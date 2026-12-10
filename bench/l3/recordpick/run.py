"""LMAP-DQ / LMAP-ZC / LMAP-AAA runner: generated and fixed cases judged by Node on the Lair source lines at dc75b4738, hand Rust and
Pruv compared on rs/rust and rs/llvm; mutants of root.pruv; the structure check against hand; a smoke perf cell (M/L) with
allocations, peak heap and max RSS. LAIR_REPO names the Lair checkout (default ~/Projects/lair).
usage: run.py [--only cases|mutants|structure|perf] [--seed N] [--random N] [--rounds N] [--sizes M,L] [--lair-copy DIR]"""
import sys
sys.dont_write_bytecode = True
import argparse, hashlib, importlib.util, json, os, random, re, shutil, subprocess
from pathlib import Path
HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
LIB = HERE.parent / 'lib'
LAIR = Path(os.environ.get('LAIR_REPO', str(Path.home() / 'Projects/lair')))
LAIR_COMMIT = 'dc75b4738'
SRC = 'src/backend/session-record-view.ts'
TURN_DIFF = 'src/shared/turn-diff.ts'
spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
c = importlib.util.module_from_spec(spec); spec.loader.exec_module(c)

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['cases', 'mutants', 'structure', 'perf'])
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=4000)
ap.add_argument('--rounds', type=int, default=9)
ap.add_argument('--sizes', default='1000,100000', help='perf record counts for the M and L cells')
ap.add_argument('--lair-copy', help=f'a folder holding {SRC} and {TURN_DIFF} at LAIR_COMMIT (lanes without the Lair repo)')
args = ap.parse_args()

WORK.mkdir(exist_ok=True)
ROOT = HERE / 'root.pruv'

# The judged lines at LAIR_COMMIT: (file, first line, last line, sha256 of the lines joined by '\n'), in the order they are
# copied into record.ts.
RANGES = [
    (TURN_DIFF, 31, 31, '0fef71271d580db55b8e0224b67c0febe205c3f2d187bbfbfdac16b2316b6f6e'),
    (TURN_DIFF, 33, 33, 'f5397240300b550655befc15f1e2f364f70d88f049eee6c8e372eb30d80ad4c8'),
    (SRC, 16, 16, '149336cdfc965728d152505367ce155deb3139c5386774bb47e3f21db7c8cbe0'),
    (SRC, 23, 43, '61cced62a2a4372ca1b3f54b2d27883a2a57204bc9cd7c4742ab9c57fd07d1ea'),
    (SRC, 51, 69, 'e9ecac18f671099aecadffd083f18d331f75866fdba20178e9e53419d911bffa'),
    (SRC, 72, 80, '0ab7a5f22cf1a3fdbd2ac377ce666bd443ac76ad3724e2fb67404775f4e47e57'),
    (SRC, 86, 97, '0db9454070f4e3de442350ec4970e1764949b94603945cc9ecefa72b35ffeeec'),
]

# the export of timeOf for the T cases (the other judged fns are exported by their own lines)
EXTRA = 'export { timeOf };\n'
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
    texts = {}
    parts = []
    for f, a, b, h in RANGES:
        if f not in texts:
            texts[f] = ((Path(args.lair_copy) / f).read_text() if args.lair_copy else
                        subprocess.run(['git', '-C', str(LAIR), 'show', f'{LAIR_COMMIT}:{f}'], capture_output=True,
                                       text=True, check=True).stdout).split('\n')
        w = '\n'.join(texts[f][a - 1:b])
        assert hashlib.sha256(w.encode()).hexdigest() == h, (f, a, b)
        parts.append(w)
    print(f'source: {len(RANGES)} ranges of {len(texts)} files match {LAIR_COMMIT} (number, sha256)')
    s = '\n'.join(parts) + '\n' + EXTRA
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
    fixed = fixed_cases()
    pointer = pointer_cases()
    print(f'cases: {len(cases)} generated, {len(fixed)} fixed, {len(pointer)} fixed pointer-row cases (LMAP-AAA)')
    all_cases = cases + fixed + pointer
    print('cases by family:', {p: sum(cs['p'] == p for cs in all_cases) for p in 'TAR'})
    return all_cases


