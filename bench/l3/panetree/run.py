"""LMAP-UJ runner: generated cases (boundaries + random) judged by Node on Lair src/logic/pane-layout-tree.ts at e462eb0f9,
hand Rust and Pruv compared on rs/rust (rs/llvm is off: see README); mutants of root.pruv; the fn structure against hand;
a smoke perf cell (M/L trees) against hand.
usage: run.py [--only cases|mutants|structure|perf] [--seed N] [--random N] [--rounds N] [--lair-copy DIR]"""
import os
import sys
sys.dont_write_bytecode = True
import argparse, importlib.util, json, random, re, subprocess
from pathlib import Path
HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
LAIR = Path(os.environ.get('LAIR_REPO', str(Path.home() / 'Projects/lair')))
LAIR_COMMIT = 'e462eb0f9'
LAIR_FILES = ['src/logic/pane-layout-tree.ts']
spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
c = importlib.util.module_from_spec(spec); spec.loader.exec_module(c)

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['cases', 'mutants', 'structure', 'perf'])
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=6000)
ap.add_argument('--rounds', type=int, default=9)
ap.add_argument('--sizes', default='300,5000', help='leaves of the M and L perf trees')
ap.add_argument('--backends', default='rust,llvm')
ap.add_argument('--only-mutants', help='comma list of mutant names')
ap.add_argument('--lair-copy', help='a dir that already holds LAIR_FILES at LAIR_COMMIT (lanes without the Lair repo)')
args = ap.parse_args()

WORK.mkdir(exist_ok=True)
g, run = c.configure(WORK)


# ---------------------------------------------------------------- cases
def lair_copy():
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


def check_cuts(lair):
    """LMAP-O form: every piece the judge runs is a run of consecutive lines of one Lair file."""
    p = subprocess.run(['node', str(HERE / 'judge.mjs'), str(lair), '-', '--print-cuts'], capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-2000:])
    files = [(lair / f).read_text().split('\n') for f in LAIR_FILES]
    cuts = json.loads(p.stdout)
    for piece in cuts:
        lines = piece.split('\n')
        hit = any(src[i:i + len(lines)] == lines for src in files for i in range(len(src)))
        assert hit, f'judge piece is not a run of Lair lines: {lines[0]}'
    return len(cuts), sum(len(x.split('\n')) for x in cuts)


IDS = ['p1', 'p2', 'p3', 'p4', 'p5', 'p6', 'a', 'b', 'ab', '', ' ', '가', '😀', 'é', 'x"y', 'a\\b', 'a\nb', 'a\tb', 'a\rb',
       '\x01', '\x1f', '\x7f', '\x08', '\x0c', ' ', ' ', '￿', 'a/b', '"', '\\', '[', ',', '"h"', 'p1,p2']
SIZES = [0.5, 0.5, 0.5, 0.3, 0.7, 0.05, 0.95, 0.049999, 0.950001, 0.0, 1.0, -0.5, 1.5, 0.25, 0.75, 1e-9, 0.123456789,
         1 / 3, 2 / 3, 0.1, 0.9, 5e-324]
BIG = [1.7976931348623157e308, 1e300]  # clampSizeA only: tree arithmetic on them gives NaN, where Math.min/max and f64_min differ (KD-2)
WIDTHS = [0, 1, 100, 239.4, 239.6, 240, 241, 480, 481, 481.5, 720, 1000, 1366, 1920, 3000, 6000]
HEIGHTS = [0, 1, 100, 119.4, 119.6, 120, 121, 240, 360, 719, 720, 1080, 2000]
GAPS = [0, 1, 2, 4, 8, 1.5]
EDGES = ['left', 'right', 'top', 'bottom']


def rtree(r, n, ids, sizes=None, dirs=None):
    """A random binary tree of n leaves; ids is a list (cycled with duplicates allowed) or a callable."""
    leaf_ids = iter(ids)

    def go(n):
        if n == 1:
            return {'t': 'l', 'id': next(leaf_ids)}
        k = r.randint(1, n - 1)
        return {'t': 's', 'd': r.choice(dirs or 'hv'), 's': r.choice(sizes or SIZES), 'a': go(k), 'b': go(n - k)}
    return go(n)


def leaf_ids(t):
    return [t['id']] if t['t'] == 'l' else leaf_ids(t['a']) + leaf_ids(t['b'])


def n_splits(t):
    return 0 if t['t'] == 'l' else 1 + n_splits(t['a']) + n_splits(t['b'])


def all_paths(t, p=''):
    out = [p]
    if t['t'] == 's':
        out += all_paths(t['a'], p + 'a') + all_paths(t['b'], p + 'b')
    return out


def uniq_ids(r, n):
    pool = IDS[:]
    r.shuffle(pool)
    return pool[:n] if n <= len(pool) else pool + [f'q{i}' for i in range(n - len(pool))]


def fixed_trees(r):
    """The hand-picked shapes: a lone leaf, pairs, chains, a 2x2, the weird-id ones."""
    L = lambda i: {'t': 'l', 'id': i}
    S = lambda d, a, b, s=0.5: {'t': 's', 'd': d, 's': s, 'a': a, 'b': b}
    trees = [L('p1'), S('h', L('p1'), L('p2')), S('v', L('p1'), L('p2')), S('h', S('h', L('p1'), L('p2')), L('p3')),
             S('h', L('p1'), S('h', L('p2'), L('p3'))), S('v', S('h', L('p1'), L('p2')), S('h', L('p3'), L('p4'))),
             S('h', S('v', L('p1'), L('p2')), S('v', L('p3'), L('p4'))), S('h', L('p1'), L('p1')),
             S('h', S('h', L('p1'), L('p2')), S('h', L('p3'), L('p4')), 0.75),
             S('v', S('v', S('v', L('p1'), L('p2')), L('p3')), L('p4'), 0.25),
             S('h', L('a"b'), S('v', L('\\'), L('\n'))), S('h', L('😀'), L('가', )), S('h', L(''), L(' ')),
             S('h', S('h', L('p1'), L('p2'), 0.3333333333333333), L('p3'), 0.6666666666666666),
             S('h', S('v', S('h', L('p1'), L('p2')), L('p3')), S('v', L('p4'), S('h', L('p5'), L('p6'))))]
    return trees


