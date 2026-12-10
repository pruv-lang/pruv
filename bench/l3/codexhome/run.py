#!/usr/bin/env python3
"""LMAP-UL runner: generated cases (boundaries + random) judged by Node on the exact Lair lines of
src/backend/codex-home.ts at e462eb0f9 (LMAP-O form), hand Rust and Pruv compared on rs/rust and rs/llvm; mutants of
root.pruv; the fn structure against hand; smoke perf cells (time, allocations, peak heap) against hand.
usage: run.py [--only cases|mutants|structure|perf] [--seed N] [--random N] [--rounds N] [--sizes M,L] [--lair-copy DIR]"""
import argparse, json, os, random, re, shutil, statistics, subprocess, sys
from pathlib import Path

sys.dont_write_bytecode = True
HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
WORK = HERE / 'work'
sys.path.insert(0, str(ROOT / 'tests'))
from llvm_lto import bench_link_args

LAIR = os.environ.get('LAIR_REPO', str(Path.home() / 'Projects/lair'))
COMMIT = 'e462eb0f9'
SRC = 'src/backend/codex-home.ts'

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['cases', 'mutants', 'structure', 'perf'])
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=5000)
ap.add_argument('--rounds', type=int, default=9)
ap.add_argument('--lair-copy', help='a folder holding src/backend/codex-home.ts at the pinned commit (lanes without the Lair repo)')
args = ap.parse_args()
WORK.mkdir(exist_ok=True)


# ---------------------------------------------------------------- the Lair copy and the judge cuts
def lair_copy():
    if args.lair_copy:
        return Path(args.lair_copy).resolve()
    dst = WORK / 'lair'
    p = subprocess.run(['git', '-C', LAIR, 'show', f'{COMMIT}:{SRC}'], capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr)
    (dst / SRC).parent.mkdir(parents=True, exist_ok=True)
    (dst / SRC).write_text(p.stdout)
    return dst


def check_cuts(lair):
    """LMAP-O form: every piece the judge runs is a run of consecutive lines of the Lair file."""
    p = subprocess.run(['node', str(HERE / 'judge.mjs'), str(lair), '-', '--print-cuts'], capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-2000:])
    src = (lair / SRC).read_text().split('\n')
    cuts = json.loads(p.stdout)
    for piece in cuts:
        lines = piece.split('\n')
        assert any(src[i:i + len(lines)] == lines for i in range(len(src))), f'judge piece is not a run of Lair lines: {lines[0]}'
    return len(cuts), sum(len(x.split('\n')) for x in cuts)


# ---------------------------------------------------------------- cases
ACCOUNTS = ['acc_a', 'acc_b', '', 'É', 'acc_a ', 'ACC_A', '가']
KEYS = ['wireEngine.account.foo', 'wireEngine.account.bar', 'k' * 600, '가' * 300, 'x' * 495 + '😀', '']
PIDS = [0, 1, 7, -3, 4242, 999999999999999, -999999999999999]
HUGE = 'x' * 499
TEXTS = ['', ' ', 'a', 'x y', '\n', '\t \n', '\xa0', '\u3000', '\ufeff', '​', '가', '😀', 'x' * 499, 'x' * 500, 'x' * 501, 'x' * 498 + '😀',
         'x' * 499 + '😀', '😀' * 249, '😀' * 250, '😀' * 251, '가' * 500, '가' * 501, 'x😀' * 200, 'é' * 300, 'a' * 1000, '  x  ',
         'ko:wireEngine.account.foo', '\u2028', 'a\u2029b']


def pick_text(r):
    k = r.random()
    if k < 0.5:
        return r.choice(TEXTS)
    n = r.choice([1, 5, 20, 100, 200, 300, 400, 499, 500, 501, 520])
    chars = ['a', 'b', ' ', '가', '😀', 'é', '\n', '.', '/']
    return ''.join(r.choice(chars) for _ in range(n))


