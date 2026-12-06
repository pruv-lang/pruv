"""LMAP-NW runner: generated cases (boundaries + random sessions of delegations / turns / queues) judged by Node on the exact
Lair source lines of src/backend/delegation/delivery-batch.ts at ec8f9b03, hand Rust and Pruv compared on rs/rust and rs/llvm;
mutants of root.pruv; a smoke perf cell set against hand.
usage: run.py [--only cases|mutants|perf] [--seed N] [--random N] [--rounds N] [--lair-copy DIR]"""
import sys
sys.dont_write_bytecode = True
import argparse, hashlib, importlib.util, json, os, random, re, shutil, subprocess
from pathlib import Path
HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
LIB = HERE.parent / 'lib'
LAIR = Path('/Users/spica4345/Projects/lair')
LAIR_COMMIT = 'ec8f9b03'
spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
c = importlib.util.module_from_spec(spec); spec.loader.exec_module(c)
LANES = c.PAIRS

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['cases', 'mutants', 'perf'])
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=20000, help='random scenarios (S); Q / R / H / P / X get a tenth each')
ap.add_argument('--rounds', type=int, default=9)
ap.add_argument('--lair-copy', help='a folder holding src/backend/delegation/delivery-batch.ts at LAIR_COMMIT (lanes without the Lair repo)')
args = ap.parse_args()

WORK.mkdir(exist_ok=True)
g, run = c.configure(WORK)
ROOT, HAND = HERE / 'root.pruv', HERE / 'hand/batchgate.rs'

PATH = 'src/backend/delegation/delivery-batch.ts'
# The exact source lines judged: (first line, last line, sha256[:16] of the lines at LAIR_COMMIT).
# 66-72 steerDeliveries queue rewrite (wrapped as steerQueue), 126-132 acceptSteeredDelivery queue rewrite (wrapped as
# acceptQueue), 143-150 holdUnconfirmedSteers, 196 BATCH_WAIT_MS, 212 QueuedState, 214-355 waitingOf .. DeliveryBatches.
PIECES = [(66, 72, 'd0866c7ff5297e5f'), (126, 132, 'a2b932aa016124c1'), (143, 150, '73032303d7514e3a'),
          (196, 196, 'a93d28bcd5a88120'), (212, 212, 'c2298f9e070e0c87'), (214, 355, '5b6b21bbfdd4e4f5'),
          (15, 16, 'c0ee95d3982ea870'), (39, 84, '3cbc04c958bbce72'), (165, 193, 'd936a8fdf7cf33a4')]
HEADER = r'''const g: any = globalThis;
const randomUUID = () => 'new';
const childResultOf = (_s: unknown, id: string) => g.__script.child(id);
const delegationBudgetRef = (_s: unknown, item: any) => g.__script.budget(item);
const sameBudgetRef = (left: string, right: string) => left === right;
const composeDelivery = (delivery: any, _s: unknown, ids: string[], opts: any) => delivery(ids, opts);
const restoreSteer = (next: any, _chain: unknown, step: any, at: string) => g.__script.restore(next, step, at);
const releaseClaim = (_chain: unknown, step: any) => g.__script.release(step);
const RUNNING = new Set(['running']);
const message = (e: unknown) => String(e);
const wire = (key: string) => ({ key });
const logLine = (..._a: unknown[]) => {};
const queueHoldAfter = (turn: any, waiting: boolean) => ({ text: waiting ? 'W' : turn.status === 'interrupted' ? 'I' : turn.status === 'unknown' ? 'U' : 'F', i18n: wire('h') });
const undelivered = (_s: unknown, id: string) => g.__undelivered.has(id);
const clearUnconfirmedCorrection = (_item: unknown) => {};
const holdRestored = (_ids: string[], _f: unknown) => {};
function recordSteerAttempts(_s: unknown, ids: string[], ..._rest: unknown[]) { g.__events.push({ s: ids[0], k: 'R' }); }
function queueDelivery(session: any, ids: string[], state: string, text?: string, i18n?: unknown, origin?: string) {
  g.__events?.push({ s: ids[0], k: 'Q' });
  const w = g.__world;
  if (!w) return;
  w.calls.push(`Q:${ids.join(',')}:${state}:${text ?? '-'}:${origin ?? '-'}`);
  session.queue ??= [];
  if (session.queue.some((q: any) => (q.delivery ?? []).some((id: string) => ids.includes(id)))) return;
  session.queue.push({ id: `n${w.seq++}`, state, delivery: ids, ...(text ? { heldReason: text } : {}), ...(origin ? { origin } : {}) });
}
'''
# the only change to the lines: TS parameter properties are not erasable, so the constructor is spelled out
CTOR = ('  constructor(private readonly deps: BatchDeps) {}',
        '  private readonly deps: BatchDeps;\n  constructor(deps: BatchDeps) { this.deps = deps; }')