def gen_trees(r, count):
    trees = fixed_trees(r)
    for _ in range(count):
        n = r.choice([1, 2, 2, 3, 3, 4, 4, 5, 5, 6, 7, 8, 9, 12])
        ids = uniq_ids(r, n) if r.random() < 0.85 else [r.choice(IDS[:8]) for _ in range(n)]
        sizes = None if r.random() < 0.7 else r.choice([[0.5], [0.25, 0.75], [0.05, 0.95], [0.5, 0.3333333333333333, 0.6666666666666666]])
        dirs = None if r.random() < 0.7 else r.choice(['h', 'v'])
        trees.append(rtree(r, n, ids, sizes, dirs))
    return trees


def ops_for(r, t, deep):
    """Cases over one tree. deep = all op families; otherwise a random handful."""
    ids = leaf_ids(t)
    paths = all_paths(t)
    absent = r.choice(['zz', 'p99', '', '가나'])
    pick = lambda: r.choice(ids + ([absent] if r.random() < 0.2 else []))
    box = lambda: (r.choice(WIDTHS), r.choice(HEIGHTS), r.choice(GAPS))
    out = []
    w, h, gap = box()
    fam = [
        lambda: {'k': 'LV', 'tree': t},
        lambda: {'k': 'NP', 'tree': t, 'path': r.choice(paths + ['aaaaaa', 'ba', 'bb', 'ab'])},
        lambda: {'k': 'PL', 'tree': t, 'id': pick()},
        lambda: {'k': 'SS', 'tree': t, 'path': r.choice(paths + ['abab', 'bbbb']), 'v': r.choice(SIZES + [0.5, 0.2])},
        lambda: {'k': 'SL', 'tree': t, 'id': pick(), 'd': r.choice('hv'), 'n': r.choice(IDS + ['zz', 'new'])},
        lambda: {'k': 'RL', 'tree': t, 'id': pick()},
        lambda: {'k': 'SF', 'tree': t, 'id': pick()},
        lambda: {'k': 'SW', 'tree': t, 'x': pick(), 'y': pick()},
        lambda: {'k': 'SZ', 'tree': t},
        lambda: {'k': 'WS', 'tree': t, 'sizes': [r.choice(SIZES) for _ in range(max(0, n_splits(t) + r.choice([0, 0, 0, 0, 1, -1, 2])))]},
        lambda: {'k': 'RN', 'tree': t, 'from': pick(), 'to': r.choice(IDS + ids + ['zz'])},
        lambda: {'k': 'ML', 'tree': t, 'src': pick(), 'tgt': pick(), 'e': r.choice(EDGES)},
        lambda: {'k': 'RW', 'tree': t, 'gap': r.choice(GAPS)},
        lambda: {'k': 'RH', 'tree': t, 'gap': r.choice(GAPS)},
        lambda: {'k': 'EQ', 'tree': t, 'box': r.random() < 0.85, 'w': w, 'h': h, 'gap': gap},
        lambda: {'k': 'GT', 'tree': t, 'n': r.choice(['new', 'n2', '가']), 'w': w, 'h': h, 'gap': gap},
        lambda: {'k': 'LF', 'tree': t, 'w': w, 'h': h, 'gap': gap},
        lambda: {'k': 'DF', 'tree': t, 'src': pick(), 'tgt': pick(), 'e': r.choice(EDGES), 'box': r.random() < 0.8, 'w': w, 'h': h, 'gap': gap},
        lambda: {'k': 'DN', 'tree': t, 'tgt': pick(), 'e': r.choice(EDGES), 'w': w, 'h': h, 'gap': gap, 'temp': r.choice(['__tmp', 'p1', 'zz'])},
        lambda: {'k': 'BP', 'tree': t, 'path': r.choice(paths + ['aaaaaa', 'ba']), 'w': w, 'h': h, 'gap': gap},
        lambda: {'k': 'FP', 'tree': t},
        lambda: {'k': 'LR', 'tree': t, 'keys': [r.choice(IDS) for _ in range(r.randint(0, 4))]},
    ]
    chosen = fam if deep else r.sample(fam, 5)
    for f in chosen:
        if deep and r.random() < 0.5:
            w, h, gap = box()
        out.append(f())
    return out


