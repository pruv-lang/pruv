"""LMAP-DQ runner: generated cases (boundaries + random) judged by Node on the Lair source lines at 74dc1179, hand Rust and
Pruv compared on rs/rust and rs/llvm; mutants of root.pruv; the structure check against hand; a smoke perf cell (M/L).
usage: run.py [--only cases|mutants|structure|perf] [--seed N] [--random N] [--rounds N] [--sizes M,L] [--lair-copy DIR]"""
import sys
sys.dont_write_bytecode = True
import argparse, importlib.util, json, os, random, re, shutil, subprocess
from pathlib import Path
HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
LIB = HERE.parent / 'lib'
LAIR = Path('/Users/spica4345/Projects/lair')
LAIR_COMMIT = '74dc1179'
SRC = 'src/backend/session-record-view.ts'
spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
c = importlib.util.module_from_spec(spec); spec.loader.exec_module(c)

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['cases', 'mutants', 'structure', 'perf'])
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=4000)
ap.add_argument('--rounds', type=int, default=9)
ap.add_argument('--sizes', default='1000,100000', help='perf record counts for the M and L cells')
ap.add_argument('--lair-copy', help=f'a folder holding {SRC} at LAIR_COMMIT (lanes without the Lair repo)')
args = ap.parse_args()

WORK.mkdir(exist_ok=True)
ROOT = HERE / 'root.pruv'