WRAP = {0: ('export function steerQueue(session: any, items: any[], included: Set<string>) {\n', '\n  return queue;\n}'),
        1: ('export function acceptQueue(session: any, steer: { delivery: string[] }) {\n', '\n}')}


def source_text():
    if args.lair_copy:
        return (Path(args.lair_copy) / PATH).read_text()
    if (HERE / 'lair-copy' / PATH).is_file():
        return (HERE / 'lair-copy' / PATH).read_text()
    return subprocess.run(['git', '-C', str(LAIR), 'show', f'{LAIR_COMMIT}:{PATH}'], capture_output=True, text=True,
                          check=True).stdout


def lair_copy():
    dst = WORK / 'lair'
    if dst.exists():
        shutil.rmtree(dst)
    dst.mkdir()
    lines = source_text().split('\n')
    parts = []
    for k, (a, b, h) in enumerate(PIECES):
        w = '\n'.join(lines[a - 1:b])
        assert hashlib.sha256(w.encode()).hexdigest()[:16] == h, (a, b)
        if k in WRAP:
            w = WRAP[k][0] + w + WRAP[k][1]
        parts.append(w)
    print(f'source: {sum(b - a + 1 for a, b, _ in PIECES)} lines in {len(PIECES)} pieces match {LAIR_COMMIT}')
    s = HEADER + '\n' + '\n\n'.join(parts) + '\n'
    assert s.count(CTOR[0]) == 1
    (dst / 'lair.ts').write_text(s.replace(*CTOR))
    return dst


# ---------------------------------------------------------------- cases
NOW = 1_800_000_000_000
D_IDS = [f'd{i}' for i in range(6)]


def stamp(r):
    k = r.random()
    if k < 0.2:
        return None
    if k < 0.3:
        return 'x'
    if k < 0.38:
        return r.choice([0, -500_000_000_000, 8_640_000_000_000_000, NOW])
    return NOW + r.randint(-200_000, 100_000)


def scenario(r):
    nt = r.randint(0, 3)
    turns = [{'id': f't{i}', 'status': r.choice([0, 0, 1, 1, 2, 3, 4]), 'completedAt': stamp(r),
              'recoveryOrigin': 'o7' if r.random() < 0.2 else None} for i in range(nt)]
    tids = [t['id'] for t in turns] + ['zz']
    dels = [{'id': f'd{i}', 'turnId': r.choice(tids), 'status': r.choice([0, 0, 1, 1, 1, 2, 3, 4]), 'wait': r.random() < 0.7,
             'canceled': r.random() < 0.15, 'completedAt': stamp(r)} for i in range(r.randint(0, 6))]
    queue = [{'id': f'q{i}', 'state': r.choice(['pending', 'held']), 'delivery': r.sample(D_IDS, r.randint(0, 3)),
              'reason': r.choice([None, 'R'])} for i in range(r.randint(0, 3))]
    k = r.random()
    if turns and k < 0.5:
        op = {'k': 'ended', 'turn': r.randrange(nt)}
    elif k < 0.55:
        op = {'k': 'fire', 'turnId': r.choice(tids)}
    elif k < 0.7:
        op = {'k': 'fire', 'turnId': r.choice(tids)}
    else:
        op = {'k': 'settle', 'id': r.choice([d['id'] for d in dels] + ['dx'])}
    return {'p': 'S', 'turns': turns, 'delegations': dels, 'queue': queue, 'recoveryTurn': r.choice(tids) if r.random() < 0.5 else None,
            'budget': [d['id'] for d in dels if r.random() < 0.15], 'now': NOW, 'closing': r.random() < 0.1, 'gone': r.random() < 0.05,
            'preTimer': r.choice(tids) if r.random() < 0.1 else None, 'op': op}