def gen_cases():
    r = random.Random(args.seed)
    cases = [{'k': 'LV', 'tree': None}, {'k': 'RW', 'tree': None, 'gap': 1}, {'k': 'RH', 'tree': None, 'gap': 1},
             {'k': 'LR', 'tree': None, 'keys': []}, {'k': 'LR', 'tree': None, 'keys': ['a', 'b']}]
    # clampSizeA: boundaries and the non-finite inputs
    for v in SIZES + BIG + ['inf', '-inf', 'nan', 0.05 + 1e-17, 0.95 - 1e-16, -0.0, 0.049999999999999996, 0.9500000000000001]:
        cases.append({'k': 'CS', 'v': v})
    # clampRatioMinPx: a grid of boundary values and random ones
    ratios = [0.5, 0.0, 1.0, 0.04, 0.96, 0.3, 0.7, 'nan', 'inf', '-inf', 0.05, 0.95, 0.123]
    totals = [0, -1, 0.5, 1, 100, 240, 241, 360, 480, 481, 500, 1000, 1366, 1920, 3000]
    divs = [-1, -0.5, 0, 1, 2, 8]
    mins = [None, 0, 119.9, 120, 240, 241, 480, 700, 960, 2000]
    for d in 'hv':
        for ratio in ratios:
            for total in totals:
                cases.append({'k': 'CR', 'd': d, 'ratio': ratio, 'total': total, 'div': r.choice(divs), 'minA': r.choice(mins), 'minB': r.choice(mins)})
    for _ in range(800):
        cases.append({'k': 'CR', 'd': r.choice('hv'), 'ratio': r.choice(ratios + [r.random() for _ in range(4)]),
                      'total': r.choice(totals + [r.uniform(0, 2500)]), 'div': r.choice(divs), 'minA': r.choice(mins), 'minB': r.choice(mins)})
    # exact boundaries of the lo > hi + 1e-9 test: total + gap = share, minA + minB + 2 gap = share (+- epsilon)
    for share in [480, 481, 240, 500, 1000]:
        for gap in [0, 1, 2]:
            for eps in [0, 1e-9, 2e-9, -1e-9, 5e-10, 1e-8, 1e-7, 5e-7, 2e-6, -1e-7]:
                total = share - gap
                cases.append({'k': 'CR', 'd': 'h', 'ratio': 0.5, 'total': total, 'div': gap, 'minA': share / 2 - gap + eps * share / 2, 'minB': share / 2 - gap + eps * share / 2})
    # targeted: same-id swap, move on a lone leaf, long chains (even_chain floor), grow on chains and 2-D grids, tiny boxes
    L = lambda i: {'t': 'l', 'id': i}
    S = lambda d, a, b, sz=0.5: {'t': 's', 'd': d, 's': sz, 'a': a, 'b': b}
    for i in ['p1', 'p2']:
        cases.append({'k': 'SW', 'tree': S('h', L('p1'), L('p2')), 'x': i, 'y': i})
    cases.append({'k': 'ML', 'tree': L('p1'), 'src': 'p1', 'tgt': 'p1', 'e': 'left'})
    cases.append({'k': 'ML', 'tree': L('p1'), 'src': 'p1', 'tgt': 'p2', 'e': 'top'})
    def chain(n, d):
        t = L('c0')
        for k in range(1, n):
            t = S(d, t, L(f'c{k}'))
        return t
    def grid(rows, cols):
        row = lambda r: (lambda t: t)(__import__('functools').reduce(lambda acc, k: S('h', acc, L(f'g{r}_{k}')), range(1, cols), L(f'g{r}_0')))
        t = row(0)
        for r in range(1, rows):
            t = S('v', t, row(r))
        return t
    def rchain(n, d):
        t = L(f'c{n - 1}')
        for k in range(n - 2, -1, -1):
            t = S(d, L(f'c{k}'), t)
        return t
    for n in [3, 8, 16, 17, 20]:
        for d in 'hv':
            cases.append({'k': 'EQ', 'tree': rchain(n, d), 'box': False, 'w': 0, 'h': 0, 'gap': 0})
            cases.append({'k': 'GT', 'tree': rchain(n, d), 'n': 'new', 'w': 6000, 'h': 2000, 'gap': 0})
    for n in [2, 3, 5, 8, 16, 17, 20, 33]:
        for d in 'hv':
            for w, h in [(6000, 2000), (3000, 1080), (1920, 1080), (481, 360), (240, 120), (0, 0), (100, 3000)]:
                for gap in [0, 4]:
                    cases.append({'k': 'GT', 'tree': chain(n, d), 'n': 'new', 'w': w, 'h': h, 'gap': gap})
                    cases.append({'k': 'EQ', 'tree': chain(n, d), 'box': True, 'w': w, 'h': h, 'gap': gap})
    for rows in [1, 2, 3, 4]:
        for cols in [1, 2, 3, 4, 5]:
            for w, h in [(6000, 2000), (3000, 1080), (1920, 1080), (1366, 720), (960, 540), (481, 360), (240, 120)]:
                for gap in [0, 1, 8]:
                    t = grid(rows, cols)
                    cases.append({'k': 'GT', 'tree': t, 'n': 'new', 'w': w, 'h': h, 'gap': gap})
                    cases.append({'k': 'EQ', 'tree': t, 'box': True, 'w': w, 'h': h, 'gap': gap})
                    cases.append({'k': 'DN', 'tree': t, 'tgt': 'g0_0', 'e': 'right', 'w': w, 'h': h, 'gap': gap, 'temp': '__tmp'})
                    cases.append({'k': 'EQ', 'tree': t, 'box': True, 'w': -5, 'h': -5, 'gap': gap})
    for a in [-1, 0, 100, 239.9, 240, 479.9, 480, 481, 1000]:
        for gap in [0, 4]:
            cases.append({'k': 'EQ', 'tree': S('h', L('a'), L('b')), 'box': True, 'w': a, 'h': a, 'gap': gap})
            cases.append({'k': 'EQ', 'tree': S('v', L('a'), L('b')), 'box': True, 'w': a, 'h': a, 'gap': gap})
    # smallest-leaf widths that straddle pane minimums (half a pixel and 1e-6 edges)
    for e in [0, 1e-7, 1e-5, 1e-3, 0.4, 0.5, 0.6, 1.0, 1.6]:
        for base_w, base_h in [(480, 360), (479, 359), (241, 121)]:
            for d in 'hv':
                for gap in [0, 1]:
                    cases.append({'k': 'GT', 'tree': S(d, L('a'), L('b')), 'n': 'n', 'w': 480 * 2 - 0 + e - 0.0 if False else base_w * 2 - e, 'h': base_h * 2 - e, 'gap': gap})
                    cases.append({'k': 'LF', 'tree': S(d, L('a'), L('b')), 'w': base_w - e, 'h': base_h - e, 'gap': gap})
    # survivor kills (found by a brute-force of the Lair TS against edited copies; see NOTES.md):
    # fits eps 1e-3 (smallest width a hair under 240), grow without the new-line fallback, grow usable bound `>= 0` (line leaf width exactly 0, before.width ~5e-7)
    cases.append({"k": "GT", "tree": {"t": "s", "d": "v", "s": 0.3, "a": {"t": "l", "id": "p0"}, "b": {"t": "l", "id": "p1"}}, "n": "new", "w": 479.9992, "h": 239, "gap": 0})
    cases.append({"k": "GT", "tree": {"t": "l", "id": "p0"}, "n": "new", "w": 479.9991, "h": 42.841578917097614, "gap": 0})
    cases.append({"k": "GT", "tree": {"t": "s", "d": "v", "s": 0.3336461326486554, "a": {"t": "s", "d": "v", "s": 0.5, "a": {"t": "l", "id": "p0"}, "b": {"t": "l", "id": "p1"}}, "b": {"t": "s", "d": "v", "s": 0.5, "a": {"t": "l", "id": "p2"}, "b": {"t": "l", "id": "p3"}}}, "n": "new", "w": 479.9999, "h": 239, "gap": 0})
    cases.append({"k": "GT", "tree": {"t": "l", "id": "p0"}, "n": "new", "w": 479.99996, "h": 200, "gap": 0})
    cases.append({"k": "GT", "tree": {"t": "s", "d": "v", "s": 0.95, "a": {"t": "s", "d": "h", "s": 0.5, "a": {"t": "s", "d": "h", "s": 0.5, "a": {"t": "l", "id": "p0"}, "b": {"t": "l", "id": "p1"}}, "b": {"t": "l", "id": "p2"}}, "b": {"t": "s", "d": "h", "s": 0.4734501402092983, "a": {"t": "l", "id": "p3"}, "b": {"t": "s", "d": "v", "s": 0.3, "a": {"t": "l", "id": "p4"}, "b": {"t": "s", "d": "h", "s": 0.5, "a": {"t": "l", "id": "p5"}, "b": {"t": "l", "id": "p6"}}}}}, "n": "new", "w": 999.99999, "h": 719, "gap": 4})
    cases.append({"k": "GT", "tree": {"t": "s", "d": "v", "s": 0.8891488599913425, "a": {"t": "s", "d": "h", "s": 0.5, "a": {"t": "l", "id": "p0"}, "b": {"t": "s", "d": "h", "s": 0.95, "a": {"t": "l", "id": "p1"}, "b": {"t": "l", "id": "p2"}}}, "b": {"t": "s", "d": "h", "s": 0.3, "a": {"t": "l", "id": "p3"}, "b": {"t": "s", "d": "v", "s": 0.5, "a": {"t": "s", "d": "h", "s": 0.7, "a": {"t": "l", "id": "p4"}, "b": {"t": "l", "id": "p5"}}, "b": {"t": "s", "d": "h", "s": 0.05, "a": {"t": "l", "id": "p6"}, "b": {"t": "l", "id": "p7"}}}}}, "n": "new", "w": 10, "h": 239, "gap": 0})
    cases.append({"k": "GT", "tree": {"t": "s", "d": "v", "s": 0.05, "a": {"t": "s", "d": "h", "s": 0.95, "a": {"t": "s", "d": "v", "s": 0.5, "a": {"t": "l", "id": "p0"}, "b": {"t": "s", "d": "h", "s": 0.95, "a": {"t": "s", "d": "h", "s": 0.5, "a": {"t": "l", "id": "p1"}, "b": {"t": "l", "id": "p2"}}, "b": {"t": "l", "id": "p3"}}}, "b": {"t": "l", "id": "p4"}}, "b": {"t": "s", "d": "h", "s": 0.5, "a": {"t": "l", "id": "p5"}, "b": {"t": "s", "d": "h", "s": 0.5, "a": {"t": "l", "id": "p6"}, "b": {"t": "l", "id": "p7"}}}}, "n": "new", "w": 1920, "h": 360, "gap": 8})
    cases.append({"k": "GT", "tree": {"t": "s", "d": "v", "s": 0.95, "a": {"t": "s", "d": "h", "s": 0.19135936393041053, "a": {"t": "l", "id": "p0"}, "b": {"t": "s", "d": "h", "s": 0.5, "a": {"t": "l", "id": "p1"}, "b": {"t": "l", "id": "p2"}}}, "b": {"t": "s", "d": "h", "s": 0.5, "a": {"t": "s", "d": "v", "s": 0.5, "a": {"t": "s", "d": "h", "s": 0.6196470559534114, "a": {"t": "l", "id": "p3"}, "b": {"t": "s", "d": "h", "s": 0.3, "a": {"t": "l", "id": "p4"}, "b": {"t": "l", "id": "p5"}}}, "b": {"t": "l", "id": "p6"}}, "b": {"t": "l", "id": "p7"}}}, "n": "new", "w": 4, "h": 174.82983730423413, "gap": 1})
    cases.append({'k': 'GT', 'tree': L('a'), 'n': 'new', 'w': 5e-7, 'h': 1000, 'gap': 5e-7})
    cases.append({'k': 'GT', 'tree': L('a'), 'n': 'new', 'w': 0, 'h': 1000, 'gap': 0})
    # equalize with total == 0 and a negative box height, with a gap and a same-direction nest (equivalent mutants, kept as regression cases)
    for gap in [0, 3, -3]:
        for d in 'hv':
            cases.append({'k': 'EQ', 'tree': chain(4, d), 'box': True, 'w': 0, 'h': 0, 'gap': gap})
            cases.append({'k': 'EQ', 'tree': chain(4, d), 'box': True, 'w': -7, 'h': -7, 'gap': gap})
            cases.append({'k': 'EQ', 'tree': S(d, S(d, L('a'), L('b')), L('c')), 'box': True, 'w': 0, 'h': -1, 'gap': gap})
    # negative gap (equalize has no precondition on gap): total == 0 and a non-zero box
    for d in 'hv':
        cases.append({'k': 'EQ', 'tree': S(d, S(d, L('a'), L('b')), L('c')), 'box': True, 'w': 0, 'h': 0, 'gap': -3})
        cases.append({'k': 'EQ', 'tree': chain(5, d), 'box': True, 'w': 900, 'h': 700, 'gap': -3})
        cases.append({'k': 'EQ', 'tree': chain(5, d), 'box': True, 'w': 900, 'h': 700, 'gap': -50})
    trees = gen_trees(r, 700)
    for t in trees[:len(fixed_trees(r))]:
        cases += ops_for(r, t, True)
        cases += ops_for(r, t, True)
    for t in trees[len(fixed_trees(r)):]:
        cases += ops_for(r, t, False)
    while len(cases) < args.random + 2000:
        t = r.choice(trees)
        cases += ops_for(r, t, False)
    return cases


