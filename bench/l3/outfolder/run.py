"""LMAP-EL runner: generated cases (boundaries + random) judged by Node on src/backend/output-folder.ts at 590e20c4 (with
the path-compare.ts lines it calls), hand Rust and Pruv compared on rs/rust and rs/llvm; mutants of root.pruv; a perf
smoke (smoke, loaded) against hand.
usage: run.py [--only cases|mutants|perf] [--seed N] [--random N] [--rounds N] [--lair-copy DIR]
       run.py --hand-only   (dev: judge the hand alone, @SOL@ = hand)"""
import sys
sys.dont_write_bytecode = True
import argparse, importlib.util, json, random, re, shutil, subprocess
from pathlib import Path
HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
LAIR = Path('/Users/spica4345/Projects/lair')
LAIR_COMMIT = '590e20c4'
spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
c = importlib.util.module_from_spec(spec); spec.loader.exec_module(c)

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['cases', 'mutants', 'perf'])
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=3000)
ap.add_argument('--rounds', type=int, default=5)
ap.add_argument('--lair-copy', help='a folder holding src/backend/{output-folder,path-compare}.ts at LAIR_COMMIT')
ap.add_argument('--hand-only', action='store_true', help='dev: run the cases with the hand on both lanes')
args = ap.parse_args()

WORK.mkdir(exist_ok=True)
g, run = c.configure(WORK)
ROOT, MANIFEST, HAND = HERE / 'root.pruv', HERE / 'pruv.json', HERE / 'hand'

