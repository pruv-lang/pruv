"""LMAP-BY runner: generated cases (boundaries + random) judged by Node on src/backend/engine-path.ts at 653ace14, hand Rust
and Pruv compared on rs/rust and rs/llvm (every entry runs on both); mutants of root.pruv; perf cells (M/L) against hand.
usage: run.py [--only cases|mutants|perf] [--seed N] [--random N] [--rounds N] [--cells ...] [--lair-copy DIR]
       run.py --hand-only   (dev: judge the hand alone, @SOL@ = hand)"""
import os
import sys
sys.dont_write_bytecode = True
import argparse, importlib.util, json, random, re, shutil, subprocess
from pathlib import Path
HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
LAIR = Path(os.environ.get('LAIR_REPO', str(Path.home() / 'Projects/lair')))
LAIR_COMMIT = '653ace14'
spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
c = importlib.util.module_from_spec(spec); spec.loader.exec_module(c)

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['cases', 'mutants', 'perf'])
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=4000)
ap.add_argument('--rounds', type=int, default=9)
ap.add_argument('--cells', default='20:0:1,5000:1000:10000',
                help='perf cells <PATH folders>:<extra folders>:<codex roots> (M, L)')
ap.add_argument('--lair-copy', help='a folder holding src/backend/engine-path.ts at LAIR_COMMIT (lanes without the Lair repo)')
ap.add_argument('--hand-only', action='store_true', help='dev: run the cases with the hand on both lanes')
args = ap.parse_args()

WORK.mkdir(exist_ok=True)
g, run = c.configure(WORK)
ROOT, MANIFEST, HAND = HERE / 'root.pruv', HERE / 'pruv.json', HERE / 'hand/enginepath.rs'

