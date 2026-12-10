"""LMAP-K runner: generated cases (boundaries + random) judged by Node on the Lair sources at 657ef63e, hand Rust and
Pruv compared on rs/rust and rs/llvm; mutants of root.pruv; a small perf cell (M/L) against hand.
usage: run.py [--only cases|mutants|perf] [--seed N] [--random N] [--rounds N] [--lair-copy DIR]"""
import os
import sys
sys.dont_write_bytecode = True
import argparse, importlib.util, json, random, shutil, subprocess
from pathlib import Path
HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
LAIR = Path(os.environ.get('LAIR_REPO', str(Path.home() / 'Projects/lair')))
LAIR_COMMIT = '657ef63e'
LAIR_FILES = ['src/backend/first-run-route.ts', 'src/backend/schedules.ts', 'src/backend/recovery-turn.ts',
              'src/backend/codex-home.ts', 'src/backend/budget-ref.ts']
spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
c = importlib.util.module_from_spec(spec); spec.loader.exec_module(c)

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['cases', 'mutants', 'perf'])
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=3000)
ap.add_argument('--rounds', type=int, default=9)
ap.add_argument('--sizes', default='10000,1000000', help='perf n for the M and L cells')
ap.add_argument('--lair-copy', help='a folder holding the five LAIR_FILES at LAIR_COMMIT (for lanes without the Lair repo)')
args = ap.parse_args()

WORK.mkdir(exist_ok=True)
g, run = c.configure(WORK)
FLAGS = ['--manifest', str(HERE / 'pruv.json')]
M = '__missing__'          # a key that is not in the record (judge.mjs drops it); None is a written JSON null


# ---------------------------------------------------------------- cases
def lair_copy():
    """The five files as of LAIR_COMMIT (git show, or --lair-copy); judge.mjs cuts the six functions out of them."""
    dst = WORK / 'lair'
    if dst.exists():
        shutil.rmtree(dst)
    for f in LAIR_FILES:
        if args.lair_copy:
            text = (Path(args.lair_copy) / f).read_text()
        else:
            p = subprocess.run(['git', '-C', str(LAIR), 'show', f'{LAIR_COMMIT}:{f}'], capture_output=True, text=True, check=True)
            text = p.stdout
        (dst / f).parent.mkdir(parents=True, exist_ok=True)
        (dst / f).write_text(text)
    return dst


ROUTES = [M, None, 'local', 'remote']
ROOTS = [M, None, '', '/Users/x/project']
FIRSTS = [M, None, {'sessionId': 's', 'turnId': 't'}]
MAXES = [M, 1, 2, 3, 7, 998, 999]
STARTED = [M, 0, 1, 2, 3, 6, 7, 8, 997, 998, 999, 1000]
KINDS = ['resume', 'limit-wait', 'fallback', 'overload', 'account']
ONLIMIT = ['stop', 'wait', 'fallback']
STORES = [M, None, 'keyring', 'ephemeral', 'file', 'auto', 'Keyring', 'KEYRING', 'keyring ', ' keyring', 'keyrin',
          'keyringg', 'ephemera', 'ephemerall', 'Ephemeral', 'file ', ' file', 'fil', 'files', 'File', '', 'null',
          'undefined', 'keyring\u0000', '파일', 'kéyring', 'ephemeral\nfile']
IDS = ['', 's', 'sess-0001', 'sess-0001 ', 'sess-0002', 'Sess-0001', 'sess-000', '예산', '예산1', 'budget-main', 'budget-mail']


def first_case(r):
    return {'p': 'F', 'route': r.choice(ROUTES), 'step': r.randint(-2, 6), 'trustedRoot': r.choice(ROOTS),
            'firstRequest': r.choice(FIRSTS)}


def runs_case(r):
    k = r.random()
    stop = M if k < 0.15 else {'maxRuns': M} if k < 0.3 else {'maxRuns': r.choice(MAXES[1:]) if r.random() < 0.5 else r.randint(1, 999)}
    s = r.random()
    started = M if s < 0.2 else (stop['maxRuns'] + r.randint(-1, 1) if isinstance(stop, dict) and stop['maxRuns'] != M
                                 and s < 0.6 else r.randint(0, 1000))
    return {'p': 'N', 'stop': stop, 'startedRuns': max(started, 0) if started != M else M}


def budget_case(r):
    ref = lambda: M if r.random() < 0.15 else [r.choice(IDS), r.choice(IDS)]
    a = ref()
    b = list(a) if a != M and r.random() < 0.4 else ref()
    if b != M and r.random() < 0.3:          # near misses on one side
        b[r.randint(0, 1)] = r.choice(IDS)
    return {'p': 'B', 'a': a, 'b': b}