# The exact source lines judged, each asserted once against the file at LAIR_COMMIT (path, first line, text):
# path-compare.ts comparePaths / samePath (33-48) and comparableForm .. withinPath (76-108); output-folder.ts
# OUTPUT_FOLDER_PARENT .. outputFolderPath (12-25), overlaps (65-66), inChatFolders / applies (70-79),
# prepareOutputFolder (86-124), runFoldersOf .. previousOutputFolder (134-159). Not loaded: imports, the input /
# result types, PROBLEM / missingProblem (wire texts), real / sound (fs), prepareSessionOutputFolder; PRELUDE stands in.
PIECES = [
    ('src/backend/path-compare.ts', 33, r'''export function comparePaths(actual: string, given: string, platform: PathPlatform = process.platform): PathComparison {
  let left: string, right: string;
  if (platform === 'win32') {
    const a = windowsForm(actual), b = windowsForm(given);
    if (a === null || b === null) return 'different';
    left = a; right = b;
  } else if (platform === 'darwin') {
    left = actual.normalize('NFC'); right = given.normalize('NFC');
  } else { left = actual; right = given; }
  if (left === right) return 'same';
  return left.toLowerCase() === right.toLowerCase() ? 'case' : 'different';
}

export function samePath(actual: string, given: string, platform: PathPlatform = process.platform): boolean {
  return comparePaths(actual, given, platform) === 'same';
}'''),
    ('src/backend/path-compare.ts', 76, r'''/** 범위 판정용 비교 표기(windowsForm·NFC). 같게 볼 수 없는 윈도우 경로는 null. 여는 경로에는 쓰지 않는다. */
function comparableForm(path: string, platform: PathPlatform): string | null {
  if (platform === 'win32') return windowsForm(path);
  return platform === 'darwin' ? path.normalize('NFC') : path;
}

/**
 * 안쪽 판정용 열쇠: 플랫폼 api 의 resolve(comparableForm(path)), win32 는 소문자까지. 같게 볼 수 없는 경로는 null.
 * 경로마다 한 번만 만들어 withinKey 에 여러 번 쓴다(docs/notes/perf-candidates-2026-11-09.md C).
 */
export function insideKey(path: string, platform: PathPlatform = process.platform): string | null {
  const form = comparableForm(path, platform);
  if (form === null) return null;
  return platform === 'win32' ? win32.resolve(form).toLowerCase() : posix.resolve(form);
}

/**
 * 열쇠 둘로 pathKey 가 rootKey 안(allowSame 이면 같은 것도)인지 본다. 옛 path.relative 판정과 같은 뜻이다:
 * relative 도 두 경로를 resolve(win32 는 소문자)한 같은 값에서 시작하고, 다른 드라이브·공유면 relative 가 절대 경로를 돌려줘 밖이며
 * 열쇠로는 앞부분이 달라 밖이다. 안쪽이면 relative 는 `..` 로 시작하지 않는 조각인데 이는 앞부분이 rootKey+구분자인 것과 같다.
 * 뿌리가 `/` 나 `C:\` 처럼 구분자로 끝나면 구분자를 또 붙이지 않고 rootKey 자체를 앞부분으로 쓴다.
 */
export function withinKey(rootKey: string, pathKey: string, allowSame: boolean, platform: PathPlatform = process.platform): boolean {
  if (rootKey === pathKey) return allowSame;
  const separator = platform === 'win32' ? '\\' : '/';
  return pathKey.startsWith(rootKey.endsWith(separator) ? rootKey : rootKey + separator);
}

/** path 가 root 안(allowSame 이면 root 자신도)인가. 표기 차이만 같게 보고 `..` 나 다른 드라이브·공유는 밖으로 본다. */
export function withinPath(root: string, path: string, allowSame = true, platform: PathPlatform = process.platform): boolean {
  const a = insideKey(root, platform), b = insideKey(path, platform);
  return a !== null && b !== null && withinKey(a, b, allowSame, platform);
}'''),
    ('src/backend/output-folder.ts', 12, r'''/** 결과 폴더를 모아 두는 앱 작업 루트 바로 아래 폴더 이름 */
const OUTPUT_FOLDER_PARENT = 'Lair Outputs';

/** 설정으로 정한 결과 폴더·새 작업트리 위치 안에서 앱이 만든 폴더 자리(B-958). 앱 작업 루트 밖이어도 그 자리 안 경로는 그 대화의 작업 폴더로 허용한다(사람이 고른 위치만, 위치 전체가 아니라 앱 관리 폴더만). */
export function saveRootScope(settings: { outputRoot?: string; worktreeRoot?: string }, path: string): { path: string } | undefined {
  const scopes = [settings.outputRoot && join(settings.outputRoot, OUTPUT_FOLDER_PARENT), settings.worktreeRoot && join(settings.worktreeRoot, WORKTREE_FOLDER)];
  const scope = scopes.find((item): item is string => Boolean(item) && withinPath(item as string, path, true));
  return scope ? { path: scope } : undefined;
}

/** `<앱 작업 루트>/Lair Outputs/<createdAt 앞 10자> <대화 번호 앞 8자>`. 제목을 넣지 않아 제목이 바뀌어도 같고, 대화 기록에 저장하지 않고 번호에서 다시 계산한다. */
export function outputFolderPath(root: string, sessionId: string, createdAt: string): string {
  return join(root, OUTPUT_FOLDER_PARENT, `${createdAt.slice(0, 10)} ${sessionId.slice(0, 8)}`);
}'''),
    ('src/backend/output-folder.ts', 65, r'''// 비교는 실제 경로끼리 한다. 대소문자 무시 볼륨은 realpath 가 정본 표기를 주고, Windows 표기 차이는 withinPath 가 처리한다.
const overlaps = (left: string, right: string) => withinPath(left, right, true) || withinPath(right, left, true);'''),
    ('src/backend/output-folder.ts', 70, r'''/** 실제 경로가 앱 작업 루트의 자동 대화 폴더 부모(Lair Chats·Lair 대화) 안인가. 갈래·복사한 대화도 경로로 잡는다. */
function inChatFolders(realRoot: string, realProject: string): boolean {
  return [CHAT_FOLDER_PARENT, LEGACY_CHAT_FOLDER_PARENT].some(parent => withinPath(join(realRoot, parent), realProject, true));
}

/** 적용 조건(설계 '적용 조건' 절). 입출력 없이 값만 본다. 자동 대화 폴더 안인지는 경로 확인이 필요해 따로 본다. */
function applies(input: OutputFolderInput): boolean {
  return !input.off && Boolean(input.workspacePath) && input.mode === 'execute' && FOLDER_ENGINES.includes(input.engine)
    && !input.temporary && !input.terminal && !input.settingsAssistant && !input.participantRun;
}'''),
    ('src/backend/output-folder.ts', 86, r'''/**
 * 적용되면 결과 폴더를 준비하고 실제 경로를 돌려준다. 순서는 검사 먼저, 생성 나중이다.
 * 1) 앱 작업 루트가 있고 실제 경로·링크가 정상이다(없어진 루트는 만들지 않는다) 2) 예상 경로가 데이터 폴더와 양방향으로 포함 관계가 아니다(겹치면 problem). 작업 폴더·원본·추가 폴더와 겹치면 skip: 결과물은 작업 폴더에, 안내 없음
 * 3) Lair Outputs 와 대화 폴더 두 단계만 만들고(recursive 아님, 이미 있으면 통과) 만든 경로를 다시 검사한다. 그 밖에 실패하면 problem 이다.
 */
export async function prepareOutputFolder(input: OutputFolderInput): Promise<OutputFolderResult> {
  if (!applies(input)) return { skip: true };
  const root = input.workspacePath!;
  try {
    const realRoot = await real(root);
    const realProject = await real(input.projectPath);
    if (inChatFolders(realRoot, realProject)) return { skip: true };
    // 작업 폴더가 앱 작업 루트 자체일 때만 묻는다(그 밖에는 어떤 파일 조회도 하지 않는다).
    if ((samePath(realProject, realRoot) || realProject === realRoot) && input.isChatFolderRoot()) return { skip: true };
    // 지정한 결과 폴더 위치가 없거나 링크면(외장 디스크 분리 등) 같은 경로를 새로 만들지 않고 기본 위치로 돌아가지도 않는다. 이 요청은 결과 폴더 없이 돈다.
    const base = input.outputRoot ?? root;
    const expected = outputFolderPath(base, input.sessionId, input.createdAt);
    const previous = input.previous?.();
    const keep = previous && basename(previous) === basename(expected) && await sound(previous, '') ? previous : undefined;
    // 이전 결과 폴더가 아직 정상이면 지정 위치가 분리돼 있어도 그 폴더를 계속 쓴다. 쓸 폴더가 없을 때만 위치를 검사한다.
    if (!keep && !await sound(base, '')) return { problem: input.outputRoot ? missingProblem(input.outputRoot) : PROBLEM };
    const expectedReal = keep ? await real(keep) : outputFolderPath(await real(base), input.sessionId, input.createdAt);
    if (overlaps(expectedReal, await real(input.dataDirectory))) return { problem: PROBLEM };
    for (const other of [input.projectPath, ...(input.projectOrigin ? [input.projectOrigin] : []), ...input.extraFolders]) {
      if (overlaps(expectedReal, await real(other))) return { skip: true };
    }
    // 부모를 만들거나 발견한 직후 검사하고, 통과한 뒤에만 대화 폴더를 만든다(부모가 소스로 가는 링크여도 소스 안에 만들지 않는다).
    if (keep) return { path: keep };
    const parent = join(base, OUTPUT_FOLDER_PARENT);
    const exists = (error: NodeJS.ErrnoException) => { if (error.code !== 'EEXIST') throw error; };
    await mkdir(parent).catch(exists);
    if (!await sound(parent, base)) return { problem: PROBLEM };
    await mkdir(expected).catch(exists);
    if (!await sound(expected, base)) return { problem: PROBLEM };
    return { path: expected };
  } catch {
    return { problem: PROBLEM };
  }
}'''),
    ('src/backend/output-folder.ts', 134, r'''/** 엔진 입력·메인 자동 승인이 쓰는 쓰기 뿌리: 프로젝트 추가 폴더 뒤에 결과 폴더를 합친다. 저장된 folders 배열은 바꾸지 않는다. 둘 다 없으면 undefined. */
export function runFoldersOf(execution: { folders?: string[]; outputFolder?: string } | undefined): string[] | undefined {
  if (!execution) return undefined;
  const list = [...(execution.folders ?? []), ...(execution.outputFolder ? [execution.outputFolder] : [])];
  return list.length ? list : undefined;
}

/**
 * 위임 folder 의 기준 폴더(B-1041). 대상이 이 대화 자신의 결과 폴더(와 그 아래)이면 그 결과 폴더, 아니면 작업 폴더다.
 * 다른 대화의 결과 폴더는 이 대화 턴에 없으므로 기준이 되지 않고, 링크 조각·정본 경로 검사는 기준 폴더로 부르는 delegationFolder 가 한다.
 */
export function delegationBase(session: { id: string; createdAt: string; projectPath: string; turns: ReadonlyArray<{ execution?: { outputFolder?: string } }> }, target: string): string {
  const output = previousOutputFolder(session).previous;
  // 갈래 대화는 복사한 턴에 원본의 결과 폴더가 남으므로, 이 대화 자신의 이름(날짜·번호)인 폴더만 인정한다.
  const own = output && basename(output) === basename(outputFolderPath('', session.id, session.createdAt));
  return output && own && withinPath(output, target, true) ? output : session.projectPath;
}

/** 이 대화의 가장 최근 결과 폴더(턴에 저장된 값). 설정으로 위치를 바꿔도 같은 대화의 결과가 갈라지지 않게 prepareOutputFolder 의 previous 로 넘긴다. 없으면 빈 객체. */
export function previousOutputFolder(session: { turns: ReadonlyArray<{ execution?: { outputFolder?: string } }> }): { previous?: string } {
  for (let index = session.turns.length - 1; index >= 0; index--) {
    const folder = session.turns[index].execution?.outputFolder;
    if (folder) return { previous: folder };
  }
  return {};
}'''),
]

