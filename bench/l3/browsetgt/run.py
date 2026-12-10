"""LMAP-DM runner: generated cases (boundaries + random) judged by Node on Lair src/backend/browser-target.ts at 2b94c19e,
hand Rust and Pruv compared on rs/rust and rs/llvm; mutants of root.pruv; the fn structure against hand; a smoke perf
cell (M/L entries) against hand.
usage: run.py [--only cases|mutants|structure|perf] [--seed N] [--random N] [--rounds N] [--lair-copy DIR]"""
import os
import sys
sys.dont_write_bytecode = True
import argparse, importlib.util, json, random, re, subprocess
from pathlib import Path
HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
LAIR = Path(os.environ.get('LAIR_REPO', str(Path.home() / 'Projects/lair')))
LAIR_COMMIT = '2b94c19e'
LAIR_FILES = ['src/backend/browser-target.ts']
spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
c = importlib.util.module_from_spec(spec); spec.loader.exec_module(c)

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['cases', 'mutants', 'structure', 'perf'])
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=3000)
ap.add_argument('--rounds', type=int, default=9)
ap.add_argument('--sizes', default='1000,100000', help='entries in the M and L perf cells')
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


# Path parts: ASCII, Hangul (3 bytes, 1 unit), emoji (4 bytes, 2 units), Latin-1 (2 bytes, 1 unit).
PARTS = ['a', 'src', 'Users', 'lair', '프로젝트', '가', '😀', '🎉x', 'é', 'ß', '/', '.', ' ', '데이터']
VIA = [(0, 1, 0), (1, 1, 0), (1, 1, 1), (1, 1, 2), (2, 1, 0), (2, 1, 1), (3, 1, 0), (3, 1, 1), (3, 1, 2), (3, 2, 0), (3, 2, 1)]
OTHER = ['open', 'read', 'click', 'screenshot', 'close', 'downloads', 'fill-login', 'evaluate', 'devtools']


def rpath(r, lo=0, hi=8):
    return ''.join(r.choice(PARTS) for _ in range(r.randint(lo, hi)))


def sv(via, root_via, rr):
    return {'via': via, 'rootVia': root_via, 'rr': rr}


def gen_cases():
    r = random.Random(args.seed)
    cases = [{'k': 's', **sv(*v)} for v in VIA]
    for v in VIA:
        for op in (0, 1, 2):
            for cand in (True, False, 'absent', 1, 'true'):
                for port in (None, 0, 3000):
                    cases.append({'k': 'x', 'op': op, 'other': OTHER[(op + len(cases)) % len(OTHER)], 'cand': cand,
                                  'port': port, **sv(*v)})
    # Views: [removed, outOfRoot, copy, within, dir]. Ties in units with different byte lengths, and longer in bytes
    # but shorter in units.
    W = lambda *vs: {'k': 'w', 'views': [list(v) for v in vs]}
    cases += [
        W(), W([0, 0, 0, 1, '']), W([0, 0, 0, 0, '/a']), W([1, 0, 0, 1, '/a']), W([0, 1, 0, 1, '/a']), W([0, 0, 1, 1, '/a']),
        W([0, 0, 0, 1, '/a'], [0, 0, 0, 1, '/b']), W([0, 0, 0, 1, '/a'], [0, 0, 0, 1, '/ab']),
        W([0, 0, 0, 1, '/가'], [0, 0, 0, 1, '/a']), W([0, 0, 0, 1, '/가가'], [0, 0, 0, 1, '/abc']),
        W([0, 0, 0, 1, '/😀'], [0, 0, 0, 1, '/ab']), W([0, 0, 0, 1, '/😀'], [0, 0, 0, 1, '/abc']),
        W([0, 0, 0, 1, '/é'], [0, 0, 0, 1, '/ab']), W([0, 0, 0, 1, '/aaaa'], [0, 0, 0, 1, '/😀😀']),
        W([1, 0, 0, 1, '/longest'], [0, 0, 0, 1, '/a']), W([0, 0, 0, 1, '/a'], [0, 0, 1, 1, '/longest'], [0, 0, 0, 1, '/b']),
        W([0, 0, 0, 1, '/same'], [0, 0, 0, 1, '/same']), W([0, 0, 0, 0, '/same'], [0, 0, 0, 1, '/same']),
        W([1, 1, 1, 1, '/x'], [1, 1, 1, 0, '/y']),
    ]
    D = lambda *ps: {'k': 'd', 'projects': [list(p) for p in ps]}
    cases += [
        D(), D([1, '']), D([0, '/a']), D([1, '/a'], [1, '/b']), D([1, '/a'], [1, '/ab']), D([1, '/ab'], [1, '/a']),
        D([0, '/abc'], [1, '/a']), D([1, '/가'], [1, '/a']), D([1, '/😀'], [1, '/ab']), D([1, '/ab'], [1, '/😀']),
        D([1, '/😀'], [1, '/abc']), D([1, '/가가가'], [1, '/abcd']), D([0, '/x'], [0, '/y']), D([1, ''], [1, '/']),
    ]
    for _ in range(args.random):
        k = r.random()
        if k < 0.1:
            cases.append({'k': 's', **sv(*r.choice(VIA))})
        elif k < 0.3:
            op = r.randrange(3)
            cases.append({'k': 'x', 'op': op, 'other': r.choice(OTHER), 'cand': r.choice([True, False, 'absent', 1]),
                          'port': r.choice([None, 0, r.randrange(1, 65536)]), **sv(*r.choice(VIA))})
        elif k < 0.65:
            pool = [rpath(r) for _ in range(r.randint(1, 6))]
            cases.append({'k': 'w', 'views': [[int(r.random() < 0.15), int(r.random() < 0.15), int(r.random() < 0.15),
                                                int(r.random() < 0.75), r.choice(pool)] for _ in range(r.randint(0, 12))]})
        else:
            seen, ps = set(), []
            for _ in range(r.randint(0, 12)):
                p = rpath(r)
                if p not in seen:
                    seen.add(p)
                    ps.append([int(r.random() < 0.7), p])
            cases.append({'k': 'd', 'projects': ps})
    return cases