# The exact source lines judged (asserted once each), in order: timeOf session-record-view.ts:15, pickDelegations 22-42,
# pickCompactions 50-68, readRecordScope 71-79, pickRecords 85-96.
LINES = [
    'const timeOf = (at: string | undefined): number => { const value = at ? Date.parse(at) : NaN; return Number.isNaN(value) ? -Infinity : value; };',
    "function pickDelegations(all: readonly Delegation[], shown: readonly Turn[], queue: Session['queue'], hasPendingApproval: (id: string) => boolean): Delegation[] {\n"
    '  const visible = new Set(shown.map(turn => turn.id));\n'
    '  // 대기열 항목·보이는 요청의 전달(delivery)·추가 지시(steers)가 가리키는 위임 번호\n'
    '  const pointed = new Set<string>();\n'
    '  for (const entry of queue ?? []) for (const id of entry.delivery ?? []) pointed.add(id);\n'
    '  for (const turn of shown) {\n'
    '    for (const id of turn.delivery?.delegationIds ?? []) pointed.add(id);\n'
    '    for (const steer of turn.steers ?? []) for (const id of steer.delivery ?? []) pointed.add(id);\n'
    '  }\n'
    '  // 화면 hasResultArea 와 같은 조건: 완료됐고 결과가 있는 조사·생성·확인 위임 중 가장 늦게 끝난 것들\n'
    '  const modes: readonly string[] = RESULT_AREA_MODES;\n'
    '  const recent = new Set(all\n'
    "    .filter(item => item.status === 'completed' && modes.includes(item.mode) && item.completedAt && (item.result !== undefined || item.archived?.result))\n"
    '    .sort((a, b) => timeOf(b.completedAt) - timeOf(a.completedAt)).slice(0, RECORD_VIEW_RECENT_RESULTS).map(item => item.id));\n'
    '  return all.filter(item => {\n'
    "    if (visible.has(item.turnId) || item.origin === 'direct' || item.status === 'running' || pointed.has(item.id) || recent.has(item.id)) return true;\n"
    '    // 끝났는데 부모에게 아직 안 간 것, 정정 결과가 아직 안 간 것, 메인 적용 예약, 명령 승인 대기\n'
    '    return !item.deliveredTurnId || (Boolean(item.correctedAt) && !item.correctionDeliveredTurnId)\n'
    "      || item.mainApply?.state === 'scheduled' || hasPendingApproval(item.id);\n"
    '  });\n'
    '}',
    'function pickCompactions(all: readonly Compaction[], shown: readonly Turn[], allTurns: readonly Turn[]): Compaction[] {\n'
    '  const visible = new Set(shown.map(turn => turn.id));\n'
    '  const position = new Map(allTurns.map((turn, index) => [turn.id, index]));\n'
    '  const lastTurnId = allTurns.at(-1)?.id;\n'
    '  let restartAt = -1;\n'
    '  for (const item of all) {\n'
    "    const at = item.restart && item.status === 'completed' && item.afterTurnId ? position.get(item.afterTurnId) ?? -1 : -1;\n"
    '    if (at > restartAt) restartAt = at;\n'
    '  }\n'
    '  let latest: Compaction | undefined;\n'
    '  for (const item of all) if (item.completedAt && (!latest || timeOf(item.completedAt) > timeOf(latest.completedAt))) latest = item;\n'
    '  const last = all.at(-1);\n'
    '  return all.filter(item => {\n'
    "    if (item === last || item === latest || item.status === 'running') return true;\n"
    '    if (!item.afterTurnId || !position.has(item.afterTurnId) || visible.has(item.afterTurnId)) return true;\n'
    "    if (restartAt >= 0 && item.restart && item.status === 'completed' && position.get(item.afterTurnId) === restartAt) return true;\n"
    "    return item.kind === 'summary' && item.status === 'completed' && lastTurnId !== undefined && (item.coversTurnId === lastTurnId || item.afterTurnId === lastTurnId);\n"
    '  });\n'
    '}',
    'export function readRecordScope(value: unknown): RecordScopeRequest | undefined {\n'
    "  if (value === 'view') return 'view';\n"
    "  if (typeof value !== 'object' || value === null) return undefined;\n"
    '  const anchor = (value as { anchor?: unknown }).anchor;\n'
    '  if (!Array.isArray(anchor) || anchor.length !== 2) return undefined;\n'
    '  const [a, b] = anchor as unknown[];\n'
    "  const ok = (item: unknown): item is string => typeof item === 'string' && item.length > 0 && item.length <= 200;\n"
    '  return ok(a) && ok(b) ? { anchor: [a, b] } : undefined;\n'
    '}',
    "export function pickRecords(session: Pick<Session, 'delegations' | 'compactions' | 'queue'>, shown: readonly Turn[], allTurns: readonly Turn[], hasPendingApproval: (id: string) => boolean, scope: RecordScopeRequest = 'view'): RecordPick {\n"
    '  const delegations = session.delegations ?? [], compactions = session.compactions ?? [];\n'
    '  let visible = shown;\n'
    '  let anchor: [string, string] | undefined;\n'
    "  if (typeof scope === 'object') {\n"
    '    const [a, b] = scope.anchor;\n'
    '    const from = allTurns.findIndex(turn => turn.id === a), to = allTurns.findIndex(turn => turn.id === b);\n'
    '    if (from >= 0 && to >= 0 && from <= to) { visible = [...shown, ...allTurns.slice(from, to + 1)]; anchor = [a, b]; }\n'
    '  }\n'
    '  return { delegations: pickDelegations(delegations, visible, session.queue, hasPendingApproval), compactions: pickCompactions(compactions, visible, allTurns),\n'
    '    counts: { delegations: delegations.length, compactions: compactions.length, ...(anchor ? { anchor } : {}) } };\n'
    '}',
]
# turn-diff.ts:31 and :33 (imported by the file; given here as the same values) and the export of timeOf for the T cases
EXTRA = ("const RECORD_VIEW_RECENT_RESULTS = 3;\nconst RESULT_AREA_MODES = ['research', 'generate', 'check'] as const;\n"
         "export { timeOf };\n")
# spec.ts: the port's rules (README.md "Intent / bug / accident")
ISO_PARSE = (r"function isoParse(s: string): number { return /^\d{4}-(0[1-9]|1[0-2])-(0[1-9]|[12]\d|3[01])"
             r"(T([01]\d|2[0-4]):[0-5]\d:[0-5]\d(\.\d{3})?(Z|[+-]([01]\d|2[0-3]):[0-5]\d))?$/.test(s) ? Date.parse(s) : NaN; }")
KD1 = [('at ? Date.parse(at) : NaN', 'at ? isoParse(at) : NaN')]
KD2 = [('modes.includes(item.mode) && item.completedAt && (', 'modes.includes(item.mode) && timeOf(item.completedAt) !== -Infinity && ('),
       ('if (item.completedAt && (!latest', 'if (timeOf(item.completedAt) !== -Infinity && (!latest')]