# Host stand-ins for the lines not loaded. windowsForm is not reached (the judge runs darwin and linux only).
# real / sound / mkdir read a per-case fs world (setWorld): real(p) is the mapped path or p, sound(p) is set
# membership, mkdir(p) rejects with EACCES for a failing path and EEXIST otherwise (the TS catch passes EEXIST).
PRELUDE = r'''import { posix, win32 } from 'node:path';
let PLATFORM = 'darwin';
const process = { get platform() { return PLATFORM; } };
const basename = (p: string) => posix.basename(p);
const join = (...parts: string[]) => posix.join(...parts);
const resolve = (...parts: string[]) => posix.resolve(...parts);
const windowsForm = (path: string): string | null => path;
const CHAT_FOLDER_PARENT = 'Lair Chats';
const LEGACY_CHAT_FOLDER_PARENT = 'Lair 대화';
const FOLDER_ENGINES: readonly string[] = ['claude', 'codex', 'agy', 'qwen', 'opencode', 'grok', 'kiro'];
const WORKTREE_FOLDER = '.lair-worktrees';
const PROBLEM = { text: 'P' };
const missingProblem = (path: string) => ({ text: 'M' + path });
let REAL = new Map<string, string>();
let SOUND = new Set<string>();
let MKFAIL = new Set<string>();
export function setWorld(real: [string, string][], sound: string[], mkfail: string[]) { REAL = new Map(real); SOUND = new Set(sound); MKFAIL = new Set(mkfail); }
const real = async (path: string): Promise<string> => REAL.has(path) ? REAL.get(path)! : path;
async function sound(path: string, below: string): Promise<boolean> { return SOUND.has(path); }
const mkdir = async (path: string) => { const e: any = new Error(path); e.code = MKFAIL.has(path) ? 'EACCES' : 'EEXIST'; throw e; };
const cut16 = (s: string, n: number) => { const t = s.slice(0, n); const c = t.charCodeAt(t.length - 1); return c >= 0xd800 && c <= 0xdbff ? t.slice(0, -1) : t; };'''

