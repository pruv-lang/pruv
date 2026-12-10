"""LMAP-B runner: generated cases (boundaries + random) judged by Node on the Lair sources at 657ef63e, hand Rust and
Pruv compared on rs/rust and rs/llvm; mutants of root.pruv; a small perf cell (M/L) against hand.
usage: run.py [--only cases|mutants|perf] [--seed N] [--random N] [--rounds N]"""
import os
import sys
sys.dont_write_bytecode = True
import argparse, importlib.util, json, random, subprocess
from pathlib import Path
HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
LAIR = Path(os.environ.get('LAIR_REPO', str(Path.home() / 'Projects/lair')))
LAIR_COMMIT = '657ef63e'
LAIR_FILES = ['src/backend/inputs/common.ts', 'src/backend/migrate/memory-split.ts', 'src/backend/transfer/schema.ts']
spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
c = importlib.util.module_from_spec(spec); spec.loader.exec_module(c)

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['cases', 'mutants', 'perf'])
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=3000)
ap.add_argument('--rounds', type=int, default=9)
ap.add_argument('--sizes', default='10000,1000000', help='perf n for the M and L cells')
ap.add_argument('--lair-copy', help='a dir that already holds LAIR_FILES at LAIR_COMMIT (lanes without the Lair repo)')
args = ap.parse_args()

WORK.mkdir(exist_ok=True)
g, run = c.configure(WORK)
FLAGS = ['--manifest', str(HERE / 'pruv.json')]

# Known differences (README.md): none. A case listed here would be judged by a spec judge instead of the TS output.
KNOWN = {}


# ---------------------------------------------------------------- cases
def lair_copy():
    """The three source files as of LAIR_COMMIT, read with git show (the judge cuts the checks out of them)."""
    if args.lair_copy:
        return Path(args.lair_copy).resolve()
    dst = WORK / 'lair'
    for f in LAIR_FILES:
        p = subprocess.run(['git', '-C', str(LAIR), 'show', f'{LAIR_COMMIT}:{f}'], capture_output=True, text=True)
        if p.returncode:
            raise RuntimeError(p.stderr)
        (dst / f).parent.mkdir(parents=True, exist_ok=True)
        (dst / f).write_text(p.stdout)
    return dst


def u(s):
    """UTF-16 code units of a Python string; ints pass through (lone surrogates)."""
    out = []
    for part in (s if isinstance(s, list) else [s]):
        if isinstance(part, int):
            out.append(part)
        else:
            b = part.encode('utf-16-le', 'surrogatepass')
            out += [b[i] | b[i + 1] << 8 for i in range(0, len(b), 2)]
    return out


HI, LO = 0xD83D, 0xDE00          # one emoji pair
SURR = [0xD800, 0xDBFF, 0xDC00, 0xDFFF, 0xD7FF, 0xE000, HI, LO]
UNSAFE = list('<>:"|?*\\/') + [chr(x) for x in range(32)]
NEAR = [' ', '!', '#', '%', '&', "'", '(', '+', ',', '-', ';', '=', '@', '[', ']', '^', '_', '`', '{', '}', '~', '\x7f',
        ' ', '：', '∕', '＼', '　']
RESERVED = ['con', 'prn', 'aux', 'nul'] + [f'{w}{d}' for w in ('com', 'lpt') for d in range(1, 10)]
RES_NEAR = ['com0', 'lpt0', 'com10', 'lpt10', 'co', 'cons', 'conx', 'xcon', 'auxx', 'nulll', 'com', 'lpt', 'com¹', 'com١',
            'lp t1', 'c0n', 'con ', ' con', 'ſon', 'cKon', 'nİl', 'COɴ', 'ｃon', 'con\u0000']


def mixcase(r, s):
    return ''.join(ch.upper() if r.random() < 0.5 else ch for ch in s)