def build(backend, src, tag, manifest):
    out = WORK / tag
    out.mkdir(exist_ok=True)
    built = g.compile_pruv('rs', str(src), str(out), backend, ['--manifest', str(manifest)])
    if built['rc']:
        return None, built['errors'] or built['stderr']
    extra = []
    if built['ll']:
        extra, err = g.build_llvm_objects(built['ll'], 'browsetgt', str(out))
        if err:
            raise RuntimeError(err)
    harness = out / 'main.rs'
    harness.write_text((HERE / 'harness.rs').read_text().replace('@SOL@', built['rs'])
                       .replace('@HAND@', str(HERE / 'hand' / 'browsetgt.rs')))
    exe = out / 'runner'
    p = subprocess.run([g.RUSTC, '-O', '--edition', '2021', str(harness), '-o', str(exe), *extra], capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-2000:])
    return exe, None


def build_backend(backend):
    return build(backend, HERE / 'root.pruv', f'rs_{backend}', HERE / 'pruv.json')


def compare(exe, expect, lanes=('hand', 'pruv')):
    p = subprocess.run([str(exe), 'cases', str(WORK / 'cases.txt')], capture_output=True, text=True, timeout=600)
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
    print(f'judge: {pieces} pieces, {lines} lines, each a run of lines of the Lair copy at {LAIR_COMMIT}')
    p = subprocess.run(['node', str(HERE / 'judge.mjs'), str(lair), str(WORK / 'cases.json')], capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-2000:])
    rows = [x.split('\t') for x in p.stdout.splitlines()]
    assert len(rows) == len(cases), (len(rows), len(cases))
    (WORK / 'cases.txt').write_text('\n'.join(r[1] for r in rows) + '\n')
    expect = [r[0] for r in rows]
    kinds = {}
    for case, e in zip(cases, expect):
        key = case['k'] + ':' + ('-1' if e == '-1' else e if case['k'] in 'sx' else 'i')
        kinds[key] = kinds.get(key, 0) + 1
    print(f'judge: {len(cases)} cases, answers {dict(sorted(kinds.items()))}; no known differences (spec = Lair)')
    return cases, expect


def show_err(err):
    for e in (err if isinstance(err, list) else [err]):
        print('  ', json.dumps(e)[:400] if not isinstance(e, dict) else
              f"{e.get('line')} {e.get('code')} {e.get('message', '')[:110]} {json.dumps(e.get('counterexample', {}))[:240]}")


def run_cases(cases, expect):
    failed = False
    for _, backend in c.PAIRS:
        exe, err = build_backend(backend)
        if err:
            print(f'rs/{backend}: compile/verify failed:'); failed = True; show_err(err); continue
        diffs, err = compare(exe, expect)
        if err:
            print(f'rs/{backend}: runner failed: {err}'); failed = True; continue
        by = {}
        for d in diffs:
            by[d[0]] = by.get(d[0], 0) + 1
        print(f'rs/{backend}: {len(cases)} cases, {len(diffs)} unexplained differences {by} (ports judged against Lair)')
        for d in diffs[:12]:
            print('  DIFF', d, json.dumps(cases[d[1]], ensure_ascii=False)[:240])
        failed |= bool(diffs)
    return failed