# ---------------------------------------------------------------- lair copy
def lair_copy():
    dst = WORK / 'lair'
    if dst.exists():
        shutil.rmtree(dst)
    dst.mkdir()
    if args.lair_copy:
        text = (Path(args.lair_copy) / SRC).read_text()
    else:
        text = subprocess.run(['git', '-C', str(LAIR), 'show', f'{LAIR_COMMIT}:{SRC}'], capture_output=True, text=True,
                              check=True).stdout
    lines = text.split('\n')
    for w in LINES:
        n = w.count('\n') + 1
        hits = sum(1 for i in range(len(lines)) if '\n'.join(lines[i:i + n]) == w)
        assert hits == 1, (w[:50], hits)
    s = EXTRA + '\n'.join(LINES) + '\n'
    (dst / 'record.ts').write_text(s)

    def edit(s, edits):
        for old, new in edits:
            assert s.count(old) == 1, old
            s = s.replace(old, new)
        return s
    s1 = edit(s, KD1) + ISO_PARSE + '\n'
    (dst / 'spec_1.ts').write_text(s1)
    (dst / 'spec.ts').write_text(edit(s1, KD2))
    return dst


# ---------------------------------------------------------------- cases
# completedAt texts: ISO (ties across forms: 09:00:01+09:00 == 00:00:01Z), non-ISO Date.parse takes (KD-1), unparseable
T_GOOD = ['2026-01-01T00:00:00.000Z', '2026-01-01T00:00:01.000Z', '2026-01-01T09:00:01+09:00', '2026-01-02',
          '2025-12-31T23:59:59Z', '0000-01-01', '9999-12-31T23:59:59.999Z', '2026-02-30', '2026-01-01T24:00:00Z']
T_KD = ['Jan 1 2026', '2026-01-01T00:00Z', '2026', '2026-01-01 00:00:02Z', 'Thu, 01 Jan 2026 00:00:03 GMT',
        '2026-01-01T00:00:00.1Z', '+002026-01-01T00:00:00Z']
T_BAD = ['', 'x', '2026-13-01', '2026-01-32', '2026-01-01T25:00:00Z', '2026-01-01T00:00:00Zx', '2026/01/01', '２０２６-01-01']
TEXTS = T_GOOD + T_KD + T_BAD
STATUS = {'running': 1, 'completed': 2, 'failed': 3, 'cancelled': 4}
MODE = {'research': 1, 'generate': 2, 'check': 3, 'write': 0, 'command': 0, 'ask': 0}
KIND = {'summary': 1, 'trim': 0, 'restart': 0}
TURN_IDS = ['t0', 't1', 't2', 't3', 't4', 't5', 't6', 't7', '턴', 'a,b', '']
ANCHOR_TEXTS = ['', 'a', 'a' * 200, 'a' * 201, '😀' * 100, '😀' * 101, '😀' * 99 + 'ab', '😀' * 100 + 'a',
                'é' * 200, '한' * 200, '한' * 201, 'a' * 198 + '😀', 'a' * 199 + '😀', 't1']


def r_time(r):
    k = r.random()
    if k < 0.6:
        return r.choice(T_GOOD[:5])
    if k < 0.75:
        ms = r.randint(1_700_000_000_000, 1_800_000_000_000)
        from datetime import datetime, timezone, timedelta
        d = datetime(1970, 1, 1, tzinfo=timezone.utc) + timedelta(milliseconds=ms)
        return d.strftime('%Y-%m-%dT%H:%M:%S.') + f'{ms % 1000:03d}Z'
    return r.choice(TEXTS)


def gen_turns(r, nt):
    turns = []
    for i in range(nt):
        t = {'id': f't{i}' if r.random() < 0.85 else r.choice(TURN_IDS)}
        if r.random() < 0.3:
            t['delivery'] = {'delegationIds': [f'd{r.randrange(8)}' for _ in range(r.randint(0, 2))]} if r.random() < 0.8 else {}
        if r.random() < 0.2:
            t['steers'] = [({'delivery': [f'd{r.randrange(8)}']} if r.random() < 0.7 else {}) for _ in range(r.randint(0, 2))]
        turns.append(t)
    return turns