# The exact source lines judged: engine-path.ts 9-109 (commonBinFolders .. windowsPathAssemblySample), one piece, asserted
# once against the file at LAIR_COMMIT. Lines 1-8 (comments, imports) are not loaded; PRELUDE stands in for the imports.
SRC = 'src/backend/engine-path.ts'
PIECE = (SRC, r'''/** 엔진 찾기 후보와 같은 흔한 설치 폴더 */
export function commonBinFolders(): string[] {
  return [join(homedir(), '.local', 'bin'), ...(process.platform === 'darwin' ? ['/opt/homebrew/bin', '/usr/local/bin'] : process.platform === 'linux' ? ['/usr/local/bin'] : [])];
}

/**
 * env의 경로를 고친 사본. prepend는 앞에(로그인 셸 PATH), extra와 흔한 설치 폴더는 뒤에 둔다.
 * 앱 프로세스의 PATH는 바꾸지 않는다.
 * 셸 위임 안내 스크립트 폴더(준비됐을 때만)는 그보다 더 앞, 맨 앞에 둔다(shell-delegation-guard.ts).
 * 엔진 자식·command 모드(claudeEnvironment)·git·파일 도구가 같이 쓰지만 가리는 이름은 deleg-do·grok-do·agy-do 뿐이라 다른 명령은 영향이 없다.
 * 사용자 터미널 칸은 이 함수를 쓰지 않아 받지 않는다. 절대 경로 호출은 PATH 로 막지 못한다.
 */
export function withEngineFolders(env: NodeJS.ProcessEnv, extra: string[] = [], prepend: string[] = []): NodeJS.ProcessEnv {
  const key = Object.keys(env).find(name => name.toUpperCase() === 'PATH') ?? 'PATH';
  const current = (env[key] ?? '').split(delimiter).filter(Boolean);
  const guard = shellGuardFolder();
  const front = [...(guard ? [guard] : []), ...prepend.filter(folder => folder && folder !== guard)];
  const added = [...extra, ...commonBinFolders()].filter((folder, index, all) => !current.includes(folder) && !front.includes(folder) && all.indexOf(folder) === index);
  if (!front.length && !added.length) return env;
  return { ...env, [key]: [...front, ...current, ...added].join(delimiter) };
}

/** 호출자가 고른 경로 규칙. win32면 역슬래시·드라이브 문자 규칙이다. */
export interface PathStyle { win32: boolean }

export function pathOf(style: PathStyle): typeof posix {
  return style.win32 ? win32 : posix;
}

/** 이 프로세스의 경로 규칙. 파일을 실제로 볼 때만 쓴다. */
export function hostPathStyle(): PathStyle {
  return { win32: process.platform === 'win32' };
}

/** npm 전역 bin에서 @scope/name 패키지 루트 후보. 윈도우는 bin과 node_modules가 같은 폴더고, 유닉스는 bin 옆 lib 아래다. */
export function npmPackageRoots(style: PathStyle, binFolder: string, scope: string, name: string): string[] {
  const path = pathOf(style);
  const scoped = path.join('node_modules', scope, name);
  const parent = path.dirname(binFolder);
  return [path.join(binFolder, scoped), path.join(parent, 'lib', scoped), path.join(parent, scoped)];
}

/** @anthropic-ai/claude-code가 설치 때 복사하는 네이티브 파일(이 맥 Homebrew 배치: bin/claude.exe). */
export function claudeNativeFile(style: PathStyle, packageRoot: string): string {
  return pathOf(style).join(packageRoot, 'bin', 'claude.exe');
}

/** 윈도우 npm 전역 bin(%APPDATA%\npm). */
export function appDataNpmBin(style: PathStyle, appData: string): string {
  return pathOf(style).join(appData, 'npm');
}

/** WinGet 링크 폴더(%LOCALAPPDATA%\Microsoft\WinGet\Links). */
export function wingetLinksDir(style: PathStyle, localAppData: string): string {
  return pathOf(style).join(localAppData, 'Microsoft', 'WinGet', 'Links');
}

/**
 * npm @openai/codex 패키지 안의 실제 실행 파일 후보.
 * 윈도우 순서는 기존 찾기와 같다(codex-install.ts). 맥·리눅스 후보는 같은 배치에 꾸러미·삼중 이름만 바꾼 것이다.
 */
export function codexNativeCandidates(style: PathStyle, packageRoot: string, arch: 'arm64' | 'x64', platform: NodeJS.Platform = 'darwin'): string[] {
  const path = pathOf(style);
  const arm = arch === 'arm64';
  const linux = !style.win32 && platform === 'linux';
  const platformPackage = style.win32
    ? (arm ? 'codex-win32-arm64' : 'codex-win32-x64')
    : linux ? (arm ? 'codex-linux-arm64' : 'codex-linux-x64') : (arm ? 'codex-darwin-arm64' : 'codex-darwin-x64');
  // 리눅스는 musl 삼중 이름이 먼저고 gnu 는 뒤따르는 후보다(파일이 있는지는 부르는 쪽이 본다).
  const triples = style.win32
    ? [arm ? 'aarch64-pc-windows-msvc' : 'x86_64-pc-windows-msvc']
    : linux ? (arm ? ['aarch64-unknown-linux-musl', 'aarch64-unknown-linux-gnu'] : ['x86_64-unknown-linux-musl', 'x86_64-unknown-linux-gnu'])
      : [arm ? 'aarch64-apple-darwin' : 'x86_64-apple-darwin'];
  const file = style.win32 ? 'codex.exe' : 'codex';
  const sibling = path.dirname(packageRoot);
  return triples.flatMap(triple => {
    const tail = ['vendor', triple, 'bin', file];
    return [
      path.join(packageRoot, 'node_modules', '@openai', platformPackage, ...tail),
      path.join(sibling, platformPackage, ...tail),
      path.join(packageRoot, ...tail),
    ];
  });
}

/** 윈도우 규칙으로만 조립한 샘플. 파일은 보지 않는다(6절 8번). */
export function windowsPathAssemblySample(home: string, appData: string, localAppData: string): Record<string, string> {
  const style: PathStyle = { win32: true };
  const path = pathOf(style);
  const npmBin = appDataNpmBin(style, appData);
  const claudePackage = npmPackageRoots(style, npmBin, '@anthropic-ai', 'claude-code')[0];
  const codexPackage = path.join(npmBin, 'node_modules', '@openai', 'codex');
  return {
    claudeOfficial: path.join(home, '.local', 'bin', 'claude.exe'),
    claudeNative: claudeNativeFile(style, claudePackage),
    npmBin,
    winget: wingetLinksDir(style, localAppData),
    codexNative: codexNativeCandidates(style, codexPackage, 'x64')[0],
    grokOfficial: path.join(home, '.grok', 'bin', 'grok.exe'),
  };
}''')
PIECES = [PIECE]