def build(backend, src, tag, manifest):
    out = WORK / tag
    out.mkdir(exist_ok=True)
    built = g.compile_pruv('rs', str(src), str(out), backend, ['--manifest', str(manifest)])
    if built['rc']:
        return None, built['errors'] or built['stderr']
    extra = []
    if built['ll']:
        extra, err = g.build_llvm_objects(built['ll'], 'panetree', str(out))
        if err:
            raise RuntimeError(err)
    harness = out / 'main.rs'
    harness.write_text((HERE / 'harness.rs').read_text().replace('@SOL@', built['rs'])
                       .replace('@HAND@', str(HERE / 'hand' / 'panetree.rs')))
    exe = out / 'runner'
    p = subprocess.run([g.RUSTC, '-O', '--edition', '2021', str(harness), '-o', str(exe), *extra], capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-2000:])
    return exe, None


def build_backend(backend):
    return build(backend, HERE / 'root.pruv', f'rs_{backend}', HERE / 'pruv.json')


def compare(exe, expect, lanes=('hand', 'pruv')):
    p = subprocess.run([str(exe), 'cases', str(WORK / 'cases.txt')], capture_output=True, text=True, timeout=1800)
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


def judged_cases():
    cases = gen_cases()
    (WORK / 'cases.json').write_text(json.dumps(cases))
    lair = lair_copy()
    pieces, lines = check_cuts(lair)
    print(f'judge: {pieces} piece, {lines} lines, a run of lines of the Lair copy at {LAIR_COMMIT}')
    p = subprocess.run(['node', str(HERE / 'judge.mjs'), str(lair), str(WORK / 'cases.json')], capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-2000:])
    rows = [x.split('\t') for x in p.stdout.splitlines()]
    assert len(rows) == len(cases), (len(rows), len(cases))
    (WORK / 'cases.txt').write_text('\n'.join(r[2] for r in rows) + '\n')
    expect = [r[0] for r in rows]
    kds = {}
    for case, (s, l, _) in zip(cases, rows):
        if s != l:
            kds[case['k']] = kds.get(case['k'], 0) + 1
    assert set(kds) <= {'GT'}, f'spec and Lair differ outside KD-1 (growTree distance): {kds}'
    kinds = {}
    for case, e in zip(cases, expect):
        key = case['k'] + ':' + ('N' if e == 'N' else 'T' if e == 'T' else 'F' if e == 'F' else e[0])
        kinds[key] = kinds.get(key, 0) + 1
    print(f'judge: {len(cases)} cases, answers by kind {dict(sorted(kinds.items()))}; spec vs Lair (KD-1) {kds}')
    return cases, expect