def gen_auth(r, out):
    toks = ['a.b.c', 'a..c', '.b.c', 'a.b.', 'a.b', 'a.b.c.d', '', '.', '..', '...', '....', 'aa.b.c', 'a.bb.cc', 'abc', 'a', 'a.b.c\n',
            'ä.가.😀', 'x' * 1200 + '.y.z', 'a.b.' + 'c' * 500, 'a. .c', '.a.', 'a.b.c.', '.a.b.c', 'e30.e30.e30']
    plain = [None, 'null', '1', 'true', '[]', '{}', '"x"', 'x', '', '{', '{"tokens":', '[1,2]', '0']
    for t in toks:
        out.append({'k': 'a', 'raw': json.dumps({'tokens': {'refresh_token': 'r', 'id_token': t}})})
    for p in plain:
        if p is not None:
            out.append({'k': 'a', 'raw': p})
    variants = [
        {'tokens': {'refresh_token': 1, 'id_token': 'a.b.c'}}, {'tokens': {'refresh_token': None, 'id_token': 'a.b.c'}},
        {'tokens': {'id_token': 'a.b.c'}}, {'tokens': {'refresh_token': 'r'}}, {'tokens': {'refresh_token': 'r', 'id_token': 5}},
        {'tokens': {'refresh_token': 'r', 'id_token': None}}, {'tokens': {'refresh_token': 'r', 'id_token': ['a.b.c']}},
        {'tokens': {'refresh_token': '', 'id_token': 'a.b.c'}}, {'tokens': [], 'x': 1}, {'tokens': None}, {'tokens': 'x'}, {'tokens': 1},
        {}, {'refresh_token': 'r', 'id_token': 'a.b.c'}, {'tokens': {'refresh_token': 'r', 'id_token': 'a.b.c'}, 'extra': 1},
        {'tokens': {'refresh_token': 'r', 'id_token': {'a': 1}}},
    ]
    for v in variants:
        out.append({'k': 'a', 'raw': json.dumps(v)})
    for _ in range(300):
        v = {}
        if r.random() < 0.85:
            t = {}
            if r.random() < 0.85:
                t['refresh_token'] = r.choice(['r', '', 1, None, 'x' * 30])
            if r.random() < 0.9:
                t['id_token'] = r.choice(toks + [1, None, True]) if r.random() < 0.7 else ''.join(r.choice('ab. 가') for _ in range(r.randint(0, 12)))
            v['tokens'] = t if r.random() < 0.9 else r.choice([[], None, 'x', 3])
        if r.random() < 0.1:
            v = r.choice([[], None, 'x', 3])
        out.append({'k': 'a', 'raw': json.dumps(v, ensure_ascii=r.random() < 0.5)})


def gen_fresh(r, out):
    sizes = [0, 1, 2, 100, 1048575, 1048576, 1048577, -1, 5000000]
    modes = [0o100600, 0o100644, 0o100400, 0o100666, 0o100700, 0o100601, 0o120777, 0o600, 0o644, 0o40600]
    for sz in sizes:
        out.append({'k': 'f', 'size': sz, 'mtime': 1000, 'started': 2000})
    for m in modes:
        out.append({'k': 'f', 'mode': m, 'mtime': 1000, 'started': 2000})
    out += [{'k': 'f', 'symlink': True, 'mtime': 1000, 'started': 2000}, {'k': 'f', 'notFile': True, 'mtime': 1000, 'started': 2000}]
    for d in range(-3, 4):
        for frac in (0, 0.5, 0.999):
            out.append({'k': 'f', 'mtime': 100000 + frac, 'started': 100000 + 1500 + d})
    for mt in (0, -5, 1.7e12, 1.7e12 + 0.25):
        for d in (-1, 0, 1):
            out.append({'k': 'f', 'mtime': mt, 'started': int(mt) + 1500 + d})
    for _ in range(150):
        mt = r.choice([0, 1000, 1.7e12, r.randint(0, 2 * 10 ** 12) + r.choice([0, 0.5])])
        out.append({'k': 'f', 'mtime': mt, 'started': int(mt) + 1500 + r.randint(-3, 3), 'size': r.choice(sizes + [100] * 6),
                    'mode': r.choice(modes + [0o100600] * 10), 'symlink': r.random() < 0.05, 'notFile': r.random() < 0.05})