# spec.ts = lair.ts with the port's rules (README KD rows): KD-1 a cut never splits a surrogate pair; KD-2 a relative
# path is outside (no cwd); KD-3 no NFC (darwin -> linux compare, LG-19).
SPEC_EDITS = [
    ('KD-1', '`${createdAt.slice(0, 10)} ${sessionId.slice(0, 8)}`', '`${cut16(createdAt, 10)} ${cut16(sessionId, 8)}`'),
    ('KD-2', '  const a = insideKey(root, platform), b = insideKey(path, platform);',
     "  if (!root.startsWith('/') || !path.startsWith('/')) return false;\n  const a = insideKey(root, platform), b = insideKey(path, platform);"),
    ('KD-3', "let PLATFORM = 'darwin';", "let PLATFORM = 'linux';"),
]


def source_text(path):
    if args.lair_copy:
        return (Path(args.lair_copy) / path).read_text()
    return subprocess.run(['git', '-C', str(LAIR), 'show', f'{LAIR_COMMIT}:{path}'], capture_output=True, text=True,
                          check=True).stdout


def lair_copy():
    """lair.ts (prelude + the judged lines as of LAIR_COMMIT), spec.ts (lair.ts + SPEC_EDITS)"""
    dst = WORK / 'lair'
    if dst.exists():
        shutil.rmtree(dst)
    dst.mkdir()
    for path, first, w in PIECES:
        lines = source_text(path).split('\n')
        n = w.count('\n') + 1
        hits = [i for i in range(len(lines)) if '\n'.join(lines[i:i + n]) == w]
        assert hits == [first - 1], (path, first, w[:60], hits)
        print(f'source: {path} {first}-{first + n - 1} ({n} lines) match {LAIR_COMMIT} once')
    s = PRELUDE + '\n\n' + '\n\n'.join(w for _, _, w in PIECES) + '\nexport { applies };\n'
    (dst / 'lair.ts').write_text(s)
    for _, old, new in SPEC_EDITS:
        assert s.count(old) == 1, old
        s = s.replace(old, new)
    (dst / 'spec.ts').write_text(s)
    return dst


