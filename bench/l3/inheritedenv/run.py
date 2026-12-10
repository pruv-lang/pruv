"""LMAP-BS runner: generated cases (boundaries + random) judged by Node on the Lair source at e148099a
(src/host/inherited-env.ts), hand Rust and Pruv compared on rs/rust and rs/llvm; mutants of root.pruv; a structure
check; the M / L perf cells against hand.
usage: run.py [--only cases|mutants|perf|structure] [--seed N] [--random N] [--rounds N] [--cells M,L]
          [--lair-copy DIR] [--no-verify] [--mutants a:b]"""
import os
import sys
sys.dont_write_bytecode = True
import argparse, hashlib, importlib.util, json, math, random, re, shutil, subprocess
from pathlib import Path
HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
LAIR = Path(os.environ.get('LAIR_REPO', str(Path.home() / 'Projects/lair')))
LAIR_COMMIT = 'e148099a'
SRC = 'src/host/inherited-env.ts'
spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
c = importlib.util.module_from_spec(spec); spec.loader.exec_module(c)

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['cases', 'mutants', 'perf', 'structure'])
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=3000)
ap.add_argument('--rounds', type=int, default=11)
ap.add_argument('--cells', default='M,L', help='perf cells (README "Perf")')
ap.add_argument('--lair-copy', help=f'a folder holding {SRC} at LAIR_COMMIT (lanes without the Lair repo)')
ap.add_argument('--mutants', help='a slice a:b of MUTANTS')
ap.add_argument('--no-verify', action='store_true', help='pass --no-verify to pruvc')
args = ap.parse_args()

WORK.mkdir(exist_ok=True)
g, run = c.configure(WORK)
ROOT, MANIFEST, HAND = HERE / 'root.pruv', HERE / 'pruv.json', HERE / 'hand/inheritedenv.rs'