def gen_delegation(r, i, turns):
    ids = [t['id'] for t in turns] + ['zz', '']
    d = {'id': f'd{i}' if r.random() < 0.9 else f'd{r.randrange(8)}', 'turnId': r.choice(ids),
         'status': r.choices(list(STATUS), [1, 6, 1, 1])[0], 'mode': r.choice(list(MODE))}
    if r.random() < 0.1:
        d['origin'] = 'direct'
    elif r.random() < 0.3:
        d['origin'] = 'main'
    if r.random() < 0.8:
        d['completedAt'] = r_time(r)
    k = r.random()
    if k < 0.5:
        d['result'] = r.choice(['r', ''])
    elif k < 0.65:
        d['archived'] = {'result': r.choice(['r', ''])}
    elif k < 0.7:
        d['archived'] = {}
    if r.random() < 0.85:
        d['deliveredTurnId'] = r.choice(['t1', 't2', '']) if r.random() < 0.95 else ''
    if r.random() < 0.1:
        d['correctedAt'] = r.choice(['2026-01-01T00:00:00Z', ''])
        if r.random() < 0.5:
            d['correctionDeliveredTurnId'] = r.choice(['t1', ''])
    if r.random() < 0.08:
        d['mainApply'] = {'state': r.choice(['scheduled', 'applied'])}
    return d


def gen_compaction(r, turns):
    ids = [t['id'] for t in turns] + ['zz']
    x = {'status': r.choices(list(STATUS), [1, 6, 1, 0])[0], 'kind': r.choice(list(KIND))}
    if r.random() < 0.85:
        x['afterTurnId'] = r.choice(ids) if r.random() < 0.93 else ''
    if r.random() < 0.25:
        x['restart'] = r.random() < 0.9
    if r.random() < 0.75:
        x['completedAt'] = r_time(r)
    if r.random() < 0.4:
        x['coversTurnId'] = r.choice(ids + [''])
    return x


def gen_record(r):
    nt = r.choice([0, 1, 2, 3, 4, 5, 6, 8])
    turns = gen_turns(r, nt)
    k = r.random()
    if nt == 0 or k < 0.1:
        shown = []
    elif k < 0.8:
        a = r.randrange(nt)
        shown = list(range(a, nt))
    else:
        shown = sorted(r.sample(range(nt), r.randint(1, nt)))
    if r.random() < 0.55:
        scope = 'view'
    else:
        ids = [t['id'] for t in turns] + ['zz']
        scope = {'anchor': [r.choice(ids), r.choice(ids)]}
    session = {}
    if r.random() < 0.92:
        session['delegations'] = [gen_delegation(r, i, turns) for i in range(r.choice([0, 1, 2, 3, 4, 5, 6, 8]))]
    if r.random() < 0.92:
        session['compactions'] = [gen_compaction(r, turns) for _ in range(r.choice([0, 1, 2, 3, 4, 5, 6]))]
    if r.random() < 0.5:
        session['queue'] = [({'delivery': [f'd{r.randrange(8)}' for _ in range(r.randint(0, 2))]} if r.random() < 0.8 else {})
                            for _ in range(r.randint(0, 2))]
    pending = [f'd{r.randrange(8)}' for _ in range(r.choice([0, 0, 0, 1]))]
    return {'p': 'R', 'turns': turns, 'shown': shown, 'scope': scope, 'session': session, 'pending': pending}


