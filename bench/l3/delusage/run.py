"""LMAP-FD runner: generated cases (single turns, single delegations and whole sessions over every mode / status /
attempt / prior-usage / account / role / canceled-row / compaction mix, boundaries + random) judged by Node on the Lair
source at 67a8cfa4, hand Rust and Pruv compared on rs/rust and rs/llvm (every entry runs on both); mutants of
root.pruv; a smoke perf cell of usage_sum (L 100,000 rows), cost_sum (L 100,000 rows) and group_slots (M 1,000
sessions of 200 turns) against hand.
usage: run.py [--only cases|mutants|perf] [--seed N] [--random N] [--rounds N] [--lair-copy DIR]"""
import sys
sys.dont_write_bytecode = True
import argparse, hashlib, importlib.util, json, math, os, random, re, shutil, subprocess
from pathlib import Path
HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
LIB = HERE.parent / 'lib'
LAIR = Path('/Users/spica4345/Projects/lair')
LAIR_COMMIT = '67a8cfa4'
spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
c = importlib.util.module_from_spec(spec); spec.loader.exec_module(c)
LANES = c.PAIRS

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['cases', 'mutants', 'perf'])
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=20000, help='random sessions (U); delegations (T) and turns (R) as many')
ap.add_argument('--rounds', type=int, default=9)
ap.add_argument('--lair-copy', help='a folder holding the four src/ files at LAIR_COMMIT (lanes without the Lair repo)')
args = ap.parse_args()

WORK.mkdir(exist_ok=True)
g, run = c.configure(WORK)
ROOT, HAND = HERE / 'root.pruv', HERE / 'hand/delusage.rs'

# The exact source lines judged, in order: (path, first line, last line, sha256[:16] of the lines at LAIR_COMMIT).
# usage.ts 8-146 (UsageExecution .. usageOf; 1-7 are the imports), delegation-write.ts 905-909 (LIVE, attemptLive,
# attemptAccount), records.ts 4 (copiedTurn), requests/common.ts 13 (RUNNING).
PIECES = [
    ('src/logic/records.ts', 4, 4, '57a863a70333718b'),
    ('src/backend/requests/common.ts', 13, 13, '8ddb576739102fbc'),
    ('src/backend/delegation-write.ts', 905, 909, '926e631fb131d7cb'),
    ('src/backend/delegation/usage.ts', 8, 146, '733b5cd77fd50f3d'),
]
HEADER = 'type TurnStatus = string;\n'
# spec.ts: the port's rule. KD-1: costs are micro-dollars, each input rounded once (`Math.round(c * 1e6)`) and summed
# exactly; TS rounds the f64 sum after every add.
ROUND = '(Math.round((A) * 1e6) + Math.round((B) * 1e6)) / 1e6'
SPEC_EDITS = [
    ('Math.round(((row.costUsd ?? 0) + execution.costUsd) * 1e6) / 1e6',
     ROUND.replace('A', 'row.costUsd ?? 0').replace('B', 'execution.costUsd'), 1),
    ('Math.round(((row.costUsd ?? 0) + turn.costUsd) * 1e6) / 1e6',
     ROUND.replace('A', 'row.costUsd ?? 0').replace('B', 'turn.costUsd'), 1),
    ('Math.round(((row.costUsd ?? 0) + line.costUsd) * 1e6) / 1e6',
     ROUND.replace('A', 'row.costUsd ?? 0').replace('B', 'line.costUsd'), 1),
    ('Math.round(((summaries.costUsd ?? 0) + item.costUsd) * 1e6) / 1e6',
     ROUND.replace('A', 'summaries.costUsd ?? 0').replace('B', 'item.costUsd'), 1),
]


def source_text(path):
    if args.lair_copy:
        return (Path(args.lair_copy) / path).read_text()
    return subprocess.run(['git', '-C', str(LAIR), 'show', f'{LAIR_COMMIT}:{path}'], capture_output=True, text=True,
                          check=True).stdout


