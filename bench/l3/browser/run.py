"""LMAP-L runner: generated cases (boundaries + random) judged by Node on the Lair sources at 657ef63e, hand Rust and
Pruv compared on rs/rust and rs/llvm (`rasterSide`: hand only, LG-20 gap row); mutants of root.pruv; a small perf cell
(M/L) against hand.
usage: run.py [--only cases|mutants|perf] [--seed N] [--random N] [--rounds N] [--lair-copy DIR]"""
import os
import sys
sys.dont_write_bytecode = True
import argparse, importlib.util, json, random, re, shutil, subprocess
from pathlib import Path
HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
LAIR = Path(os.environ.get('LAIR_REPO', str(Path.home() / 'Projects/lair')))
LAIR_COMMIT = '657ef63e'
LAIR_FILES = ['src/desktop/browser/read-diff.ts', 'src/desktop/browser/takeover.ts', 'src/desktop/browser/totp.ts',
              'src/desktop/svg-raster.ts', 'src/shared/preview-agent.ts']
spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
c = importlib.util.module_from_spec(spec); spec.loader.exec_module(c)

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['cases', 'mutants', 'perf'])
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=3000)
ap.add_argument('--rounds', type=int, default=9)
ap.add_argument('--sizes', default='10000,1000000', help='perf n for the M and L cells')
ap.add_argument('--lair-copy', help='a folder holding the LAIR_FILES at LAIR_COMMIT (for lanes without the Lair repo)')
args = ap.parse_args()

WORK.mkdir(exist_ok=True)
g, run = c.configure(WORK)
FLAGS = ['--manifest', str(HERE / 'pruv.json')]

# The exact source text of each piece (the whole files import Electron and the app's text modules).
PIECES = [
    ('src/desktop/browser/read-diff.ts', r'export function baselineProblem\(.*?\n\}\n'),
    ('src/desktop/browser/read-diff.ts', r'export const mostlyChanged = .*?;\n'),
    ('src/desktop/browser/takeover.ts', r'const OPEN_OPS: .*?;\n'),
    ('src/desktop/browser/takeover.ts', r'export const takeoverBlocks = .*?;\n'),
    ('src/desktop/browser/totp.ts', r'export function secondsLeft\(.*?\n\}\n'),
    ('src/desktop/svg-raster.ts', r'export function rasterSide\(.*?\n\}\n'),
]


# ---------------------------------------------------------------- cases
def lair_text(f):
    if args.lair_copy:
        return (Path(args.lair_copy) / f).read_text()
    return subprocess.run(['git', '-C', str(LAIR), 'show', f'{LAIR_COMMIT}:{f}'], capture_output=True, text=True, check=True).stdout


def lair_copy():
    """pieces.ts (the six snippets as written) and the op names of the BrowserAction union."""
    dst = WORK / 'lair'
    if dst.exists():
        shutil.rmtree(dst)
    dst.mkdir()
    texts = {f: lair_text(f) for f in LAIR_FILES}
    out = []
    for f, pat in PIECES:
        found = re.findall(pat, texts[f], re.S)
        assert len(found) == 1, (f, pat)
        out.append(found[0])
    (dst / 'pieces.ts').write_text('\n'.join(out))
    union = texts['src/shared/preview-agent.ts']
    union = union[union.index('export type BrowserAction ='):]
    union = union[:union.index('};\n')]
    ops = re.findall(r"\| \{ op: '([a-z-]+)'", union)
    assert len(ops) >= 30 and len(set(ops)) == len(ops), ops
    return dst, ops


OPEN = ['list', 'open', 'downloads', 'handoff-start', 'handoff-end']
SESSIONS = ['3f2b8c1e-6d4a-4b7e-9a01-2c5d7e9f0a13', '3f2b8c1e-6d4a-4b7e-9a01-2c5d7e9f0a14', '3F2B8C1E-6D4A-4B7E-9A01-2C5D7E9F0A13',
            '3f2b8c1e-6d4a-4b7e-9a01-2c5d7e9f0a1', '', 'a', 'b', 'local', '대화', '대화 ', 'é', 'é']
COUNTERS = [0, 1, 2, -1, 7, 2**31 - 1, 2**31, 2**53]


def near(word, r):
    k = r.randint(0, 4)
    if k == 0 or not word:
        return word + r.choice(['x', ' ', '-', 's'])
    if k == 1:
        return word[:-1]
    if k == 2:
        return word.upper()
    if k == 3:
        i = r.randrange(len(word))
        return word[:i] + chr(ord(word[i]) + 1) + word[i + 1:]
    return ' ' + word