def show_err(err):
    for e in (err if isinstance(err, list) else [err]):
        print('  ', json.dumps(e)[:400] if not isinstance(e, dict) else
              f"{e.get('line')} {e.get('code')} {e.get('message', '')[:110]} {json.dumps(e.get('counterexample', {}))[:240]}")


def run_cases(cases, expect):
    failed = False
    for backend in args.backends.split(','):
        exe, err = build_backend(backend)
        if err:
            if backend == 'llvm':
                code = err[0].get('code') if isinstance(err, list) and err and isinstance(err[0], dict) else str(err)[:60]
                print(f'rs/llvm: off (compile rejected: {code}); see README / GAPS'); show_err(err); continue
            print(f'rs/{backend}: compile/verify failed:'); failed = True; show_err(err); continue
        diffs, err = compare(exe, expect)
        if err:
            print(f'rs/{backend}: runner failed: {err}'); failed = True; continue
        by = {}
        for d in diffs:
            by[d[0]] = by.get(d[0], 0) + 1
        print(f'rs/{backend}: {len(cases)} cases, {len(diffs)} unexplained differences {by} (ports judged against spec)')
        for d in diffs[:12]:
            print('  DIFF', d[0], d[1], json.dumps(cases[d[1]], ensure_ascii=False)[:300], '\n     want', d[2][:200], '\n     got ', d[3][:200])
        failed |= bool(diffs)
    return failed