# The host the piece reads (homedir, process.platform, delimiter, the host join, shellGuardFolder) as settable values.
# posix / win32 are node:path's own; the host `join` is win32.join on win32 and posix.join elsewhere, as on a real host.
PRELUDE = r'''import { posix, win32 } from 'node:path';
let HOME = '';
let PLATFORM = 'darwin';
let GUARD: string | undefined;
let delimiter = ':';
export function setHost(home: string, platform: string, guard: string | undefined, delim: string) { HOME = home; PLATFORM = platform; GUARD = guard; delimiter = delim; }
const homedir = () => HOME;
const process = { get platform() { return PLATFORM; } };
const join = (...parts: string[]) => (PLATFORM === 'win32' ? win32 : posix).join(...parts);
const shellGuardFolder = () => GUARD;'''
# spec.ts: the port's rules. KD-1 (toUpperCase on the reserved-name check inside node's win32.join vs the port's ASCII
# upper) needs no edit: the 13 non-ASCII code points whose upper case is all [A-Z0-9¹²³] (ß ı ſ ﬀ-ﬆ ¹²³) cannot make a
# reserved name, so spec.ts = lair.ts and the KD-1 probe cases must agree (README KD-1).
SPEC_EDITS = []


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
    for path, w in PIECES:
        lines = source_text(path).split('\n')
        n = w.count('\n') + 1
        hits = [i for i in range(len(lines)) if '\n'.join(lines[i:i + n]) == w]
        assert len(hits) == 1, (path, w[:60], hits)
        print(f'source: {n} lines ({path} {hits[0] + 1}-{hits[0] + n}) match {LAIR_COMMIT} once')
    s = PRELUDE + '\n\n' + PIECE[1] + '\n'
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
# Path texts at the rule boundaries of posix/win32 join, normalize and dirname: roots, drives, UNC and device forms,
# '.'/'..' runs, mixed separators, reserved device names (with and without ':', the ¹²³ forms, a reserved name in a
# later part) and the KD-1 probes (non-ASCII letters whose upper case is ASCII).
NASTY = ['', '.', '..', '...', '/', '\\', '//', '\\\\', '///', '\\\\\\', '/a', 'a/', 'a//b', 'a/./b', 'a/../b', '../..',
         '/..', '/../a', 'a/b/../../..', './', '.\\', 'C:', 'c:', 'C:\\', 'C:/', 'c:/x', 'C:x', 'C:..\\x', 'C:\\..',
         'C:\\a\\..\\..', 'C:.', 'Z:\\', '1:', ':', 'a:b', 'a/b:', 'x:\\y:z', 'CON', 'con', 'con:', 'CON:', 'CONx:',
         'COM1:', 'com9:', 'COM0:', 'COM10:', 'COM¹:', 'lpt³:', 'LPT²:', 'LPT4:x', 'aux:/a', 'AUX:\\b', 'nul:', 'PRN:',
         'x/CON:', 'x\\CON:', 'a\\nul:x', '\\\\?\\COM1:x', '\\\\?\\C:\\x', '\\\\.\\x', '\\\\.\\COM1', '\\\\server\\share',
         '\\\\server\\share\\', '\\\\server\\share\\x\\..\\..', '//server/share/', '//server', '\\\\server', '\\\\\\x',
         '/\\x', '\\/x', 'a\\b/c', E, 'COM' + E, E + ':', '가/나', '폴더\\..\\x', 'ß:', 'ı:', 'ſ:', 'ﬆ:', 'COß:', 'Cı:',
         'NUſ:', 'AUX ', ' CON:', 'CON.txt:', 'node_modules', '@openai', '@anthropic-ai/x', 'codex', '.local', '~']