# The judged lines at LAIR_COMMIT: (first line, last line, sha256 prefix of the lines joined by '\n' plus a final '\n',
# the first line's text, the glue line before, the glue lines after). Each range is asserted by number, text and hash,
# so a different file cannot pass. l18-43 run at the top level (SESSION_ONLY .. isUnder); the other ranges are the body
# of a small export fn whose params are the names the lines read (env, the flags, fakeHomes, droppedDirs, marks).
RANGES = [
    (18, 43, 'e1e64403f06a1f77', '/** 다른 에이전트 세션 안에서만 생기는 변수. 앱이 직접 정하는 변수와 이름이 겹치지 않는다. */', '', ''),
    (67, 69, 'c367f83f8cd74487', '  const claudeSession = Boolean(env.CLAUDECODE || env.CLAUDE_CODE_ENTRYPOINT || env.CLAUDE_CODE_SESSION_ID);',
     'export function flags(env: any): boolean[] {', '  return [claudeSession, codexSession, lairRunner];\n}'),
    (78, 84, 'eeb1844b2f6b874d', '  for (const key of Object.keys(env)) {',
     'export function dropKeys(env: any, claudeSession: boolean, codexSession: boolean, lairRunner: boolean): string[] {\n  const dropped: string[] = [];',
     '  return dropped;\n}'),
    (88, 89, '29ad911585d05479', '  const fakeProfile = win && oldProfile && PROFILE_HOME_PART.test(oldProfile) ? oldProfile : undefined;',
     'export function fakeOf(win: boolean, oldProfile: string | undefined, oldHome: string | undefined): boolean[] {',
     '  return [fakeProfile !== undefined, fakeHome !== undefined];\n}'),
    (121, 127, 'e654f3ebe5b66754', "      for (const key of ['CODEX_HOME', 'CLAUDE_CONFIG_DIR']) {",
     'export function accountDrop(env: any, fakeHomes: string[], marks: string[]): string[] {', '  return marks;\n}'),
    (132, 136, 'a9071157f4bf2287', '        const kept = entries.filter(entry => {',
     'export function pathKept(entries: string[], droppedDirs: string[]): string[] {', '  return kept;\n}'),
    (142, 148, 'ea5ac48bb20a098e', '      for (const key of XDG_KEYS) {',
     'export function xdgDrop(env: any, droppedDirs: string[], marks: string[]): string[] {', '  return marks;\n}'),
]
# Before the judged lines (they replace l14-16, the fs / os / path imports; fs and os are only read by the host-side
# realDirectory / osUserHome, not copied): `path` is node's posix or win32 module per case with resolve taking the case's
# cwd as process.cwd(), and process.platform follows. WIN_MODEL picks the port's Windows resolve (KD-3, spec only).
PRELUDE = r'''import * as P from 'node:path';
const WIN_MODEL = false;
let CWD = '/';
let path: any = P.posix;
// the port's Windows path.resolve (README KD-3): `X:` + sep is a drive root, a leading sep is the cwd's drive root,
// anything else is relative to the cwd; `/` and `\\` split, `.` and empty parts go, `..` drops one part
function winResolve(cwd: string, v: string): string {
  const sep = (ch: string) => ch === '/' || ch === '\\';
  const drv = (t: string) => t.length >= 3 && /[A-Za-z]/.test(t[0]) && t[1] === ':' && sep(t[2]);
  const parts: string[] = [];
  const walk = (t: string, from: number) => {
    for (const s of t.slice(from).split(/[\\/]/)) {
      if (!s || s === '.') continue;
      if (s === '..') parts.pop(); else parts.push(s);
    }
  };
  let root: string;
  if (drv(v)) { root = v.slice(0, 2) + '\\'; walk(v, 3); }
  else if (v.length > 0 && sep(v[0])) { root = drv(cwd) ? cwd.slice(0, 2) + '\\' : '\\'; walk(v, 1); }
  else {
    root = drv(cwd) ? cwd.slice(0, 2) + '\\' : cwd.length > 0 && sep(cwd[0]) ? '\\' : '';
    walk(cwd, drv(cwd) ? 3 : cwd.length > 0 && sep(cwd[0]) ? 1 : 0);
    walk(v, 0);
  }
  return root + parts.join('\\');
}
export function setPlat(win: boolean, cwd: string): void {
  const base = win ? P.win32 : P.posix;
  CWD = cwd;
  path = { ...base, resolve: (v: string) => (win && WIN_MODEL ? winResolve(CWD, v) : base.resolve(CWD, v)) };
  Object.defineProperty(process, 'platform', { value: win ? 'win32' : 'linux', configurable: true });
}'''
GLUE = 'export { SESSION_ONLY, LAIR_RUNNER, PROFILE_HOME_PART, XDG_KEYS, normalizeDir, isUnder };'
# spec2.ts: KD-2, Windows lower case is ASCII A-Z only. spec.ts: spec2.ts and KD-3, the port's Windows resolve.
KD2 = ('return isWindows() ? resolved.toLowerCase() : resolved;',
       'return isWindows() ? resolved.replace(/[A-Z]/g, ch => ch.toLowerCase()) : resolved;')
KD3 = ('const WIN_MODEL = false;', 'const WIN_MODEL = true;')


def source_text(src):
    if args.lair_copy:
        return (Path(args.lair_copy) / src).read_text()
    return subprocess.run(['git', '-C', str(LAIR), 'show', f'{LAIR_COMMIT}:{src}'], capture_output=True, text=True,
                          check=True).stdout


def lair_copy():
    dst = WORK / 'lair'
    if dst.exists():
        shutil.rmtree(dst)
    dst.mkdir()
    lines = source_text(SRC).split('\n')
    parts, count = [PRELUDE], 0
    for a, b, h, first, before, after in RANGES:
        w = '\n'.join(lines[a - 1:b])
        assert lines[a - 1] == first, (a, lines[a - 1][:60])
        assert hashlib.sha256((w + '\n').encode()).hexdigest()[:16] == h, (a, b)
        parts += [x for x in (before, w, after) if x]
        count += b - a + 1
    print(f'source: {count} lines in {len(RANGES)} ranges of {SRC} match {LAIR_COMMIT} (number, first line, hash)')
    s = '\n'.join(parts) + '\n' + GLUE + '\n'
    (dst / 'lair.ts').write_text(s)
    for old, new in (KD2, KD3):
        assert s.count(old) == 1, old
        s = s.replace(old, new)
        (dst / ('spec2.ts' if old == KD2[0] else 'spec.ts')).write_text(s)
    return dst