def edge_records():
    T = lambda *ids: [{'id': i} for i in ids]
    done = lambda at, **kw: {'status': 'completed', 'completedAt': at, **kw}
    dl = lambda i, at, **kw: {'id': f'd{i}', 'turnId': 'zz', 'status': 'completed', 'mode': 'research', 'result': 'r',
                              'deliveredTurnId': 't1', **({'completedAt': at} if at is not None else {}), **kw}
    E = []
    add = lambda turns, shown, scope, session, pending=(): E.append(
        {'p': 'R', 'turns': turns, 'shown': shown, 'scope': scope, 'session': session, 'pending': list(pending)})
    add([], [], 'view', {})
    add(T('t0'), [0], 'view', {'delegations': [], 'compactions': []})
    # recent top 3: ties keep the earlier one; equal instants in two forms; 4 candidates -> the oldest is dropped
    add(T('t0'), [], 'view', {'delegations': [dl(i, a) for i, a in enumerate(
        ['2026-01-01T00:00:01.000Z', '2026-01-01T09:00:01+09:00', '2026-01-01T00:00:01Z', '2026-01-01T00:00:01.000Z'])]})
    add(T('t0'), [], 'view', {'delegations': [dl(i, a) for i, a in enumerate(
        ['2026-01-01T00:00:00Z', '2026-01-01T00:00:03Z', '2026-01-01T00:00:02Z', '2026-01-01T00:00:01Z', '2026-01-02'])]})
    # not candidates: write mode, no result, archived '' result, failed, missing time
    add(T('t0'), [], 'view', {'delegations': [dl(0, '2026-01-01T00:00:00Z', mode='write'), dl(1, '2026-01-01T00:00:00Z', result=None),
                                              {**dl(2, '2026-01-01T00:00:00Z', archived={'result': ''}), }, dl(3, None),
                                              dl(4, '2026-01-01T00:00:00Z', status='failed')]})
    # KD-2: unparseable present completedAt among fewer than 3 parseable ones
    add(T('t0'), [], 'view', {'delegations': [dl(0, 'x'), dl(1, '2026-01-01T00:00:00Z'), dl(2, '')]})
    # anchors: found, reversed, missing, same, duplicate turn ids (findIndex first, Map last)
    for a, b in (('t1', 't2'), ('t2', 't1'), ('t1', 'zz'), ('t2', 't2'), ('t0', 't0')):
        add(T('t0', 't1', 't2', 't3', 't0'), [4], {'anchor': [a, b]},
            {'delegations': [{**dl(0, None), 'turnId': 't1'}, {**dl(1, None), 'turnId': 't2', 'id': 'd1'}],
             'compactions': [done('2026-01-01T00:00:00Z', afterTurnId='t1', kind='trim'),
                             done('2026-01-01T00:00:00Z', afterTurnId='t0', kind='trim'),
                             done('2026-01-01T00:00:09Z', afterTurnId='t3', kind='trim'),
                             done('2026-01-01T00:00:00Z', afterTurnId='t3', kind='trim')]})
    # compactions: restarts at the furthest position (two at the same one), summary covering the last turn, latest
    add(T('t0', 't1', 't2', 't3'), [3], 'view', {'compactions': [
        done('2026-01-01T00:00:00Z', afterTurnId='t1', restart=True, kind='restart'),
        done('2026-01-01T00:00:00Z', afterTurnId='t2', restart=True, kind='restart'),
        done('2026-01-01T00:00:00Z', afterTurnId='t2', restart=True, kind='trim'),
        {'status': 'failed', 'afterTurnId': 't2', 'restart': True, 'kind': 'restart'},
        done('2026-01-01T00:00:00Z', afterTurnId='t0', kind='summary', coversTurnId='t3'),
        done('2026-01-01T00:00:00Z', afterTurnId='t3', kind='summary'),
        done('2026-01-01T00:00:05Z', afterTurnId='t0', kind='trim'),
        done('2026-01-01T00:00:00Z', afterTurnId='t0', kind='trim')]})
    # KD-2 in compactions: every present completedAt unparseable -> ts takes the first present one as latest
    add(T('t0', 't1', 't2'), [], 'view', {'compactions': [
        done('', afterTurnId='t0', kind='trim'), done('x', afterTurnId='t0', kind='trim'), done('y', afterTurnId='t1', kind='trim'),
        done('z', afterTurnId='t0', kind='trim')]})
    # flags: direct, running, undelivered, correction, apply, pending, pointed by queue / delivery / steers
    add([{'id': 't0', 'delivery': {'delegationIds': ['d5']}}, {'id': 't1', 'steers': [{'delivery': ['d6']}, {}]}], [0, 1], 'view',
        {'delegations': [dl(0, None, origin='direct'), dl(1, None, status='running'), {**dl(2, None), 'deliveredTurnId': ''},
                         dl(3, None, correctedAt='2026', correctionDeliveredTurnId=''), dl(4, None, mainApply={'state': 'scheduled'}),
                         dl(5, None), dl(6, None), dl(7, None), dl(8, None)],
         'queue': [{'delivery': ['d7']}, {}]}, ['d8'])
    return E


def gen_cases():
    r = random.Random(args.seed)
    cases = [{'p': 'T', 'present': p, 'text': t} for t in TEXTS for p in (0, 1)]
    for _ in range(300):
        cases.append({'p': 'T', 'present': 1, 'text': r_time(r)})
    cases += [{'p': 'A', 'a': a, 'b': b} for a in ANCHOR_TEXTS for b in ANCHOR_TEXTS]
    cases += edge_records()
    cases += [gen_record(r) for _ in range(args.random)]
    return cases


# ---------------------------------------------------------------- harness lines (README.md "Entries")
def hx(s):
    return 'x' + s.encode('utf-8').hex()


def lst(xs):
    return ','.join(xs) if xs else '_'


def truthy(v):
    return v not in (None, False, '', 0)


