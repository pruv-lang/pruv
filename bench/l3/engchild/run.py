#!/usr/bin/env python3
"""LMAP-UB runner: generated cases (boundaries + random) judged by Node on the exact Lair 5144fa1c7 lines of
src/backend/engine-children.ts (16 to the end, behind a stub preamble); hand Rust and Pruv compared on rs/rust and rs/llvm; mutants of
root.pruv; structure check; smoke perf cells with allocs and peak heap.
usage: run.py [--only cases|mutants|structure|perf] [--seed N] [--random N] [--rounds N] [--lair-copy DIR]"""
import argparse, hashlib, json, os, random, re, shutil, statistics, subprocess, sys
from collections import Counter
from pathlib import Path

sys.dont_write_bytecode = True
HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
WORK = HERE / 'work'
sys.path.insert(0, str(ROOT / 'tests'))
from llvm_lto import bench_link_args

LAIR = os.environ.get('LAIR_REPO', str(Path.home() / 'Projects/lair'))
COMMIT = '5144fa1c7'
SRC = 'src/backend/engine-children.ts'
BODY_SHA = ''   # filled by the first run (sha256 of lines 16-end); checked afterwards

PREAMBLE = r'''import { AsyncLocalStorage } from 'node:async_hooks';
import { win32 } from 'node:path';
type EngineId = string; type ChildProcess = any; type ChildProcessByStdio<A, B, C> = any; type SpawnOptions = any;
type SpawnOptionsWithStdioTuple<A, B, C> = any; type StdioNull = any; type StdioPipe = any; type Readable = any; type Writable = any;
type InstructionLanguage = any;
const ENGINE_LABELS: Record<string, string> = { codex: 'Codex', claude: 'Claude', grok: 'Grok', opencode: 'OpenCode', kiro: 'Kiro', qwen: 'Qwen',
  agy: 'Agy', gemini: 'Gemini', copilot: 'Copilot', cursor: 'Cursor' };
const isAcpEngine = (_e: string) => (globalThis as any).__acp === true;
const engineHasLeftoverInstall = (_e: string) => (globalThis as any).__left === true;
const wire = (k: string, _v?: any) => k;
class WireError extends Error {
  wireText: string; code?: string;
  constructor(wireText: string, message?: string, code?: string) { super(message ?? wireText); this.wireText = wireText; this.code = code; }
}
(globalThis as any).__WireError = WireError;
const engineText = (entry: any, _l?: any) => () => entry;
const SERVICE_ENGINE_TEXT = { engineUpdating: 'updating', engineInstalling: 'installing' };
const recordEngineRoot = (_c: any, _e: string, _d: boolean) => {};
const spawn = (file: string, _a?: any, _o?: any) => { (globalThis as any).__spawned.push(file); return { pid: 1, once() {} } as any; };
const existsSync = (p: string) => (globalThis as any).__present.has(p);
const join = (f: string, n: string) => ((globalThis as any).__log.push(f), win32.join(f, n));
const dirname = win32.dirname;
'''
ENGINES = ['codex', 'claude', 'grok', 'opencode', 'kiro', 'qwen', 'agy', 'gemini', 'copilot', 'cursor']
TABLE = ['EACCES', 'ENOENT', 'ETXTBSY', 'EBUSY', 'EPERM', 'ENOEXEC']

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['cases', 'mutants', 'structure', 'perf'])
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=1200)
ap.add_argument('--rounds', type=int, default=9)
ap.add_argument('--lair-copy', help='a folder holding src/backend/engine-children.ts at the pinned commit (lanes without the Lair repo)')
args = ap.parse_args()


def lair_text():
    if args.lair_copy:
        return (Path(args.lair_copy) / SRC).read_text()
    return subprocess.run(['git', '-C', LAIR, 'show', f'{COMMIT}:{SRC}'], capture_output=True, text=True, check=True).stdout


def lair_copy():
    dst = WORK / 'lair'
    if dst.exists():
        shutil.rmtree(dst)
    dst.mkdir(parents=True)
    text = lair_text()
    lines = text.split('\n')
    assert lines[0].startswith('// 엔진 실행 파일로 도는 자식 수'), 'header moved'
    assert lines[15].startswith('const counts: Record<EngineId, number>'), lines[15]
    body = '\n'.join(lines[15:])
    (dst / 'blocks_ts.ts').write_text(PREAMBLE + body)
    (dst / 'body.sha').write_text(hashlib.sha256(body.encode()).hexdigest())
    return dst