def close_case(r, kind, err=None, **kw):
    c = {'k': kind, 'child': r.random() < 0.5, 'tree': r.choice([True, False, 'unknown']), 'notStarted': r.random() < 0.3,
         'err': err, 'i18n': None}
    c.update(kw)
    return c


def gen_close(r, out):
    errs = [None, ''] + TEXTS
    for child in (True, False):
        for tree in (True, False, 'unknown'):
            for ns in (True, False):
                for err in errs[:12]:
                    for i18n in (None, 'wireEngine.account.foo'):
                        for kind in ('cs', 'cw', 'n'):
                            out.append({'k': kind, 'child': child, 'tree': tree, 'notStarted': ns, 'err': err, 'i18n': i18n})
    for _ in range(500):
        err = r.choice([None, None, '']) if r.random() < 0.3 else pick_text(r)
        out.append(close_case(r, r.choice(['cs', 'cw', 'cw', 'n']), err, i18n=None if r.random() < 0.6 else r.choice(KEYS)))


NAMES = ['PATH', 'HOME', 'LANG', 'CODEX_HOME', 'codex_home', 'Codex_Home', 'CODEX_API_KEY', 'codex_api_key', 'CODEX_ACCESS_TOKEN',
         'OPENAI_FEDERATION_RULE_ID', 'OPENAI_IDENTITY_TOKEN_FILE', 'OPENAI_WORKLOAD_IDENTITY_CONTEXT', 'OPENAI_API_KEY',
         'openai_api_key', 'OpenAI_Api_Key', 'LAIR_SESSION_ID', 'LAIR_PARENT_SESSION_ID', 'LAIR_DELEG_', 'LAIR_DELEG_X', 'LAIR_DELEG_a.b',
         'LAIR_DELEG_\n', 'LAIR_DELEG_a\nb', 'LAIR_DELEG_\r', 'LAIR_DELEG_a\u2028b', 'LAIR_DELEG_a\u2029', 'LAIR_DELEG_a\u2027b', 'LAIR_DELEG',
         'lair_deleg_x', 'LAIR_SESSION_ID_', 'LAIR_SESSION_IDX', 'XLAIR_SESSION_ID', 'lair_session_id', 'CODEX_THREAD_ID', 'CODEX_SESSION_ID',
         'CODEX_THREAD_IDX', 'codex_thread_id', 'CODEX_THREAD', 'CODEX_HOME_', 'CODEX_HOMEX', 'ACODEX_HOME', 'CODEX_API_KEY2', 'CODEX_API_KE',
         'CODEX_API_\u212aEY', 'codex_home\u212a', 'OPENAI_API_\u212aEY', '\u0130', 'CODEX_HOME ', ' CODEX_HOME', 'codex-home', 'ÇODEX_HOME',
         '가', 'a b', '', 'X', 'x'.upper() * 40]
NAMES = [n for n in dict.fromkeys(NAMES)]
HOMES = ['/h/engine-homes/codex/acc_0123456789abcdef', '', '/', '가', 'a b', '/h/\n']
VALUES = ['', 'v', ' ', '가😀', 'a\nb', 'x' * 100, '/p:/q']


def int_like(n):
    return re.fullmatch(r'0|[1-9][0-9]*', n) is not None and int(n) < 4294967295