PIECES_R = ['a', 'b', 'C:', 'c:', '\\', '/', '/', '\\', '.', '..', 'CON', 'con', 'COM1', 'LPT¹', 'AUX', ':', 'x:', E, '가',
            'ß', 'ı', 'ﬆ', '\\\\', '//', 'server', 'share', ' ', 'nul.txt', 'npm', 'lib', 'bin', '?']
HOMES = ['', '/Users/me', '/home/u/', 'C:\\Users\\me', 'C:/Users/me/', '\\\\srv\\home\\me', 'rel', '.', '/', 'C:',
         '/a/../b', '홈', 'CON:', 'x\\CON:']


def r_path(r):
    if r.random() < 0.4:
        return r.choice(NASTY)
    return ''.join(r.choice(PIECES_R) for _ in range(r.choice([0, 1, 2, 3, 5, 8, r.randint(0, 20)])))


FOLDERS = ['/usr/bin', '/bin', '/usr/local/bin', '/opt/homebrew/bin', '/Users/me/.local/bin', '/home/u/.local/bin',
           '/home/u/.local/bin/', '/x', '/x/', 'C:\\Users\\me\\.local\\bin', 'C:\\Windows', '', ' ', 'a:b', 'a;b',
           '/guard/bin', E, '/login/shell/bin']


def p_case(r, delim, hg, guard, prepend, extra, cur_items, home, platform):
    return {'p': 'P', 'cur': hx(delim.join(cur_items)), 'delim': hx(delim), 'hg': hg, 'guard': hx(guard),
            'prepend': hex_list(prepend), 'extra': hex_list(extra), 'home': hx(home), 'platform': platform}


def r_folders(r, n):
    return [r.choice(FOLDERS) if r.random() < 0.7 else r_path(r) for _ in range(n)]