# ---------------------------------------------------------------- mutants (string edits of root.pruv)
MUTANTS = [
    ('root_ignored', [('  if via == 3 {\n    root = root_via;', '  if via == 4 {\n    root = root_via;', 1)]),
    ('remote_run_ignored', [('  return root == 2 || (root == 1 && root_remote_run != 0);', '  return root == 2;', 1)]),
    ('local_is_remote', [('  return root == 2 || (root == 1 && root_remote_run != 0);', '  return root == 2 || root == 1;', 1)]),
    ('sent_from_any_op', [('  if op == 2 && via != 0 {', '  if via != 0 {', 1)]),
    ('sent_from_absent', [('  if op == 2 && via != 0 {', '  if op == 2 {', 1)]),
    ('port_no_candidates', [('  if op == 1 && candidates_true != 0 && port_present != 0 {', '  if op == 1 && port_present != 0 {', 1)]),
    ('bytes_not_units', [('  if c >= 240 {\n    return 2;', '  if c >= 240 {\n    return 1;', 1), ('  if c >= 128 && c < 192 {\n    return 0;', '  if c >= 128 && c < 192 {\n    return 1;', 1)]),
    ('emoji_one_unit', [('  if c >= 240 {\n    return 2;', '  if c >= 240 {\n    return 1;', 1)]),
    ('last_wins_tie', [('      if best < 0 || u > best_units {', '      if best < 0 || u >= best_units {', 2)]),
    ('shortest', [('      if best < 0 || u > best_units {', '      if best < 0 || u < best_units {', 2)]),
    ('copy_ok', [(' && is_copy[i] == 0 && within_folder[i] != 0 {', ' && within_folder[i] != 0 {', 1)]),
    ('removed_ok', [('    if removed[i] == 0 && out_of_root[i] == 0', '    if out_of_root[i] == 0', 1)]),
    ('within_ignored', [('    if within[i] != 0 {\n', '    if true {\n', 1)]),
    ('always_none', [('  return best;\n}\n\n// deepest', '  return -1;\n}\n\n// deepest', 1)]),
]


def run_mutants(cases, expect):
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
    return any(r['status'] == 'SURVIVED' for r in results)


# ---------------------------------------------------------------- structure (fn names and order against hand)
def run_structure():
    pruv = re.findall(r'^(?:pub )?fn (\w+)', (HERE / 'root.pruv').read_text(), re.M)
    hand = re.findall(r'^(?:pub )?fn (\w+)', (HERE / 'hand' / 'browsetgt.rs').read_text(), re.M)
    pub_p = re.findall(r'^pub fn (\w+)', (HERE / 'root.pruv').read_text(), re.M)
    pub_h = re.findall(r'^pub fn (\w+)', (HERE / 'hand' / 'browsetgt.rs').read_text(), re.M)
    same = pruv == hand and pub_p == pub_h
    print(f'structure: {len(pruv)} fns, {len(pub_p)} pub; diff vs hand = {0 if same else 1}'
          + ('' if same else f'\n  pruv {pruv} {pub_p}\n  hand {hand} {pub_h}'))
    return not same


# ---------------------------------------------------------------- perf (smoke only)
def run_perf():
    for _, backend in c.PAIRS:
        exe, err = build_backend(backend)
        if err:
            print(f'rs/{backend}: off ({json.dumps(err)[:160]})'); continue
        rows = {}
        for n in args.sizes.split(','):
            p = subprocess.run([str(exe), 'perf', str(args.rounds), n], capture_output=True, text=True, timeout=1800)
            if p.returncode:
                print(f'rs/{backend}: perf failed {p.stderr[-500:]}'); break
            for line in p.stdout.splitlines():
                j = json.loads(line)
                rows[(j['lane'], j['n'])] = j
        print(f'\nrs/{backend} perf, smoke, loaded (median ns over {args.rounds} rounds; one round = about 10^6 entries visited, extras = 10^6 calls; ratio = Pruv / hand)')
        for (lane, n), j in sorted(rows.items(), key=lambda kv: (kv[0][1], kv[0][0])):
            if lane.endswith('_pruv'):
                h = rows[(lane[:-5] + '_hand', n)]
                ok = 'same' if j['check'] == h['check'] else 'CHECK DIFFERS'
                print(f"  {lane[:-5]:<6} entries={n:<7} pruv {j['median_ns']:>12} hand {h['median_ns']:>12} "
                      f"ratio {j['median_ns'] / max(h['median_ns'], 1):6.3f} allocs {j['allocs_per_round']}/{h['allocs_per_round']} {ok}")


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