def gen_env(r, out):
    for n in NAMES:
        out.append({'k': 'e', 'home': HOMES[0], 'env': [['A', '1'], [n, 'v'], ['B', '2']]})
        out.append({'k': 'e', 'home': HOMES[0], 'env': [[n, 'v']]})
    out.append({'k': 'e', 'home': HOMES[0], 'env': []})
    out.append({'k': 'e', 'home': '', 'env': [['A', '']]})
    for _ in range(500):
        names = r.sample(NAMES, r.randint(0, 8)) + ['V' + str(i) + r.choice(['', 'x', '가']) for i in range(r.randint(0, 5))]
        r.shuffle(names)
        out.append({'k': 'e', 'home': r.choice(HOMES), 'env': [[n, r.choice(VALUES)] for n in names if not int_like(n) and n != '__proto__']})


DATA_DIRS = ['/Users/x/.lair', '/Users/x/.lair/', '', '/', 'a', 'a/', '/a//', '/a//b', '/a/./b', '/a/../b', '//a', '.', './', '..', '/a/b/',
             '/데이터/폴더', '/a b/c', '/a/b//', 'C:\\x', '가', '/😀/x', '/a/.', '/a/..']
IDS = ['acc_0123456789abcdef', 'acc_ffffffffffffffff', 'acc_0123456789abcde', 'acc_0123456789ABCDEF', 'acc_0123456789abcdeg', '', 'acc_',
       'acc_0123456789abcdef0', ' acc_0123456789abcdef', 'acc_0123456789abcdef\n', 'acc_0123456789abcd가', 'ACC_0123456789abcdef',
       'acc-0123456789abcdef']


def spec_home(d, i):
    return (d if d == '' or d.endswith('/') else d + '/') + 'engine-homes/codex/' + i


def gen_paths(r, out):
    for h in HOMES + DATA_DIRS:
        out.append({'k': 'p', 'home': h})
    import posixpath
    for d in DATA_DIRS:
        for i in IDS:
            base = spec_home(d, i)
            norm = posixpath.normpath(base) if base else '.'
            for home in {base, base + '/', base[:-1], norm, '/' + base, base.replace('engine-homes', 'engine_homes'), '', d, base + 'x', 'x' + base}:
                out.append({'k': 'd', 'dataDir': d, 'id': i, 'home': home})
    for _ in range(600):
        d = r.choice(DATA_DIRS) if r.random() < 0.6 else '/' + '/'.join(r.choice(['a', 'b', '가', '.', '..', '', 'x y', '😀']) for _ in range(r.randint(0, 4)))
        i = r.choice(IDS)
        base = spec_home(d, i)
        home = base if r.random() < 0.5 else (posixpath.normpath(base) if base else base) if r.random() < 0.5 else ''.join(
            r.choice([ch, ch, ch, r.choice('/a가')]) for ch in base)
        out.append({'k': 'd', 'dataDir': d, 'id': i, 'home': home})
    out.append({'k': 'p', 'home': 'x' * 500})