def gen_cases():
    r = random.Random(args.seed)
    cases = []
    for home in HOMES + NASTY[:30]:
        for pl in range(4):
            cases.append({'p': 'B', 'home': hx(home), 'platform': pl})
    # withEngineFolders pins: empty everything (env unchanged), guard only, guard '' (falsy), guard also in prepend /
    # PATH / extra, '' items, duplicates within and across extra and common, a delimiter inside a folder, ':' and ';'.
    # The delimiter is the host's one byte (node:path delimiter); '' (a split into UTF-16 units) is outside the port.
    pins = [
        (':', 0, '', [], [], [], '/Users/me', 3), (':', 0, '', [], [], [], '', 2), (':', 1, '', [], [], [], '', 3),
        (':', 1, '/g', [], [], [], '', 3), (':', 1, '/g', [], [], ['/g'], '', 3), (':', 1, '/g', ['/g', '/g'], [], [], '', 3),
        (':', 0, '', [''], [''], [], '', 3), (':', 0, '', [], [''], [''], '', 3), (':', 0, '', [], ['', ''], [], '', 3),
        (':', 0, '', [], ['/x', '/x'], ['/x'], '', 3), (':', 0, '', [], ['/x', '/x/'], ['/x'], '', 3),
        (':', 0, '', ['/a', '/a'], [], [], '', 3), (':', 0, '', ['/a'], ['/a'], [], '', 3),
        (':', 0, '', [], ['/opt/homebrew/bin'], [], '/Users/me', 0), (':', 0, '', [], [], ['/usr/local/bin'], '/u', 0),
        (':', 0, '', [], [], ['/usr/local/bin', '/u/.local/bin', '/opt/homebrew/bin'], '/u', 0),
        (':', 0, '', [], ['a:b'], ['a', 'b'], '', 3), (';', 0, '', [], ['a;b'], ['a;b'], '', 3),
        (';', 1, 'C:\\g', [], [], ['C:\\Windows', '', 'C:\\Windows'], 'C:\\Users\\me', 2),
        (':', 1, '/g', ['', '/p', '/g', '/p'], ['/g', '/e', '/p'], ['/g', '/c'], '/h', 1),
        ('x', 0, '', [], ['x'], ['axb', 'z'], '', 3),
        (':', 0, '', [], [], ['::', ':'], '', 3), (':', 1, '/g', [], ['/g'], [], '', 3),
    ]
    for delim, hg, guard, prepend, extra, cur, home, pl in pins:
        cases.append(p_case(r, delim, hg, guard, prepend, extra, cur, home, pl))
    for w in (0, 1):
        for x in NASTY:
            for p in 'FAW':
                cases.append({'p': p, 'w': w, 'x': hx(x)})
            for arm in (0, 1):
                for pl in range(4):
                    cases.append({'p': 'X', 'w': w, 'x': hx(x), 'arm': arm, 'platform': pl})
            cases.append({'p': 'R', 'w': w, 'bin': hx(x), 'scope': hx('@openai'), 'name': hx('codex')})
            cases.append({'p': 'R', 'w': w, 'bin': hx('/usr/local/bin'), 'scope': hx(x), 'name': hx('x')})
    for h in HOMES:
        for a in HOMES:
            for f in range(6):
                cases.append({'p': 'S', 'field': f, 'home': hx(h), 'app': hx(a), 'local': hx(a)})
    for _ in range(args.random):
        k = r.random()
        if k < 0.1:
            cases.append({'p': 'B', 'home': hx(r_path(r)), 'platform': r.randint(0, 3)})
        elif k < 0.4:
            delim = r.choice([':', ':', ';', ';', 'x'])
            hg = r.randint(0, 1)
            guard = r.choice(FOLDERS) if r.random() < 0.8 else r_path(r)
            cur = r_folders(r, r.choice([0, 1, 2, 5, 10, 30]))
            pre = r_folders(r, r.choice([0, 0, 1, 2, 4]))
            ext = r_folders(r, r.choice([0, 0, 1, 2, 4, 10]))
            if r.random() < 0.3:
                pre.append(guard)
            cases.append(p_case(r, delim, hg, guard, pre, ext, cur, r.choice(HOMES + [r_path(r)]), r.randint(0, 3)))
        elif k < 0.55:
            cases.append({'p': 'R', 'w': r.randint(0, 1), 'bin': hx(r_path(r)), 'scope': hx(r_path(r)), 'name': hx(r_path(r))})
        elif k < 0.7:
            cases.append({'p': r.choice('FAW'), 'w': r.randint(0, 1), 'x': hx(r_path(r))})
        elif k < 0.9:
            cases.append({'p': 'X', 'w': r.randint(0, 1), 'x': hx(r_path(r)), 'arm': r.randint(0, 1), 'platform': r.randint(0, 3)})
        else:
            cases.append({'p': 'S', 'field': r.randint(0, 5), 'home': hx(r_path(r)), 'app': hx(r_path(r)), 'local': hx(r_path(r))})
    return cases


def harness_line(cs):
    p = cs['p']
    if p == 'B':
        return f"B {cs['home']} {cs['platform']}"
    if p == 'P':
        return f"P {cs['cur']} {cs['delim']} {cs['hg']} {cs['guard']} {cs['prepend']} {cs['extra']} {cs['home']} {cs['platform']}"
    if p == 'R':
        return f"R {cs['w']} {cs['bin']} {cs['scope']} {cs['name']}"
    if p in 'FAW':
        return f"{p} {cs['w']} {cs['x']}"
    if p == 'X':
        return f"X {cs['w']} {cs['x']} {cs['arm']} {cs['platform']}"
    return f"S {cs['field']} {cs['home']} {cs['app']} {cs['local']}"