# ---------------------------------------------------------------- cases
def hx(s):
    return s.encode('utf-8').hex() or '-'


def lst(v):
    return ','.join('k' + s.encode('utf-8').hex() for s in v) if v else '-'


def opt(v):
    return 'u' if v is None else hx(v)


SESSION = ['CLAUDECODE', 'CLAUDE_CODE_ENTRYPOINT', 'CLAUDE_CODE_SESSION_ID', 'CLAUDE_CODE_SESSION_ATTENDED',
           'CLAUDE_CODE_CHILD_SESSION', 'CLAUDE_CODE_MESSAGING_SOCKET', 'CLAUDE_CODE_MESSAGING_TOKEN', 'CLAUDE_CODE_EXECPATH',
           'CLAUDE_CODE_SILENT_TURN_REMINDER_TEXT', 'CLAUDE_CODE_DISABLE_BACKGROUND_TASKS', 'CLAUDE_CODE_SSE_PORT',
           'CLAUDE_PID', 'CLAUDE_EFFORT', 'AI_AGENT', 'CODEX_THREAD_ID', 'CODEX_SANDBOX', 'CODEX_SANDBOX_NETWORK_DISABLED']
RUNNER = ['LAIR_DELEG_', 'LAIR_DELEG_X', 'LAIR_DELEGATION_', 'LAIR_DELEGATION_LEASE_FILE', 'LAIR_DELEGATE_',
          'LAIR_DELEGATE_ID', 'LAIR_RUNNER_', 'LAIR_RUNNER_SESSION_FILE', 'LAIR_SESSION_ID', 'LAIR_SESSION_GUEST',
          'LAIR_SESSION_RUNNER', 'LAIR_PARENT_SESSION_ID', 'LAIR_PROGRESS_FILE', 'LAIR_SUBPROCESS', 'LAIR_PROFILE_HOST_HOME']
OTHER = ['', 'PATH', 'HOME', 'CODEX_HOME', 'CLAUDE_CONFIG_DIR', 'LAIR_NEXT_DATA', 'LAIR_SERVICE', 'LAIR_LAUNCH_AGENT',
         'LAIR_DELEG', 'LAIR_DELEGATION', 'LAIR_DELEGATEX', 'LAIR_RUNNER', 'LAIR_SESSION', 'LAIR_SESSION_IDS',
         'LAIR_SESSION_RUNNER_', 'LAIR_SUBPROCESSES', 'lair_deleg_x', 'CLAUDE_CODE_', 'CLAUDE_CODE_SESSION',
         'CLAUDE_CODE_SESSION_IDX', 'CODEX_SANDBOX_NETWORK', 'CODEX_SANDBOX_', 'XCLAUDECODE', 'claudecode', 'AI_AGENTS',
         'CLAUDE_PIDS', 'LAIR_PARENT_SESSION', 'LAIR_PROFILE_HOST', 'CLAUDE_CODE_SSE_PORT\n', 'LAIR_RUNNER_한']
POSIX_CWD = ['/', '/home/u', '/Users/A b/x', '/a/b/']
WIN_CWD = ['C:\\Users\\Me', 'c:\\', 'D:/work/Proj']
PARTS = ['a', 'B', '..', '.', '', 'engine-homes', 'participant-homes', 'arg0', 'codex-arg0', 'codex-arg0x', 'É', '한',
         'İ', 'C:', 'x\\y', 'Users', 'Me', 'home', 'u', 'ENGINE-HOMES', 'engine-homesx', 'xengine-homes']