def gen_blocked(r, out):
    def row(acc=None):
        reason = None if r.random() < 0.45 else pick_text(r)
        return {'account': acc if acc is not None else r.choice(ACCOUNTS[:3]), 'message': pick_text(r), 'reason': reason,
                'i18n': r.choice(KEYS) if reason is not None and r.random() < 0.35 else None,
                'hint': r.choice([0, 0, 1, 2, 2]), 'pid': r.choice(PIDS)}

    def case(rows, account, name):
        return {'k': 'b', 'account': account, 'name': name, 'rows': rows}
    out.append(case([], 'acc_a', None))
    out.append(case([row('acc_b')], 'acc_a', None))
    out.append(case([dict(row('acc_a'), reason=None, i18n=None, hint=0)], 'acc_a', None))
    out.append(case([dict(row('acc_a'), reason=None, i18n=None, hint=0)], 'acc_a', '이름'))
    out.append(case([dict(row('acc_a'), reason='r', i18n=None, hint=0)], 'acc_a', '이름'))
    out.append(case([dict(row('acc_a'), reason=None, i18n=None, hint=1)], 'acc_a', None))
    out.append(case([dict(row('acc_a'), reason=None, i18n=None, hint=2, pid=5), dict(row('acc_a'), reason=None, i18n=None, hint=2, pid=5)], 'acc_a', 'n'))
    out.append(case([dict(row('acc_a'), reason=None, i18n=None, hint=2, pid=5), dict(row('acc_a'), reason=None, i18n=None, hint=2, pid=6),
                     dict(row('acc_a'), reason=None, i18n=None, hint=1, pid=5), dict(row('acc_a'), reason=None, i18n=None, hint=1, pid=9)], 'acc_a', None))
    for _ in range(args.random // 2):
        n = r.choice([0, 1, 1, 2, 3, 4, 6, 9])
        acc = r.choice(ACCOUNTS)
        rows = [row(acc if r.random() < 0.6 else None) for _ in range(n)]
        if r.random() < 0.15:
            rows = [dict(x, reason=None, i18n=None) for x in rows]
        if r.random() < 0.2:
            rows = [dict(x, hint=0) for x in rows]
        out.append(case(rows, acc, None if r.random() < 0.5 else pick_text(r)))
    # long reasons: the 500-unit cap over the joined parts, in both languages
    for _ in range(100):
        acc = 'acc_a'
        rows = [dict(row(acc), reason=r.choice(['x' * r.randint(100, 300), '가' * r.randint(100, 300), '😀' * r.randint(50, 150), 'é' * 200, '']),
                     i18n=None, hint=0) for _ in range(r.randint(1, 5))]
        out.append(case(rows, acc, None))


def gen_cases():
    r = random.Random(args.seed)
    out = []
    gen_auth(r, out)
    gen_fresh(r, out)
    gen_close(r, out)
    gen_env(r, out)
    gen_paths(r, out)
    gen_blocked(r, out)
    return out


# ---------------------------------------------------------------- judging
def run_node(lair, cases):
    (WORK / 'cases.json').write_text(json.dumps(cases))
    p = subprocess.run(['node', str(HERE / 'judge.mjs'), str(lair), str(WORK / 'cases.json')], capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-2000:])
    return [x.split('\t') for x in p.stdout.splitlines()]


def kd_tag(case, spec, lair):
    """Known differences: KD-1 Unicode toLowerCase of env keys, KD-2 slice(0, 500) keeping a lone surrogate, KD-3 node:path join."""
    if spec == lair:
        return None
    txt = json.dumps(case, ensure_ascii=False)
    k = case['k']
    if k == 'e' and any(ord(ch) > 127 for n, _ in case['env'] for ch in n):
        return 'KD-1'
    if k in ('cw', 'b') and any(ord(ch) > 0xFFFF for ch in txt):
        return 'KD-2'
    if k in ('p', 'd'):
        return 'KD-3'
    return 'UNKNOWN'


def judged_cases():
    cases = gen_cases()
    lair = lair_copy()
    pieces, lines = check_cuts(lair)
    print(f'judge: {pieces} pieces, {lines} lines, each a run of lines of the Lair copy at {COMMIT}')
    rows = run_node(lair, cases)
    assert len(rows) == len(cases), (len(rows), len(cases))
    (WORK / 'cases.txt').write_text('\n'.join(x[2] for x in rows) + '\n')
    expect = [x[0] for x in rows]
    kds = {}
    for case, (s, l, _) in zip(cases, rows):
        t = kd_tag(case, s, l)
        if t:
            kds[t] = kds.get(t, 0) + 1
            if t == 'UNKNOWN':
                print('  UNKNOWN spec/lair difference', json.dumps(case, ensure_ascii=False)[:300], s[:80], l[:80])
    assert 'UNKNOWN' not in kds, 'spec and Lair differ outside KD-1 / KD-2 / KD-3'
    kinds = {}
    for case in cases:
        kinds[case['k']] = kinds.get(case['k'], 0) + 1
    print(f'judge: {len(cases)} cases by kind {dict(sorted(kinds.items()))}; spec vs Lair (known differences) {kds}')
    (WORK / 'kd.json').write_text(json.dumps(kds))
    return cases, expect