def harness_line(cs):
    if cs['p'] == 'T':
        return f"T {cs['present']} {hx(cs['text'])}"
    if cs['p'] == 'A':
        return f"A {hx(cs['a'])} {hx(cs['b'])}"
    turns, s = cs['turns'], cs['session']
    tid, tend, tptr = [], [], []
    for t in turns:
        tid.append(hx(t['id']))
        tptr += [hx(x) for x in (t.get('delivery') or {}).get('delegationIds') or []]
        for st in t.get('steers') or []:
            tptr += [hx(x) for x in st.get('delivery') or []]
        tend.append(str(len(tptr)))
    anchor = [hx(x) for x in cs['scope']['anchor']] if isinstance(cs['scope'], dict) else []
    queue = [hx(x) for e in s.get('queue') or [] for x in e.get('delivery') or []]
    pend = set(cs['pending'])
    D = s.get('delegations') or []
    d = [[hx(x['turnId']) for x in D], [hx(x['id']) for x in D], [str(int(x.get('origin') == 'direct')) for x in D],
         [str(STATUS[x['status']]) for x in D], [str(MODE[x['mode']]) for x in D],
         [str(int('completedAt' in x)) for x in D], [hx(x.get('completedAt', '')) for x in D],
         [str(int('result' in x or truthy((x.get('archived') or {}).get('result')))) for x in D],
         [str(int(not truthy(x.get('deliveredTurnId')))) for x in D],
         [str(int(truthy(x.get('correctedAt')) and not truthy(x.get('correctionDeliveredTurnId')))) for x in D],
         [str(int((x.get('mainApply') or {}).get('state') == 'scheduled')) for x in D],
         [str(int(x['id'] in pend)) for x in D]]
    C = s.get('compactions') or []
    cc = [[hx(x.get('afterTurnId', '')) for x in C], [str(int('afterTurnId' in x)) for x in C],
          [str(STATUS[x['status']]) for x in C], [str(KIND[x['kind']]) for x in C], [str(int(truthy(x.get('restart')))) for x in C],
          [str(int('completedAt' in x)) for x in C], [hx(x.get('completedAt', '')) for x in C],
          [hx(x.get('coversTurnId', '')) for x in C], [str(int('coversTurnId' in x)) for x in C]]
    return ' '.join(['R'] + [lst(x) for x in [tid, tend, tptr, [str(i) for i in cs['shown']], anchor, queue] + d + cc])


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
        extra, err = g.build_llvm_objects(sol['ll'], 'recordpick', str(out))
        if err:
            raise RuntimeError(err)
    harness = out / 'main.rs'
    harness.write_text((HERE / 'harness.rs').read_text().replace('@SOL@', sol['rs'])
                       .replace('@HAND@', str(HERE / 'hand/recordpick.rs')))
    exe = out / 'runner'
    p = subprocess.run([g.RUSTC, '-O', '--edition', '2021', str(harness), '-o', str(exe), *extra], capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-3000:])
    return exe, None


def judged_cases():
    cases = gen_cases()
    (WORK / 'cases.json').write_text(json.dumps(cases))
    lair = lair_copy()
    p = subprocess.run(['node', str(HERE / 'judge.mjs'), str(lair), str(WORK / 'cases.json')], capture_output=True, text=True,
                       env={**os.environ, 'TZ': 'UTC'})
    if p.returncode:
        raise RuntimeError(p.stderr[-2000:])
    expect = [e.split('\t') for e in p.stdout.split('\n')[:-1]]
    assert len(expect) == len(cases), (len(expect), len(cases))
    assert not any('ANCHOR' in x for e in expect for x in e), 'counts.anchor is not the scope pair'
    (WORK / 'cases.txt').write_text('\n'.join(harness_line(cs) for cs in cases) + '\n')
    kinds = {}
    for cs in cases:
        kinds[cs['p']] = kinds.get(cs['p'], 0) + 1
    picked = sum(len(e[2].split('|')[0].split(',')) - (e[2].split('|')[0] == '') for cs, e in zip(cases, expect) if cs['p'] == 'R')
    print(f'judged: {len(cases)} cases {kinds}; {picked} picked delegations in R cases')
    return cases, expect