def items(r, sel_ok=True):
    out = []
    for i in range(r.randint(0, 5)):
        sel = r.random() < 0.5
        has = sel or r.random() < 0.85
        out.append({'id': f'q{i}', 'selected': sel, 'delivery': r.sample(D_IDS, r.randint(0, 4)) if has else None})
    return out


def q_case(r):
    return {'p': 'Q', 'queue': items(r), 'undelivered': [d for d in D_IDS if r.random() < 0.7], 'included': [d for d in D_IDS if r.random() < 0.35]}


def r_case(r):
    return {'p': 'R', 'queue': items(r), 'steer': [d for d in D_IDS if r.random() < 0.4]}


def h_case(r):
    return {'p': 'H', 'steers': [{'id': f's{i}', 'status': r.randint(0, 3), 'delivery': r.random() < 0.85} for i in range(r.randint(0, 5))]}


# Queue rows encode held, has delivery, has text, and has attachments.
def steer(**overrides):
    return {'p': 'P', 'gates': [1, 0, 0, 0, 1, 0, 0], 'engine': 0, 'steers': 0,
            'queue': [[0, 1, 0, 0]], 'ends': [1], 'flat': ['d0'],
            'child': [], 'bad_budget': [], 'missing': [], 'undelivered': D_IDS,
            'included': ['d0'], 'bytes': 8, 'cut': 0, 'save_fail': 0, **overrides}


def steer_boundaries():
    base = steer()['gates']
    return [
        *[steer(gates=base[:i] + [1 - v for v in base[i:]]) for i in range(len(base))],
        steer(queue=[], ends=[], flat=[]),
        steer(queue=[[1, 1, 0, 0]], engine=1, steers=31),
        *[steer(engine=1, steers=n) for n in (30, 31, 32)],
        steer(included=[], bytes=2097153),
        steer(bytes=2097152, cut=1), steer(bytes=2097153),
        steer(engine=1, bytes=2097153), steer(engine=2, bytes=2097153),
        steer(save_fail=1),
        steer(flat=[], ends=[0], included=[]),
        steer(queue=[[0, 1, 0, 0]] * 5, ends=[-2, 2, 1, 99, 99], flat=D_IDS, missing=['d1']),
        steer(queue=[[1, 1, 0, 0], [0, 0, 0, 0], [0, 1, 1, 0], [0, 1, 0, 1]]
                    + [[0, 1, 0, 0]] * 4,
              ends=[1, 1, 2, 3, 5, 7, 8, 10], flat=['d0', 'd0', 'd0', 'd0', 'd1', 'd0', 'd2', 'd3', 'd4', 'd5'],
              child=['d1'], bad_budget=['d2'], missing=['d3'], undelivered=['d0', 'd4'], included=['d3', 'd5']),
    ]


def random_steer(r):
    queue, flat, ends = [], [], []
    for _ in range(r.randrange(7)):
        row = [int(r.random() < p) for p in (.25, .85, .2, .2)]
        if row[1]:
            flat.extend(r.sample(D_IDS, r.randrange(4)))
        queue.append(row)
        ends.append(len(flat))
    gates = [v if r.random() < .94 else 1 - v for v in steer()['gates']]
    sets = {key: [d for d in D_IDS if r.random() < prob] for key, prob in
            [('child', .2), ('bad_budget', .25), ('missing', .2), ('undelivered', .7), ('included', .4)]}
    return steer(queue=queue, flat=flat, ends=ends, gates=gates, engine=r.randrange(3), steers=r.randrange(34),
                 cut=r.randrange(2), save_fail=int(r.random() < .15), bytes=r.randrange(16), **sets)