def pointer_cases():
    """the pointer rows pickDelegations walks: only an id's pointer can pick these delegations"""
    E = []
    rec = lambda turns, shown, scope, ids, queue=None: E.append(
        {'p': 'R', 'turns': turns, 'shown': shown, 'scope': scope, 'pending': [], 'session': {
            'delegations': [{'id': i, 'turnId': 'zz', 'status': 'failed', 'mode': 'write', 'deliveredTurnId': 't1'} for i in ids],
            **({} if queue is None else {'queue': queue})}})
    T = [{'id': f't{k}'} for k in range(4)]
    # queue entries without / with an empty delivery around one that points
    rec(T, [], 'view', ['a', 'b'], [{}, {'delivery': []}, {'delivery': ['a']}, {}])
    # only the first / only the last queue entry points
    rec(T, [], 'view', ['a', 'b'], [{'delivery': ['a']}, {}])
    rec(T, [], 'view', ['a', 'b'], [{}, {'delivery': ['b']}])
    # a turn with steers and no delivery; an id only a steer points at
    steer = [{'id': 't0', 'steers': [{}, {'delivery': []}, {'delivery': ['a']}]}, {'id': 't1', 'delivery': {'delegationIds': []}}]
    rec(steer, [0, 1], 'view', ['a', 'b'])
    rec(steer, [1], 'view', ['a', 'b'])
    # only the first / only the last shown turn points
    two = [{'id': 't0', 'delivery': {'delegationIds': ['a']}}, {'id': 't1', 'delivery': {'delegationIds': ['b']}}]
    rec(two, [0, 1], 'view', ['a', 'b', 'c'])
    rec(two, [1], 'view', ['a', 'b', 'c'])
    # the same id from the queue, a turn and a steer
    same = [{'id': 't0', 'delivery': {'delegationIds': ['a']}, 'steers': [{'delivery': ['a']}]}]
    rec(same, [0], 'view', ['a', 'b'], [{'delivery': ['a', 'a']}])
    # range turns (first, middle, last) pointing at ids no shown turn points at; the turns outside it do not count
    five = [{'id': f't{k}', 'delivery': {'delegationIds': [f'd{k}']}} for k in range(5)]
    ids = [f'd{k}' for k in range(5)]
    for a, b in (('t1', 't3'), ('t1', 't1'), ('t3', 't3'), ('t0', 't4'), ('t4', 't0')):
        rec(five, [], {'anchor': [a, b]}, ids)
        rec(five, [4], {'anchor': [a, b]}, ids)
    # more than 32 shown turns, queue entries and turns (the LG7-8 stack / heap row-header switch)
    for n in (32, 33, 40):
        turns = [{'id': f't{k}', 'delivery': {'delegationIds': [f's{k}']}} for k in range(n)]
        queue = [{'delivery': [f'q{k}']} if k % 3 else {} for k in range(n)]
        ids = [f's{k}' for k in range(n)] + [f'q{k}' for k in range(n)] + ['none']
        rec(turns, list(range(n)), 'view', ids, queue)
        rec(turns, [], {'anchor': ['t0', f't{n - 1}']}, ids, queue)
        rec(turns, [n - 1], 'view', ids)
    # C0 bytes in ids pointed at from the queue and from a steer
    for x in range(32):
        a, b = 'a' + chr(x), chr(x) + 'b'
        rec([{'id': 't0', 'steers': [{'delivery': [b]}]}], [0], 'view', [a, b, 'a', 'b'], [{'delivery': [a]}])
    return E