def compare(exe, cases, expect, lanes=('hand', 'pruv')):
    p = subprocess.run([str(exe), 'cases', str(WORK / 'cases.txt')], capture_output=True, text=True, timeout=600)
    if p.returncode:
        return None, p.stderr[-500:]
    got = p.stdout.split('\n')[:-1]
    assert len(got) == len(cases), (len(got), len(cases))
    diffs, kd = [], {}
    for cs, (ts, s1, want), line in zip(cases, expect, got):
        h, s = line.split('\t')
        if ts != s1:
            kd[f"KD-1 {cs['p']}"] = kd.get(f"KD-1 {cs['p']}", 0) + 1
        if s1 != want:
            kd[f"KD-2 {cs['p']}"] = kd.get(f"KD-2 {cs['p']}", 0) + 1
        for lane, v in (('hand', h), ('pruv', s)):
            if lane in lanes and v != want:
                diffs.append((lane, cs, want, v))
    return (diffs, kd), None


def run_cases(cases, expect):
    failed = False
    for _, backend in c.PAIRS:
        exe, err = build(backend, f'rs_{backend}')
        if err:
            print(f'rs/{backend}: compile/verify failed: {err}'); failed = True; continue
        res, err = compare(exe, cases, expect)
        if err:
            print(f'rs/{backend}: runner failed: {err}'); failed = True; continue
        diffs, kd = res
        print(f'rs/{backend}: {len(cases)} cases, {len(diffs)} unexplained differences; judged by spec (ts != spec): {kd}')
        for d in diffs[:10]:
            print('  DIFF', d[0], 'want', d[2], 'got', d[3], json.dumps(d[1])[:1500])
        failed |= bool(diffs)
    return failed


# ---------------------------------------------------------------- mutants (string edits of root.pruv)
MUTANTS = [
    ('recent_ge', 'if r0 < 0 || t > completed_ms[r0] {', 'if r0 < 0 || t >= completed_ms[r0] {'),
    ('recent_two', '          if r2 < 0 || t > completed_ms[r2] {\n            r2 = i;', '          if false {\n            r2 = i;'),
    ('recent_no_result', ' && has_result[i] == 1 {', ' {'),
    ('recent_any_time', '&& completed_ms[i] != neg_inf() && has_result', '&& has_result'),
    ('mode_check', 'm == result_area_mode(1) || m == result_area_mode(2))', 'm == result_area_mode(1))'),
    ('range_to_excl', '    while u <= to\n      invariant range / 4294967296 <= u && u <= to + 1\n      invariant len(visible) <= len(shown_turn_ids) + u - range / 4294967296\n      decreases to + 1 - u\n    {\n      let _b: bool = set_insert::<String>(inout visible, own(vec_get::<String>(all_turn_ids, u)));\n      u = u + 1;\n    }\n  }\n  let mut pointed',
     '    while u < to\n      invariant range / 4294967296 <= u && u <= to + 1\n      invariant len(visible) <= len(shown_turn_ids) + u - range / 4294967296\n      decreases to + 1 - u\n    {\n      let _b: bool = set_insert::<String>(inout visible, own(vec_get::<String>(all_turn_ids, u)));\n      u = u + 1;\n    }\n  }\n  let mut pointed'),
    ('recent_by_index', '|| (r0 >= 0 && string_eq(vec_get::<String>(item_id, j), vec_get::<String>(item_id, r0)))', '|| j == r0'),
    ('pointed_off', '|| set_contains::<String>(pointed, vec_get::<String>(item_id, j))', '|| false'),
    ('pending_off', '|| apply_scheduled[j] == 1 || pending_approval[j] == 1', '|| apply_scheduled[j] == 1'),
    ('anchor_rev', 'if from >= 0 && to >= 0 && from <= to {', 'if from >= 0 && to >= 0 {'),
    ('anchor_len', 'return len(s) > 0 && utf16_len(s) <= 200;', 'return len(s) > 0 && len(s) <= 200;'),
    ('utf16_astral', '    if s[i] >= 240 {\n      n = n + 1;', '    if s[i] >= 248 {\n      n = n + 1;'),
    ('restart_lt', '          if p > restart_at {', '          if p < restart_at || restart_at < 0 {'),
    ('latest_ge', 'completed_ms[c] > completed_ms[latest]', 'completed_ms[c] >= completed_ms[latest]'),
    ('no_last', 'if j == last || j == latest', 'if j == latest'),
    ('summary_covers', '(has_covers[j] == 1 && string_eq(', '(has_covers[j] == 0 && string_eq('),
    ('missing_pos', '        None => {\n          out = vec_push::<i64>(move out, j);\n        },', '        None => {},'),
    ('time_present', '  if present == 0 || len(at) == 0 {\n    return neg_inf();', '  if len(at) == 0 {\n    return neg_inf();'),
]