DIRS = ['/home/u/.lair/engine-homes/codex', '/Users/A b/x/participant-homes/p1', '/a/b', 'C:\\Users\\Me\\engine-homes\\c',
        'c:\\users\\me', 'D:/work/Proj/a', '/', '', 'C:\\', 'rel/dir', '../up', '\\\\srv\\share\\x']


def gen_cases():
    r = random.Random(args.seed)
    cases = ['C']
    keys = SESSION + RUNNER + OTHER + [k[:-1] for k in SESSION] + [k + 'X' for k in SESSION] + [k.lower() for k in RUNNER]
    for k in keys:
        cases.append(f'S {hx(k)}')
    for k in keys:
        for cs, xs, lr in ((0, 0, 0), (1, 0, 0), (0, 1, 0), (0, 0, 1), (1, 1, 1)):
            cases.append(f'D {hx(k)} {cs} {xs} {lr}')
    # PROFILE_HOME_PART: anchors, both separators, case, near misses
    homes = ['', 'engine-homes', 'participant-homes', '/engine-homes', 'engine-homes/', '\\engine-homes\\x', 'a/engine-homes/b',
             'a\\participant-homes', 'xengine-homes', 'engine-homesx', 'a/engine-homesx/b', 'ENGINE-HOMES', 'engine-home',
             'a//engine-homes', 'participant-home/s', 'a/xparticipant-homes/b', 'engine-homes-participant-homes',
             '/Users/u/.lair/engine-homes/codex/prf_1', 'C:\\Users\\Me\\.lair\\participant-homes\\p', '한/engine-homes', 'engine-homes한']
    for t in homes:
        cases.append(f'H {hx(t)}')
    # the flags: each variable unset / empty / set
    for i in range(8):
        for v in (None, '', '1'):
            o = ['u'] * 8
            o[i] = opt(v)
            cases.append('F ' + ' '.join(o))
    for _ in range(40):
        cases.append('F ' + ' '.join(opt(r.choice([None, '', 'x'])) for _ in range(8)))
    # fake homes
    for win in (0, 1):
        for p in [None] + homes[:12]:
            for h in [None, '', '/home/u', '/x/engine-homes/y', 'engine-homesx']:
                cases.append(f'P {win} {opt(p)} {opt(h)}')
    # normalizeDir / isUnder: fixed paths on each cwd
    fixed = ['', '.', '..', '/', '//', '///a', '/a/b/', '/a/b\\', '/a/\\', 'a', 'a/../..', '../../../x', './a/./b/', 'a//b',
             '/a/b/../../..', '\\', '\\\\', 'C:\\', 'C:/', 'c:\\x\\', 'C:', 'C:foo', 'C:\\a\\..\\..\\b', 'D:/Work/X/',
             '\\\\srv\\share\\x', '//srv/share', '/É/İ/한', 'C:\\ÉCOLE\\İ', 'A:\\', 'z:/Z', '1:\\x', 'é:\\x', 'x\\y/z\\',
             '/a/./b/.', '/a/..b/c..', '...', 'a/.../b']
    for win, cwds in ((0, POSIX_CWD), (1, WIN_CWD)):
        for cwd in cwds:
            for v in fixed:
                cases.append(f'N {win} {hx(cwd)} {hx(v)}')
            for x in fixed[::3]:
                for y in fixed[::2]:
                    cases.append(f'U {win} {hx(cwd)} {hx(x)} {hx(y)}')
    # PATH entries: codex arg0 folders and near misses
    entries = ['', 'arg0/codex-arg0', '/arg0/codex-arg0', '/t/arg0/codex-arg0abc/', '/t/arg0/codex-arg0abc//', 'x/arg0/codex-arg0',
               'xarg0/codex-arg0', '/t/arg0\\codex-arg0x\\', 'C:\\t\\arg0\\codex-arg0', '/t/arg0/codex-arg0/x', '/t/arg0/codex-arg',
               '/t/ARG0/codex-arg0', '/t/arg0/Codex-arg0', '/t/arg0//codex-arg0', 'arg0\\codex-arg0', '/arg0/codex-arg0한',
               '/usr/bin', 'bin', './bin', '/home/u/.lair/engine-homes/codex/bin', '/home/u/.lair/engine-homes/codexx/bin',
               '/a/b', '/a/bc', '/a', 'C:\\Users\\Me\\engine-homes\\c\\bin', 'c:\\USERS\\me\\x', 'C:\\Users\\MeX']
    dirsets = [[], DIRS[:3], DIRS[3:6], DIRS[6:9], DIRS, ['/a/b', '']]
    for win, cwds in ((0, POSIX_CWD), (1, WIN_CWD)):
        for cwd in cwds:
            for e in entries:
                for ds in dirsets:
                    cases.append(f'K {win} {hx(cwd)} {hx(e)} {lst(ds)}')
            for ds in dirsets:
                cases.append(f'Q {win} {hx(cwd)} {lst(entries)} {lst(ds)}')
                for v in [None, '', '/a/b/c', 'C:\\Users\\Me\\engine-homes\\c\\codex', '/home/u/.lair/engine-homes/codex', 'rel/dir/x']:
                    cases.append(f'A {win} {hx(cwd)} {opt(v)} {lst(ds)}')
                cases.append(f'X {win} {hx(cwd)} {opt(None)} {opt("")} {opt("/a/b/x")} {opt("C:/Users/Me/engine-homes/c")} {lst(ds)}')

    # random paths from parts and separators
    def rpath(win):
        n = r.randint(0, 6)
        seps = ['/', '\\', '//', '/\\'] if win else ['/', '/', '//', '\\']
        lead = r.choice(['', '/', '\\', 'C:\\', 'c:/', 'D:\\', '\\\\', 'C:'] if win else ['', '/', '/', '//', '\\'])
        return lead + ''.join(r.choice(PARTS) + r.choice(seps) for _ in range(n)) + r.choice(PARTS)

    for i in range(args.random):
        win = r.randint(0, 1)
        cwd = r.choice(WIN_CWD if win else POSIX_CWD)
        k = i % 6
        if k == 0:
            cases.append(f'N {win} {hx(cwd)} {hx(rpath(win))}')
        elif k == 1:
            cases.append(f'U {win} {hx(cwd)} {hx(rpath(win))} {hx(rpath(win))}')
        elif k == 2:
            cases.append(f'H {hx(rpath(win))}')
        elif k == 3:
            ds = [rpath(win) for _ in range(r.randint(0, 3))]
            cases.append(f'K {win} {hx(cwd)} {hx(rpath(win))} {lst(ds)}')
        elif k == 4:
            ds = [rpath(win) for _ in range(r.randint(0, 3))]
            cases.append(f'Q {win} {hx(cwd)} {lst([rpath(win) for _ in range(r.randint(0, 6))])} {lst(ds)}')
        else:
            ds = [rpath(win) for _ in range(r.randint(0, 3))]
            vs = ' '.join(opt(r.choice([None, '', rpath(win)])) for _ in range(4))
            cases.append(f'X {win} {hx(cwd)} {vs} {lst(ds)}')
    return cases


