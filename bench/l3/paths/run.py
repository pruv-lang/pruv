"""LMAP-C / LMAP-ZR runner: generated cases (boundaries + control characters + random) judged by Node on the Lair
sources at dc75b4738, hand Rust and Pruv compared on rs/rust and rs/llvm; mutants of root.pruv; a structure check
against the hand Rust; a small perf cell (M/L) with time and memory.
usage: run.py [--only cases|mutants|perf|structure] [--seed N] [--random N] [--rounds N] [--lair-copy DIR]"""
import sys
sys.dont_write_bytecode = True
import argparse, hashlib, importlib.util, json, os, random, re, shutil, subprocess
from pathlib import Path
HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
LAIR = os.environ.get('LAIR_REPO', str(Path.home() / 'Projects/lair'))
LAIR_COMMIT = 'dc75b4738'
LAIR_FILES = ['src/backend/workspace-scan.ts', 'src/backend/path-compare.ts', 'src/backend/project-relocate/map.ts',
              'src/terminal/process-id.ts']
SHA256 = [  # whole files at LAIR_COMMIT, in LAIR_FILES order
    '3986aef3f9eb30a8c544285cf42fc2ba4b5118fd87b1aa94865bd988112b7dc8',
    '787d093891684bea64f7589641d86920e3f384c9360df696af20e477176d3632',
    '1b57f2dba81dbe4781ef1b85bc40538bb8bee98947a8407d85df0144e84686ec',
    '8fca17531ebc39c7156f48178b19619eac8d53814f159d5617853a79db6d17eb',
]
spec = importlib.util.spec_from_file_location('llvm_lto', HERE.parents[2] / 'tests/llvm_lto.py')
llvm_lto = importlib.util.module_from_spec(spec); spec.loader.exec_module(llvm_lto)
spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
c = importlib.util.module_from_spec(spec); spec.loader.exec_module(c)

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['cases', 'mutants', 'perf', 'structure'])
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=3000)
ap.add_argument('--rounds', type=int, default=9)
ap.add_argument('--sizes', default='10000,300000', help='perf n for the M and L cells')
ap.add_argument('--lair-copy', help='a folder holding the LAIR_FILES as of LAIR_COMMIT (lanes without the Lair repo)')
args = ap.parse_args()

WORK.mkdir(exist_ok=True)
g, run = c.configure(WORK)
FLAGS = ['--manifest', str(HERE / 'pruv.json')]

# Known differences (README.md): the case is judged by the spec judge instead of the TS output.
KNOWN = {'cwd': 'a relative or empty `from` resolves against process.cwd() in the TS; the port keeps the path (KD-1)'}

SHIM = """export const readFileSync = () => globalThis.__shimText;
export const execFileSync = () => globalThis.__shimText;
export const execFile = () => { throw new Error('not used by the judge'); };
"""


# ---------------------------------------------------------------- cases
def lair_copy():
    """The LAIR_FILES as of LAIR_COMMIT (git show, or --lair-copy), with `.ts` on relative imports and process-id.ts's
    IO imports pointed at shim.mjs."""
    dst = WORK / 'lair'
    if dst.exists():
        shutil.rmtree(dst)
    for f, want in zip(LAIR_FILES, SHA256):
        if args.lair_copy:
            raw = (Path(args.lair_copy) / f).read_bytes()
        else:
            p = subprocess.run(['git', '-C', LAIR, 'show', f'{LAIR_COMMIT}:{f}'], capture_output=True)
            if p.returncode:
                raise RuntimeError(p.stderr.decode())
            raw = p.stdout
        got = hashlib.sha256(raw).hexdigest()
        if got != want:
            raise RuntimeError(f'{f}: sha256 {got}, expected {want} ({LAIR_COMMIT})')
        text = raw.decode()
        text = re.sub(r"from '(\.{1,2}/[^']+?)(?<!\.ts)'", r"from '\1.ts'", text)
        if f.endswith('process-id.ts'):
            text = text.replace("from 'node:child_process'", "from './shim.mjs'").replace("from 'node:fs'", "from './shim.mjs'")
            (dst / f).parent.mkdir(parents=True, exist_ok=True)
            (dst / f).parent.joinpath('shim.mjs').write_text(SHIM)
        (dst / f).parent.mkdir(parents=True, exist_ok=True)
        (dst / f).write_text(text)
    return dst


SEGS = ['a', 'src', 'x.y', '.git', '.', '..', '...', 'node_modules', '__pycache__', 'venv', 'venv2', 'Node_modules',
        '사진', '.env', '..\\x', 'a\\.b', 'node_modules\\a', 'é', '']