def run_mutants(cases, expect):
    mdir = WORK / 'mutants'
    mdir.mkdir(exist_ok=True)
    results = []
    src = ROOT.read_text()
    for name, old, new in MUTANTS:
        assert src.count(old) == 1, name
        d = mdir / name
        d.mkdir(exist_ok=True)
        (d / 'root.pruv').write_text(src.replace(old, new))
        exe, err = build('rust', f'mut_{name}', d / 'root.pruv')
        if err:
            # only a verifier diagnostic kills; a compiler that did not run or crashed is BROKEN, not a kill
            code = err[0].get('code') if isinstance(err, list) and err and isinstance(err[0], dict) else None
            status = f'rejected ({code})' if code else f'BROKEN ({str(err)[:80]})'
        else:
            res, rerr = compare(exe, cases, expect, lanes=('pruv',))
            status = 'detected (runner failed)' if rerr else f'detected ({len(res[0])} cases)' if res[0] else 'SURVIVED'
        results.append({'mutant': name, 'status': status})
        print(f'mutant {name}: {status}', flush=True)
    (WORK / 'mutants.json').write_text(json.dumps(results, indent=1))
    return any(r['status'] == 'SURVIVED' or r['status'].startswith('BROKEN') for r in results)


# ---------------------------------------------------------------- structure (fn names, order, loop / alloc spots)
def run_structure():
    """the same fns in the same order (hand's iso helpers are the lib's ms_from_iso; root's neg_inf / own are hand's
    i64::MIN / to_owned) and the same count of loops, set / map inserts and output pushes per pick."""
    hand = (HERE / 'hand/recordpick.rs').read_text()
    root = ROOT.read_text()
    hf = [m for m in re.findall(r'^(?:pub )?fn (\w+)', hand, re.M) if m not in ('days_from_civil', 'digits', 'iso_parse')]
    rf = [m for m in re.findall(r'^(?:pub )?fn (\w+)', root, re.M) if m not in ('neg_inf', 'own')]
    diffs = 0 if hf == rf else 1
    print(f'fns hand {hf}\nfns root {rf}\nfn diff {diffs}')

    def body(src, name):
        i = src.index(f'fn {name}(')
        j = src.find('\nfn ', i + 1)
        k = src.find('\npub fn ', i + 1)
        return src[i:min(x for x in (j, k, len(src)) if x > 0)]
    for f in ('pick_delegations', 'pick_compactions', 'anchor_range', 'find_index', 'utf16_len'):
        hb, rb = body(hand, f), body(root, f)
        h = (hb.count('while '), hb.count('.insert('), hb.count('out.push('))
        r = (rb.count('while '), rb.count('set_insert') + rb.count('map_insert'), rb.count('vec_push'))
        print(f'  {f}: hand loops/inserts/pushes {h}, root {r}')
        diffs += h != r
    print(f'structure diff vs hand: {diffs}')
    return bool(diffs)


# ---------------------------------------------------------------- perf (smoke, loaded)
def run_perf():
    for _, backend in c.PAIRS:
        exe, err = build(backend, f'rs_{backend}')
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
        print(f'\nrs/{backend} perf, smoke, loaded (median ns over {args.rounds} rounds; ratio = Pruv / hand; allocs per round)')
        for (lane, n), j in sorted(rows.items(), key=lambda kv: (kv[0][1], kv[0][0])):
            if lane.endswith('_pruv'):
                h = rows[(lane[:-5] + '_hand', n)]
                print(f"  {lane[:-5]:<6} n={n:<8} pruv {j['median_ns']:>12} hand {h['median_ns']:>12} "
                      f"ratio {j['median_ns'] / max(h['median_ns'], 1):6.3f} allocs {j['allocs_per_round']}/{h['allocs_per_round']}"
                      f"{'' if j['check'] == h['check'] else '  CHECK MISMATCH'}")


failed = False
if args.only == 'structure':
    sys.exit(1 if run_structure() else 0)
g, run = c.configure(WORK)
if args.only in (None, 'cases', 'mutants'):
    cases, expect = judged_cases()
    if args.only in (None, 'cases'):
        failed |= run_cases(cases, expect)
    if args.only in (None, 'mutants'):
        failed |= run_mutants(cases, expect)
if args.only is None:
    failed |= run_structure()
if args.only in (None, 'perf'):
    run_perf()
sys.exit(1 if failed else 0)