# ---------------------------------------------------------------- cases
def hx(s):
    return s.encode('utf-8').hex() or '-'


def hex_list(items):
    return ','.join('k' + s.encode('utf-8').hex() for s in items) if items else '-'


E = '😀'
NFD = 'é'
SEGS = ['w', 'Lair Chats', 'Lair 대화', 'Lair Outputs', '.lair-worktrees', '..', '.', '', 'a', 'x y', NFD, 'é', E,
        '2026-12-05 abcdefgh', 'W', 'lair chats']
ROOTS = ['/w', '/w/', '/Users/me/Lair', '/', '/w/../w', '/w/./', '/w/Lair Chats', '/w/Lair Outputs', 'rel/w', '',
         '/' + NFD, '/é', '/W', '//w', '/w/Lair Chats/s']
STAMPS = ['2026-12-05T01:02:03.000Z', '', 'short', '2026-12-0' + E, E * 6, '가나다라마바사아자차카', 'a/b/../c', '..',
          'x' * 20, '2026-12-05', '123456789' + E, '/abs/x', '. ']
IDS = ['4587db90-1234-5678', '', 'ab', '1234567' + E, '/../..', '가' * 10, 'abcdefgh', 'abc/defgh', E * 5, '..']


def r_path(r, abs_=True):
    n = r.randint(0, 4)
    p = '/'.join(r.choice(SEGS) for _ in range(n))
    if abs_ or r.random() < 0.8:
        p = r.choice(['/w/', '/', '/Users/me/Lair/', '/data/', '//', '/w/Lair Outputs/']) + p
    if r.random() < 0.15:
        p += '/'
    return p


def out_name(created, sid):
    # outputFolderPath for clean inputs (no '/' or dots and no cut surrogate): only used to aim the fs world
    return f'Lair Outputs/{created[:10]} {sid[:8]}'