# ---------------------------------------------------------------- build / run
def command(a, **kw):
    return subprocess.run(a, text=True, capture_output=True, timeout=900, **kw)


def checked(a, **kw):
    p = command(a, **kw)
    if p.returncode:
        raise RuntimeError(f'{a[0]} failed ({p.returncode})\n{p.stdout[-3000:]}\n{p.stderr[-3000:]}')
    return p.stdout


def build(backend, tag, source=None):
    """-> (exe, None) or (None, compile error json)"""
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
        p = command(a + ['--emit', 'll', '-o', str(ll), '--rust-bindings', str(generated)])
        if p.returncode:
            return None, (p.stdout or p.stderr)[-1500:]
        clang = os.environ.get('CLANG', shutil.which('clang') or 'clang')
        extra = ['--cfg', 'llvm', *bench_link_args(clang, ll, ROOT / 'pruvc/runtime.c', rustc=rustc)]
    else:
        p = command(a + ['--emit', 'rs', '-o', str(generated)])
        if p.returncode:
            return None, (p.stdout or p.stderr)[-1500:]
    main = out / 'main.rs'
    main.write_text((HERE / 'harness.rs').read_text().replace('@SOL@', str(generated)).replace('@HAND@', str(HERE / 'hand/codexhome.rs')))
    exe = out / 'runner'
    checked([rustc, '-O', '--edition', '2021', str(main), '-o', str(exe), *extra])
    return exe, None


def build_backend(backend):
    return build(backend, f'rs_{backend}')


def compare(exe, expect, lanes=('hand', 'pruv')):
    p = subprocess.run([str(exe), 'cases', str(WORK / 'cases.txt')], capture_output=True, text=True, timeout=900)
    if p.returncode:
        return None, p.stderr[-500:]
    got = p.stdout.splitlines()
    if len(got) != len(expect):
        return None, f'{len(got)} answers for {len(expect)} cases'
    diffs = []
    for i, (e, line) in enumerate(zip(expect, got)):
        h, s = line.split('|')
        for lane, ans in (('hand', h), ('pruv', s)):
            if lane in lanes and ans != e:
                diffs.append((lane, i, e, ans))
    return diffs, None


def run_cases(cases, expect):
    failed = False
    for backend in ('rust', 'llvm'):
        exe, err = build_backend(backend)
        if err:
            print(f'rs/{backend}: compile/verify failed: {err}'); failed = True; continue
        diffs, err = compare(exe, expect)
        if err:
            print(f'rs/{backend}: runner failed: {err}'); failed = True; continue
        by = {}
        for d in diffs:
            by[d[0]] = by.get(d[0], 0) + 1
        print(f'rs/{backend}: {len(cases)} cases, {len(diffs)} unexplained differences {by} (hand and Pruv judged against spec)')
        for d in diffs[:12]:
            print('  DIFF', d[0], d[1], 'want', d[2][:100], 'got', d[3][:100], json.dumps(cases[d[1]], ensure_ascii=False)[:260])
        failed |= bool(diffs)
    return failed