def release(steps, original=(), live=None, save_fail=0):
    return {'p': 'X', 'steps': steps, 'original': original, 'live': live, 'save_fail': save_fail}


def release_boundaries():
    statuses = [(f's{i}', i) for i in range(5)]
    return [
        release(None), release([], statuses), release(['missing']),
        release(['s0'], statuses[:1]),
        release(['missing', *[s for s, _ in statuses]], [*statuses, ('keep', 0)]),
        release(['s1', 's0'], [('s0', 0), ('s1', 1), ('old', 2)], [('s0', 2), ('s1', 0), ('live', 0)]),
        release(['s0'], statuses[:1], [], save_fail=1),
        release(['s0'], statuses[:1], []),
    ]


def random_release(r):
    pool = [f's{i}' for i in range(6)]

    def steers():
        return [(s, r.randrange(5)) for s in pool if r.random() < .6]

    return release(r.sample(pool + ['missing'], r.randrange(8)), steers(),
                   steers() if r.random() < .5 else None, int(r.random() < .15))


def gen_cases():
    r = random.Random(args.seed)
    cases = [h_case(r) for _ in range(args.random // 10)] + [q_case(r) for _ in range(args.random // 10)]
    cases += [r_case(r) for _ in range(args.random // 10)] + [scenario(r) for _ in range(args.random)]
    return (cases + steer_boundaries() + release_boundaries()
            + [random_steer(r) for _ in range(args.random // 10)]
            + [random_release(r) for _ in range(args.random // 10)])


# ---------------------------------------------------------------- harness encoding (harness.rs parse_w / items)
def cc(v):
    return 'n' if v is None else str(v)


def ids(v):
    return ' '.join([str(len(v)), *v])


def line(cs):
    p = cs['p']
    if p == 'S':
        op = cs['op']
        a = op.get('id', op.get('turn', op.get('turnId')))
        t = ' '.join(f"{x['id']} {x['status']} {cc(x['completedAt'])} {x['recoveryOrigin'] or '-'}" for x in cs['turns'])
        d = ' '.join(f"{x['id']} {x['turnId']} {x['status']} {int(x['wait'])} {int(x['canceled'])} {cc(x['completedAt'])}" for x in cs['delegations'])
        q = ' '.join(f"{x['id']} {int(x['state'] == 'held')} {ids(x['delivery'])} {x['reason'] or '-'}" for x in cs['queue'])
        return ' '.join(s for s in ['S', op['k'], str(a), str(cs['now']), str(int(cs['closing'])), str(int(cs['gone'])), cs['preTimer'] or '-',
                                    str(len(cs['turns'])), t, str(len(cs['delegations'])), d, str(len(cs['queue'])), q,
                                    cs['recoveryTurn'] or '-', ids(cs['budget'])] if s != '')
    if p == 'H':
        return ' '.join(['H', str(len(cs['steers']))] + [f"{x['id']} {x['status']} {int(x['delivery'])}" for x in cs['steers']])
    if p == 'P':
        numbers = [*cs['gates'], cs['engine'], cs['steers'], cs['bytes'], cs['cut'], cs['save_fail'], len(cs['queue'])]
        for row, end in zip(cs['queue'], cs['ends']):
            numbers.extend([*row, end])
        fields = ('flat', 'child', 'bad_budget', 'missing', 'undelivered', 'included')
        return ' '.join(['P', *map(str, numbers), *(ids(cs[k]) for k in fields)])
    if p == 'X':
        def steers(items):
            return ' '.join([str(len(items)), *(f'{key} {status}' for key, status in items)])
        return ' '.join(['X', str(int(cs['live'] is not None)), str(cs['save_fail']), ids(cs['steps'] or []),
                         steers(cs['original']), steers(cs['live'] or [])])
    its = ' '.join(f"{x['id']} {int(x['selected'])} {int(x['delivery'] is not None)} {ids(x['delivery'] or [])}" for x in cs['queue'])
    its = f"{len(cs['queue'])} {its}".strip()
    if p == 'Q':
        return f"Q {its} {ids(cs['undelivered'])} {ids(cs['included'])}"
    return f"R {its} {ids(cs['steer'])}"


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
        extra, err = g.build_llvm_objects(sol['ll'], 'batchgate', str(out))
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
    (WORK / 'cases.txt').write_text('\n'.join(line(cs) for cs in cases) + '\n')
    return cases, expect


def compare(exe, cases, expect, lanes=('hand', 'pruv')):
    p = subprocess.run([str(exe), 'cases', str(WORK / 'cases.txt')], capture_output=True, text=True, timeout=1200)
    if p.returncode:
        return None, p.stderr[-500:]
    got = p.stdout.split('\n')[:-1]
    assert len(got) == len(cases), (len(got), len(cases))
    diffs = []
    for cs, want, ln in zip(cases, expect, got):
        h, s = ln.split('\t')
        res = {'hand': h, 'pruv': s}
        for lane in lanes:
            if res[lane] != want:
                diffs.append((lane, cs, want, res[lane]))
    return diffs, None


def run_cases(cases, expect):
    failed = False
    for _, backend in LANES:
        exe, err = build(backend, f'rs_{backend}')
        if err:
            print(f'rs/{backend}: compile/verify failed: {err}'); failed = True; continue
        diffs, err = compare(exe, cases, expect)
        if err:
            print(f'rs/{backend}: runner failed: {err}'); failed = True; continue
        by, per = {}, {}
        for lane, cs, _, _ in diffs:
            by[f"{lane}:{cs['p']}"] = by.get(f"{lane}:{cs['p']}", 0) + 1
        for cs in cases:
            per[cs['p']] = per.get(cs['p'], 0) + 1
        print(f'rs/{backend}: {len(cases)} cases {per}, {len(diffs)} unexplained differences {by}')
        for lane, cs, want, got in diffs[:10]:
            print('  DIFF', lane, json.dumps(cs, ensure_ascii=False)[:900], '\n    want', want[:400], '\n    got ', got[:400])
        failed |= bool(diffs)
    return failed


# ---------------------------------------------------------------- mutants (string edits of root.pruv)
MUTANTS = [
    ('waiting_canceled', 'if wait[i] != 0 && canceled[i] == 0 && running[i] == 0 && turn_ok[i] != 0 {', 'if wait[i] != 0 && running[i] == 0 && turn_ok[i] != 0 {'),
    ('early_timeout', 'if marked_status[i] == FAILED || marked_status[i] == TIMEOUT {', 'if marked_status[i] == FAILED {'),
    ('ready_wait', 'if turn_state == 0 {\n    return 1;', 'if turn_state != 0 {\n    return 1;'),
    ('ended_waiting', 'if last_failed != 0 && recovery_matches != 0 {', 'if last_failed != 0 || recovery_matches != 0 {'),
    ('ended_completed', 'if how != 0 || has_last == 0 || last_running != 0 || last_completed != 0 {', 'if how != 0 || has_last == 0 || last_running != 0 {'),
    ('budget_first', 'if budget_index >= 0 {', 'if budget_index > 0 {'),
    ('fresh_ge', 'if held != 0 && after > before {', 'if held != 0 && after >= before {'),
    ('delay_max', 'if turn_ms > first {', 'if turn_ms < first {'),
    ('delay_now', 'if at < first {', 'if at > first {'),
    ('expire_running', 'if turn_state == 0 {\n    return 3;', 'if turn_state != 0 {\n    return 3;'),
    ('drain_held', 'if send != 0 && held == 0 {', 'if send != 0 || held == 0 {'),
    ('end_path_marked', 'if marked_count > 0 {\n    return 2;', 'if marked_count >= 0 {\n    return 2;'),
    ('hold_delivery', 'if has_delivery[i] != 0 && status[i] != DELIVERED {', 'if status[i] != DELIVERED {'),
    ('rewrite_undelivered', 'if selected[i] != 0 && (included[j] != 0 || undelivered[j] == 0) {', 'if selected[i] != 0 && included[j] != 0 {'),
    ('accept_in_steer', 'if in_steer[j] != 0 {', 'if in_steer[j] == 0 {'),
]
Q_MUTANTS = [
    ('steer_pre_closing', 'if closing != 0 { return 2; }', 'if closing == 0 { return 2; }'),
    ('steer_pre_aborted', 'if aborted != 0 { return 6; }', 'if aborted == 0 { return 6; }'),
    ('steer_pre_limit', 'if engine == CLAUDE && steers_len + 1 >= CLAUDE_SENT_LIMIT',
     'if engine == CLAUDE && steers_len + 1 > CLAUDE_SENT_LIMIT'),
    ('steer_post_empty', 'if included_count == 0 { return 10; }', 'if included_count != 0 { return 10; }'),
    ('steer_post_bytes', 'if engine == CODEX && text_bytes > CODEX_STEER_BYTES',
     'if engine == CODEX && text_bytes >= CODEX_STEER_BYTES'),
    ('qualifying_child', 'if id_child[j] != 0 || id_ok[j] == 0 {', 'if id_ok[j] == 0 {'),
    ('qualifying_budget', 'if id_child[j] != 0 || id_ok[j] == 0 {\n        ok = 0;',
     'if id_child[j] != 0 {\n        ok = 0;'),
    ('release_sending', 'if status[i] == SENDING {', 'if status[i] != SENDING {'),
    ('keep_step', 'if is_step[i] == 0 {', 'if is_step[i] != 0 {'),
    ('keep_count', 'kept = kept + keep;', 'kept = kept + 0;'),
]
VERIFY_CODES = {'ensures', 'assert', 'requires', 'invariant_entry', 'invariant_preserved', 'decreases', 'call_requires', 'overflow'}


def run_mutants(cases, expect):
    mdir = WORK / 'mutants'
    mdir.mkdir(exist_ok=True)
    results = []
    src = ROOT.read_text()
    jobs = [(name, old, new, 'rust') for name, old, new in MUTANTS]
    jobs += [(name, old, new, backend) for name, old, new in Q_MUTANTS for _, backend in LANES]
    for name, old, new, backend in jobs:
        assert src.count(old) == 1, name
        d = mdir / name
        if d.exists():
            shutil.rmtree(d)
        d.mkdir(parents=True)
        (d / 'root.pruv').write_text(src.replace(old, new))
        exe, err = build(backend, f'mut_{backend}_{name}', d / 'root.pruv')
        if err:
            code = err[0].get('code') if isinstance(err, list) and err and isinstance(err[0], dict) else None
            status = f'rejected ({code})' if code in VERIFY_CODES else f'BROKEN ({str(err)[:160]})'
        else:
            diffs, rerr = compare(exe, cases, expect, lanes=('pruv',))
            status = f'BROKEN (runner failed: {rerr})' if rerr else f'detected ({len(diffs)} cases)' if diffs else 'SURVIVED'
        results.append({'mutant': name, 'backend': backend, 'status': status})
        print(f'mutant {name} rs/{backend}: {status}', flush=True)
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
        for ln in p.stdout.splitlines():
            j = json.loads(ln)
            rows[(j['lane'], j['n'])] = j
        print(f'\nrs/{backend} perf, smoke, loaded (median ns per call over {args.rounds} rounds; ratio = Pruv / hand; allocs per round)')
        for (lane, n), j in rows.items():
            if lane.endswith('_pruv'):
                h = rows[(lane[:-5] + '_hand', n)]
                print(f"  {lane[:-5]:<19} n={n:<7} pruv {j['per_call_ns']:>10} hand {h['per_call_ns']:>10} "
                      f"ratio {j['median_ns'] / max(h['median_ns'], 1):6.3f} allocs {j['allocs_per_round']}/{h['allocs_per_round']}"
                      f"{'' if j['check'] == h['check'] else '  CHECK MISMATCH'}")
                failed |= j['check'] != h['check']
    return failed


def check_structure():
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