def lair_copy():
    """lair.ts (type stub + the judged lines as of LAIR_COMMIT), spec.ts (lair.ts + SPEC_EDITS)"""
    dst = WORK / 'lair'
    if dst.exists():
        shutil.rmtree(dst)
    dst.mkdir()
    parts = []
    for path, a, b, h in PIECES:
        w = '\n'.join(source_text(path).split('\n')[a - 1:b])
        assert hashlib.sha256(w.encode()).hexdigest()[:16] == h, (path, a, b)
        parts.append(w)
    print(f'source: {sum(b - a + 1 for _, a, b, _ in PIECES)} lines in {len(PIECES)} pieces match {LAIR_COMMIT}')
    s = HEADER + '\n'.join(parts) + '\n'
    (dst / 'lair.ts').write_text(s)
    for old, new, k in SPEC_EDITS:
        assert s.count(old) == k, old
        s = s.replace(old, new)
    (dst / 'spec.ts').write_text(s)
    return dst


# ---------------------------------------------------------------- cases
ENGINES = ['claude', 'codex', 'grok', 'agy', 'kiro']
ROLES = ['research', 'implement', 'review']
STATUSES = ['running', 'completed', 'failed', 'timeout', 'stopped', 'interrupted', 'unknown', 'preparing']
TURN_STATUSES = ['running', 'waiting-approval', 'stopping', 'completed', 'failed', 'interrupted', 'unknown']
ACC_IDS = ['acc_1', 'acc_2', '', 'é계정\U0001F600']


def cost(r):
    k = r.random()
    if k < 0.1:
        return 0
    if k < 0.6:
        return round(r.random() * r.choice([0.01, 1, 50]), 6)
    return round(r.random() * r.choice([0.01, 1, 50]), 9)


def usage(r):
    k = r.random()
    if k < 0.3:
        return None if r.random() < 0.5 else 'absent'
    u = {'inputTokens': r.randint(0, 200000), 'outputTokens': r.randint(0, 50000)}
    if r.random() < 0.7:
        u['cachedInputTokens'] = r.randint(0, 100000)
    if r.random() < 0.5:
        u['cacheWriteTokens'] = r.randint(0, 30000)
    return u


def account(r):
    return {'id': r.choice(ACC_IDS), 'name': r.choice(['기본', 'Codex 2', '', 'n'])}


def execution(r, fields=True):
    e = {}
    if r.random() < 0.85:
        e['engine'] = r.choice(ENGINES)
    if r.random() < 0.6:
        e['account'] = account(r)
    u = usage(r)
    if u != 'absent':
        e['usage'] = u
    if r.random() < 0.6:
        e['costUsd'] = cost(r)
    return e


def attempt(r):
    a = {'id': 'a', 'status': r.choice(STATUSES)}
    a.update(execution(r))
    if r.random() < 0.4:
        a['workerStarted'] = r.choice([True, False])
    if r.random() < 0.3:
        a['engineModels'] = r.choice([[], ['m'], ['m', 'n']])
    if r.random() < 0.3:
        a['priorUsage'] = [execution(r) for _ in range(r.randint(0, 3))]
    if r.random() < 0.3:
        a['defaultAccount'] = r.choice([True, False])
    return a


def delegation(r):
    d = {'id': 'd', 'status': r.choice(STATUSES[:7] + ['running', 'completed'])}
    mode = r.choice(['command', 'write', 'write', 'research', 'generate', 'check', None])
    if mode:
        d['mode'] = mode
    d.update(execution(r))
    if r.random() < 0.7:
        d['role'] = r.choice(ROLES)
    if r.random() < 0.4:
        d['priorUsage'] = [execution(r) for _ in range(r.randint(0, 3))]
    if mode == 'write' and r.random() < 0.9 or r.random() < 0.05:
        d['write'] = {'attempts': [attempt(r) for _ in range(r.randint(0, 4))]}
    return d