GLUE_LLVM = 'impl Text for sol::pruv_owned::PruvText { fn text(&self) -> &[u8] { self.as_slice() } }'
GLUE_RUST = ''


def manifest(root):
    root = Path(root)
    if root == ROOT:
        return MANIFEST
    m = root.parent / 'pruv.json'
    m.write_text(json.dumps({**json.loads(MANIFEST.read_text()), 'root': root.name}))
    return m


def build(backend, tag, root=None):
    root = root or ROOT
    out = WORK / tag
    out.mkdir(exist_ok=True)
    flags = ['--manifest', str(manifest(root))] + (['--no-verify'] if args.no_verify else [])
    sol = g.compile_pruv('rs', str(root), str(out), backend, flags)
    if sol['rc']:
        return None, sol['errors'] or sol['stderr']
    extra = []
    if sol['ll']:
        extra, err = g.build_llvm_objects(sol['ll'], 'inheritedenv', str(out))
        if err:
            raise RuntimeError(err)
    harness = out / 'main.rs'
    harness.write_text((HERE / 'harness.rs').read_text().replace('@SOL@', sol['rs']).replace('@HAND@', str(HAND))
                       .replace('@OUTIMPL@', GLUE_LLVM if sol['ll'] else GLUE_RUST))
    exe = out / 'runner'
    p = subprocess.run([g.RUSTC, '-O', '--edition', '2021', str(harness), '-o', str(exe), *extra], capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-3000:])
    return exe, None