def gen_cases():
    r = random.Random(args.seed)
    cases = []
    # firstRunRoute: every route field shape (missing, null, each route) against every step and presence shape
    for route in ROUTES:
        for step in range(-1, 6):
            for root in ROOTS:
                for first in FIRSTS:
                    cases.append({'p': 'F', 'route': route, 'step': step, 'trustedRoot': root, 'firstRequest': first})
    # runsReached: stop missing, maxRuns missing, every limit against every count
    for mx in MAXES:
        for st in STARTED:
            cases.append({'p': 'N', 'stop': {'maxRuns': mx}, 'startedRuns': st})
            if mx == M:
                cases.append({'p': 'N', 'stop': M, 'startedRuns': st})
    # recoveryAllowed: the whole table
    for kind in KINDS:
        for ar in (False, True):
            for ol in ONLIMIT:
                for of in (False, True):
                    cases.append({'p': 'R', 'kind': kind, 'autoResume': ar, 'onLimit': ol, 'overloadFallback': of})
    # codex stores: missing, null, the four words and near misses
    for s in STORES:
        cases.append({'p': 'C', 'store': s})
    # sameBudgetRef: presence shapes, equal pairs, one-side near misses
    for a in [M, ['s', 'b'], ['', '']]:
        for b in [M, ['s', 'b'], ['s', 'b '], ['s ', 'b'], ['', ''], ['b', 's']]:
            cases.append({'p': 'B', 'a': a, 'b': b})
    for _ in range(args.random):
        cases.append(first_case(r))
        cases.append(runs_case(r))
        cases.append(budget_case(r))
    return cases


def hx(s):
    return '-' if not s else s.encode().hex()


def harness_line(cs):
    p = cs['p']
    if p == 'F':
        code = 0 if cs['route'] == M else 1 if cs['route'] is None else 2
        return ' '.join(['F', str(code), str(int(cs['route'] == 'remote')), str(cs['step']),
                         str(int(cs['trustedRoot'] != M)), str(int(cs['firstRequest'] != M))])
    if p == 'N':
        mx = M if cs['stop'] == M else cs['stop']['maxRuns']
        st = cs['startedRuns']
        return ' '.join(['N', str(int(mx != M)), str(0 if mx == M else mx), str(int(st != M)), str(0 if st == M else st)])
    if p == 'R':
        return ' '.join(['R', str(KINDS.index(cs['kind'])), str(int(cs['autoResume'])), str(ONLIMIT.index(cs['onLimit'])),
                         str(int(cs['overloadFallback']))])
    if p == 'C':
        s = cs['store']
        return ' '.join(['C', str(0 if s == M else 1 if s is None else 2), hx('' if s in (M, None) else s)])
    a, b = cs['a'], cs['b']
    side = lambda x: ['0', '-', '-'] if x == M else ['1', hx(x[0]), hx(x[1])]
    return ' '.join(['B', *side(a), *side(b)])


def build(backend, src, tag):
    out = WORK / tag
    out.mkdir(exist_ok=True)
    built = g.compile_pruv('rs', str(src), str(out), backend, FLAGS)
    if built['rc']:
        return None, built['errors'] or built['stderr']
    extra = []
    if built['ll']:
        extra, err = g.build_llvm_objects(built['ll'], 'policy', str(out))
        if err:
            raise RuntimeError(err)
    harness = out / 'main.rs'
    harness.write_text((HERE / 'harness.rs').read_text().replace('@SOL@', built['rs'])
                       .replace('@HAND@', str(HERE / 'hand' / 'policy.rs')))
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
        ts, want = e.split('|')
        if ts != want:                    # judge.mjs has no spec override; a difference here is a judge bug
            kd['spec'] = kd.get('spec', 0) + 1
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
        print(f'rs/{backend}: {len(cases)} cases, {len(diffs)} unexplained differences {by}; known differences judged by '
              f'spec: {kd}')
        for d in diffs[:10]:
            print('  DIFF', d)
        failed |= bool(diffs)
    return failed


# ---------------------------------------------------------------- mutants (q_mutants style: string edits of root.pruv)
MUTANTS = [
    ('null_guessed', 'RouteField::Null => { return None; }', 'RouteField::Null => {}'),
    ('step_ge', '  if step > 1 || has_trusted_root', '  if step >= 1 || has_trusted_root'),
    ('started_gt', '      return started >= limit;', '      return started > limit;'),
    ('started_one', '      let mut started: i64 = 0;', '      let mut started: i64 = 1;'),
    ('account_false', 'RecoveryKind::Account => { return true; }', 'RecoveryKind::Account => { return false; }'),
    ('managed_null_open', 'StoreField::Null => { return true; }', 'StoreField::Null => { return false; }'),
    ('ephemeral_dropped', 'return same(s, "keyring") || same(s, "ephemeral");', 'return same(s, "keyring");'),
    ('budget_session_only', 'return same(x.session_id, y.session_id) && same(x.budget_id, y.budget_id);',
     'return same(x.session_id, y.session_id);'),
    # driver edits sit outside the contracts: only the judged cases can catch them
    ('driver_overload', ' else if kind == 3 { k = RecoveryKind::Overload; }', ''),
    ('driver_store_code', '  if codex_store_blocked(f) {\n    v = 10;', '  if codex_store_blocked(f) {\n    v = 1;'),
    ('driver_trusted', '  match first_run_route(route_field(code, route), step, has_trusted_root, has_first_request) {',
     '  match first_run_route(route_field(code, route), step, has_first_request, has_first_request) {'),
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