# ---------------------------------------------------------------- cases
def hx(s):
    return 'x' + s.encode('utf-8').hex()


def b(x):
    return '1' if x else '0'


JOBS = ['a', 'b', 'é']
SESS = ['s1', 's2', 's3']


def op_tokens(o):
    k = o['o']
    if k in ('bi', 'ei'):
        return [k, str(o['e']), hx(o['job'])]
    if k == 'uu':
        return [k, str(o['e']), hx(o['job']), b(o['left'])]
    if k in ('rs', 'rl', 'ts'):
        return [k, str(o['e'])]
    if k == 'tf':
        return [k, str(o['k'])]
    if k == 'ho':
        return [k, str(o['e']), hx(o['s']), b(o['left']), b(o['check'])]
    if k == 'ra':
        return [k, hx(o['s'])]
    if k == 'rr':
        return [k, hx(o['s']), str(o['k'])]
    if k == 'q':
        return [k, str(o['e']), b(o['left']), b(o['check'])]
    raise ValueError(k)


def gen_script(r, n_ops, engines):
    ops = []
    holds = 0
    for _ in range(n_ops):
        k = r.choice(['bi', 'ei', 'uu', 'rs', 'rl', 'ts', 'tf', 'ho', 'ho', 'ho', 'ra', 'rr', 'q', 'q'])
        o = {'o': k, 'e': r.choice(engines), 'job': r.choice(JOBS), 'left': r.random() < 0.2, 'check': r.random() < 0.3, 's': r.choice(SESS)}
        if k == 'ho':
            holds += 1
        if k == 'tf':
            o['k'] = r.randrange(4)
        if k == 'rr':
            o['k'] = r.randrange(max(holds, 1) + 1)
        ops.append(o)
    return {'k': 'S', 'ops': ops}


SPECS = [{'kind': 'child'}, {'kind': 'wire'}, {'kind': 'plain'}, {'kind': 'none'}, {'kind': 'undef'}, {'kind': 'num'},
         {'kind': 'code', 'code': 'EACCES'}, {'kind': 'code', 'code': 'ENOENT'}, {'kind': 'code', 'code': 'EXDEV'}, {'kind': 'code', 'code': 'ETXTBSY'},
         {'kind': 'code', 'code': 'eacces'}, {'kind': 'code', 'code': ''}, {'kind': 'wirecode', 'code': 'EACCES'}, {'kind': 'wirecode', 'code': 'EXDEV'}]
SECONDS = [{'kind': 'child'}, {'kind': 'wire'}, {'kind': 'code', 'code': 'EBUSY'}, {'kind': 'code', 'code': 'EXDEV'}, {'kind': 'plain'}]
COMMANDS = ['a.js', 'a.JS', 'a.cjs', 'a.MJS', 'a.mjs', 'a.Cjs', 'js', '.js', 'x.js', 'a.xjs', 'a.ejs', 'a.cmd', 'a.exe', 'C:\\p\\q\\r\\s\\a.js',
            'C:\\a\\b.js', 'a.js ', 'cjs', '.cjs', 'ajs', 'a.cj', 'a.mj', 'é.js', 'a.\u212a.js']
PATHS = ['', 'C:\\n;D:\\m', 'C:\\n', ';;', 'C:\\x;C:\\y;C:\\z', 'D:\\m;']
FOLDERS = ['', 'C:\\n', 'D:\\m', 'C:\\x', 'C:\\y', 'C:\\z', 'C:\\p\\q\\r\\s', 'C:\\p', 'C:\\', '.']


def spec_tokens(spec):
    if spec['kind'] == 'child':
        return ['c']
    if spec['kind'] == 'wire':
        return ['e', '1', '-']
    if spec['kind'] == 'code':
        return ['e', '0', hx(spec['code'])]
    if spec['kind'] == 'wirecode':
        return ['e', '1', hx(spec['code'])]
    return ['e', '0', '-']