def manifest(root):
    """pruvc wants the manifest's root to be the input file, so a copied root.pruv gets its own pruv.json."""
    root = Path(root)
    if root == ROOT:
        return MANIFEST
    m = root.parent / 'pruv.json'
    m.write_text(json.dumps({**json.loads(MANIFEST.read_text()), 'root': root.name}))
    return m


OUTIMPL = 'impl Bytes for sol::pruv_owned::PruvText { fn bytes(&self) -> &[u8] { self.as_slice() } }'


def build(backend, tag, root=None):
    """root: optional mutant root.pruv. Returns (exe, err)."""
    out = WORK / tag
    out.mkdir(exist_ok=True)
    if args.hand_only:
        sol = {'rs': str(HAND), 'll': None}
    else:
        root = root or ROOT
        sol = g.compile_pruv('rs', str(root), str(out), backend, ['--manifest', str(manifest(root))])
        if sol['rc']:
            return None, sol['errors'] or sol['stderr']
    extra = []
    if sol['ll']:
        extra, err = g.build_llvm_objects(sol['ll'], 'enginepath', str(out))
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
    diffs, kd = [], []
    for cs, e, line in zip(cases, expect, got):
        h, s = line.split('\t')
        ts, want = e.split('\t')
        if ts != want:
            kd.append(cs['p'])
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
        if isinstance(v, str) and k not in ('p',):
            if ',' in v or v.startswith('k'):
                v = [unhex(x[1:] or '-') for x in v.split(',')] if v != '-' else []
            else:
                v = unhex(v)
        out[k] = v
    return out


def run_cases(cases, expect):
    failed = False
    for _, backend in c.PAIRS:
        exe, err = build(backend, f'rs_{backend}')
        if err:
            print(f'rs/{backend}: compile/verify failed: {err}'); failed = True; continue
        res, err = compare(exe, cases, expect)
        if err:
            print(f'rs/{backend}: runner failed: {err}'); failed = True; continue
        diffs, kd = res
        by, per = {}, {}
        for lane, cs, _, _ in diffs:
            by[f"{lane}:{cs['p']}"] = by.get(f"{lane}:{cs['p']}", 0) + 1
        for cs in cases:
            per[cs['p']] = per.get(cs['p'], 0) + 1
        print(f'rs/{backend}: {len(cases)} cases {per}, {len(diffs)} unexplained differences {by}; '
              f'lair.ts != spec.ts on {len(kd)} cases', flush=True)
        for lane, cs, want, got in diffs[:12]:
            print('  DIFF', lane, str(show(cs))[:300], '\n    want', want[:200], '\n    got ', got[:200])
        failed |= bool(diffs) or bool(kd)
        if args.hand_only:
            break
    return failed