def judged_cases():
    cases = gen_cases()
    (WORK / 'cases.json').write_text(json.dumps({'cases': cases}))
    lair = lair_copy()
    p = subprocess.run(['node', str(HERE / 'judge.mjs'), str(lair), str(WORK / 'cases.json')], capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-2000:])
    expect = p.stdout.split('\n')[:-1]
    assert len(expect) == len(cases), (len(expect), len(cases))
    (WORK / 'cases.txt').write_text('\n'.join(cases) + '\n')
    return cases, expect


def compare(exe, cases, expect, lanes=('hand', 'pruv')):
    try:
        p = subprocess.run([str(exe), 'cases', str(WORK / 'cases.txt')], capture_output=True, text=True, timeout=300)
    except subprocess.TimeoutExpired:
        return None, 'timeout 300 s'
    if p.returncode:
        return None, p.stderr[-500:]
    got = p.stdout.split('\n')[:-1]
    assert len(got) == len(cases)
    diffs, kd = [], []
    for cs, e, line in zip(cases, expect, got):
        h, s = line.split('\t')
        ts, want, tag = e.split('\t')
        if tag != '-':
            kd.append(f'{tag}:{cs[0]}')
        res = {'hand': h, 'pruv': s}
        for lane in lanes:
            if res[lane] != want:
                diffs.append((lane, cs[:200], want[:200], res[lane][:200]))
    return (diffs, kd), None


def run_cases(cases, expect):
    failed = False
    per = {}
    for cs in cases:
        per[cs[0]] = per.get(cs[0], 0) + 1
    for _, backend in c.PAIRS:
        exe, err = build(backend, f'rs_{backend}')
        if err:
            print(f'rs/{backend}: compile/verify failed: {err}'); failed = True; continue
        res, err = compare(exe, cases, expect)
        if err:
            print(f'rs/{backend}: runner failed: {err}'); failed = True; continue
        diffs, kd = res
        by, kinds = {}, {}
        for lane, cs, _, _ in diffs:
            by[f'{lane}:{cs[0]}'] = by.get(f'{lane}:{cs[0]}', 0) + 1
        for k in kd:
            kinds[k] = kinds.get(k, 0) + 1
        print(f'rs/{backend}: {len(cases)} cases {per}, {len(diffs)} unexplained differences {by}; KD judged by spec: '
              f'{len(kd)} {kinds}')
        for d in diffs[:6]:
            print('  DIFF', d)
        failed |= bool(diffs)
    return failed


def run_mutants(cases, expect):
    mdir = WORK / 'mutants'
    mdir.mkdir(exist_ok=True)
    results = []
    src = ROOT.read_text()
    a, b = (int(x) if x else None for x in (args.mutants or ':').split(':'))
    for name, old, new in MUTANTS[a:b]:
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