WS = [' ', '\t', '\n', '\r', '\x0b', '\x0c', '\u00a0', '\u1680', '\u2000', '\u200a', '\u2028', '\u2029', '\u202f',
      '\u205f', '\u3000', '\ufeff']
NOT_WS = ['\u200b', '\u0085', '\u180e', '\u2060', 'x']
# Fixed cases (GAPS LMAPWXWY-T1): characters the random generators rarely make.
ODD = [chr(i) for i in range(32)] + ['"', '\\', '\u2028', '\u2029', '\ufeff', '\u3000', '\u0085']


def fixed_cases():
    cases = [{'p': 'L', 'win': w, 'name': ''} for w in (False, True)]
    for key in ('from', 'to', 'path'):
        cases.append({'p': 'M', 'from': '/a', 'to': '/n', 'path': '/a/b', key: ''})
    cases += [{'p': p, 'text': ''} for p in 'SPBD']
    texts = {'S': '1 (x) S' + ' 7' * 20, 'P': 'Thu Dec 4', 'B': 'a1b2', 'D': 'sec = 12'}
    for ch in ODD:
        for put in (lambda s: ch + s, lambda s: s + ch):
            for name in ('a', '.a', 'a/b', 'node_modules/a'):
                cases += [{'p': 'L', 'win': w, 'name': put(name)} for w in (False, True)]
            for key in ('from', 'to', 'path'):
                m = {'p': 'M', 'from': '/a', 'to': '/n', 'path': '/a/b'}
                m[key] = put(m[key])
                cases.append(m)
            cases += [{'p': p, 'text': put(t)} for p, t in texts.items()]
    return cases


def rand_path(r, lead):
    k = r.randint(0, 5)
    seps = ['/', '/', '/', '\\', '//']
    s = lead
    for i in range(k):
        s += r.choice(SEGS)
        if i < k - 1 or r.random() < 0.3:
            s += r.choice(seps)
    return s


def stat_text(r):
    comm = r.choice(['bash', 'my proc', 'a)b', 'x) (y', ')', '', '사진', 'a ) 1 2 3'])
    n = r.choice([17, 18, 19, 20, 21, 22, 30])
    fields = [r.choice(['S', '1', '0', '-1', '987654321', '', 'é', '18446744073709551615']) for _ in range(n)]
    sep = ' ' if r.random() < 0.85 else r.choice(['  ', '\t', ' '])
    tail = r.choice(['', '\n', ' ', ')'])
    pre = r.choice(['', '\u00e9', '!', ' '])
    return f'{r.randint(1, 99999)} ({comm}){pre}' + (' ' if r.random() < 0.9 else '') + sep.join(fields) + tail