def gen_cases():
    r = random.Random(args.seed)
    cases = []
    for _ in range(args.random):
        cases.append(gen_script(r, r.choice([1, 3, 6, 10, 16, 24]), r.choice([[0], [0, 1], [0, 1, 2, 9], list(range(10))])))
    for _ in range(400):    # the hold table: two sessions, two engines, a count read after every few steps
        ops = []
        for _ in range(r.choice([6, 9, 12, 16])):
            k = r.choice(['ho', 'ho', 'ho', 'ra', 'rr', 'q'])
            ops.append({'o': k, 'e': r.choice([0, 1]), 's': r.choice(SESS[:2]), 'left': False, 'check': False, 'k': r.randrange(6)})
            if r.random() < 0.4:
                ops.append({'o': 'q', 'e': r.choice([0, 1]), 'left': False, 'check': False})
        ops.append({'o': 'q', 'e': 0, 'left': False, 'check': False})
        ops.append({'o': 'q', 'e': 1, 'left': False, 'check': False})
        cases.append({'k': 'S', 'ops': ops})
    for first in SPECS:
        for abort in ('none', 'before', 'during'):
            for second in SECONDS:
                cases.append({'k': 'T', 'first': first, 'abort': abort, 'second': second})
    for spec in SPECS[1:]:
        cases.append({'k': 'F', 'err': spec})
    for code in TABLE + ['', 'eacces', 'EACCES ', 'EACCESS', 'EXDEV', 'ENOTDIR', 'E', 'ENOEN', 'ENOENTT', '한', '\u0130NOENT']:
        cases.append({'k': 'C', 'code': code})
    for win32 in (False, True):
        for acp in (False, True):
            for cmd in COMMANDS:
                for path in PATHS[:3]:
                    cases.append({'k': 'N', 'win32': win32, 'acp': acp, 'command': cmd, 'path': path, 'present': []})
    for _ in range(300):
        path = r.choice(PATHS)
        cases.append({'k': 'N', 'win32': True, 'acp': True, 'command': r.choice(['C:\\p\\q\\r\\s\\a.js', 'C:\\a\\b.js', 'a.js']), 'path': path,
                      'present': r.sample(FOLDERS, r.choice([0, 1, 2, 3]))})
    # scripts that stay on one engine, every pair of the gate inputs
    for left in (False, True):
        for check in (False, True):
            for pre in ('none', 'install', 'update', 'hold', 'child'):
                ops = {'none': [], 'install': [{'o': 'bi', 'e': 0, 'job': 'a'}], 'update': [{'o': 'uu', 'e': 0, 'job': 'a', 'left': False}],
                       'hold': [{'o': 'ho', 'e': 0, 's': 's1', 'left': False, 'check': False}], 'child': [{'o': 'ts', 'e': 0}]}[pre]
                ops = ops + [{'o': 'q', 'e': 0, 'left': left, 'check': check}, {'o': 'ho', 'e': 0, 's': 's2', 'left': left, 'check': check},
                             {'o': 'uu', 'e': 0, 'job': 'b', 'left': left}, {'o': 'rs', 'e': 0}, {'o': 'rs', 'e': 0}, {'o': 'q', 'e': 0, 'left': left, 'check': check}]
                cases.append({'k': 'S', 'ops': ops})
    return cases


def harness_line(cs, aux):
    k = cs['k']
    if k == 'S':
        toks = ['S', str(len(cs['ops']))]
        for o in cs['ops']:
            toks += op_tokens(o)
        return ' '.join(toks)
    if k == 'T':
        return ' '.join(['T'] + spec_tokens(cs['first']) + [{'none': 'n', 'before': 'b', 'during': 'd'}[cs['abort']]] + spec_tokens(cs['second']))
    if k == 'F':
        return ' '.join(['F'] + spec_tokens(cs['err'])[1:])
    if k == 'C':
        return ' '.join(['C', hx(cs['code'])])
    if k == 'N':
        flags = aux.split('#')[1] if '#' in aux else ''
        return ' '.join(['N', b(cs['win32']), b(cs['acp']), hx(cs['command']), flags or '-'])
    raise ValueError(k)


# ---------------------------------------------------------------- build / run
def command(a, **kw):
    return subprocess.run(a, text=True, capture_output=True, timeout=900, **kw)