# ---------------------------------------------------------------- mutants (string edits of root.pruv)
MUTANTS = [
    ('id_len_21', [('if len(value) != 20 {', 'if len(value) != 21 {', 1)]),
    ('strip_home_name', [('eq_ci(name, 0, "codex_home")', 'eq_ci(name, 0, "codex_hom3")', 1)]),
    ('strip_no_ci', [('(n == 14 && eq_ci(name, 0, "openai_api_key"))', '(n == 14 && eq_at(name, 0, "openai_api_key"))', 1)]),
    ('marker_no_parent', [('string_eq(name, "LAIR_PARENT_SESSION_ID") || ', '', 1)]),
    ('deleg_newline', [(' && !line_end_in(name, 11))', ')', 1)]),
    ('line_end_2029', [('(t[k + 2] == 168 || t[k + 2] == 169) {\n      return true;', '(t[k + 2] == 168) {\n      return true;', 1)]),
    ('kept_all', [('return !session_marker(e.name) && !stripped(e.name);', 'return !session_marker(e.name);', 1)]),
    ('home_blank', [('EnvVar { name: own("CODEX_HOME"), value: own(home) }', 'EnvVar { name: own("CODEX_HOME"), value: own("") }', 1)]),
    ('join_no_slash', [('a[len(a) - 1] != 47', 'a[len(a) - 1] != 46', 1)]),
    ('folder_codex', [('"engine-homes/codex/"', '"engine-homes/codey/"', 1)]),
    ('folder_sep', [('if p > d && home[d] != 47 {', 'if p > d && home[d] != 46 {', 1)]),
    ('jwt_empty_first', [('if first == 0 || first == n {', 'if first == n {', 1)]),
    ('jwt_empty_third', [('if second == first + 1 || second + 1 >= n {', 'if second == first + 1 {', 1)]),
    ('jwt_fourth', [('    if v[k] == 46 {\n      return false;', '    if v[k] == 47 {\n      return false;', 1)]),
    ('damaged_refresh', [(' || !a.refresh_is_string', '', 1)]),
    ('damaged_no_id', [('    None => { return true; },\n  }\n}', '    None => { return false; },\n  }\n}', 1)]),
    ('fresh_window', [('return ready && mtime_ms + 1500 >= started_ms;', 'return ready && mtime_ms + 1499 >= started_ms;', 1),
                      ('ensures result == (ready && mtime_ms + 1500 >= started_ms)', 'ensures result == (ready && mtime_ms + 1499 >= started_ms)', 1)]),
    ('close_tree', [('r.child_done && r.tree_gone && !truthy', 'r.child_done && !truthy', 1)]),
    ('cap_501', [('head_end(t, len(t), 500)', 'head_end(t, len(t), 501)', 1)]),
    ('wire_en_ko', [('reason_en: cap_reason(i18n_en)', 'reason_en: cap_reason(i18n_ko)', 1)]),
    ('given_swapped', [('    if r.has_i18n {\n      return WireOut { kind: WireKind::Given', '    if !r.has_i18n {\n      return WireOut { kind: WireKind::Given', 1)]),
    ('failed_sep', [('string_push_char(move out, 32)', 'string_push_char(move out, 44)', 1)]),
    ('failed_cap', [('if u + 1 > 500 ||', 'if u + 1 > 501 ||', 1)]),
    ('units_pair', [('  if b >= 240 {\n    return 2;', '  if b >= 241 {\n    return 2;', 1)]),
    ('hint_pid_ignored', [(' && vec_get::<HintOut>(out, j).pid == h.pid', '', 1)]),
    ('hint_unver_pid', [('return Some(HintOut { kind: HintKind::Unverifiable, pid: 0 });', 'return Some(HintOut { kind: HintKind::Unverifiable, pid: f.pid });', 1)]),
    ('plain_hint', [('    Some(k) => { return false; },\n    None => {},\n  }\n  return true;', '    Some(k) => { return true; },\n    None => {},\n  }\n  return true;', 1)]),
    ('kind_swap', [('if all_plain {', 'if !all_plain {', 1)]),
    ('parts_reason', [('      if vec_get::<Failure>(fails, i).has_reason {\n        kind = PartKind::Reason;', '      if !vec_get::<Failure>(fails, i).has_reason {\n        kind = PartKind::Reason;', 1)]),
    ('note_blank', [('if !is_blank(e) {', 'if len(e) > 0 {', 1)]),
    ('note_truthy', [('if child_done && tree_gone && !truthy(cleanup_error) {', 'if child_done && tree_gone {', 1)]),
]