def gen_cases():
    r = random.Random(args.seed)
    cases = []
    # validEffort: lengths around 1 and 40 in UTF-16 units (emoji = 2 units), and every non-string kind
    for n in [0, 1, 2, 39, 40, 41, 80, 1000]:
        cases.append({'p': 'E', 'v': {'t': 'str', 'u': u('a' * n)}})
    for s in [[HI, LO] * 20, [HI, LO] * 20 + [97], [HI, LO] * 19 + [97, HI], [HI], [LO], [0], ['high'], ['é' * 40]]:
        cases.append({'p': 'E', 'v': {'t': 'str', 'u': u(s)}})
    for v in [{'t': 'num', 'v': 5}, {'t': 'num', 'v': 0}, {'t': 'null'}, {'t': 'undef'}, {'t': 'bool', 'v': True},
              {'t': 'arr', 'u': u('high')}, {'t': 'obj', 'v': 5}]:
        cases.append({'p': 'E', 'v': v})
    for _ in range(args.random // 4):
        n = r.choice([r.randint(0, 3), r.randint(37, 43), r.randint(0, 100)])
        cases.append({'p': 'E', 'v': {'t': 'str', 'u': [r.choice([97, 0x4E00, HI, LO, 0]) for _ in range(n)]}})
    # clip: max 0, 1, around len, a high/low surrogate at max-1 and at max
    for text in [[], u('a'), u('ab'), [HI, LO], u(['a', HI, LO, 'b']), [HI], [LO], [HI, HI], [LO, HI, LO], [0xDBFF, 0xE000],
                 [0xD800, 0xDC00, 0xD800], [0xD7FF, 0xDC00], u('한글😀x')]:
        for mx in range(0, len(text) + 3):
            cases.append({'p': 'C', 'u': text, 'max': mx})
    for mx in [10000, 2 ** 40, 2 ** 63 - 1]:
        cases.append({'p': 'C', 'u': u('abc'), 'max': mx})
    for _ in range(args.random):
        n = r.randint(0, 24)
        text = [r.choice([97, 0x4E00, 0] + SURR) for _ in range(n)]
        cases.append({'p': 'C', 'u': text, 'max': r.randint(0, n + 2)})
    # plainFileName: length 254-256, every unsafe unit, its neighbours, trailing dot/space, '.', '..', device names
    names = ['', '.', '..', '...', 'a', 'a.', 'a ', 'a. ', 'a .', '.a', ' a', 'a.b', 'a..b', '. ', ' ', '.git', 'a' * 254,
             'a' * 255, 'a' * 256, 'a' * 254 + '.', 'a' * 254 + ' ', '😀' * 127 + 'a', '😀' * 128, 'x' * 255 + 'y']
    for ch in UNSAFE + NEAR:
        names += [ch, f'a{ch}b', f'ab{ch}', f'{ch}ab']
    for w in RESERVED + RES_NEAR:
        for form in ['{}', '{}.txt', '{}.', '{}..', '{}.a.b', '{}x', '{} ', '{}x.txt', 'a{}', '{}/', '{}\\x']:
            names.append(form.format(w))
            names.append(form.format(w.upper()))
            names.append(form.format(mixcase(r, w)))
    cases += [{'p': 'F', 'u': u(n)} for n in names]
    for s in [[HI], [LO], [HI, 97], [97, LO], [0xDBFF], [LO, HI], [99, 111, 110, 0xDC00], [99, 111, 110, 46, HI]]:
        cases.append({'p': 'F', 'u': s})
    pieces = ['a', 'file', 'CON', 'lpt3', 'Com7', '.', '..', ' ', 'x.y', '사진', '😀', 'nul', 'aux', '-', '_', '.txt', 'é']
    for _ in range(args.random):
        k = r.random()
        if k < 0.6:
            s = u(''.join(r.choice(pieces) for _ in range(r.randint(1, 4))))
        elif k < 0.8:
            s = u(r.choice(pieces)) + [r.choice(SURR + [ord(x) for x in UNSAFE[:12]] + [46, 32, 0x7F])] + u(r.choice(pieces))
        else:
            n = r.choice([r.randint(250, 260), r.randint(0, 8)])
            s = [r.choice([97, 46, 32, 0x4E00, HI, LO, 31, 47]) for _ in range(n)]
        cases.append({'p': 'F', 'u': s})
    return cases


def hexu(units):
    return ''.join(f'{x:04x}' for x in units)


def harness_line(cs):
    if cs['p'] == 'E':
        v = cs['v']
        return f"E 1 {hexu(v['u'])}" if v['t'] == 'str' else 'E 0'
    if cs['p'] == 'C':
        return f"C {cs['max']} {hexu(cs['u'])}"
    return 'F ' + hexu(cs['u'])


def known(cs):
    return None


def build(backend, src, tag):
    out = WORK / tag
    out.mkdir(exist_ok=True)
    built = g.compile_pruv('rs', str(src), str(out), backend, FLAGS)
    if built['rc']:
        return None, built['errors'] or built['stderr']
    extra = []
    if built['ll']:
        extra, err = g.build_llvm_objects(built['ll'], 'inputs', str(out))
        if err:
            raise RuntimeError(err)
    harness = out / 'main.rs'
    harness.write_text((HERE / 'harness.rs').read_text().replace('@SOL@', built['rs'])
                       .replace('@HAND@', str(HERE / 'hand' / 'inputs.rs')))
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
    assert len(expect) == len(cases), (len(expect), len(cases))
    (WORK / 'cases.txt').write_text('\n'.join(harness_line(cs) for cs in cases) + '\n')
    return cases, expect


def compare(exe, cases, expect, lanes=('hand', 'pruv')):
    p = subprocess.run([str(exe), 'cases', str(WORK / 'cases.txt')], capture_output=True, text=True, timeout=600)
    if p.returncode:
        return None, p.stderr[-500:]
    got = p.stdout.splitlines()
    diffs, kd, blocked = [], {}, 0
    for cs, e, line in zip(cases, expect, got):
        h, s = line.split('|')
        want = e
        res = {'hand': h, 'pruv': s}
        for lane in lanes:
            if res[lane] == 'blocked':
                blocked += 1
            elif res[lane] != want:
                diffs.append((lane, cs['p'], json.dumps(cs)[:160], want, res[lane]))
    return (diffs, kd, blocked), None


def run_cases(cases, expect):
    failed = False
    by_piece = {}
    for cs in cases:
        by_piece[cs['p']] = by_piece.get(cs['p'], 0) + 1
    for _, backend in c.PAIRS:
        exe, err = build(backend, HERE / 'root.pruv', f'rs_{backend}')
        if err:
            print(f'rs/{backend}: compile/verify failed: {err}'); failed = True; continue
        res, err = compare(exe, cases, expect)
        if err:
            print(f'rs/{backend}: runner failed: {err}'); failed = True; continue
        diffs, kd, blocked = res
        by = {}
        for d in diffs:
            by[f'{d[0]}:{d[1]}'] = by.get(f'{d[0]}:{d[1]}', 0) + 1
        print(f'rs/{backend}: {len(cases)} cases {by_piece}, {len(diffs)} unexplained differences {by}; known differences '
              f'judged by spec: {kd}; pruv lane blocked (LMAPB-G1 validEffort): {blocked}')
        for d in diffs[:10]:
            print('  DIFF', d)
        failed |= bool(diffs)
    return failed


# ---------------------------------------------------------------- mutants (q_mutants style: string edits of root.pruv)
# (name, [(old, new, count)]): every occurrence of `old` is replaced; `count` pins how many there are.
MUTANTS = [
    ('clip_le_lt', [('if len(text) <= max {', 'if len(text) < max {', 1)]),
    ('clip_hi_bound', [('last <= 56319', 'last <= 56320', 1)]),
    ('clip_hi_bound_spec_too', [('56319', '56320', 3)]),
    ('clip_lo_bound_spec_too', [('55296', '55295', 3)]),
    ('clip_no_max_guard', [('  if max > 0 {\n    let last', '  if max >= 0 {\n    let last', 1)]),
    ('name_max_256', [('FILE_NAME_MAX: i64 = 255;', 'FILE_NAME_MAX: i64 = 256;', 1)]),
    ('unsafe_drop_slash', [('c == 92 || c == 47;', 'c == 92;', 2)]),
    ('unsafe_lt_31', [('return c < 32 ||', 'return c < 31 ||', 2)]),
    ('trail_no_space', [('if name[n - 1] == 46 || name[n - 1] == 32 {', 'if name[n - 1] == 46 {', 1)]),
    ('trail_no_space_spec_too', [('if name[n - 1] == 46 || name[n - 1] == 32 {', 'if name[n - 1] == 46 {', 1),
                                 (' && name[len(name) - 1] != 32', '', 1)]),
    ('digit_from_0_spec_too', [('name[3] >= 49', 'name[3] >= 48', 1), ('49 <= name[3]', '48 <= name[3]', 1)]),
    ('lpt_typo', [('starts_folded(name, "lpt")', 'starts_folded(name, "lpx")', 1)]),
    ('reserved_any_tail', [('return end == len(name) || name[end] == 46;', 'return true;', 1)]),
    ('fold_upper_z', [('if c >= 65 && c <= 90 { c = c + 32; }', 'if c >= 65 && c <= 89 { c = c + 32; }', 1)]),
]


def run_mutants(cases, expect):
    global FLAGS
    src = (HERE / 'root.pruv').read_text()
    mdir = WORK / 'mutants'
    mdir.mkdir(exist_ok=True)
    (mdir / 'pruv.json').write_text((HERE / 'pruv.json').read_text())
    results = []
    for name, edits in MUTANTS:
        m = src
        for old, new, count in edits:
            assert m.count(old) == count, (name, old, m.count(old))
            m = m.replace(old, new)
        (mdir / 'root.pruv').write_text(m)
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
        print(f'\nrs/{backend} perf (median ns over {args.rounds} rounds; ratio = Pruv / hand; allocs per round)')
        for (lane, n), j in sorted(rows.items(), key=lambda kv: (kv[0][1], kv[0][0])):
            if lane.endswith('_pruv'):
                h = rows[(lane[:-5] + '_hand', n)]
                ok = 'same' if j['check'] == h['check'] else 'CHECK DIFFERS'
                print(f"  {lane[:-5]:<8} n={n:<8} pruv {j['median_ns']:>12} hand {h['median_ns']:>12} "
                      f"ratio {j['median_ns'] / max(h['median_ns'], 1):6.3f} allocs {j['allocs_per_round']}/{h['allocs_per_round']} {ok}")


failed = False
if args.only in (None, 'cases', 'mutants'):
    cases, expect = judged_cases()
    if args.only in (None, 'cases'):
        failed |= run_cases(cases, expect)
    if args.only in (None, 'mutants'):
        failed |= run_mutants(cases, expect)
if args.only in (None, 'perf'):
    run_perf()
sys.exit(1 if failed else 0)