def checked(a, **kw):
    p = command(a, **kw)
    if p.returncode:
        raise RuntimeError(f'{a[0]} failed ({p.returncode})\n{p.stdout[-3000:]}\n{p.stderr[-3000:]}')
    return p.stdout


def build(backend, tag, source=None):
    out = WORK / tag
    out.mkdir(exist_ok=True)
    root, manifest = HERE / 'root.pruv', HERE / 'pruv.json'
    if source is not None:
        root = out / 'root.pruv'
        root.write_text(source)
        manifest = out / 'pruv.json'
        manifest.write_text((HERE / 'pruv.json').read_text())
    generated = out / 'sol.rs'
    pruvc = os.environ.get('PRUVC_RS', str(ROOT / 'pruvc-rs/target/release/pruvc'))
    a = [pruvc, str(root), '--manifest', str(manifest), '--backend', backend]
    extra = []
    rustc = os.environ.get('RUSTC', shutil.which('rustc') or str(Path.home() / '.cargo/bin/rustc'))
    if backend == 'llvm':
        ll = out / 'sol.ll'
        checked(a + ['--emit', 'll', '-o', str(ll), '--rust-bindings', str(generated)])
        clang = os.environ.get('CLANG', shutil.which('clang') or 'clang')
        extra = ['--cfg', 'llvm', *bench_link_args(clang, ll, ROOT / 'pruvc/runtime.c', rustc=rustc)]
    else:
        checked(a + ['--emit', 'rs', '-o', str(generated)])
    main = out / 'main.rs'
    main.write_text((HERE / 'harness.rs').read_text().replace('@SOL@', str(generated)).replace('@HAND@', str(HERE / 'hand/engchild.rs')))
    exe = out / 'runner'
    checked([rustc, '-O', '--edition', '2021', str(main), '-o', str(exe), *extra])
    return exe


def judged_cases():
    cases = gen_cases()
    # the judge takes engine indexes and the JSON shape of its own
    (WORK / 'cases.json').write_text(json.dumps(cases))
    lair = lair_copy()
    p = command(['node', str(HERE / 'judge.mjs'), str(lair), str(WORK / 'cases.json')])
    if p.returncode:
        raise RuntimeError(p.stderr[-2000:])
    expect = p.stdout.split('\n')[:-1]
    assert len(expect) == len(cases), (len(expect), len(cases))
    for cs, e in zip(cases, expect):
        want, _, aux = e.partition('\t')
        cs['line'] = harness_line(cs, aux)
        cs['want'] = want
    return cases


def output(exe, lane, lines, n=1):
    text = checked([str(exe), lane, str(n)], input=''.join(l + '\n' for l in lines))
    rows = [l.split('\t') for l in text.splitlines()]
    if len(rows) != len(lines):
        raise RuntimeError(f'{lane}: {len(rows)} answers for {len(lines)} cases')
    return rows


def diffs(exe, lane, cases):
    rows = output(exe, lane, [c['line'] for c in cases])
    return [(i, c['k'], c['want'][:80], r[0][:80]) for i, (c, r) in enumerate(zip(cases, rows)) if c['want'] != r[0]]