def gen_cases():
    r = random.Random(args.seed)
    cases = []
    # applies: every flag alone and random mixes
    base = dict(p='A', off=0, ws=hx('/w'), mode=2, engine=1, temp=0, term=0, assist=0, part=0)
    cases.append(dict(base))
    for k, v in [('off', 1), ('ws', '-'), ('mode', 0), ('mode', 1), ('mode', 3), ('engine', 0), ('engine', 8),
                 ('engine', 7), ('engine', -1), ('temp', 1), ('term', 1), ('assist', 1), ('part', 1)]:
        cases.append({**base, k: v})
    for _ in range(args.random // 10):
        cases.append(dict(p='A', off=int(r.random() < .2), ws=r.choice([hx('/w'), '-', hx('rel')]), mode=r.randint(0, 3),
                          engine=r.randint(-1, 8), temp=int(r.random() < .2), term=int(r.random() < .2),
                          assist=int(r.random() < .2), part=int(r.random() < .2)))
    # outputFolderPath
    for root in ROOTS:
        for st in STAMPS:
            cases.append(dict(p='O', root=hx(root), sid=hx(r.choice(IDS)), at=hx(st)))
    for sid in IDS:
        cases.append(dict(p='O', root=hx('/w'), sid=hx(sid), at=hx(STAMPS[0])))
    # withinPath
    for a in ROOTS:
        for b in ROOTS:
            cases.append(dict(p='I', a=hx(a), b=hx(b)))
    for _ in range(args.random // 3):
        a = r_path(r, False)
        b = a + '/' + r_path(r, False).lstrip('/') if r.random() < .4 else r_path(r, False)
        cases.append(dict(p='I', a=hx(a), b=hx(b)))
    # saveRootScope
    for o in ['', '/o', 'rel', '/o/', '/w']:
        for t in ['', '/t', 'rel', '/w']:
            for path in ['/o/Lair Outputs', '/o/Lair Outputs/x', '/t/.lair-worktrees/a', '/w/Lair Outputs/z',
                         '/w/.lair-worktrees', '/o/Lair Outputsx', 'rel/Lair Outputs/x', '/o/./Lair Outputs/../Lair Outputs/q', '']:
                cases.append(dict(p='S', o=hx(o), t=hx(t), path=hx(path)))
    for _ in range(args.random // 10):
        cases.append(dict(p='S', o=hx(r.choice(['', '/o', '/w', r_path(r)])), t=hx(r.choice(['', '/t', '/w', r_path(r)])),
                          path=hx(r_path(r, False))))
    # runFoldersOf, previousOutputFolder
    for folders in [None, [], [''], ['/a'], ['/a', '/b', ''], ['', '']]:
        for out in ['', '/o']:
            cases.append(dict(p='R', has=int(folders is not None), folders=hex_list(folders or []), out=hx(out)))
    for turns in [[], [''], ['/a'], ['/a', ''], ['', '/a', ''], ['/a', '/b'], ['', '', '']]:
        cases.append(dict(p='V', turns=hex_list(turns)))
    for _ in range(args.random // 20):
        cases.append(dict(p='V', turns=hex_list([r.choice(['', '', '/a', '/b/c']) for _ in range(r.randint(0, 6))])))
    # delegationBase
    for _ in range(args.random // 4):
        sid, at = r.choice(IDS), r.choice(STAMPS)
        own = r.choice(['/w', '/o', '/w/x/']) + '/' + out_name(at, sid) + r.choice(['', '/', '//'])
        prev = r.choice([own, own, '', '/w/Lair Outputs/other', r_path(r), 'rel/' + out_name(at, sid)])
        turns = r.choice([[prev], [prev, ''], ['', prev], [prev, '/x'], []])
        target = r.choice([prev, prev + '/sub', prev + '/../x', '/w', r_path(r), 'rel', ''])
        cases.append(dict(p='D', turns=hex_list(turns), sid=hx(sid), at=hx(at), proj=hx('/w/proj'), target=hx(target)))
    # prepareOutputFolder with an fs world
    for _ in range(args.random):
        cases.append(p_case(r))
    return cases


def p_case(r):
    root = r.choice(['/w', '/w', '/Users/me/Lair', '/w/'])
    has_or = r.random() < .4
    out_root = r.choice(['/ext', '', '/w', '/w/sub', '/data']) if has_or else ''
    sid, at = r.choice(['4587db90abc', 'abcdefgh', 'x']), r.choice(['2026-12-05T01:02:03Z', '2026-01-01'])
    base = out_root if has_or else root
    exp = base.rstrip('/') + '/' + out_name(at, sid)
    project = r.choice(['/proj', root, root + '/Lair Chats/c', root + '/Lair 대화/c', '/w/' + NFD, exp, exp + '/in',
                        '/ext', root.rstrip('/') + '/Lair Outputs'])
    data = r.choice(['/data', '/data', exp + '/d', '/w', base])
    origin = r.choice(['', '', '/orig', exp, base])
    extras = r.sample(['/e1', '/e2', exp + '/e', '/w', '/w/Lair Outputs'], r.randint(0, 3))
    prev = r.choice(['', exp, '/old/Lair Outputs/' + out_name(at, sid)[13:], '/old/other', exp + '/'])
    turns = r.choice([[], [prev], [prev, ''], ['/zz', prev]])
    cands = [root, base, out_root, prev, exp, base.rstrip('/') + '/Lair Outputs', project, data, origin] + extras
    real = [(p, r.choice(['/real' + p, root, exp, '/data', '/proj', p.upper()])) for p in cands if p and r.random() < .1]
    sound = [p for p in cands if p and r.random() < .8]
    mkfail = [p for p in cands if p and r.random() < .05]
    return dict(p='P', off=int(r.random() < .05), mode=2 if r.random() < .95 else 1, engine=r.choice([1, 2, 7, 7, 0]),
                ws=hx(root if r.random() < .97 else ''), hor=int(has_or), oroot=hx(out_root), data=hx(data),
                proj=hx(project), origin=hx(origin), extras=hex_list(extras), sid=hx(sid), at=hx(at),
                turns=hex_list(turns), chat=int(r.random() < .5),
                rk=hex_list([k for k, _ in real]), rv=hex_list([v for _, v in real]), sound=hex_list(sound),
                mkfail=hex_list(mkfail))


ORDER = {'A': 'off ws mode engine temp term assist part', 'O': 'root sid at', 'I': 'a b', 'S': 'o t path',
         'R': 'has folders out', 'V': 'turns', 'D': 'turns sid at proj target',
         'P': 'off mode engine ws hor oroot data proj origin extras sid at turns chat rk rv sound mkfail'}


def harness_line(cs):
    return ' '.join([cs['p']] + [str(cs[k]) for k in ORDER[cs['p']].split()])


OUTIMPL = 'impl Bytes for sol::pruv_owned::PruvOwned<u8> { fn bytes(&self) -> &[u8] { self.as_slice() } }'


def manifest(root):
    root = Path(root)
    if root == ROOT:
        return MANIFEST
    m = root.parent / 'pruv.json'
    m.write_text(json.dumps({**json.loads(MANIFEST.read_text()), 'root': root.name}))
    return m


def build(backend, tag, root=None):
    """root: optional mutant root.pruv (its folder gets form.pruv). Returns (exe, err)."""
    out = WORK / tag
    out.mkdir(exist_ok=True)
    if args.hand_only:
        sol = {'rs': str(out / 'hand_sol.rs'), 'll': None}
        Path(sol['rs']).write_text(f'#[path = "{HAND}/form.rs"] mod form;\n' + (HAND / 'outfolder.rs').read_text()
                                   .replace('use super::form;', ''))
    else:
        root = root or ROOT
        if root != ROOT:
            shutil.copy(HERE / 'form.pruv', Path(root).parent / 'form.pruv')
        sol = g.compile_pruv('rs', str(root), str(out), backend, ['--manifest', str(manifest(root))])
        if sol['rc']:
            return None, sol['errors'] or sol['stderr']
    extra = []
    if sol['ll']:
        extra, err = g.build_llvm_objects(sol['ll'], 'outfolder', str(out))
        if err:
            raise RuntimeError(err)
    harness = out / 'main.rs'
    harness.write_text((HERE / 'harness.rs').read_text().replace('@SOL@', sol['rs']).replace('@HAND@', str(HAND))
                       .replace('@OUTIMPL@', OUTIMPL if sol['ll'] else ''))
    exe = out / 'runner'
    p = subprocess.run([g.RUSTC, '-O', '--edition', '2021', str(harness), '-o', str(exe), *extra], capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-3000:])
    return exe, None


def judged_cases():
    cases = gen_cases()
    (WORK / 'cases.json').write_text(json.dumps(cases))
    lair = lair_copy()
    p = subprocess.run(['node', str(HERE / 'judge.mjs'), str(lair), str(WORK / 'cases.json')], capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-2000:])
    expect = p.stdout.split('\n')[:-1]
    assert len(expect) == len(cases), (len(expect), len(cases))
    (WORK / 'cases.txt').write_text('\n'.join(harness_line(cs) for cs in cases) + '\n')
    return cases, expect


def compare(exe, cases, expect, lanes=('hand', 'pruv')):
    p = subprocess.run([str(exe), 'cases', str(WORK / 'cases.txt')], capture_output=True, text=True, timeout=1800)
    if p.returncode:
        return None, p.stderr[-500:]
    got = p.stdout.split('\n')[:-1]
    assert len(got) == len(cases)
    diffs, kd = [], {}
    for cs, e, line in zip(cases, expect, got):
        h, s = line.split('\t')
        ts, want = e.split('\t')
        if ts != want:
            kd[cs['p']] = kd.get(cs['p'], 0) + 1
        res = {'hand': h, 'pruv': s}
        for lane in lanes:
            if res[lane] != want:
                diffs.append((lane, cs, want, res[lane]))
    return (diffs, kd), None


def unhex(h):
    return '' if h == '-' else bytes.fromhex(h).decode('utf-8')


def show(cs):
    out = {}
    for k, v in cs.items():
        if isinstance(v, str) and k != 'p':
            v = [unhex(x[1:] or '-') for x in v.split(',')] if v.startswith('k') else unhex(v)
        out[k] = v
    return out


def run_cases(cases, expect):
    failed = False
    per = {}
    for cs in cases:
        per[cs['p']] = per.get(cs['p'], 0) + 1
    for _, backend in c.PAIRS:
        exe, err = build(backend, f'rs_{backend}')
        if err:
            print(f'rs/{backend}: compile/verify failed: {err}'); failed = True; continue
        res, err = compare(exe, cases, expect)
        if err:
            print(f'rs/{backend}: runner failed: {err}'); failed = True; continue
        diffs, kd = res
        by = {}
        for lane, cs, _, _ in diffs:
            by[f"{lane}:{cs['p']}"] = by.get(f"{lane}:{cs['p']}", 0) + 1
        print(f'rs/{backend}: {len(cases)} cases {per}, {len(diffs)} unexplained differences {by}; '
              f'lair.ts != spec.ts (KD) on {sum(kd.values())} cases {kd}', flush=True)
        for lane, cs, want, got in diffs[:12]:
            print('  DIFF', lane, str(show(cs))[:400], '\n    want', want[:200], '\n    got ', got[:200])
        failed |= bool(diffs)
        if args.hand_only:
            break
    return failed


# ---------------------------------------------------------------- mutants
# (name, old, new): each old text is in root.pruv once.
MUTANTS = [
    ('engine_range', '  return code >= 1 && code <= 7;', '  return code >= 1 && code <= 6;'),
    ('utf16_pair_one_unit', '    let mut n: i64 = 2;', '    let mut n: i64 = 1;'),
    ('base_end_no_trim', '  while e > 1 && p[e - 1] == 47', '  while false && p[e - 1] == 47'),
    ('chat_parent_text', 'join(real_root, "Lair Chats")', 'join(real_root, "Lair Chat")'),
    ('base_missing_as_problem', '      if len(output_root) == 0 {\n        return PROBLEM;', '      if len(output_root) == 0 {\n        return MISSING;'),
    ('origin_check_off', 'if len(real_origin) > 0 && overlaps(expected_real, real_origin)', 'if false && overlaps(expected_real, real_origin)'),
    ('prev_index_first', 'if len(vec_get::<String>(folders, k - 1)) > 0 {', 'if len(vec_get::<String>(folders, k - 1)) > 0 && k == 1 {'),
]


def run_mutants(cases, expect):
    mdir = WORK / 'mutants'
    mdir.mkdir(exist_ok=True)
    results = []
    src = ROOT.read_text()
    for name, old, new in MUTANTS:
        assert src.count(old) == 1, name
        d = mdir / name
        d.mkdir(exist_ok=True)
        (d / 'root.pruv').write_text(src.replace(old, new))
        exe, err = build('rust', f'mut_{name}', d / 'root.pruv')
        if err:
            code = err[0].get('code') if isinstance(err, list) and err else str(err)[:60]
            status = f'rejected ({code})'
        else:
            res, rerr = compare(exe, cases, expect, lanes=('pruv',))
            status = 'detected (runner failed)' if rerr else f'detected ({len(res[0])} cases)' if res[0] else 'SURVIVED'
        results.append({'mutant': name, 'status': status})
        print(f'mutant {name}: {status}', flush=True)
    (WORK / 'mutants.json').write_text(json.dumps(results, indent=1))
    return any(r['status'] == 'SURVIVED' for r in results)


# ---------------------------------------------------------------- perf
def run_perf():
    for _, backend in c.PAIRS:
        exe, err = build(backend, f'rs_{backend}')
        if err:
            print(f'rs/{backend}: compile/verify failed: {err}'); continue
        rows = {}
        for cell in ['ofp', 'verdict', 'prev_m', 'prev_l', 'deleg']:
            p = subprocess.run([str(exe), 'perf', str(args.rounds), cell], capture_output=True, text=True, timeout=3600)
            if p.returncode:
                print(f'rs/{backend}: perf failed {p.stderr[-500:]}'); break
            for line in p.stdout.splitlines():
                j = json.loads(line)
                rows[(j['lane'], j['n'])] = j
        print(f'\nrs/{backend} perf, smoke, loaded (median ns per round over {args.rounds} rounds; ratio = Pruv / hand; allocs per round)')
        for (lane, n), j in rows.items():
            if lane.endswith('_pruv'):
                h = rows[(lane[:-5] + '_hand', n)]
                print(f"  {lane[:-5]:<22} {n:<12} pruv {j['median_ns']:>12} hand {h['median_ns']:>12} "
                      f"ratio {j['median_ns'] / max(h['median_ns'], 1):6.3f} allocs {j['allocs_per_round']}/{h['allocs_per_round']}"
                      f"{'' if j['check'] == h['check'] else '  CHECK MISMATCH'}", flush=True)


def check_structure():
    """the fn names of root.pruv and the hand, in file order (same pieces, same order)"""
    pat = re.compile(r'^(?:pub )?fn (\w+)', re.M)
    pv, hd = pat.findall(ROOT.read_text()), pat.findall((HAND / 'outfolder.rs').read_text())
    print(f'structure: {len(pv)} fns in root.pruv, {len(hd)} in hand, '
          + ('same names in the same order' if pv == hd else f'DIFFER {pv} != {hd}'))
    return pv != hd


failed = False if args.hand_only else check_structure()
if args.only in (None, 'cases', 'mutants'):
    cases, expect = judged_cases()
    if args.only in (None, 'cases'):
        failed |= run_cases(cases, expect)
    if args.only in (None, 'mutants') and not args.hand_only:
        failed |= run_mutants(cases, expect)
if args.only in (None, 'perf'):
    run_perf()
sys.exit(1 if failed else 0)