def fixed_cases():
    """GAPS LMAPWXWY-T1: inputs the random generator rarely makes. Lone surrogates stay host-side (a String is UTF-8)."""
    E = []
    odd = [chr(x) for x in range(32)] + ['"', '\\', '\u2028', '\u2029', '\ufeff']
    good = '2026-01-01T00:00:00Z'
    rec = lambda turns, shown, scope, session, pending=(): E.append(
        {'p': 'R', 'turns': turns, 'shown': shown, 'scope': scope, 'session': session, 'pending': list(pending)})
    dl = lambda i, turn='zz', at=good, **kw: {'id': i, 'turnId': turn, 'status': 'completed', 'mode': 'research',
                                              'result': 'r', 'deliveredTurnId': 't1', 'completedAt': at, **kw}
    cp = lambda after, **kw: {'status': 'completed', 'kind': 'trim', 'afterTurnId': after, 'completedAt': good, **kw}
    for ch in odd:
        for t in (good + ch, ch + good, ch):
            E.append({'p': 'T', 'present': 1, 'text': t})
        for a, b in (('a' + ch, 'a'), ('a', ch + 'a'), (ch, ch)):
            E.append({'p': 'A', 'a': a, 'b': b})
        # turn ids, delegation ids, anchors, record turn ids and stamps carrying the char at either end
        for x, y in (('t0' + ch, 't0'), (ch + 't0', 't0'), (ch, '')):
            turns = [{'id': x, 'delivery': {'delegationIds': ['d' + ch]}}, {'id': y}, {'id': 't2'}, {'id': 't3'}]
            rec(turns, [0], {'anchor': [x, x]}, {
                'delegations': [dl('d' + ch, y), dl(ch + 'd', x), dl('d', y, good + ch), dl('e', y, ch + good)],
                'compactions': [cp(x), cp(y), cp(ch + 't2'), cp('t2', kind='summary', coversTurnId='t3' + ch),
                                cp('t2', kind='summary', coversTurnId=x), cp('t2', completedAt=good + ch)],
                'queue': [{'delivery': [ch + 'd']}]}, ['d' + ch])
    for t in ('', ):
        E.append({'p': 'T', 'present': 1, 'text': t})
        E.append({'p': 'A', 'a': t, 'b': t})
    for a in ('a' * 198 + '😀', 'a' * 199 + '😀', '😀' + 'a' * 198, '😀' + 'a' * 199):
        E.append({'p': 'A', 'a': a, 'b': 'a'})
        E.append({'p': 'A', 'a': 'a', 'b': a})
    # empty lists
    rec([], [], {'anchor': ['', '']}, {'delegations': [], 'compactions': [], 'queue': []})
    rec([{'id': 't0'}], [], 'view', {'delegations': [], 'compactions': [], 'queue': [{'delivery': []}]})
    rec([], [], 'view', {'delegations': [dl('d0')], 'compactions': [cp('t0'), cp('t0')]})
    # every flag false, nothing pointed: not picked
    plain = {'id': 'd0', 'turnId': 'zz', 'status': 'failed', 'mode': 'write', 'deliveredTurnId': 't1'}
    rec([{'id': 't0'}], [0], 'view', {'delegations': [plain, {**plain, 'id': 'd1'}], 'compactions': []})
    # texts outside the unions
    for odd_text in ('', 'queued', 'Running', 'completed ', 'Research', 'Summary'):
        rec([{'id': 't0'}, {'id': 't1'}], [], 'view', {
            'delegations': [dl('d0', status=odd_text), dl('d1', mode=odd_text), dl('d2'), dl('d3'), dl('d4'), dl('d5')],
            'compactions': [cp('t1', status=odd_text), cp('t1', kind=odd_text), cp('t0'), cp('t0')]})
    # the same delegation id among the recent three
    for ids in (('a', 'a', 'b', 'c', 'a'), ('a', 'b', 'a', 'b', 'c'), ('x', 'y', 'z', 'x', 'y')):
        rec([{'id': 't0'}], [], 'view', {'delegations': [dl(i, at=f'2026-01-01T00:00:0{9 - k}Z') for k, i in enumerate(ids)]})
        rec([{'id': 't0'}], [], 'view', {'delegations': [dl(i, at=f'2026-01-01T00:00:0{k}Z') for k, i in enumerate(ids)]})
    return E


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
    queue, qend = [], []
    for e in s.get('queue') or []:
        queue += [hx(x) for x in e.get('delivery') or []]
        qend.append(str(len(queue)))
    pend = set(cs['pending'])
    D = s.get('delegations') or []
    d = [[hx(x['turnId']) for x in D], [hx(x['id']) for x in D], [str(int(x.get('origin') == 'direct')) for x in D],
         [str(STATUS.get(x['status'], 0)) for x in D], [str(MODE.get(x['mode'], 0)) for x in D],
         [str(int('completedAt' in x)) for x in D], [hx(x.get('completedAt', '')) for x in D],
         [str(int('result' in x or truthy((x.get('archived') or {}).get('result')))) for x in D],
         [str(int(not truthy(x.get('deliveredTurnId')))) for x in D],
         [str(int(truthy(x.get('correctedAt')) and not truthy(x.get('correctionDeliveredTurnId')))) for x in D],
         [str(int((x.get('mainApply') or {}).get('state') == 'scheduled')) for x in D],
         [str(int(x['id'] in pend)) for x in D]]
    C = s.get('compactions') or []
    cc = [[hx(x.get('afterTurnId', '')) for x in C], [str(int('afterTurnId' in x)) for x in C],
          [str(STATUS.get(x['status'], 0)) for x in C], [str(KIND.get(x['kind'], 0)) for x in C], [str(int(truthy(x.get('restart')))) for x in C],
          [str(int('completedAt' in x)) for x in C], [hx(x.get('completedAt', '')) for x in C],
          [hx(x.get('coversTurnId', '')) for x in C], [str(int('coversTurnId' in x)) for x in C]]
    return ' '.join(['R'] + [lst(x) for x in [tid, tend, tptr, [str(i) for i in cs['shown']], anchor, queue, qend] + d + cc])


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
    ('recent_rank', '          if beats(t, t0) {', '          if beats(t, t2) {'),
    ('recent_two', '              if beats(t, t2) {\n                r2 = Some(i);', '              if false {\n                r2 = Some(i);'),
    ('recent_no_result', ' && d.has_result {', ' {'),
    ('recent_any_time', '                t2 = Some(t);\n              }\n            }\n          }\n        }\n        None => {}', '                t2 = Some(t);\n              }\n            }\n          }\n        }\n        None => { r2 = Some(i); }'),
    ('mode_check', '  return m == Mode::Research || m == Mode::Generate || m == Mode::Check;', '  return m == Mode::Research || m == Mode::Generate;'),
    ('range_to_excl', '      while u <= s.to\n', '      while u < s.to\n'),
    ('recent_first_id', '|| same_id(items, r0, d.id) ||', '||'),
    ('pointed_off', ' || set_contains::<String>(pointed, d.id) {', ' {'),
    ('pending_off', '|| d.apply_scheduled || d.pending_approval\n       || set_contains', '|| d.apply_scheduled\n       || set_contains'),
    ('anchor_rev', '          if from <= to {', '          if true {'),
    ('anchor_len', 'return len(s) > 0 && utf16_len(s) <= 200;', 'return len(s) > 0 && len(s) <= 200;'),
    ('utf16_astral', '    if s[i] >= 240 {\n      n = n + 1;', '    if s[i] >= 248 {\n      n = n + 1;'),
    ('restart_lt', '                    if p > r {', '                    if p < r {'),
    ('latest_any', '        if beats(at, latest_ms) {', '        if true {'),
    ('no_last', 'let mut keep: bool = j + 1 == n || x.status', 'let mut keep: bool = x.status'),
    ('summary_covers', '                      if string_eq(covers, ', '                      if !string_eq(covers, '),
    ('missing_pos', '              None => { keep = true; }\n              Some(p) => {', '              None => {}\n              Some(p) => {'),
    ('time_missing', '    None => { return None; }\n    Some(s) => {\n      if len(s) == 0 {', '    None => { return Some(0); }\n    Some(s) => {\n      if len(s) == 0 {'),
    # LMAP-ZC: the new shapes
    ('other_mode_recent', '  return m == Mode::Research || m == Mode::Generate || m == Mode::Check;', '  return m == Mode::Research || m == Mode::Generate || m == Mode::Check || m == Mode::Other;'),
    ('none_takes_slot', '                t2 = Some(t);\n              }\n            }\n          }\n        }\n        None => {}', '                t2 = Some(t);\n              }\n            }\n          }\n        }\n        None => { r0 = Some(i); }'),
    ('range_ignored', '      let mut u: usize = s.from;', '      let mut u: usize = s.to + 1;'),
    ('no_after_dropped', '        None => { keep = true; }\n        Some(after) => {', '        None => {}\n        Some(after) => {'),
    ('queue_from_1', '  let mut qi: usize = 0;\n', '  let mut qi: usize = 0;\n  if len(queue_delivery) > 0 { qi = 1; }\n'),
    ('shown_skips_last', '  while si < len(shown_ptrs)\n', '  while si + 1 < len(shown_ptrs)\n'),
    ('range_from_next', '      let mut ti: usize = s.from;', '      let mut ti: usize = s.from + 1;'),
    ('ties_later', '    Some(u) => { return t > u; }', '    Some(u) => { return t >= u; }'),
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
    """the same types and fns in the same order (hand's iso helpers are the lib's ms_from_iso; root's own is hand's
    to_owned) and, per fn, the same count of loops, set / map inserts and output pushes."""
    hand = (HERE / 'hand/recordpick.rs').read_text()
    root = ROOT.read_text()
    types = r'^(?:pub )?(?:struct|enum) (\w+)'
    ht, rt = re.findall(types, hand, re.M), re.findall(types, root, re.M)
    hf = [m for m in re.findall(r'^(?:pub )?fn (\w+)', hand, re.M) if m not in ('days_from_civil', 'digits', 'iso_parse')]
    rf = [m for m in re.findall(r'^(?:pub )?fn (\w+)', root, re.M) if m != 'own']
    diffs = (ht != rt) + (hf != rf)
    print(f'types hand {ht}\ntypes root {rt}\nfns hand {hf}\nfns root {rf}\ntype / fn diff {diffs}')

    def body(src, name):
        m = re.search(r'^(?:pub )?fn ' + name + r'\b.*?^}', src, re.M | re.S)
        return re.sub(r'//.*', '', m.group(0))
    for f in hf:
        hb, rb = body(hand, f), body(root, f)
        h = (len(re.findall(r'\b(?:while|for) ', hb)), hb.count('.insert('), hb.count('out.push('))
        r = (len(re.findall(r'\b(?:while|for) ', rb)), rb.count('set_insert') + rb.count('map_insert'), rb.count('vec_push'))
        if h != r or f.startswith('pick_'):
            print(f'  {f}: hand loops/inserts/pushes {h}, root {r}')
        diffs += h != r
    guards = root.count('if len(pointed) < 1099511627776 {')
    print(f'language-forced difference: {guards} bound guards before pointed inserts in root.pruv only (LMAPPLAN163-G1)')
    print(f'structure diff vs hand: {diffs} (over {len(hf)} fns)')
    return bool(diffs)