def gen_cases():
    r = random.Random(args.seed)
    cases = []
    # listable: boundaries then random segment paths, both OS rules
    for name in ['', '/', '\\', '.', '..', 'a', '.a', 'a/.b', 'a/.b/', 'a\\.b', '.git\\x', 'node_modules',
                 'node_modules/', 'node_modules//', 'node_modules/a', 'a/node_modules', 'a/node_modules/', 'venv/x', 'venw/x', 'vena\\b',
                 'x/venv', '__pycache__/y', 'node_modules\\a', 'a\\node_modules\\', '//a//', 'a/./b', 'a/../b',
                 'Node_modules/a', 'venvs/a', 'ven/a', '사진/.x', '사진/node_modules/a']:
        for win in (False, True):
            cases.append({'p': 'L', 'win': win, 'name': name})
    for _ in range(args.random):
        cases.append({'p': 'L', 'win': r.random() < 0.5, 'name': rand_path(r, r.choice(['', '/', '\\', 'C:\\']))})
    # map: roots and sub-paths around the boundary
    froms = ['/', '/a', '/a/', '/a/b', '/a/./b', '/a/../b', '//a', '/a/b/..', '/a\\b', '/사진', '', 'a', 'rel/x', '/a/b/c']
    tos = ['/', '/new', '/new/', 'rel', '', '../up', '../../x', 'a/../..', '..', '/n/./m', '/x/..', '.', '/n\\m', '/새']
    sufs = ['', '/', '/c', '/c/', '/c/d', '/./c', '/../c', '/..\\c', '/.\\c', '/c/..', '/c/../..', 'x', 'b', '/b/c',
            '\\c', '/..', '//c', '/사진']
    for f in froms:
        for t in tos:
            for s in sufs:
                cases.append({'p': 'M', 'from': f, 'to': t, 'path': (f + s) if f else s})
    # KD-1 seen from the TS side: a relative `from` under the judge's cwd does move paths there
    for f in ['work', '', '.']:
        cases.append({'p': 'M', 'from': f, 'to': '/n', 'path': os.path.join(os.getcwd(), 'work', 'x')})
    for p in ['', 'a', './a', 'c:/x', '\\a']:
        cases.append({'p': 'M', 'from': '/a', 'to': '/n', 'path': p})
    for _ in range(args.random):
        f = rand_path(r, '/') if r.random() < 0.9 else rand_path(r, '')
        p = f + rand_path(r, r.choice(['/', '', '/..', '/.'])) if r.random() < 0.7 else rand_path(r, '/')
        cases.append({'p': 'M', 'from': f, 'to': r.choice(tos + [rand_path(r, '/')]), 'path': p})
    # process-id texts
    for t in ['', ')', ') ', '()', 'no paren', ')' + ' ' * 19, ') ' + ' ' * 19, ') ' + ' ' * 18, ') ' + ' ' * 20 + 'x',
              ')x' + ' f' * 19, ')x' + ' f' * 18, ')é' + ' f' * 19]:
        cases.append({'p': 'S', 'text': t})
    for _ in range(args.random // 2):
        cases.append({'p': 'S', 'text': stat_text(r)})
    trims = ['', ' ', '  \n', 'Thu Dec  4 03:40:00 2026', ' Thu Dec 4 \n', '\u3000a\u3000', '\ufeffa', '\u200ba\u200b',
             '\u0085a\u0085', '미확보', 'a b']
    for t in trims:
        cases.append({'p': 'P', 'text': t})
        cases.append({'p': 'B', 'text': t})
    for _ in range(args.random // 2):
        mid = ''.join(r.choice(['a', '-', ' ', '9', '사', r.choice(WS)]) for _ in range(r.randint(0, 6)))
        t = ''.join(r.choice(WS + NOT_WS) for _ in range(r.randint(0, 3))) + mid + \
            ''.join(r.choice(WS + NOT_WS) for _ in range(r.randint(0, 3)))
        cases.append({'p': r.choice('PB'), 'text': t})
    for t in ['', 'sec', 'sec=', 'sec=1', 'sec =', 'sec = 1', '{ sec = 1764800000, usec = 123 } Thu Dec  4', 'usec = 9',
              'sec = x sec = 5', 'secsec = 7', 'sec\u3000=\u00a042', 'sec = \u0663', 'sec\u200b= 1', 'SEC = 1',
              'se c = 1', 'sec==1', 'sec = 12a', 'sec\n=\n3']:
        cases.append({'p': 'D', 'text': t})
    for _ in range(args.random // 2):
        parts = [r.choice(['sec', 'usec', 'se', 's', ' ', '=', '\t', '1', '42', '\u00a0', ',', '{', 'x', '\u0663'])
                 for _ in range(r.randint(0, 8))]
        if r.random() < 0.6:
            w = lambda: ''.join(r.choice(WS + NOT_WS[:2]) for _ in range(r.randint(0, 2)))
            parts = [r.choice(['', '{ ', 'u', 'x sec = ', 'sec']), 'sec', w(), r.choice(['=', '=', '==', ':']), w(),
                     r.choice(['1764800000', '0', '', '\u0663', '12a', '-1']), r.choice(['', ', usec = 1 }', '\n'])]
        cases.append({'p': 'D', 'text': ''.join(parts)})
    return cases + fixed_cases()


def hx(s):
    return 'x' + s.encode().hex()


def harness_line(cs):
    p = cs['p']
    if p == 'L':
        return f"L {int(cs['win'])} {hx(cs['name'])}"
    if p == 'M':
        return f"M {hx(cs['from'])} {hx(cs['to'])} {hx(cs['path'])}"
    return f"{p} {hx(cs['text'])}"


def known(cs):
    if cs['p'] == 'M' and cs['path'][:1] == '/' and cs['from'][:1] != '/':
        return 'cwd'
    return None


def spec_judge(cs, why):
    """KD-1: a `from` that is not absolute is not a project folder the map can place; the path stays as it is."""
    assert why == 'cwd'
    return hx(cs['path'])


def build(backend, src, tag):
    out = WORK / tag
    out.mkdir(exist_ok=True)
    built = g.compile_pruv('rs', str(src), str(out), backend, FLAGS)
    if built['rc']:
        return None, built['errors'] or built['stderr']
    extra = []
    if built['ll']:
        extra = llvm_lto.bench_link_args(g.CLANG, built['ll'], HERE.parents[2] / 'pruvc/runtime.c', rustc=g.RUSTC)
    harness = out / 'main.rs'
    harness.write_text((HERE / 'harness.rs').read_text().replace('@SOL@', built['rs'])
                       .replace('@HAND@', str(HERE / 'hand' / 'paths.rs')))
    exe = out / 'runner'
    p = subprocess.run([g.RUSTC, '-O', '--edition', '2021', str(harness), '-o', str(exe), *extra], capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-2000:])
    return exe, None


def judged_cases():
    cases = gen_cases()
    (WORK / 'cases.json').write_text(json.dumps(cases))
    lair = lair_copy()
    p = subprocess.run(['node', str(HERE / 'judge.mjs'), str(lair), str(WORK / 'cases.json')], capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-2000:])
    expect = p.stdout.splitlines()
    assert len(expect) == len(cases)
    (WORK / 'cases.txt').write_text('\n'.join(harness_line(cs) for cs in cases) + '\n')
    return cases, expect


def compare(exe, cases, expect, lanes=('hand', 'pruv')):
    p = subprocess.run([str(exe), 'cases', str(WORK / 'cases.txt')], capture_output=True, text=True, timeout=600)
    if p.returncode:
        return None, p.stderr[-500:]
    got = p.stdout.splitlines()
    diffs, kd = [], {}
    for cs, e, line in zip(cases, expect, got):
        h, s = line.split('|')
        why = known(cs)
        want = e
        if why:
            want = spec_judge(cs, why)
            if e != want:
                kd[why] = kd.get(why, 0) + 1
        res = {'hand': h, 'pruv': s}
        for lane in lanes:
            if res[lane] != want:
                diffs.append((lane, cs, want, res[lane]))
    return (diffs, kd), None


def run_cases(cases, expect):
    failed = False
    for _, backend in c.PAIRS:
        exe, err = build(backend, HERE / 'root.pruv', f'rs_{backend}')
        if err:
            print(f'rs/{backend}: compile/verify failed: {err}'); failed = True; continue
        res, err = compare(exe, cases, expect)
        if err:
            print(f'rs/{backend}: runner failed: {err}'); failed = True; continue
        diffs, kd = res
        by = {}
        for _, cs, _, _ in diffs:
            by[cs['p']] = by.get(cs['p'], 0) + 1
        per = {}
        for cs in cases:
            per[cs['p']] = per.get(cs['p'], 0) + 1
        print(f'rs/{backend}: {len(cases)} cases {per}, {len(diffs)} unexplained differences {by}; known differences '
              f'judged by spec: {kd}')
        for d in diffs[:10]:
            print('  DIFF', d)
        failed |= bool(diffs)
    return failed


# ---------------------------------------------------------------- mutants (q_mutants style: string edits of root.pruv)
MUTANTS = [
    ('sep_win_slash_only', 'return b == 47 || (windows && b == 92);', 'return b == 47;'),
    ('list_last_skips', 'if e < end && skipped_dir(name, i, e) {', 'if e <= end && skipped_dir(name, i, e) {'),
    ('list_venv_len', '(n == 4 && eq_range(p, i64(a), "venv", 0, 4))', '(n == 4 && eq_range(p, i64(a), "venv", 0, 3))'),
    ('norm_keep_dot', '} else if e > i && !(e - i == 1 && p[i] == 46) {', '} else if e > i {'),
    ('norm_pop_dotdot', 'if k > 0 && !is_dotdot(p, vec_get::<Span>(spans, k - 1).lo, vec_get::<Span>(spans, k - 1).hi) {', 'if k > 0 {'),
    ('map_root_start', '  if len(a) == 1 {\n    start = 1;', '  if len(a) == 1 {\n    start = 2;'),
    ('map_no_sep_check', ' || b[len(a)] != 47)) {', ')) {'),
    ('map_escape_off', 'b[start + 2] == 92', 'b[start + 2] == 93'),
    ('trim_no_feff', '(c == 239 && d == 187 && e == 191)', '(c == 239 && d == 187 && e == 190)'),
    ('stat_field_18', 'while field < 19', 'while field < 18'),
    ('boot_no_ws_eq', '        j = skip_ws(out, j + 1);', '        j = j + 1;'),
    ('ws_no_3000', '(c == 227 && d == 128 && e == 128)', '(c == 227 && d == 128 && e == 129)'),
    ('trim_keep_one_trailing', '  return Span { lo: lo, hi: hi };',
     '  if hi < len(s) {\n    return Span { lo: lo, hi: hi + 1 };\n  }\n  return Span { lo: lo, hi: hi };'),
    # '..' pops even when the last kept span is '..' and above_root keeps it (the condition norm_pop_dotdot drops, on
    # the other branch).
    ('norm_no_above_root', '} else if above_root {', '} else if false {'),
]


def run_mutants(cases, expect):
    src = (HERE / 'root.pruv').read_text()
    mdir = WORK / 'mutants'
    mdir.mkdir(exist_ok=True)
    (mdir / 'pruv.json').write_text((HERE / 'pruv.json').read_text())
    results = []
    for name, old, new in MUTANTS:
        assert src.count(old) == 1, name
        (mdir / 'root.pruv').write_text(src.replace(old, new))
        global FLAGS
        saved, FLAGS = FLAGS, ['--manifest', str(mdir / 'pruv.json')]
        try:
            exe, err = build('rust', mdir / 'root.pruv', f'mut_{name}')
        finally:
            FLAGS = saved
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


# ---------------------------------------------------------------- structure
def structure():
    """Every fn (pub and private) and type of hand/paths.rs and root.pruv, in order, with parameter and field names."""
    def shapes(file):
        src = re.sub(r'//[^\n]*', '', (HERE / file).read_text())
        found = []
        for m in re.finditer(r'^(?:pub )?(?:fn (\w+)\(([^)]*)\)|(struct|enum) (\w+)\s*\{([^}]*)\})', src, re.M):
            fn, params, kind, name, body = m.groups()
            if fn:
                found.append(('fn', fn, re.findall(r'(?:^|,)\s*(?:(?:mut|take|inout) )?(\w+)\s*:', params)))
            else:
                found.append((kind, name, re.findall(r'(\w+)\s*:', body)))
        return found
    h, p = shapes('hand/paths.rs'), shapes('root.pruv')
    # The hand `push_spans` takes `mut out` and appends to it; Pruv takes `take base` and moves it into a local `out`.
    h = [(k, n, ['base' if n == 'push_spans' and a == 'out' else a for a in ps]) for k, n, ps in h]
    diff = [(a, b) for a, b in zip(h, p) if a != b]
    count = len(diff) + abs(len(h) - len(p))
    print(f'structure: hand {len(h)} / pruv {len(p)} fns and types, differences = {count}')
    for a, b in diff[:5]:
        print('  hand', a, '\n  pruv', b)
    return count != 0


# ---------------------------------------------------------------- perf
def run_perf():
    for _, backend in c.PAIRS:
        exe, err = build(backend, HERE / 'root.pruv', f'rs_{backend}')
        if err:
            print(f'rs/{backend}: compile/verify failed: {err}'); continue
        rows = {}
        for n in args.sizes.split(','):
            p = subprocess.run([str(exe), 'perf', str(args.rounds), n], capture_output=True, text=True, timeout=1800)
            if p.returncode:
                print(f'rs/{backend}: perf failed {p.stderr[-500:]}'); break
            for line in p.stdout.splitlines():
                j = json.loads(line)
                rows[(j['lane'], j['n'])] = j
        print(f'\nrs/{backend} perf (median ns over {args.rounds} rounds; ratio = Pruv / hand; allocs per round and peak heap bytes, Pruv/hand)')
        for (lane, n), j in sorted(rows.items(), key=lambda kv: (kv[0][1], kv[0][0])):
            if lane.endswith('_pruv'):
                h = rows[(lane[:-5] + '_hand', n)]
                print(f"  {lane[:-5]:<10} n={n:<8} pruv {j['median_ns']:>12} hand {h['median_ns']:>12} "
                      f"ratio {j['median_ns'] / max(h['median_ns'], 1):6.3f} allocs {j['allocs_per_round']}/{h['allocs_per_round']}"
                      f" peak {j['peak_bytes']}/{h['peak_bytes']}"
                      f"{'' if j['check'] == h['check'] else '  CHECK MISMATCH'}")


failed = False
if args.only in (None, 'structure'):
    failed |= structure()
if args.only in (None, 'cases', 'mutants'):
    cases, expect = judged_cases()
    if args.only in (None, 'cases'):
        failed |= run_cases(cases, expect)
    if args.only in (None, 'mutants'):
        failed |= run_mutants(cases, expect)
if args.only in (None, 'perf'):
    run_perf()
sys.exit(1 if failed else 0)