def run_mutants(cases, expect):
    src = (HERE / 'root.pruv').read_text()
    results = []
    for name, edits in MUTANTS:
        m = src
        for old, new, count in edits:
            assert m.count(old) == count, (name, old, m.count(old))
            m = m.replace(old, new)
        exe, err = build('rust', f'mut_{name}', m)
        if err:
            m = re.search(r'"code": ?"(\w+)"', err)
            code = m.group(1) if m else err.strip()[:60]
            status = f'rejected ({code})'
        else:
            res, rerr = compare(exe, expect, lanes=('pruv',))
            status = 'detected (runner failed)' if rerr else f'detected ({len(res)} cases)' if res else 'SURVIVED'
        results.append({'mutant': name, 'status': status})
        print(f'mutant {name}: {status}', flush=True)
        shutil.rmtree(WORK / f'mut_{name}', ignore_errors=True)
    (WORK / 'mutants.json').write_text(json.dumps(results, indent=1))
    killed = sum(1 for r in results if r['status'] != 'SURVIVED')
    print(f'mutants: {killed}/{len(results)} killed')
    return any(r['status'] == 'SURVIVED' for r in results)


# ---------------------------------------------------------------- structure (fn names and order against hand)
def run_structure():
    pruv_t = (HERE / 'root.pruv').read_text()
    hand_t = (HERE / 'hand' / 'codexhome.rs').read_text()
    pruv = re.findall(r'^(?:pub )?fn (\w+)', pruv_t, re.M)
    hand = re.findall(r'^(?:pub )?fn (\w+)', hand_t, re.M)
    pub_p = re.findall(r'^pub fn (\w+)', pruv_t, re.M)
    pub_h = re.findall(r'^pub fn (\w+)', hand_t, re.M)
    same = pruv == hand and pub_p == pub_h
    print(f'structure: {len(pruv)} fns, {len(pub_p)} pub; diff vs hand = {0 if same else 1}'
          + ('' if same else f'\n  pruv {pruv} {pub_p}\n  hand {hand} {pub_h}'))
    return not same


# ---------------------------------------------------------------- perf (smoke)
def run_perf():
    allrows = []
    for backend in ('rust', 'llvm'):
        exe, err = build_backend(backend)
        if err:
            print(f'rs/{backend}: off ({err[:160]})'); continue
        print(f'\nrs/{backend} perf, smoke (median ns over {args.rounds} alternating rounds; ratio = Pruv / hand)')
        p = subprocess.run([str(exe), 'perf', str(args.rounds)], capture_output=True, text=True, timeout=3600)
        if p.returncode:
            print(f'rs/{backend}: perf failed {p.stderr[-500:]}'); continue
        for line in p.stdout.splitlines():
            j = json.loads(line)
            ratio = j['pruv_ns'] / max(j['hand_ns'], 1)
            allrows.append({'backend': backend, **j, 'ratio': round(ratio, 3)})
            print(f"  {j['cell']:<12} calls={j['n']:<7} pruv {j['pruv_ns']:>12} hand {j['hand_ns']:>12} ratio {ratio:6.3f}"
                  f" allocs {j['pruv_allocs']}/{j['hand_allocs']} peak {j['pruv_peak']}/{j['hand_peak']} {j['check']}")
    (WORK / 'perf.json').write_text(json.dumps(allrows, indent=1))


failed = False
if args.only in (None, 'structure'):
    failed |= run_structure()
if args.only in (None, 'cases', 'mutants'):
    cases, expect = judged_cases()
    if args.only in (None, 'cases'):
        failed |= run_cases(cases, expect)
    if args.only in (None, 'mutants'):
        failed |= run_mutants(cases, expect)
if args.only in (None, 'perf'):
    run_perf()
sys.exit(1 if failed else 0)