def turn(r):
    t = {'status': r.choice(TURN_STATUSES + ['completed'] * 4)}
    if r.random() < 0.08:
        t['copiedFrom'] = r.choice(['s1', ''])
    if r.random() < 0.06:
        t['imported'] = r.choice([True, False])
    if r.random() < 0.9:
        t['execution'] = {'engine': r.choice(ENGINES)} if r.random() < 0.95 else {}
    if r.random() < 0.08:
        t['dispatch'] = r.choice(['pending', 'sent'])
    if r.random() < 0.08:
        t['interruption'] = r.choice(['app-exit', 'user'])
    u = usage(r)
    if u != 'absent':
        t['usage'] = u
    if r.random() < 0.6:
        t['costUsd'] = cost(r)
    return t


def saved_row(r):
    s = {'engine': r.choice(ENGINES), 'requests': r.randint(0, 9), 'known': r.randint(0, 9),
         'inputTokens': r.randint(0, 100000), 'cachedInputTokens': r.randint(0, 1000), 'outputTokens': r.randint(0, 1000)}
    if r.random() < 0.6:
        s['costUsd'] = cost(r)
    if r.random() < 0.6:
        s['costKnown'] = r.randint(0, 9)
    return s


def compaction(r):
    k = {'kind': r.choice(['summary', 'summary', 'compact', 'restart']), 'status': r.choice(['completed', 'completed', 'failed', 'running'])}
    if r.random() < 0.3:
        k['restart'] = {}
        if r.random() < 0.5:
            k['restart']['reusedId'] = r.choice(['x', ''])
        if r.random() < 0.5:
            k['restart']['newWork'] = r.choice([True, False])
    u = usage(r)
    if u != 'absent':
        k['usage'] = u
    if r.random() < 0.6:
        k['costUsd'] = cost(r)
    return k


def session(r, big=False):
    s = {'turns': [turn(r) for _ in range(r.randint(0, 40 if big else 8))]}
    if r.random() < 0.3:
        s['canceledUsage'] = [saved_row(r) for _ in range(r.randint(0, 4))]
    if r.random() < 0.8:
        s['delegations'] = [delegation(r) for _ in range(r.randint(0, 20 if big else 5))]
    if r.random() < 0.6:
        s['compactions'] = [compaction(r) for _ in range(r.randint(0, 5))]
    return s