def gen_cases(ops):
    r = random.Random(args.seed)
    cases = []
    # baselineProblem: every kind, every single difference and every pair, on equal and near-miss session ids
    m = {'session': SESSIONS[0], 'doc': 7, 'restore': 3, 'share': 2}
    for kind in (0, 1, 2):
        for sess in SESSIONS:
            for dd in range(8):
                b = {'session': sess, 'doc': 7 + (dd & 1), 'restore': 3 + (dd >> 1 & 1), 'share': 2 + (dd >> 2 & 1)}
                cases.append({'p': 'B', 'kind': kind, 'b': b, 'm': m})
    for _ in range(args.random):
        ms = r.choice(SESSIONS)
        bs = ms if r.random() < 0.6 else r.choice(SESSIONS)
        mm = {'session': ms, 'doc': r.choice(COUNTERS), 'restore': r.choice(COUNTERS), 'share': r.choice(COUNTERS)}
        bb = {k: (v if r.random() < 0.7 else r.choice(COUNTERS)) for k, v in mm.items() if k != 'session'}
        bb['session'] = bs
        cases.append({'p': 'B', 'kind': r.choice([0, 1, 2, 2, 2, 2]), 'b': bb, 'm': mm})
    # mostlyChanged: the half boundary on both sides, both maxima, and the array length limit
    for a in range(0, 7):
        for rm in range(0, 7):
            for b in range(0, 13):
                for n in (0, 5, 6, 7, 12):
                    cases.append({'p': 'M', 'a': a, 'r': rm, 'b': b, 'n': n})
    big = 2**32 - 1
    for a, rm, b, n in [(big, 0, big, big), (big // 2 + 1, 0, big, 0), (big // 2, big // 2, big, big), (0, big, 0, big)]:
        cases.append({'p': 'M', 'a': a, 'r': rm, 'b': b, 'n': n})
    for _ in range(args.random):
        lim = r.choice([10, 1000, 2**32 - 1])
        cases.append({'p': 'M', 'a': r.randint(0, lim), 'r': r.randint(0, lim), 'b': r.randint(0, lim), 'n': r.randint(0, lim)})
    # takeoverBlocks: every op of the union, near misses of the open ones, and other words
    for op in ops + ['', 'List', 'opens', 'handoff', 'handoff-', 'download', 'handoff-start ', 'unknown', '열기']:
        cases.append({'p': 'T', 'op': op})
    for _ in range(args.random // 3):
        cases.append({'p': 'T', 'op': near(r.choice(ops), r)})
    # secondsLeft: period range edges and the second / period boundaries
    for period in (15, 16, 29, 30, 31, 60, 119, 120):
        for now in [0, 1, 999, 1000, 1001, period * 1000 - 1, period * 1000, period * 1000 + 999, 1_733_000_000_000,
                    1_733_000_000_999, 2**53 - 1, 2**53, 2**53 - 1000, 2**52 + 1]:
            cases.append({'p': 'S', 'period': period, 'now': now})
    for _ in range(args.random):
        top = r.choice([10**5, 2 * 10**12, 2**53])
        cases.append({'p': 'S', 'period': r.randint(15, 120), 'now': r.randint(0, top)})
    # rasterSide: the clamp, odd sides (halves after /2), near-halves, fractions, large sides
    for v in [0, 0.5, 1, 1.5, 2, 2.5, 3, 3.0000001, 2.9999999, 4, 5, 6, 7, 99, 100, 101, 0.9999999999999999,
              1.0000000000000002, 2.9999999999999996, 3.0000000000000004, -0.0, -1, -3, -4.5, -7, 1e12 + 1, 4503599627370495,
              4503599627370497, 123.456, 1919.5, 1920.0000001]:
        cases.append({'p': 'R', 'v': repr(float(v))})
    for _ in range(args.random):
        k = r.random()
        v = r.uniform(-10, 4000) if k < 0.6 else r.randint(-3, 5000) + r.choice([0.5, -0.5, 0, 1e-9, -1e-9]) if k < 0.9 else r.uniform(0, 1e12)
        cases.append({'p': 'R', 'v': repr(float(v))})
    return cases


def hx(s):
    return '-' if not s else s.encode().hex()


def harness_line(cs):
    p = cs['p']
    if p == 'B':
        b, m = cs['b'], cs['m']
        return ' '.join(['B', str(cs['kind']), hx(b['session']), str(b['doc']), str(b['restore']), str(b['share']),
                         hx(m['session']), str(m['doc']), str(m['restore']), str(m['share'])])
    if p == 'M':
        return f"M {cs['a']} {cs['r']} {cs['b']} {cs['n']}"
    if p == 'T':
        return f"T {hx(cs['op'])}"
    if p == 'S':
        return f"S {cs['period']} {cs['now']}"
    return f"R {cs['v']}"


def build(backend, src, tag):
    out = WORK / tag
    out.mkdir(exist_ok=True)
    built = g.compile_pruv('rs', str(src), str(out), backend, FLAGS)
    if built['rc']:
        return None, built['errors'] or built['stderr']
    extra = []
    if built['ll']:
        extra, err = g.build_llvm_objects(built['ll'], 'browser', str(out))
        if err:
            raise RuntimeError(err)
    harness = out / 'main.rs'
    harness.write_text((HERE / 'harness.rs').read_text().replace('@SOL@', built['rs'])
                       .replace('@HAND@', str(HERE / 'hand' / 'browser.rs')))
    exe = out / 'runner'
    p = subprocess.run([g.RUSTC, '-O', '--edition', '2021', str(harness), '-o', str(exe), *extra], capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-2000:])
    return exe, None


def judged_cases():
    lair, ops = lair_copy()
    cases = gen_cases(ops)
    (WORK / 'cases.json').write_text(json.dumps(cases))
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
    diffs, gaps = [], 0
    for cs, e, line in zip(cases, expect, got):
        h, s = line.split('|')
        ts, want = e.split('|')
        res = {'hand': h, 'pruv': s}
        for lane in lanes:
            if lane == 'pruv' and s == 'gap':      # rasterSide: LG-20 gap row, hand only
                gaps += 1
                continue
            if res[lane] != want:
                diffs.append((lane, cs, want, res[lane]))
    return (diffs, gaps), None


def run_cases(cases, expect):
    failed = False
    for _, backend in c.PAIRS:
        exe, err = build(backend, HERE / 'root.pruv', f'rs_{backend}')
        if err:
            print(f'rs/{backend}: compile/verify failed: {err}'); failed = True; continue
        res, err = compare(exe, cases, expect)
        if err:
            print(f'rs/{backend}: runner failed: {err}'); failed = True; continue
        diffs, gaps = res
        by, kinds = {}, {}
        for lane, cs, _, _ in diffs:
            by[f"{lane}:{cs['p']}"] = by.get(f"{lane}:{cs['p']}", 0) + 1
        for cs in cases:
            kinds[cs['p']] = kinds.get(cs['p'], 0) + 1
        print(f'rs/{backend}: {len(cases)} cases {kinds}, {len(diffs)} unexplained differences {by}; '
              f'Pruv gap cells (rasterSide, LG-20): {gaps}')
        for d in diffs[:10]:
            print('  DIFF', d)
        failed |= bool(diffs)
    return failed


# ---------------------------------------------------------------- mutants (q_mutants style: string edits of root.pruv)
MUTANTS = [
    ('session_skip', '      if !same(b.session_id, meta.session_id) {\n        return Some(DiffFallback::Session);\n      }\n', ''),
    ('doc_first', '      if !same(b.session_id, meta.session_id) {\n        return Some(DiffFallback::Session);\n      }\n      if b.doc != meta.doc {\n        return Some(DiffFallback::Doc);\n      }\n',
     '      if b.doc != meta.doc {\n        return Some(DiffFallback::Doc);\n      }\n      if !same(b.session_id, meta.session_id) {\n        return Some(DiffFallback::Session);\n      }\n'),
    ('share_vs_restore', '      if b.share_gen != meta.share_gen {', '      if b.share_gen != meta.restore_gen {'),
    ('over_none', '    BaseIn::Over => { return Some(DiffFallback::Limit); }', '    BaseIn::Over => { return Some(DiffFallback::NoBase); }'),
    ('same_len_only', '    if a[k] != b[k] {\n      return false;\n    }\n', ''),
    ('half_ge', '  return changed * 2 > lines;', '  return changed * 2 >= lines;'),
    ('lines_next_only', '  if base_lines > next_lines {\n    lines = base_lines;\n  }\n', ''),
    ('changed_added_only', '  let mut changed: i64 = removed;', '  let mut changed: i64 = 0;'),
    ('downloads_blocked', ' || same(op, "downloads")', ''),
    ('handoff_prefix', 'same(op, "handoff-end")', 'same(op, "handoff-en")'),
    ('seconds_ceil', '  let seconds: i64 = now_ms / 1000;', '  let seconds: i64 = (now_ms + 999) / 1000;'),
    ('seconds_zero', '  return period - seconds % period;', '  return (period - seconds % period) % period;'),
]


def run_mutants(cases, expect):
    src = (HERE / 'root.pruv').read_text()
    mdir = WORK / 'mutants'
    mdir.mkdir(exist_ok=True)
    (mdir / 'pruv.json').write_text((HERE / 'pruv.json').read_text())
    results = []
    global FLAGS
    for name, old, new in MUTANTS:
        assert src.count(old) == 1, name
        (mdir / 'root.pruv').write_text(src.replace(old, new))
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
                print(f"  {lane[:-5]:<12} n={n:<8} pruv {j['median_ns']:>12} hand {h['median_ns']:>12} "
                      f"ratio {j['median_ns'] / max(h['median_ns'], 1):6.3f} allocs {j['allocs_per_round']}/{h['allocs_per_round']}"
                      f"{'' if j['check'] == h['check'] else '  CHECK MISMATCH'}")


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