# ---------------------------------------------------------------- mutants
# (name, text in root.pruv, replacement): each changes one verdict the cases must catch (or the verifier rejects)
MUTANTS = [
    ('session_name', '"CLAUDE_PID"', '"CLAUDE_PIX"'),
    ('runner_prefix', 'starts(key, "LAIR_RUNNER_")', 'starts(key, "LAIR_RUNNER")'),
    ('any_sep_slash_only', 'return b == 47 || b == 92;', 'return b == 47;'),
    ('participant_len', 'end = at + 17;', 'end = at + 16;'),
    ('part_anchor', '(i == 0 || any_sep(text[i - 1]))', '(i == 0 || true)'),
    ('xdg_name', '"XDG_STATE_HOME"', '"XDG_STATE_HOMe"'),
    ('backslash_posix', '(win && b == 92)', '(b == 92)'),
    ('drive_colon', 't[1] == 58', 't[1] == 59'),
    ('lower_off', 'c + 32', 'c + 33'),
    ('dot_kept', 'if b - a == 1 && t[a] == 46 {', 'if b - a == 1 && t[a] == 47 {'),
    ('dotdot_root', 'if len(st) >= 2 {\n      let n', 'if len(st) >= 4 {\n      let n'),
    ('no_trim', 'while b > a && any_sep(', 'while b > a && false && any_sep('),
    ('empty_span_kept', 'if b > a {\n      st = vec_push::<i64>(move st, a);', 'if true {\n      st = vec_push::<i64>(move st, a);'),
    ('win_sep', '    sep = 92;\n  }\n  let mut out: String', '    sep = 47;\n  }\n  let mut out: String'),
    ('drive_not_lowered', 'push_low(move out, value, 0, 2, true)', 'push_low(move out, value, 0, 2, false)'),
    ('under_no_boundary', '|| c[len(p)] == sep)', '|| true)'),
    ('under_empty_parent', 'if len(p) == 0 {\n    return false;', 'if len(p) == 0 {\n    return true;'),
    ('config_dir_runner', '(claude_session || lair_runner))', '(claude_session))'),
    ('under_any_swapped', 'is_under(value, vec_get::<String>(dirs, k), cwd, win)', 'is_under(vec_get::<String>(dirs, k), value, cwd, win)'),
    ('arg0_anchor', '(s == 4 || any_sep(entry[s - 5]))', '(s == 4 || true)'),
    ('arg0_name', '"codex-arg0", 0, 10', '"codex-arg1", 0, 10'),
    ('arg0_kept', 'return !codex_arg0(entry);', 'return true;'),
    ('fake_profile_any_os', 'return win && has && len(text) > 0', 'return has && len(text) > 0'),
]


# ---------------------------------------------------------------- perf
def run_perf():
    for _, backend in c.PAIRS:
        exe, err = build(backend, f'rs_{backend}')
        if err:
            print(f'rs/{backend}: compile/verify failed: {err}'); continue
        rows = {}
        for cell in args.cells.split(','):
            p = subprocess.run([str(exe), 'perf', str(args.rounds), cell], capture_output=True, text=True, timeout=1800)
            if p.returncode:
                print(f'rs/{backend}: perf failed {p.stderr[-500:]}'); break
            for line in p.stdout.splitlines():
                j = json.loads(line)
                rows[(j['lane'], j['n'])] = j
        print(f'\nrs/{backend} perf (median ns over {args.rounds} rounds; ratio = Pruv / hand; allocs per round)')
        for (lane, n), j in sorted(rows.items(), key=lambda kv: (kv[0][1], kv[0][0])):
            if lane.endswith('_pruv'):
                h = rows[(lane[:-5] + '_hand', n)]
                print(f"  {lane[:-5]:<8} cell={n} pruv {j['median_ns']:>12} hand {h['median_ns']:>12} "
                      f"ratio {j['median_ns'] / max(h['median_ns'], 1):6.3f} allocs {j['allocs_per_round']}/{h['allocs_per_round']}"
                      f"{'' if j['check'] == h['check'] else '  CHECK MISMATCH'}")


def check_structure():
    pat = re.compile(r'^(?:pub )?fn (\w+)', re.M)
    pv, hd = pat.findall(ROOT.read_text()), pat.findall(HAND.read_text())
    print(f'structure: {len(pv)} fns in root.pruv, {len(hd)} in hand, '
          + ('same names in the same order' if pv == hd else f'DIFFER {pv} != {hd}'))
    return pv != hd


failed = check_structure()
if args.only in (None, 'cases', 'mutants'):
    cases, expect = judged_cases()
    if args.only in (None, 'cases'):
        failed |= run_cases(cases, expect)
    if args.only in (None, 'mutants'):
        failed |= run_mutants(cases, expect)
if args.only in (None, 'perf'):
    run_perf()
sys.exit(1 if failed else 0)