def gen_cases():
    r = random.Random(args.seed)
    cases = [{'p': 'T', 'd': {'id': 'd', 'status': 'completed', 'mode': 'command', 'costUsd': 1}},
             {'p': 'T', 'd': {'id': 'd', 'status': 'running', 'mode': 'research'}},
             {'p': 'T', 'd': {'id': 'd', 'status': 'completed', 'mode': 'write'}},
             {'p': 'U', 's': {'turns': []}}]
    for st in TURN_STATUSES:
        cases.append({'p': 'R', 't': {'status': st, 'execution': {'engine': 'codex'}, 'usage': {'inputTokens': 1, 'outputTokens': 2}, 'costUsd': 0.000001}})
    for st in STATUSES:
        for flag in ('workerStarted', 'usage', 'costUsd', 'engineModels', None):
            a = {'id': 'a', 'status': st, 'engine': 'grok'}
            if flag == 'usage':
                a['usage'] = {'inputTokens': 3, 'outputTokens': 4}
            elif flag == 'costUsd':
                a['costUsd'] = 0
            elif flag == 'engineModels':
                a['engineModels'] = ['m']
            elif flag:
                a['workerStarted'] = True
            cases.append({'p': 'T', 'd': {'id': 'd', 'status': 'completed', 'mode': 'write', 'write': {'attempts': [a]}}})
    cases += [{'p': 'R', 't': turn(r)} for _ in range(args.random)]
    cases += [{'p': 'T', 'd': delegation(r)} for _ in range(args.random)]
    cases += [{'p': 'U', 's': session(r)} for _ in range(args.random)]
    cases += [{'p': 'U', 's': session(r, True)} for _ in range(args.random // 20)]
    return cases


# ---------------------------------------------------------------- harness encoding (README "Entries")
ENGINE_CODE = {e: i for i, e in enumerate(ENGINES)}
ROLE_CODE = {**{x: i for i, x in enumerate(ROLES)}, 'none': len(ROLES)}
STATUS_CODE = {s: i for i, s in enumerate(STATUSES)}
TURN_CODE = {s: i for i, s in enumerate(TURN_STATUSES)}
MODE_CODE = {'write': 1, 'command': 2}


def hx(s):
    return s.encode('utf-8').hex() or '-'


def js_round(x):
    f = math.floor(x)
    return f + 1 if x - f >= 0.5 else f


def b(v):
    return '1' if v else '0'


def usage_tokens(u):
    """usage present, input, cached, output, cw present, cw (host reads `usage?`, `?? 0`)"""
    if not u:
        return ['0', '0', '0', '0', '0', '0']
    return ['1', str(u['inputTokens']), str(u.get('cachedInputTokens', 0)), str(u['outputTokens']),
            b('cacheWriteTokens' in u), str(u.get('cacheWriteTokens', 0))]


def cost_tokens(x):
    return ['1', str(js_round(x['costUsd'] * 1e6))] if 'costUsd' in x else ['0', '0']


def exec_tokens(e, acc='own'):
    a = e.get('account') if acc == 'own' else acc
    return [b('engine' in e), str(ENGINE_CODE.get(e.get('engine'), 0)), b(a), hx(a['id']) if a else '-',
            hx(a['name']) if a else '-', *usage_tokens(e.get('usage')), *cost_tokens(e)]


def attempt_account(d, a):
    """delegation-write.ts attemptAccount (not ported: the host's answer)"""
    if 'account' in a and a['account'] is not None:
        return a['account']
    return None if (a.get('defaultAccount') or a.get('priorUsage')) else d.get('account')


def deleg_tokens(d):
    mode = d.get('mode')
    t = [str(MODE_CODE.get(mode, 0)), str(STATUS_CODE[d['status']]), str(ROLE_CODE[d.get('role') or 'none'])]
    pri = d.get('priorUsage') or []
    t += [str(len(pri))] + [x for e in pri for x in exec_tokens(e)] + exec_tokens(d)
    atts = (d.get('write') or {}).get('attempts', []) if mode == 'write' else []
    t.append(str(len(atts)))
    for a in atts:
        ap = a.get('priorUsage') or []
        t += [str(STATUS_CODE[a['status']]), b(a.get('workerStarted')), str(len(a.get('engineModels') or [])),
              str(len(ap))] + [x for e in ap for x in exec_tokens(e)] + exec_tokens(a, attempt_account(d, a))
    return t


def turn_tokens(t):
    ex = t.get('execution') or {}
    return [b(t.get('copiedFrom')), b(t.get('imported')), b(ex.get('engine')), str(ENGINE_CODE.get(ex.get('engine'), 0)),
            b(t.get('dispatch') == 'pending'), b(t.get('interruption') == 'app-exit'), str(TURN_CODE[t['status']]),
            *usage_tokens(t.get('usage'))[:4], *cost_tokens(t)]


def harness_line(cs):
    p = cs['p']
    if p == 'R':
        return ' '.join(['R'] + turn_tokens(cs['t']))
    if p == 'T':
        return ' '.join(['T'] + deleg_tokens(cs['d']))
    s = cs['s']
    t = ['U']
    cu = s.get('canceledUsage') or []
    t.append(str(len(cu)))
    for x in cu:
        t += [str(ENGINE_CODE[x['engine']]), str(x['requests']), str(x['known']), str(x['inputTokens']),
              str(x['cachedInputTokens']), str(x['outputTokens']), *cost_tokens(x), b('costKnown' in x), str(x.get('costKnown', 0))]
    t.append(str(len(s['turns'])))
    for x in s['turns']:
        t += turn_tokens(x)
    ds = s.get('delegations') or []
    t.append(str(len(ds)))
    for d in ds:
        t += deleg_tokens(d)
    ks = s.get('compactions') or []
    t.append(str(len(ks)))
    for k in ks:
        rs = k.get('restart') or {}
        t += [b(k['kind'] == 'summary'), b(k['status'] == 'completed'), b(rs.get('reusedId')), b(rs.get('newWork')),
              *usage_tokens(k.get('usage'))[:4], *cost_tokens(k)]
    return ' '.join(t)


OUTIMPL = 'impl Ints for sol::pruv_owned::PruvOwned<i64> { fn ints(&self) -> &[i64] { self.as_slice() } }'


def build(backend, tag, root=None):
    """root: optional mutant root.pruv. Returns (exe, err)."""
    root = root or ROOT
    out = WORK / tag
    out.mkdir(exist_ok=True)
    sol = g.compile_pruv('rs', str(root), str(out), backend, ['--lib', str(LIB)])
    if sol['rc']:
        return None, sol['errors'] or sol['stderr']
    extra = []
    if sol['ll']:
        extra, err = g.build_llvm_objects(sol['ll'], 'delusage', str(out))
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
    (WORK / 'cases.json').write_text(json.dumps(cases, ensure_ascii=False))
    lair = lair_copy()
    p = subprocess.run(['node', str(HERE / 'judge.mjs'), str(lair), str(WORK / 'cases.json')], capture_output=True,
                       text=True, env={**os.environ, 'TZ': 'UTC'})
    if p.returncode:
        raise RuntimeError(p.stderr[-2000:])
    expect = p.stdout.split('\n')[:-1]
    assert len(expect) == len(cases), (len(expect), len(cases))
    (WORK / 'cases.txt').write_text('\n'.join(harness_line(cs) for cs in cases) + '\n')
    return cases, expect


def compare(exe, cases, expect, lanes=('hand', 'pruv')):
    p = subprocess.run([str(exe), 'cases', str(WORK / 'cases.txt')], capture_output=True, text=True, timeout=1200)
    if p.returncode:
        return None, p.stderr[-500:]
    got = p.stdout.split('\n')[:-1]
    assert len(got) == len(cases)
    diffs, kd = [], {}
    for cs, e, line in zip(cases, expect, got):
        h, s = line.split('\t')
        ts, want = e.split('\t')
        if ts != want:
            kd[cs['p']] = kd.get(cs['p'], 0) + 1
        res = {'hand': h, 'pruv': s}
        for lane in lanes:
            if res[lane] != want:
                diffs.append((lane, cs, want, res[lane]))
    return (diffs, kd), None


def run_cases(cases, expect):
    failed = False
    for _, backend in LANES:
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
              f'KD-1 (TS rounds the f64 cost after every add) judged by spec: {sum(kd.values())} {kd}')
        for lane, cs, want, got in diffs[:10]:
            print('  DIFF', lane, json.dumps(cs, ensure_ascii=False)[:900], '\n    want', want[:400], '\n    got ', got[:400])
        failed |= bool(diffs)
    return failed


# ---------------------------------------------------------------- mutants (q_mutants style: string edits of root.pruv)
MUTANTS = [
    ('live_preparing', 'return status == PREPARING || status == RUNNING;', 'return status == RUNNING;'),
    ('ran_completed', 'return started != 0 || usage != 0 || costed != 0 || models > 0 || status == COMPLETED;',
     'return started != 0 || usage != 0 || costed != 0 || models > 0;'),
    ('ran_models', 'return started != 0 || usage != 0 || costed != 0 || models > 0 || status == COMPLETED;',
     'return started != 0 || usage != 0 || costed != 0 || status == COMPLETED;'),
    ('item_running', '  if item_status != RUNNING {\n    g = 1;', '  if item_status != COMPLETED {\n    g = 1;'),
    ('reset_add', '        acc[b] = count[i];\n', '        acc[b] = acc[b] + count[i];\n'),
    ('cw_flag', '          acc[b + 5] = 1;\n', '          acc[b + 5] = 0;\n'),
    # (`ck` on the add path is always 1: usageRowOf sets costKnown 1, so `+ 1` there is an equivalent mutant)
    ('cost_ck', '        acc[b + 3] = ck[i];', '        acc[b + 3] = 1;'),
    ('cost_reset', '        acc[b + 1] = micros[i];', '        acc[b + 1] = acc[b + 1] + micros[i];'),
    ('row_copied', '  if copied_turn(has_copied_from, has_imported) {\n    return false;', '  if has_copied_from {\n    return false;'),
    ('row_running', 'return has_engine && !pending && !app_exit && !is_running(status);', 'return has_engine && !pending && !app_exit;'),
    ('slot_text', '        if codes[f] == codes[i] && string_eq(vec_get::<String>(texts, f), vec_get::<String>(texts, i)) {',
     '        if codes[f] == codes[i] {'),
    ('summary_reused', '    if is_summary[i] != 0 && completed[i] != 0 && reused[i] == 0 && new_work[i] == 0 {',
     '    if is_summary[i] != 0 && completed[i] != 0 && new_work[i] == 0 {'),
    ('compaction_kind', '    if completed[i] != 0 && is_summary[i] == 0 {', '    if completed[i] != 0 {'),
]
VERIFY_CODES = {'ensures', 'assert', 'requires', 'invariant_entry', 'invariant_preserved', 'decreases', 'call_requires'}


def run_mutants(cases, expect):
    mdir = WORK / 'mutants'
    mdir.mkdir(exist_ok=True)
    results = []
    src = ROOT.read_text()
    for name, old, new in MUTANTS:
        assert src.count(old) == 1, name
        d = mdir / name
        if d.exists():
            shutil.rmtree(d)
        d.mkdir(parents=True)
        (d / 'root.pruv').write_text(src.replace(old, new))
        exe, err = build('rust', f'mut_{name}', d / 'root.pruv')
        if err:
            # only a verifier diagnostic kills; a compiler that did not run or crashed is BROKEN, not a kill
            code = err[0].get('code') if isinstance(err, list) and err and isinstance(err[0], dict) else None
            status = f'rejected ({code})' if code in VERIFY_CODES else f'BROKEN ({str(err)[:160]})'
        else:
            res, rerr = compare(exe, cases, expect, lanes=('pruv',))
            status = 'detected (runner failed)' if rerr else f'detected ({len(res[0])} cases)' if res[0] else 'SURVIVED'
        results.append({'mutant': name, 'status': status})
        print(f'mutant {name}: {status}', flush=True)
    (WORK / 'mutants.out.json').write_text(json.dumps(results, indent=1))
    return any(r['status'] == 'SURVIVED' or r['status'].startswith('BROKEN') for r in results)


# ---------------------------------------------------------------- perf (smoke, loaded)
def run_perf():
    failed = False
    for _, backend in LANES:
        exe, err = build(backend, f'rs_{backend}')
        if err:
            print(f'rs/{backend}: compile/verify failed: {err}'); failed = True; continue
        p = subprocess.run([str(exe), 'perf', str(args.rounds)], capture_output=True, text=True, timeout=1800)
        if p.returncode:
            print(f'rs/{backend}: perf failed {p.stderr[-500:]}'); failed = True; continue
        rows = {}
        for line in p.stdout.splitlines():
            j = json.loads(line)
            rows[(j['lane'], j['n'])] = j
        print(f'\nrs/{backend} perf, smoke, loaded (median ns per call over {args.rounds} rounds; ratio = Pruv / hand; allocs per round)')
        for (lane, n), j in rows.items():
            if lane.endswith('_pruv'):
                h = rows[(lane[:-5] + '_hand', n)]
                print(f"  {lane[:-5]:<17} n={n:<7} pruv {j['per_call_ns']:>10} hand {h['per_call_ns']:>10} "
                      f"ratio {j['median_ns'] / max(h['median_ns'], 1):6.3f} allocs {j['allocs_per_round']}/{h['allocs_per_round']}"
                      f"{'' if j['check'] == h['check'] else '  CHECK MISMATCH'}")
                failed |= j['check'] != h['check']
    return failed


def check_structure():
    """the pub fn names of root.pruv and the hand, in file order (same entries, same order)"""
    pat = re.compile(r'^pub fn (\w+)', re.M)
    pv, hd = pat.findall(ROOT.read_text()), pat.findall(HAND.read_text())
    print(f'structure: {len(pv)} pub fns in root.pruv, {len(hd)} in hand, '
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
    failed |= run_perf()
sys.exit(1 if failed else 0)
