"""LMAP-FA runner: generated cases (boundaries + random) judged by Node on src/backend/project-folders.ts at 67a8cfa4 (with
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
LAIR_COMMIT = '67a8cfa4'
spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
c = importlib.util.module_from_spec(spec); spec.loader.exec_module(c)

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['cases', 'mutants', 'perf'])
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=3000)
ap.add_argument('--rounds', type=int, default=5)
ap.add_argument('--lair-copy', help='a folder holding src/backend/{project-folders,path-compare}.ts at LAIR_COMMIT')
ap.add_argument('--hand-only', action='store_true', help='dev: run the cases with the hand on both lanes')
args = ap.parse_args()

WORK.mkdir(exist_ok=True)
g, run = c.configure(WORK)
ROOT, MANIFEST, HAND = HERE / 'root.pruv', HERE / 'pruv.json', HERE / 'hand'

# The exact source lines judged, each asserted once against the file at LAIR_COMMIT (path, first line, text):
# path-compare.ts comparableForm .. withinPath (76-108); project-folders.ts 11-133 (all but the comment head and the
# imports). PRELUDE stands in for the imports.
PIECES = [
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
    ('src/backend/project-folders.ts', 11, r'''/** 검증에 필요한 값. 바깥 프로젝트 검증이 앱 데이터 폴더와 겹치는지 보려고 요구하는 것 하나뿐이다. */
export interface ProjectFolderContext { dataDirectory: string }

const platform = process.platform;
/** 대소문자를 가리지 않는 플랫폼은 소문자로 맞춰 비교한다(workspace.ts 와 같은 방식). */
const folded = (path: string) => platform === 'darwin' || platform === 'win32' ? path.toLowerCase() : path;
const inside = (root: string, path: string) => withinPath(folded(root), folded(path), true, platform);

/** 없어진 폴더(바깥 프로젝트 검증이 던진 '찾을 수 없음' 계열 문제)인가. 폴더 자리에 파일이 있는 경우도 같은 분류다. */
function isMissing(error: unknown): boolean {
  return error instanceof Error && (error as { problem?: unknown }).problem === 'missing';
}

/** 프로젝트 등록 전용 거절 문구 키 → 추가 폴더 문구 키. 인자는 그대로 둔다. */
const FOLDER_WORDING: Record<string, string> = {
  'wireWork.folder.project.tooWide': 'wireWork.projectFolders.tooWide',
  'wireWork.folder.project.systemFolder': 'wireWork.projectFolders.systemFolder',
  'wireWork.folder.project.dataFolder': 'wireWork.projectFolders.dataFolder',
  'wireWork.folder.project.denied': 'wireWork.projectFolders.denied',
  'wireWork.folder.project.other': 'wireWork.projectFolders.other',
  'wireWork.folder.project.pseudo': 'wireWork.projectFolders.pseudo',
};

/** 바깥 프로젝트 검증이 던진 등록 전용 문구를 추가 폴더 문구로 바꿔 던진다(오류 코드도 함께 옮긴다). 없어진 폴더(missing)와 그 밖의 오류는 그대로 둔다. */
function asFolderError(error: unknown): unknown {
  const text = wireOf(error);
  const key = text && FOLDER_WORDING[text.key];
  const code = (error as { code?: unknown }).code;
  return key ? new WireError({ key, ...(text.args ? { args: text.args } : {}) }, undefined, typeof code === 'string' ? code : undefined) : error;
}

/** 넓은 범위 동의: 이번 요청에서 새로 더하는 폴더의 broad(checkRunFolders 는 저장된 폴더라 inherited). */
export interface FolderConsent { broad?: boolean }

/** 추가 폴더 하나를 정본 경로로 바꾸고 거절할 곳을 거른다(checkBroad 한 곳). 없어진 폴더는 isMissing 오류 그대로 던진다. */
function canonicalFolder(path: string, context: ProjectFolderContext, secret: (real: string) => boolean, consent: FolderConsent | 'inherited'): string {
  const options = consent === 'inherited' ? { consent: 'inherited' as const } : (consent.broad ? { consent: 'human' as const } : {});
  try { return validateOutsideProject(path, context.dataDirectory, { ...options, secret }); } catch (error) { throw asFolderError(error); }
}

/** 정본 경로 목록의 중복을 없애고 개수, 기본 폴더와의 겹침, 서로의 겹침을 본다. */
function settle(base: string, canonicals: string[]): string[] {
  const seen = new Set<string>();
  const unique = canonicals.filter(path => !seen.has(folded(path)) && Boolean(seen.add(folded(path))));
  if (unique.length > PROJECT_FOLDER_LIMIT) throw new WireError(wire('wireWork.projectFolders.tooMany', { limit: PROJECT_FOLDER_LIMIT }));
  let baseReal = base;
  try { baseReal = realpathSync(base); } catch { /* 기본 폴더가 없으면 준 경로로 비교한다. 기본 폴더 문제는 부르는 쪽이 따로 막는다. */ }
  for (const path of unique) {
    if (inside(baseReal, path) || inside(path, baseReal)) throw new WireError(wire('wireWork.projectFolders.sameAsBase', { path }));
  }
  for (const [index, path] of unique.entries()) {
    const other = unique.slice(index + 1).find(next => inside(path, next) || inside(next, path));
    if (other) throw new WireError(wire('wireWork.projectFolders.overlap', { path, other }));
  }
  return unique;
}

/**
 * 저장하기 전 검증. 각 경로를 바깥 프로젝트 검증(checkBroad: 가짜 파일 체계·앱 데이터 겹침 거절, 넓은 범위는 consent 의 broad 가 있어야 통과)으로 정본화하고,
 * 중복을 없애고 기본 폴더·서로와 겹치면 거절하고 8개를 넘으면 거절한다.
 * 정본 경로 목록을 돌려준다. 새로 더하는 없는 폴더는 거절한다.
 * stored 는 이미 저장돼 있던 경로다. 글자 그대로 같은 것은 디스크 검증 없이 두어(없어진 폴더도 하나씩 뺄 수 있게) 개수·겹침 검사만 받는다.
 */
export function validateProjectFolders(base: string, folders: string[], context: ProjectFolderContext, stored: string[] = [], consent: FolderConsent = {}): string[] {
  if (folders.length > PROJECT_FOLDER_LIMIT) throw new WireError(wire('wireWork.projectFolders.tooMany', { limit: PROJECT_FOLDER_LIMIT }));
  const secret = folders.length ? sensitiveFolderCheck() : () => false;
  const canonicals = folders.map(path => {
    if (stored.includes(path)) return path;
    try { return canonicalFolder(path, context, secret, consent); } catch (error) {
      if (isMissing(error)) throw new WireError(wire('wireWork.projectFolders.notFound', { path }));
      throw error;
    }
  });
  return settle(base, canonicals);
}

/**
 * 요청을 시작할 때의 검증. 없어진 폴더(없음·폴더 아님)만 missing 에 준 경로 그대로 모으고 나머지는 모두 위와 같이 거절한다.
 * folders 는 남은 폴더의 정본 경로다.
 */
export function checkRunFolders(base: string, folders: string[], context: ProjectFolderContext): { folders: string[]; missing: string[] } {
  const secret = folders.length ? sensitiveFolderCheck() : () => false;
  const canonicals: string[] = [];
  const missing: string[] = [];
  for (const path of folders) {
    try {
      // 저장된 폴더라 저장 때 사람이 동의한 것으로 본다(가짜 파일 체계·데이터 폴더 판정은 그대로).
      const canonical = canonicalFolder(path, context, secret, 'inherited');
      // 저장 뒤에 폴더가 링크로 바뀌어 정본이 달라졌으면 다른 폴더를 쓰기 뿌리로 고정하지 않고 거절한다.
      // 저장된 경로는 저장 때 정본화한 값이라 대소문자를 접지 않고 글자 그대로 비교한다.
      if (canonical !== path) throw new WireError(wire('wireWork.projectFolders.moved', { path, canonical }));
      canonicals.push(canonical);
    } catch (error) {
      if (!isMissing(error)) throw error;
      missing.push(path);
    }
  }
  return { folders: settle(base, canonicals), missing };
}

/**
 * 프로젝트의 추가 폴더를 실행에 실어 보내는 엔진(Claude --add-dir, Codex writableRoots, agy --add-dir, qwen --include-directories,
 * grok --add-dir, opencode external_directory). Kiro 는 엔진에 넘길 수단이 없어 요청 문맥 한 줄과 앱 승인으로만 덮는다.
 */
export const FOLDER_ENGINES: readonly string[] = ['claude', 'codex', 'agy', 'qwen', 'opencode', 'grok', 'kiro'];

/**
 * 요청을 시작할 때 고정할 추가 폴더. 엔진이 추가 폴더를 못 쓰거나 프로젝트에 묶은 폴더가 없으면 undefined(칸을 두지 않음).
 * 없어진 폴더가 있으면 omitMissing 이 아닌 한 보내기를 확정 거절하고, 검증 실패(민감 경로 등)는 언제나 거절한다.
 * base 는 프로젝트 원본 경로다(작업트리 대화도 추가 폴더는 원본 경로 그대로).
 */
export function pinRunFolders(engine: string, project: { path: string; folders?: Array<{ path: string }> } | undefined,
  omitMissing: boolean, context: ProjectFolderContext): string[] | undefined {
  if (!FOLDER_ENGINES.includes(engine) || !project?.folders?.length) return undefined;
  const checked = checkRunFolders(project.path, project.folders.map(folder => folder.path), context);
  if (checked.missing.length && !omitMissing) throw projectFoldersMissingError(checked.missing.map(path => basename(path) || path));
  return checked.folders.length ? checked.folders : undefined;
}

/** 없어진 추가 폴더 때문에 보내기를 막는 오류. 화면이 코드로 갈라 '빼고 보내기'를 고르게 한다. names 는 폴더 이름들이다. */
export function projectFoldersMissingError(names: string[]): WireError {
  return new WireError(wire('wireWork.projectFolders.missingOnSend', { names: names.join(', ') }), undefined, 'project-folders-missing');
}'''),
]
# Host stand-ins for the imports. `platform` is read once at module load: judge.mjs loads each module twice (darwin and
# linux) with globalThis.__PF set first. windowsForm / win32 are not reached (no win32 cases, KD-4). The per-case world:
# realpathSync(base) gives the mapped real path or throws for a failing base; validateOutsideProject reads a kind per
# path (0 fine, 1 missing: an Error with problem 'missing' and a generic wire text, 2..7 a FOLDER_WORDING key (2 tooWide
# only without a consent option), 8 a plain Error, 9 a wire text outside FOLDER_WORDING) and returns the mapped
# canonical path or the path.
PRELUDE = r'''import { posix, win32 } from 'node:path';
const PLATFORM = (globalThis as any).__PF;
const process = { platform: PLATFORM };
type PathPlatform = string;
const basename = (p: string) => posix.basename(p);
const windowsForm = (path: string): string | null => path;
const PROJECT_FOLDER_LIMIT = 8;
class WireError extends Error {
  i18n: any; code?: string;
  constructor(i18n: any, _cause?: unknown, code?: string) { super(i18n.key); this.i18n = i18n; this.code = code; }
}
const wire = (key: string, args?: any) => args ? { key, args } : { key };
const wireOf = (v: any) => v?.i18n;
const sensitiveFolderCheck = () => (_real: string) => false;
const WORDS = ['tooWide', 'systemFolder', 'dataFolder', 'denied', 'other', 'pseudo'];
let BASE = new Map<string, string>();
let BASEFAIL = new Set<string>();
let KIND = new Map<string, number>();
let CANON = new Map<string, string>();
export function setWorld(base: [string, string][], baseFail: string[], kind: [string, number][], canon: [string, string][]) {
  BASE = new Map(base); BASEFAIL = new Set(baseFail); KIND = new Map(kind); CANON = new Map(canon);
}
function realpathSync(path: string): string {
  if (BASEFAIL.has(path)) throw new Error('ENOENT ' + path);
  return BASE.has(path) ? BASE.get(path)! : path;
}
function validateOutsideProject(path: string, _data: string, options: { consent?: string; secret: (real: string) => boolean }): string {
  const k = KIND.get(path) ?? 0;
  if (k === 1) { const e: any = new Error(path); e.problem = 'missing'; e.i18n = { key: 'wireWork.folder.generic.missing', args: { path } }; throw e; }
  if (k >= 2 && k <= 7 && !(k === 2 && options.consent)) throw new WireError({ key: 'wireWork.folder.project.' + WORDS[k - 2], args: { path } }, undefined, 'c' + k);
  if (k === 8) throw new Error(path);
  if (k === 9) throw new WireError({ key: 'wireWork.folder.generic.notDir', args: { path } }, undefined, 'c9');
  return CANON.has(path) ? CANON.get(path)! : path;
}'''

# spec.ts = lair.ts with the port's rules (README KD rows): KD-1 folded lowers ASCII A-Z only; KD-2 a relative path is
# outside (no cwd); KD-3 no NFC on darwin (LG-19).
SPEC_EDITS = [
    ('KD-1', "platform === 'darwin' || platform === 'win32' ? path.toLowerCase() : path;",
     "platform === 'darwin' || platform === 'win32' ? path.replace(/[A-Z]/g, ch => ch.toLowerCase()) : path;"),
    ('KD-2', '  const a = insideKey(root, platform), b = insideKey(path, platform);',
     "  if (!root.startsWith('/') || !path.startsWith('/')) return false;\n  const a = insideKey(root, platform), b = insideKey(path, platform);"),
    ('KD-3', "  return platform === 'darwin' ? path.normalize('NFC') : path;", '  return path;'),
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
    s = PRELUDE + '\n\n' + '\n\n'.join(w for _, _, w in PIECES) + '\n'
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
NFD = 'é'
BASES = ['/p', '/p/', '/P', '/Users/me/proj', '/', '/p/../p', 'rel', '', '/p/sub', '/' + NFD, '/é', '/Ä']
SEGS = ['a', 'A', 'b', 'p', 'P', 'sub', '..', '.', '', 'x y', NFD, 'é', 'É', E, 'Ä', 'ä', 'data', 'Lair', 'Zz', 'zZ', 'z', 'Z']
ROOTS = ['/e/', '/', '/p/', '/E/', '//', '/Users/me/', 'rel/', '/data/']


def r_path(r):
    n = r.randint(0, 3)
    p = r.choice(ROOTS) + '/'.join(r.choice(SEGS) for _ in range(n))
    if r.random() < 0.1:
        p = p.lstrip('/')
    if r.random() < 0.1:
        p += '/'
    return p


def r_world(r, paths):
    """per-path kind (weighted to 0) and canonical path; a base real or a failing base"""
    kinds, canon = [], []
    for p in dict.fromkeys(paths):
        x = r.random()
        if x < 0.75:
            continue
        k = r.choice([1, 1, 2, 2, 3, 4, 5, 6, 7, 8, 9, 0])
        kinds.append((p, k))
        if k == 0 and p:
            canon.append((p, r.choice([p.upper(), p + '/x', '/real' + p, p.rstrip('/'), p.lower()])))
    return kinds, canon


def world_fields(r, base, paths, rate=0.12):
    kinds, canon = r_world(r, paths) if r.random() < 0.7 else ([], [])
    if r.random() > 0.5:
        kinds = [(p, k) for p, k in kinds if r.random() < rate * 4]
    bfail = int(r.random() < 0.1)
    breal = r.choice([base, base, base.upper(), '/real' + base, '/e', '/'])
    return dict(base=hx(base), bfail=bfail, breal=hx(breal), kk=hex_list([p for p, _ in kinds]),
                kv=','.join(str(k) for _, k in kinds) or '-', ck=hex_list([p for p, _ in canon]),
                cv=hex_list([v for _, v in canon]))


def gen_cases():
    r = random.Random(args.seed)
    cases = []
    pf = lambda: r.choice(['d', 'l'])
    # names (projectFoldersMissingError)
    for names in [[], [''], ['a'], ['a', 'b'], ['a', '', 'c'], [E, NFD, 'x y'], ['a, b', 'c'], ['x' * 70, 'y']]:
        cases.append(dict(p='N', names=hex_list(names)))
    # validateProjectFolders: boundaries
    fixed = [[], ['/e/a'], ['/e/a', '/e/a'], ['/e/a', '/E/A'], ['/e/a', '/e/a/b'], ['/e/a/b', '/e/a'], ['/e/a', '/e/ab'],
             ['/p'], ['/p/x'], ['/'], ['/e/a', '/e/b/../a'], ['/e/' + NFD, '/e/é'], ['/e/Ä', '/e/ä'], ['rel', '/e/a'],
             ['/e/%d' % i for i in range(8)], ['/e/%d' % i for i in range(9)], ['/e/%d' % i for i in range(8)] + ['/e/0'],
             ['/e/%d' % i for i in range(8)] + ['/E/0'], ['', '/e/a'], ['/e/a/', '/e/a']]
    for folders in fixed:
        for base in ['/p', '/e', '/P', 'rel', '/e/a/b']:
            for p_ in 'dl':
                cases.append(dict(p='V', pf=p_, **world_fields(random.Random(0), base, []), folders=hex_list(folders),
                                  stored='-', broad=0))
    # kinds one by one, stored skip, consent
    for k in range(10):
        for broad in (0, 1):
            for st in (0, 1):
                w = dict(base=hx('/p'), bfail=0, breal=hx('/p'), kk=hex_list(['/e/b']), kv=str(k), ck='-', cv='-')
                cases.append(dict(p='V', pf='d', **w, folders=hex_list(['/e/a', '/e/b', '/e/c']),
                                  stored=hex_list(['/e/b'] if st else []), broad=broad))
                cases.append(dict(p='C', pf='l', **w, folders=hex_list(['/e/a', '/e/b', '/e/c'])))
                cases.append(dict(p='P', pf='d', **w, engine=1, has=1, folders=hex_list(['/e/a', '/e/b', '/e/c']), omit=st))
    # random
    for _ in range(args.random):
        n = r.choice([0, 1, 2, 3, 3, 4, 5, 8, 9])
        folders = [r_path(r) for _ in range(n)]
        if folders and r.random() < 0.3:
            folders.append(r.choice(folders).upper() if r.random() < 0.5 else r.choice(folders))
        base = r.choice(BASES + [r_path(r)])
        stored = r.sample(folders, r.randint(0, len(folders))) + ([r_path(r)] if r.random() < 0.2 else [])
        w = world_fields(r, base, folders)
        t = r.choice('VCP')
        if t == 'V':
            cases.append(dict(p='V', pf=pf(), **w, folders=hex_list(folders), stored=hex_list(stored),
                              broad=int(r.random() < .5)))
        elif t == 'C':
            cases.append(dict(p='C', pf=pf(), **w, folders=hex_list(folders)))
        else:
            cases.append(dict(p='P', pf=pf(), **w, engine=r.choice([1, 2, 3, 4, 5, 6, 7, 0, 8, -1]),
                              has=int(r.random() < .9), folders=hex_list(folders), omit=int(r.random() < .5)))
    return cases


W = 'pf base bfail breal kk kv ck cv'
ORDER = {'N': 'names', 'V': W + ' folders stored broad', 'C': W + ' folders', 'P': W + ' engine has folders omit'}


def harness_line(cs):
    return ' '.join([cs['p']] + [str(cs[k]) for k in ORDER[cs['p']].split()])


OUTIMPL = ('impl Bytes for sol::pruv_owned::PruvOwned<u8> { fn bytes(&self) -> &[u8] { self.as_slice() } }\n'
           'impl Ints for sol::pruv_owned::PruvOwned<i64> { fn ints(&self) -> &[i64] { self.as_slice() } }\n'
           'impl FromInts for sol::pruv_owned::PruvOwned<i64> { fn from_ints(v: &[i64]) -> Self { Self::from_slice(v) } }')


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
        Path(sol['rs']).write_text(f'#[path = "{HAND}/form.rs"] mod form;\n' + (HAND / 'projfolders.rs').read_text()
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
        extra, err = g.build_llvm_objects(sol['ll'], 'projfolders', str(out))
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
        if isinstance(v, str) and k not in ('p', 'pf', 'kv'):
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
    ('fold_z_left_out', 'if fold && v >= 65 && v <= 90 {', 'if fold && v >= 65 && v <= 89 {'),
    ('dedup_off', '    if m == len(keys) {', '    if true {'),
    ('limit_off_by_one', '  if len(keys) > folder_limit() {', '  if len(keys) >= folder_limit() {'),
    ('base_one_way', 'if overlaps(string_to_str(base_key), vec_get::<String>(keys, u)) {',
     'if within_path(string_to_str(base_key), vec_get::<String>(keys, u)) {'),
    ('pair_one_way', 'if overlaps(vec_get::<String>(keys, a), vec_get::<String>(keys, b)) {',
     'if within_path(vec_get::<String>(keys, a), vec_get::<String>(keys, b)) {'),
    ('stored_skip_off', 'if !is_stored(vec_get::<String>(folders, k), stored) {', 'if true {'),
    ('moved_off', 'if code != OK || !string_eq(vec_get::<String>(real, k), vec_get::<String>(stored, k)) {', 'if code != OK {'),
    ('wording_shift', '    return WORDING_FIRST + kind - 2;', '    return WORDING_FIRST + kind - 1;'),
    ('missing_kept_first', '      missing = vec_push::<i64>(move missing, k);', '      missing = vec_push::<i64>(move missing, 0);'),
    ('join_no_space', 's = string_push_str(move s, ", ");', 's = string_push_str(move s, ",");'),
    ('name_whole_path', '  if e > s && is_char_boundary(p, s)', '  if e > s + 1000000 && is_char_boundary(p, s)'),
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
        for cell in ['settle', 'check', 'names']:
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
    pv, hd = pat.findall(ROOT.read_text()), pat.findall((HAND / 'projfolders.rs').read_text())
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