# ---------------------------------------------------------------- mutants (string edits of root.pruv)
MUTANTS = [
    ('size_min_06', [('ensures result == 0.05 { return 0.05; }', 'ensures result == 0.06 { return 0.06; }', 1)]),
    ('clamp_hi_96', [('    if n > 0.95 { return 0.95; }\n    return n;', '    if n > 0.96 { return 0.96; }\n    return n;', 1)]),
    ('clamp_lo_strict', [('    if n < 0.05 { return 0.05; }\n    if n > 0.95', '    if n <= 0.05 { return 0.06; }\n    if n > 0.95', 1)]),
    ('clamp_nan_to_0', [('    return n;\n  }\n  return 0.5;\n}', '    return n;\n  }\n  return 0.0;\n}', 1)]),
    ('pane_min_h_241', [('fn pane_min_h() -> f64 { return 240.0; }', 'fn pane_min_h() -> f64 { return 241.0; }', 1)]),
    ('pane_min_v_121', [('fn pane_min_v() -> f64 { return 120.0; }', 'fn pane_min_v() -> f64 { return 121.0; }', 1)]),
    ('path_side_swap', [('    if vec_get::<bool>(path, i) { node = b; } else { node = a; }', '    if vec_get::<bool>(path, i) { node = a; } else { node = b; }', 1)]),
    ('split_ratio_03', [('      return push(inout out, mk_split(dir, l, r, 0.5));', '      return push(inout out, mk_split(dir, l, r, 0.3));', 1)]),
    ('split_new_first', [('      let r: usize = push(inout out, mk_leaf(new_pane));\n      return push(inout out, mk_split(dir, l, r, 0.5));', '      let r: usize = push(inout out, mk_leaf(new_pane));\n      return push(inout out, mk_split(dir, r, l, 0.5));', 1)]),
    ('split_every_match', [('    if !done && string_eq(vec_get::<PNode>(nodes, node).pane, pane) {\n      done = true;\n      let r: usize', '    if string_eq(vec_get::<PNode>(nodes, node).pane, pane) {\n      done = true;\n      let r: usize', 1)]),
    ('remove_keeps_a', [('      done = true;\n      return copy_tree(nodes, b, inout out);', '      done = true;\n      return copy_tree(nodes, a, inout out);', 1)]),
    ('remove_no_done', [('  if !done {\n    if vec_get::<PNode>(nodes, a).kind == Kind::Leaf && string_eq(vec_get::<PNode>(nodes, a).pane, pane) {\n      done = true;\n      return', '  if true {\n    if vec_get::<PNode>(nodes, a).kind == Kind::Leaf && string_eq(vec_get::<PNode>(nodes, a).pane, pane) {\n      done = true;\n      return', 1)]),
    ('sibling_last_leaf', [('  return first_leaf(nodes, a);\n}\n\nfn sibling_walk', '  return first_leaf(nodes, b);\n}\n\nfn sibling_walk', 1)]),
    ('swap_same_ok', [('  if string_eq(pane_a, pane_b) || !has_leaf(nodes, root, pane_a) || !has_leaf(nodes, root, pane_b) {', '  if !has_leaf(nodes, root, pane_a) || !has_leaf(nodes, root, pane_b) {', 1)]),
    ('swap_one_missing_ok', [('|| !has_leaf(nodes, root, pane_a) || !has_leaf(nodes, root, pane_b) {', '|| (!has_leaf(nodes, root, pane_a) && !has_leaf(nodes, root, pane_b)) {', 1)]),
    ('ratio_eps_1e-6', [('  if lo > hi + 0.000000001 { return 0.5; }', '  if lo > hi + 0.000001 { return 0.5; }', 1)]),
    ('ratio_no_gap_in_lo', [('  let lo: f64 = (ma + gap) / share;', '  let lo: f64 = ma / share;', 1)]),
    ('ratio_min_b_as_a', [('  let hi: f64 = 1.0 - (mb + gap) / share;', '  let hi: f64 = 1.0 - (ma + gap) / share;', 1)]),
    ('ratio_single_v_swap', [('  let mut single: f64 = pane_min_h();\n  if dir == Dir::V { single = pane_min_v(); }', '  let mut single: f64 = pane_min_v();\n  if dir == Dir::V { single = pane_min_h(); }', 1)]),
    ('ratio_nonfinite_0', [('  if f64_is_finite(ratio) { r = ratio; }', '  if f64_is_finite(ratio) && ratio > 0.0 { r = ratio; }', 1)]),
    ('sizes_order_b_first', [('  let ok_a: bool = sizes_into(nodes, a, inout out);\n  let ok_b: bool = sizes_into(nodes, b, inout out);', '  let ok_b: bool = sizes_into(nodes, b, inout out);\n  let ok_a: bool = sizes_into(nodes, a, inout out);', 1)]),
    ('with_sizes_no_clamp', [('  if at < usize(len(sizes)) { size_a = clamp_size_a(vec_get::<f64>(sizes, at)); }', '  if at < usize(len(sizes)) { size_a = vec_get::<f64>(sizes, at); }', 1)]),
    ('with_sizes_len_loose', [('  return len(split_sizes(nodes, root)) == len(sizes);', '  return len(split_sizes(nodes, root)) <= len(sizes);', 1)]),
    ('rename_all_leaves', [('    if string_eq(vec_get::<PNode>(nodes, node).pane, from) { return push(inout out, mk_leaf(to)); }', '    if true { return push(inout out, mk_leaf(to)); }', 1)]),
    ('move_top_as_bottom', [('      if edge == Edge::Left || edge == Edge::Top { return push', '      if edge == Edge::Left || edge == Edge::Bottom { return push', 1)]),
    ('move_dir_swap', [('  if edge == Edge::Left || edge == Edge::Right { return Dir::H; }\n  return Dir::V;', '  if edge == Edge::Left || edge == Edge::Right { return Dir::V; }\n  return Dir::H;', 1)]),
    ('move_leaf_root_ok', [('  if vec_get::<PNode>(nodes, root).kind != Kind::Split { return false; }', '  if false { return false; }', 1)]),
    ('req_w_v_sum', [('  if vec_get::<PNode>(nodes, node).dir == Dir::V { return f64_max(wa, wb); }\n  return wa + wb + gap;', '  if vec_get::<PNode>(nodes, node).dir == Dir::H { return f64_max(wa, wb); }\n  return wa + wb + gap;', 1)]),
    ('req_h_no_gap', [('  if vec_get::<PNode>(nodes, node).dir == Dir::H { return f64_max(ha, hb); }\n  return ha + hb + gap;', '  if vec_get::<PNode>(nodes, node).dir == Dir::H { return f64_max(ha, hb); }\n  return ha + hb;', 1)]),
    ('need_cols_always_sum', [('        if dir == Dir::V { if na.rows < 1000000000', '        if dir == Dir::H { if na.rows < 1000000000', 1)]),
    ('need_width_no_gap', [('        let mut width: f64 = na.width + nb.width + gap;', '        let mut width: f64 = na.width + nb.width;', 1)]),
    ('equalize_ratio_rows_h', [('  let mut ratio: f64 = f64(i64(na.rows)) / f64(i64(na.rows + nb.rows));', '  let mut ratio: f64 = f64(i64(na.cols)) / f64(i64(na.cols + nb.cols));', 1)]),
    ('equalize_box_h_neg', [('  if has_box { w = f64_max(box_w, 0.0); h = f64_max(box_h, 0.0); }', '  if has_box { w = box_w; h = box_h; }', 1)]),
    ('equalize_total_gt0', [('  if total > 0.0 {\n    a_px = size_a', '  if total >= 0.0 {\n    a_px = size_a', 1)]),
    ('count_dir_ignored', [('  if vec_get::<PNode>(nodes, node).kind == Kind::Split && vec_get::<PNode>(nodes, node).dir == dir {\n    let a: usize = vec_get::<PNode>(nodes, node).a;\n    let b: usize = vec_get::<PNode>(nodes, node).b;\n    if !children_ok(node, a, b) { return 1; }', '  if vec_get::<PNode>(nodes, node).kind == Kind::Split {\n    let a: usize = vec_get::<PNode>(nodes, node).a;\n    let b: usize = vec_get::<PNode>(nodes, node).b;\n    if !children_ok(node, a, b) { return 1; }', 1)]),
    ('even_chain_ratio_b', [('  let ratio: f64 = f64(i64(count_of(nodes, a, dir))) / f64(i64(count_of(nodes, node, dir)));', '  let ratio: f64 = f64(i64(count_of(nodes, b, dir))) / f64(i64(count_of(nodes, node, dir)));', 1)]),
    ('even_chain_clamp_90', [('f64_min(size_a_max(), f64_max(size_a_min(), ratio))', 'f64_min(0.90, f64_max(size_a_min(), ratio))', 1)]),
    ('fill_at_off_by_one', [('  if here != index { return copy_tree(nodes, node, inout out); }', '  if here + 1 != index { return copy_tree(nodes, node, inout out); }', 1)]),
    ('fill_ratio_04', [('  let top: usize = push(inout tmp, mk_split(c, l, r, 0.5));\n  if top >= usize(len(tmp)) { return push(inout out, mk_leaf("")); }', '  let top: usize = push(inout tmp, mk_split(c, l, r, 0.4));\n  if top >= usize(len(tmp)) { return push(inout out, mk_leaf("")); }', 1)]),
    ('new_line_ratio_04', [('  let top: usize = push(inout tmp, mk_split(m, l, r, 0.5));\n  let mut out', '  let top: usize = push(inout tmp, mk_split(m, l, r, 0.4));\n  let mut out', 1)]),
    ('smallest_min_to_max', [('    min = Leaf2 { width: f64_min(min.width, width), height: f64_min(min.height, height) };', '    min = Leaf2 { width: f64_max(min.width, width), height: f64_min(min.height, height) };', 1)]),
    ('smallest_no_gap', [('  let a_px: f64 = size_a * (total + gap) - gap;\n  let b_px: f64 = (1.0 - size_a) * (total + gap) - gap;\n  let mut aw: f64 = width;\n  let mut ah: f64 = a_px;\n  let mut bw: f64 = width;\n  let mut bh: f64 = b_px;\n  if horizontal {\n    aw = a_px;\n    ah = height;\n    bw = b_px;\n    bh = height;\n  }\n  let ok_a: bool = smallest_walk', '  let a_px: f64 = size_a * total;\n  let b_px: f64 = (1.0 - size_a) * total;\n  let mut aw: f64 = width;\n  let mut ah: f64 = a_px;\n  let mut bw: f64 = width;\n  let mut bh: f64 = b_px;\n  if horizontal {\n    aw = a_px;\n    ah = height;\n    bw = b_px;\n    bh = height;\n  }\n  let ok_a: bool = smallest_walk', 1)]),
    ('distance_not_inverted', [('  if r > 1.0 { return r; }\n  return 1.0 / r;', '  return r;', 1)]),
    ('fits_eps_1e-3', [('  return (after.width >= pane_min_h() - 0.000001 || after.width >= before.width - 0.000001)', '  return (after.width >= pane_min_h() - 0.001 || after.width >= before.width - 0.000001)', 1)]),
    ('fits_height_axis_h', [('      && (after.height >= pane_min_v() - 0.000001 || after.height >= before.height - 0.000001);', '      && (after.height >= pane_min_h() - 0.000001 || after.height >= before.height - 0.000001);', 1)]),
    ('fits_width_only', [('      && (after.height >= pane_min_v() - 0.000001 || after.height >= before.height - 0.000001);', '      && true;', 1)]),
    ('grow_widest_min', [('    if vec_get::<usize>(counts, i) > widest { widest = vec_get::<usize>(counts, i); }', '    if vec_get::<usize>(counts, i) < widest || widest == 0 { widest = vec_get::<usize>(counts, i); }', 1)]),
    ('grow_short_last', [('        Some(k) => { if n < best { first_short = Some(i); best = n; } }', '        Some(k) => { if n <= best { first_short = Some(i); best = n; } }', 1)]),
    ('grow_no_fallback_line', [('      let cand2: Vec<PNode> = new_line_tree(nodes, root, m, new_pane);\n      if fits(cand2, before, box_w, box_h, gap) { return move cand2; }\n', '', 1)]),
    ('grow_fill_first_always', [('      let fill_first: bool = usable && distance(fill_leaf) < distance(line_leaf);', '      let fill_first: bool = true;', 1)]),
    ('grow_usable_loose', [('      let usable: bool = line_leaf.width > 0.0 &&', '      let usable: bool = line_leaf.width >= 0.0 &&', 1)]),
    ('grow_tie_to_fill', [('      let fill_first: bool = usable && distance(fill_leaf) < distance(line_leaf);', '      let fill_first: bool = usable && distance(fill_leaf) <= distance(line_leaf);', 1)]),
    ('grow_rest_from_0', [('      let mut index: usize = 1;', '      let mut index: usize = 0;', 1)]),
    ('grow_m_always_h', [('  if vec_get::<PNode>(nodes, root).kind == Kind::Split && vec_get::<PNode>(nodes, root).dir == Dir::V { m = Dir::V; }', '  if false { m = Dir::V; }', 1)]),
    ('fit_leaf_min_strict', [('return width >= pane_min_h() - 0.5 && height >= pane_min_v() - 0.5; }', 'return width >= pane_min_h() && height >= pane_min_v() - 0.5; }', 1)]),
    ('fit_leaf_half_px_1', [('return width >= pane_min_h() - 0.5 && height >= pane_min_v() - 0.5; }', 'return width >= pane_min_h() - 1.5 && height >= pane_min_v() - 0.5; }', 1)]),
    ('fit_no_min_clamp_a', [('    a = f64_max(a, req_w(nodes, ia, gap));\n    a = f64_min(a, total - gap - req_w(nodes, ib, gap));\n  }\n  let b: f64 = total - a - gap;', '    a = f64_min(a, total - gap - req_w(nodes, ib, gap));\n  }\n  let b: f64 = total - a - gap;', 1)]),
    ('fit_no_max_clamp_a', [('    a = f64_max(a, req_w(nodes, ia, gap));\n    a = f64_min(a, total - gap - req_w(nodes, ib, gap));\n  }\n  let b: f64 = total - a - gap;', '    a = f64_max(a, req_w(nodes, ia, gap));\n  }\n  let b: f64 = total - a - gap;', 1)]),
    ('dock_no_box_false', [('  if !has_box { return true; }', '  if !has_box { return false; }', 1)]),
    ('dock_height_ignored', [('  return tree_required_width(next, last, gap) <= w && tree_required_height(next, last, gap) <= h;', '  return tree_required_width(next, last, gap) <= w;', 1)]),
    ('dock_strict_lt', [('  return tree_required_width(next, last, gap) <= w && tree_required_height(next, last, gap) <= h;', '  return tree_required_width(next, last, gap) < w && tree_required_height(next, last, gap) <= h;', 1)]),
    ('dock_new_wrong_dir', [('  let cand: Vec<PNode> = split_leaf(nodes, root, target, dir_of(edge), temp);', '  let cand: Vec<PNode> = split_leaf(nodes, root, target, Dir::H, temp);', 1)]),
    ('box_path_side_swap', [('    if side { length = total - a - gap; }', '    if !side { length = total - a - gap; }', 1)]),
    ('box_path_no_clamp', [('    if horizontal { a = f64_min(f64_max(a, req_w(nodes, ia, gap)), total - gap - req_w(nodes, ib, gap)); }', '', 1)]),
    ('box_path_dim_swap', [('    if horizontal { width = length; } else { height = length; }', '    if horizontal { height = length; } else { width = length; }', 1)]),
    ('json_no_quote_escape', [('    if code == 34 { out = string_push_str(move out, "\\\\\\""); }\n    else if', '    if code == 34 { out = string_push_char(move out, 34); }\n    else if', 1)]),
    ('json_ctl_32_ok', [('    else if code < 32 {', '    else if code < 31 {', 1)]),
    ('json_del_escaped', [('    else if code < 32 {', '    else if code < 32 || code == 127 {', 1)]),
    ('json_hex_upper', [('  if d < 10 { return 48 + d; }\n  return 87 + d;\n}\n\nfn json_str', '  if d < 10 { return 48 + d; }\n  return 55 + d;\n}\n\nfn json_str', 1)]),
    ('finger_dir_swapped', [('    if vec_get::<PNode>(nodes, node).dir == Dir::H { out = string_push_str(move out, "\\"h\\","); }', '    if vec_get::<PNode>(nodes, node).dir == Dir::V { out = string_push_str(move out, "\\"h\\","); }', 1)]),
    ('rev_seed_off', [('  let mut hash: i64 = 2166136261;', '  let mut hash: i64 = 2166136262;', 1)]),
    ('rev_prime_off', [('    hash = band(hash * 16777619, 4294967295);', '    hash = band(hash * 16777618, 4294967295);', 1)]),
    ('rev_xor_to_add', [('    hash = band(bxor(hash, i64(u)), 4294967295);', '    hash = band(hash + i64(u), 4294967295);', 1)]),
    ('rev_base_35', [('    s = string_prepend_char(move s, hex_digit36(n % 36));\n    n = n / 36;', '    s = string_prepend_char(move s, hex_digit36(n % 35));\n    n = n / 35;', 1)]),
    ('rev_zero_empty', [('  if hash == 0 { return string_from("0"); }', '  if hash == 0 { return string_new(); }', 1)]),
]