MUTANTS = {
    'reserve_always': ('if state.reserved {\n    return Next { state: copy_state(state), ok: false };', 'if false {\n    return Next { state: copy_state(state), ok: false };'),
    'end_install_any_id': ('if option_is(state.install_job, job) {', 'if has_job(state.install_job) {'),
    'end_update_kept': ('if option_is(state.update_job, job) {', 'if false {'),
    'begin_install_generation': ('generation: state.generation + 1, install_job: Some(copy_text(job)),\n                    update_job: copy_option(state.update_job)', 'generation: state.generation, install_job: Some(copy_text(job)),\n                    update_job: copy_option(state.update_job)'),
    'begin_update_count': ('if state.count > 0 || has_job(state.install_job) || leftover {', 'if has_job(state.install_job) || leftover {'),
    'begin_update_leftover': (' || has_job(state.install_job) || leftover {', ' || has_job(state.install_job) {'),
    'begin_update_not_owned': ('update_job: Some(copy_text(job)), reserved', 'update_job: None, reserved'),
    'free_gate_check_ignored': ('if in_check {\n    return Gate::Free;\n  }\n  if has_job(state.install_job) || leftover {', 'if has_job(state.install_job) || leftover {'),
    'free_gate_leftover': ('if has_job(state.install_job) || leftover {\n    return gate_error', 'if has_job(state.install_job) {\n    return gate_error'),
    'openable_update_in_check': ('has_job(state.update_job) && !in_check', 'has_job(state.update_job)'),
    'updating_reserved': ('return state.reserved || has_job(state.update_job);', 'return has_job(state.update_job);'),
    'locked_reserved': ('return has_job(state.install_job) || state.reserved;', 'return has_job(state.install_job);'),
    'install_only_update': ('if has_job(state.update_job) {\n    return None;', 'if false {\n    return None;'),
    'counts_requests': ('requests = state.count - terminals;', 'requests = state.count;'),
    'counts_other_engines': ('if held_engine(vec_get::<Hold>(holds, i)) == engine && terminals <', 'if terminals <'),
    'track_finish_twice': ('if done {', 'if false {'),
    'hold_refusal_reports_free': ('    return HoldOut { holds: move out, delta: move delta, gate: gate };\n  }\n  let mut placed', '    return HoldOut { holds: move out, delta: move delta, gate: Gate::Free };\n  }\n  let mut placed'),
    'hold_slot_moves': ('if same_engine(vec_get::<Hold>(holds, i), engine) {', 'if false {'),
    'hold_no_up': ('delta = add_delta(move delta, engine, 1, 0);', 'delta = add_delta(move delta, engine, 0, 0);'),
    'hold_release_one': ('        delta = add_delta(move delta, held_engine(vec_get::<Hold>(holds, i)), 0, run_count(vec_get::<Hold>(holds, i)));', '        delta = add_delta(move delta, held_engine(vec_get::<Hold>(holds, i)), 0, 1);'),
    'release_all_one': ('0, run_count(vec_get::<Hold>(holds, i)));\n    } else {\n      let mut found: bool', '0, 1);\n    } else {\n      let mut found: bool'),
    'release_empty_kept': ('if len(runs) > 0 {', 'if true {'),
    'start_table_ebusy': ('string_eq(code, "EBUSY")', 'string_eq(code, "EBUSY ")'),
    'start_table_enoexec': ('if string_eq(code, "ENOEXEC") { return StartCode::Enoexec; }', ''),
    'start_failure_wire': ('if is_wire {\n    return false;\n  }\n  return code_in_table', 'if false {\n    return false;\n  }\n  return code_in_table'),
    'first_started': ('if started {\n    return Retry::Return;', 'if false {\n    return Retry::Return;'),
    'first_abort': ('if aborted {\n    return Retry::Stopped;', 'if false {\n    return Retry::Stopped;'),
    'first_rethrow': ('if !failure {\n    return Retry::Rethrow;', 'if false {\n    return Retry::Rethrow;'),
    'after_wait_abort': ('if aborted {\n    return Again::Stopped;', 'if false {\n    return Again::Stopped;'),
    'second_failed': ('if failure {\n    return Last::Failed;', 'if true {\n    return Last::Failed;'),
    'node_cjs_only': ('(lower(c) == 99 || lower(c) == 109)', 'lower(c) == 99'),
    'node_ext_case': ('lower(byte(command, n - 1)) != 115', 'byte(command, n - 1) != 115'),
    'node_dot_js': ('if c == 46 {\n    return true;', 'if false {\n    return true;'),
    'node_pick_first': ('return Some(i);', 'return Some(0);'),
}


def run_mutants(cases):
    src = (HERE / 'root.pruv').read_text()
    failed = False
    for name, (before, after) in MUTANTS.items():
        assert src.count(before) == 1, (name, src.count(before))
        try:
            exe = build('rust', f'mut_{name}', src.replace(before, after))
        except RuntimeError as err:
            print(f'mutant {name}: rejected ({str(err)[-80:]!r})')
            continue
        try:
            hits = len(diffs(exe, 'pruv', cases))
            how = 'detected (%d cases)' % hits if hits else 'SURVIVED'
        except RuntimeError as err:    # a contract panic in the runner is a kill too
            hits = 1
            how = 'detected (runner panic: %s)' % re.sub(r'\s+', ' ', err.args[0].split('panicked at')[-1])[:110]
        print(f'mutant {name}: {how}', flush=True)
        failed |= hits == 0
    return failed