# ---------------------------------------------------------------- mutants (q_mutants style: string edits of root.pruv)
MUTANTS = [
    ('posix_dir_root_slash', "    if has_root {\n      return string_from(\"/\");", "    if has_root {\n      return string_from(\".\");"),
    ('reserved_con_n', '(x == 67 && y == 79 && z == 78)', '(x == 67 && y == 79 && z == 77)'),
    ('reserved_sup_digit', 'p[a + 4] == 185 || p[a + 4] == 178', 'p[a + 4] == 184 || p[a + 4] == 178'),
    ('win_sep_slash', 'let e: i64 = seg_end(p, true, i);', 'let e: i64 = seg_end(p, false, i);'),
    ('win_unc_trailing', '            out = string_push_str(move out, "\\\\");\n            return move out;', '            return move out;'),
    ('win_drive_colon_pos', 'if is_letter(p[0]) && colon == 1 {', 'if is_letter(p[0]) && colon <= 2 {'),
    ('win_cve_off', 'if p[i] == 58 && (i == n - 1 || is_sep(true, p[i + 1])) {', 'if p[i] == 58 && i == n - 1 {'),
    ('win_trailing_sep', 'if len(tail) > 0 && is_sep(true, p[n - 1]) {', 'if len(tail) > 0 && p[n - 1] == 92 {'),
    ('join_lead_one', 'if lead >= 2 {', 'if lead >= 3 {'),
    ('join_reserved_slash', 'q = find_byte(c, 47, r, n);', 'q = find_byte(c, 92, r, n);'),
    ('windir_drive_root', '      root_end = 3;\n    }\n    offset = root_end;', '      root_end = 2;\n    }\n    offset = root_end;'),
    ('add_part_sep', '        out = string_push_str(move out, "\\\\");\n      } else {\n        out = string_push_str(move out, "/");', '        out = string_push_str(move out, "/");\n      } else {\n        out = string_push_str(move out, "/");'),
    ('common_linux_two', '  } else if platform == 1 {\n    out = vec_push::<String>(move out, string_from("/usr/local/bin"));', '  } else if platform == 3 {\n    out = vec_push::<String>(move out, string_from("/usr/local/bin"));'),
    ('keeps_no_guard', 'return len(folder) > 0 && !(has_guard && string_eq(folder, guard));', 'return len(folder) > 0;'),
    ('guard_empty_used', 'let use_guard: bool = has_guard && len(guard) > 0;', 'let use_guard: bool = has_guard;'),
    ('first_at_dupes', '    if string_eq(vec_get::<String>(extra, q), folder) {\n      return false;', '    if string_eq(vec_get::<String>(extra, q), folder) && q < 0 {\n      return false;'),
    ('in_spans_prefix', 'if hi[k] - lo[k] == len(folder) && eq_range(', 'if hi[k] - lo[k] >= len(folder) && eq_range('),
    ('none_when_empty', 'if !use_guard && len(keep) == 0 && len(added) == 0 {\n    return None;', 'if !use_guard && len(keep) == 0 && len(added) == 0 && len(lo) > 0 {\n    return None;'),
    ('codex_linux_gnu', '"x86_64-unknown-linux-gnu"', '"x86_64-unknown-linux-musl"'),
    ('codex_darwin_arm_pkg', '    pkg = "codex-darwin-arm64";', '    pkg = "codex-darwin-x64";'),
    ('codex_exe', '    file = "codex.exe";', '    file = "codex";'),
    ('npm_lib', '  b = add_part(move b, win32, "lib");', '  b = add_part(move b, win32, "lib64");'),
    ('winget_links', '"Links"', '"Link"'),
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
        for cell in args.cells.split(','):
            folders, extra, roots = cell.split(':')
            p = subprocess.run([str(exe), 'perf', str(args.rounds), folders, extra, roots], capture_output=True, text=True,
                               timeout=3600)
            if p.returncode:
                print(f'rs/{backend}: perf failed {p.stderr[-500:]}'); break
            for line in p.stdout.splitlines():
                j = json.loads(line)
                rows[(j['lane'], j['n'])] = j
        print(f'\nrs/{backend} perf (median ns per round over {args.rounds} rounds; ratio = Pruv / hand; allocs per round)')
        for (lane, n), j in rows.items():
            if lane.endswith('_pruv'):
                h = rows[(lane[:-5] + '_hand', n)]
                print(f"  {lane[:-5]:<22} {n:<12} pruv {j['median_ns']:>12} hand {h['median_ns']:>12} "
                      f"ratio {j['median_ns'] / max(h['median_ns'], 1):6.3f} allocs {j['allocs_per_round']}/{h['allocs_per_round']}"
                      f"{'' if j['check'] == h['check'] else '  CHECK MISMATCH'}", flush=True)


def check_structure():
    """the fn names of root.pruv and the hand, in file order (same pieces, same order)"""
    pat = re.compile(r'^(?:pub )?fn (\w+)', re.M)
    pv, hd = pat.findall(ROOT.read_text()), pat.findall(HAND.read_text())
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