def run_mutants(cases, expect):
    src = (HERE / 'root.pruv').read_text()
    mdir = WORK / 'mutants'
    mdir.mkdir(exist_ok=True)
    (mdir / 'pruv.json').write_text((HERE / 'pruv.json').read_text())
    results = []
    only = set(args.only_mutants.split(',')) if args.only_mutants else None
    for name, edits in MUTANTS:
        if only and name not in only:
            continue
        m = src
        for old, new, count in edits:
            assert m.count(old) == count, (name, old, m.count(old))
            m = m.replace(old, new)
        (mdir / 'root.pruv').write_text(m)
        exe, err = build('rust', mdir / 'root.pruv', f'mut_{name}', mdir / 'pruv.json')
        if err:
            code = err[0].get('code') if isinstance(err, list) and err else str(err)[:60]
            status = f'rejected ({code})'
        else:
            res, rerr = compare(exe, expect, lanes=('pruv',))
            status = 'detected (runner failed)' if rerr else f'detected ({len(res)} cases)' if res else 'SURVIVED'
        results.append({'mutant': name, 'status': status})
        print(f'mutant {name}: {status}', flush=True)
    (WORK / 'mutants.json').write_text(json.dumps(results, indent=1))
    killed = sum(1 for r in results if r['status'] != 'SURVIVED')
    print(f'mutants: {killed}/{len(results)} killed')
    return any(r['status'] == 'SURVIVED' for r in results)