def structure():
    def shapes(file):
        src = (HERE / file).read_text()
        fns = []
        for vis, name, params in re.findall(r'^(pub )?fn (\w+)\(([^)]*)\)', src, re.M):
            if vis:
                fns.append((name, re.findall(r'(?:^|,)\s*(?:(?:mut|take|inout) )?(\w+)\s*:', params)))
        types = []
        for kind, name, body in re.findall(r'^pub (enum|struct) (\w+)\s*\{([^}]*)}', src, re.M):
            types.append((kind, name, re.findall(r'(\w+)\s*:', body) if kind == 'struct' else re.findall(r'(\w+)\s*(?:\([^)]*\))?\s*(?:,|$)', body.strip())))
        return fns, types
    h, p = shapes('hand/engchild.rs'), shapes('root.pruv')
    print(f'structure: {len(p[0])} entries, {len(p[1])} types; entry shape/order diff = {int(h != p)}')
    if h != p:
        for a, b2 in zip(h[0] + h[1], p[0] + p[1]):
            if a != b2:
                print('  hand', a, '\n  pruv', b2)
                break
    return h != p


# ---------------------------------------------------------------- perf (smoke)
def perf_cells():
    cells = [('counts_M', 'PC 2000 3', 20000), ('counts_L', 'PC 20000 3', 1000),
             ('holds_stream_M', 'PH 200 2000', 20), ('holds_stream_S', 'PH 40 400', 400),
             ('start_codes', 'PS 100000', 200), ('node_pick_L', 'PN 200 200000', 1)]
    return [(name, {'line': line}, n) for name, line, n in cells]


def smoke(binaries, rounds):
    rows = []
    for backend, exe in binaries.items():
        for name, cs, n in perf_cells():
            samples = {'hand': [], 'pruv': []}
            for i in range(rounds):
                for lane in (('hand', 'pruv') if i % 2 == 0 else ('pruv', 'hand')):
                    ans, *nums = output(exe, lane, [cs['line']], n)[0]
                    samples[lane].append((ans, list(map(int, nums))))
            if len({a for lane in samples.values() for a, _ in lane}) != 1:
                raise RuntimeError(f'smoke answers differ {backend}/{name}')
            for metric, h, p in zip(('ns', 'allocs', 'peak_bytes'), *[map(statistics.median, zip(*[x for _, x in samples[l]])) for l in ('hand', 'pruv')]):
                ratio = p / h if h else (float('inf') if p else 1)
                rows.append(dict(backend=backend, cell=name, metric=metric, hand=h, pruv=p, ratio=ratio if ratio != float('inf') else 'inf'))
                print(f'smoke {backend}/{name} {metric}: {p}/{h} = {ratio:.4f}x', flush=True)
    (WORK / 'smoke.json').write_text(json.dumps(rows, indent=1) + '\n')


def main():
    WORK.mkdir(exist_ok=True)
    (WORK / 'tmp').mkdir(exist_ok=True)
    os.environ['TMPDIR'] = str(WORK / 'tmp')
    failed = False
    if args.only in (None, 'structure'):
        failed |= structure()
    if args.only == 'structure':
        return failed
    cases = judged_cases() if args.only != 'perf' else []
    if cases:
        print(f'judged: {len(cases)} cases {dict(Counter(c["k"] for c in cases))}', flush=True)
    binaries = {}
    for backend in (('rust',) if args.only == 'mutants' else ('rust', 'llvm')):
        try:
            binaries[backend] = build(backend, backend)
        except RuntimeError as err:
            print(f'rs/{backend}: {err}', flush=True)
            failed = True
            continue
        if args.only in (None, 'cases'):
            for lane in ('hand', 'pruv'):
                d = diffs(binaries[backend], lane, cases)
                print(f'rs/{backend}/{lane}: {len(cases)} cases, {len(d)} unexplained differences', d[:5], flush=True)
                failed |= bool(d)
    if args.only in (None, 'mutants') and 'rust' in binaries:
        failed |= run_mutants(cases)
    if args.only in (None, 'perf') and binaries:
        smoke(binaries, args.rounds)
    return failed


if __name__ == '__main__':
    sys.exit(main())