# ---------------------------------------------------------------- perf (smoke)
def memory(exe, n, lane):
    """allocations and peak heap of one lane run, and the max RSS (KB) of that process"""
    p = subprocess.Popen([str(exe), 'mem', str(n), lane], stdout=subprocess.PIPE, text=True)
    out = p.stdout.read()
    _, status, usage = os.wait4(p.pid, 0)
    p.returncode = os.waitstatus_to_exitcode(status)
    assert p.returncode == 0, (n, lane, p.returncode)
    rss = usage.ru_maxrss // 1024 if sys.platform == 'darwin' else usage.ru_maxrss
    return {**json.loads(out), 'rss_kb': rss}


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
        print(f'\nrs/{backend} perf, smoke (median ns over {args.rounds} rounds; ratio = Pruv / hand; Pruv/hand allocs, '
              f'peak heap bytes, max RSS KB)')
        for (lane, n), j in sorted(rows.items(), key=lambda kv: (kv[0][1], kv[0][0])):
            if lane.endswith('_pruv'):
                name = lane[:-5]
                h = rows[(name + '_hand', n)]
                mp, mh = memory(exe, n, lane), memory(exe, n, name + '_hand')
                print(f"  {name:<6} n={n:<8} pruv {j['median_ns']:>12} hand {h['median_ns']:>12} "
                      f"ratio {j['median_ns'] / max(h['median_ns'], 1):6.3f} allocs {mp['allocs']}/{mh['allocs']} "
                      f"heap {mp['peak_heap']}/{mh['peak_heap']} rss {mp['rss_kb']}/{mh['rss_kb']}"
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