# ---------------------------------------------------------------- structure (fn names and order against hand)
def run_structure():
    pruv = re.findall(r'^(?:pub )?fn (\w+)', (HERE / 'root.pruv').read_text(), re.M)
    hand = re.findall(r'^(?:pub )?fn (\w+)', (HERE / 'hand' / 'panetree.rs').read_text(), re.M)
    pub_p = re.findall(r'^pub fn (\w+)', (HERE / 'root.pruv').read_text(), re.M)
    pub_h = re.findall(r'^pub fn (\w+)', (HERE / 'hand' / 'panetree.rs').read_text(), re.M)
    same = pruv == hand and pub_p == pub_h
    print(f'structure: {len(pruv)} fns, {len(pub_p)} pub; diff vs hand = {0 if same else 1}'
          + ('' if same else f'\n  pruv {pruv} {pub_p}\n  hand {hand} {pub_h}'))
    return not same


# ---------------------------------------------------------------- perf (smoke only)
def run_perf():
    for backend in args.backends.split(','):
        exe, err = build_backend(backend)
        if err:
            print(f'rs/{backend}: off ({json.dumps(err)[:160]})'); continue
        rows = {}
        for n in args.sizes.split(','):
            p = subprocess.run([str(exe), 'perf', str(args.rounds), n], capture_output=True, text=True, timeout=3600)
            if p.returncode:
                print(f'rs/{backend}: perf failed {p.stderr[-500:]}'); break
            for line in p.stdout.splitlines():
                j = json.loads(line)
                rows[(j['lane'], j['n'])] = j
        print(f'\nrs/{backend} perf, smoke (median ns over {args.rounds} rounds; ratio = Pruv / hand; allocs and peak bytes pruv/hand)')
        for (lane, n), j in sorted(rows.items(), key=lambda kv: (kv[0][1], kv[0][0])):
            if lane.endswith('_pruv'):
                h = rows[(lane[:-5] + '_hand', n)]
                ok = 'same' if j['check'] == h['check'] else 'CHECK DIFFERS'
                print(f"  {lane[:-5]:<12} leaves={n:<6} pruv {j['median_ns']:>12} hand {h['median_ns']:>12} "
                      f"ratio {j['median_ns'] / max(h['median_ns'], 1):6.3f} allocs {j['allocs_per_round']}/{h['allocs_per_round']} "
                      f"peak {j['peak_bytes']}/{h['peak_bytes']} {ok}")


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
