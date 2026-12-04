"""LMAP-DI runner: generated cases (boundaries + random delegation records over every status/stamp mix: valid, invalid
and absent stamps, hold 0 and 6h) judged by Node on the Lair source at 125f84be, hand Rust and Pruv compared on rs/rust
and rs/llvm (every entry runs on both); mutants of root.pruv; a smoke perf cell (M/L calls) of
released_checkpoint_attempt and referenced_checkpoints against hand.
usage: run.py [--only cases|mutants|perf] [--seed N] [--random N] [--rounds N] [--lair-copy DIR]"""
import sys
sys.dont_write_bytecode = True
import argparse, importlib.util, json, os, random, re, shutil, subprocess
from pathlib import Path
HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
LIB = HERE.parent / 'lib'
LAIR = Path('/Users/spica4345/Projects/lair')
LAIR_COMMIT = '125f84be'
spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
c = importlib.util.module_from_spec(spec); spec.loader.exec_module(c)
LANES = c.PAIRS

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['cases', 'mutants', 'perf'])
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=20000, help='random records per entry (U, R, F)')
ap.add_argument('--rounds', type=int, default=9)
ap.add_argument('--cells', default='10000,1000000', help='perf cells: calls per round (M, L)')
ap.add_argument('--lair-copy', help='a folder holding the two src/ files at LAIR_COMMIT (lanes without the Lair repo)')
args = ap.parse_args()

WORK.mkdir(exist_ok=True)
g, run = c.configure(WORK)
ROOT, HAND = HERE / 'root.pruv', HERE / 'hand/ckptkeep.rs'

# The exact source lines judged, per file, in order; each asserted once against the file at LAIR_COMMIT:
# write-undo.ts lines 4-12 (CHECKPOINT_KEEP_REQUESTS, undoSources) and delegation-retention.ts lines 12-44
# (RELEASED_HOLD_MS, releasedCheckpointAttempt, referencedCheckpoints). Both go in one file, so the `undoSources` import
# of delegation-retention.ts is not needed; nothing else is appended.
UNDO = 'src/logic/write-undo.ts'
RET = 'src/backend/delegation-retention.ts'
PIECES = [
    (UNDO, r'''export const CHECKPOINT_KEEP_REQUESTS = 100;

/** 마지막으로 끝난(done) 되돌리기 뒤의 적용 작업(done·partial·failed·interrupted)에서 실제로 쓴·지운 경로가 있는 것(시간 순). 되돌리기가 다루는 묶음이다. */
export function undoSources(write: Pick<DelegationWrite, 'ops' | 'undoExpiredAt'>): DelegationApplyOp[] {
  if (write.undoExpiredAt) return [];
  const ops = write.ops ?? [];
  const lastUndo = ops.map(op => op.kind === 'undo' && op.stage === 'done').lastIndexOf(true);
  return ops.filter((op, index) => index > lastUndo && op.kind === 'apply' && op.files.some(file => file.result === 'written' || file.result === 'deleted'));
}'''),
    (RET, r'''/** 종료 확정(완료·반납·적용/폐기) 뒤 개별 되돌리기와 임시 체크포인트를 남겨 두는 시간 */
export const RELEASED_HOLD_MS = 6 * 60 * 60 * 1000;

/**
 * 종료와 사본 반납이 확정된 후보만 임시 체크포인트를 놓는다. 폴더 부재는 금고가 잠금 안에서 따로 확인한다.
 * hold 를 주면 완료·반납·적용/폐기 시각 중 가장 늦은 것이 hold 만큼 지난 뒤에만 true 다.
 */
export function releasedCheckpointAttempt(item: Pick<Delegation, 'status' | 'write'>, attempt: DelegationAttempt, now = Date.now(), hold = 0): boolean {
  const ended = (status: string) => ['completed', 'failed', 'timeout', 'stopped'].includes(status);
  const past = (at: string | undefined) => at !== undefined && Number.isFinite(Date.parse(at)) && Date.parse(at) <= now - hold;
  const write = item.write;
  if (!write || !ended(item.status) || !ended(attempt.status) || attempt.place || attempt.pid || attempt.resultUnknown
    || !past(attempt.completedAt) || !past(attempt.placeRemoved?.at)
    || (hold > 0 && write.outcome !== undefined && !past(write.outcome.at))
    || write.attempts.some(candidate => !ended(candidate.status) || candidate.pid || candidate.resultUnknown)
    || write.ops?.some(op => ['preparing', 'writing', 'interrupted'].includes(op.stage))) return false;
  return Boolean(write.outcome && ['applied', 'discarded'].includes(write.outcome.kind) && past(write.outcome.at))
    || Boolean(attempt.placeRemoved?.reason === 'no-changes' && attempt.files?.length === 0 && !attempt.filesError && !attempt.blocked);
}

/** 이 위임이 참조하는 스냅숏 번호(P7): 원본 기준·미확정 후보·적용/되돌림 앞뒤·되돌리기에 필요한 후보 결과 */
export function referencedCheckpoints(item: Pick<Delegation, 'write'> & Partial<Pick<Delegation, 'status'>>): string[] {
  const write = item.write;
  if (!write) return [];
  const ids: Array<string | undefined> = [write.baseCheckpoint];
  const undoAttempts = new Set(undoSources(write).filter(op => op.files.some(file => file.result === 'written' && !file.merged)).map(op => op.attemptId));
  for (const attempt of write.attempts) {
    if (!item.status || !releasedCheckpointAttempt({ ...item, status: item.status }, attempt)) ids.push(attempt.startCheckpoint, attempt.afterCheckpoint);
    else if (undoAttempts.has(attempt.id)) ids.push(attempt.afterCheckpoint);
  }
  for (const op of write.ops ?? []) ids.push(op.beforeCheckpoint, op.afterCheckpoint);
  return ids.filter((id): id is string => Boolean(id));
}'''),
]
# spec.ts: the port's rule (README KD-1): Date.parse only on the ISO forms of R-6k-1, NaN on every other text.
ISO_PARSE = (r"function isoParse(s: string): number { return /^\d{4}-(0[1-9]|1[0-2])-(0[1-9]|[12]\d|3[01])"
             r"(T([01]\d|2[0-4]):[0-5]\d:[0-5]\d(\.\d{3})?(Z|[+-]([01]\d|2[0-3]):[0-5]\d))?$/.test(s) ? Date.parse(s) : NaN; }")
SPEC_EDITS = [('Date.parse(', 'isoParse(', 2)]


def source_text(path):
    if args.lair_copy:
        return (Path(args.lair_copy) / path).read_text()
    return subprocess.run(['git', '-C', str(LAIR), 'show', f'{LAIR_COMMIT}:{path}'], capture_output=True, text=True,
                          check=True).stdout


def lair_copy():
    """lair.ts (the judged lines as of LAIR_COMMIT), spec.ts (lair.ts + SPEC_EDITS + isoParse)"""
    dst = WORK / 'lair'
    if dst.exists():
        shutil.rmtree(dst)
    dst.mkdir()
    texts = {}
    for path, w in PIECES:
        if path not in texts:
            texts[path] = source_text(path).split('\n')
        lines = texts[path]
        n = w.count('\n') + 1
        hits = sum(1 for i in range(len(lines)) if '\n'.join(lines[i:i + n]) == w)
        assert hits == 1, (path, w[:60], hits)
    print(f'source: {sum(w.count(chr(10)) + 1 for _, w in PIECES)} lines in {len(PIECES)} pieces match {LAIR_COMMIT} once each')
    s = '\n\n'.join(w for _, w in PIECES) + '\n'
    (dst / 'lair.ts').write_text(s)
    for old, new, k in SPEC_EDITS:
        assert s.count(old) == k, old
        s = s.replace(old, new)
    (dst / 'spec.ts').write_text(s + ISO_PARSE + '\n')
    return dst


# ---------------------------------------------------------------- cases
DAY = 86400000
JS_MAX = 8640000000000000
HOLD = 6 * 60 * 60 * 1000
T0 = 1_764_900_000_000  # 2025-12-05, where real stamps sit


def days_from_civil(y, m, d):
    y -= m <= 2
    era = y // 400
    yoe = y - era * 400
    doy = (153 * ((m + 9) % 12) + 2) // 5 + d - 1
    return era * 146097 + yoe * 365 + yoe // 4 - yoe // 100 + doy - 719468


def civil(ms):
    z = ms // DAY + 719468
    era = z // 146097
    doe = z - era * 146097
    yoe = (doe - doe // 1460 + doe // 36524 - doe // 146096) // 365
    doy = doe - (365 * yoe + yoe // 4 - yoe // 100)
    mp = (5 * doy + 2) // 153
    d = doy - (153 * mp + 2) // 5 + 1
    m = mp + 3 if mp < 10 else mp - 9
    t = ms % DAY
    return yoe + era * 400 + (m <= 2), m, d, t // 3600000, t // 60000 % 60, t // 1000 % 60, t % 1000


def iso(ms, frac=True, zone='Z'):
    y, m, d, h, mi, s, f = civil(ms)
    return f'{y:04}-{m:02}-{d:02}T{h:02}:{mi:02}:{s:02}' + (f'.{f:03}' if frac else '') + zone


def py_parse(t):
    """the port's rule (R-6k-1) in Python, used only to aim `now` at the boundaries"""
    m = re.fullmatch(r'(\d{4})-(\d\d)-(\d\d)(?:T(\d\d):(\d\d):(\d\d)(?:\.(\d{3}))?(Z|([+-])(\d\d):(\d\d)))?', t, re.A)
    if not m:
        return None
    y, mo, d = int(m[1]), int(m[2]), int(m[3])
    if not (1 <= mo <= 12 and 1 <= d <= 31):
        return None
    v = days_from_civil(y, mo, d) * DAY
    if m[4] is None:
        return v
    h, mi, s, f = int(m[4]), int(m[5]), int(m[6]), int(m[7] or 0)
    if h > 24 or mi > 59 or s > 59 or (h == 24 and (mi or s or f)):
        return None
    off = 0
    if m[8] != 'Z':
        oh, om = int(m[10]), int(m[11])
        if oh > 23 or om > 59:
            return None
        off = (oh * 60 + om) * 60000 * (-1 if m[9] == '-' else 1)
    return v + h * 3600000 + mi * 60000 + s * 1000 + f - off


# Stamps Node's Date.parse takes that the port refuses (README KD-1), stamps both refuse, and odd ones both take
KD_STAMPS = ['2025-12-05T10:00Z', '2025-12-05T10:00:00.1Z', '2025-12-05 10:00:00Z', 'Fri, 05 Dec 2025 10:00:00 GMT',
             '2025-12-05T10:00:00', '+002025-12-05T10:00:00.000Z', 'Dec 5 2025']
BAD_STAMPS = ['', 'x', 'not a date', '2025-13-01T00:00:00Z', '2025-12-05T25:00:00Z', '2025-12-05T10:00:00.000Zx']
ODD_STAMPS = ['2025-12-05', '2025-12-05T24:00:00Z', '2025-02-30T00:00:00Z', '0000-01-01T00:00:00.000Z',
              '9999-12-31T23:59:59.999Z', '2025-12-05T10:00:00+09:00', '2025-12-05T10:00:00.000-13:00']

STATUSES = ['running', 'completed', 'failed', 'timeout', 'stopped', 'interrupted', 'unknown', 'preparing', 'weird', '']
ENDED = ['completed', 'failed', 'timeout', 'stopped']
STAGES = ['preparing', 'writing', 'done', 'partial', 'failed', 'interrupted', 'other']
CALM = ['done', 'partial', 'failed']
RESULTS = ['pending', 'written', 'deleted', 'skipped', 'failed']


class Gen:
    """one random record; `calm` biases toward the released path (ended statuses, no pid, settled ops)"""
    def __init__(self, r, calm=False):
        self.r = r
        self.calm = calm
        self.marks = []  # parsed stamp values, to aim `now`

    def stamp(self):
        r = self.r
        k = r.random()
        if k < (0.95 if self.calm else 0.75):
            ms = T0 + r.randint(-3 * DAY, 3 * DAY)
            z = r.random()
            t = iso(ms) if z < 0.6 else iso(ms, frac=False) if z < 0.8 else iso(ms + 9 * 3600000, zone='+09:00')
        elif k < 0.85:
            t = r.choice(KD_STAMPS)
        elif k < 0.93:
            t = r.choice(BAD_STAMPS)
        else:
            t = r.choice(ODD_STAMPS)
        v = py_parse(t)
        if v is not None:
            self.marks.append(v)
        return t

    def opt_stamp(self, p_absent=0.12):
        return None if self.r.random() < p_absent else self.stamp()

    def status(self, calm):
        r = self.r
        return r.choice(ENDED) if calm and r.random() < 0.95 else r.choice(STATUSES)

    def cid(self, pool):
        r = self.r
        x = r.random()
        return None if x < 0.15 else '' if x < 0.2 else r.choice(pool)

    def attempt(self, calm, ids):
        r = self.r
        a = {'id': r.choice(ids), 'status': self.status(calm)}
        if r.random() < (0.05 if calm else 0.3):
            a['place'] = {'kind': 'copy', 'dir': '/p'}
        if r.random() < (0.05 if calm else 0.3):
            a['pid'] = r.choice([0, 0, 4242])
        if r.random() < (0.05 if calm else 0.2):
            a['resultUnknown'] = True
        t = self.opt_stamp()
        if t is not None:
            a['completedAt'] = t
        if r.random() < 0.85:
            pr = {'reason': r.choice(['no-changes', 'no-changes', 'returned', 'applied'])}
            t = self.opt_stamp(0.05)
            if t is not None:
                pr['at'] = t
            a['placeRemoved'] = pr
        if r.random() < 0.8:
            a['files'] = [] if r.random() < 0.6 else ['a.txt'] * r.randint(1, 3)
        if r.random() < 0.15:
            a['filesError'] = r.choice(['', 'EACCES'])
        if r.random() < 0.15:
            a['blocked'] = r.choice(['', 'outside'])
        for key in ('startCheckpoint', 'afterCheckpoint'):
            v = self.cid(['cp-1', 'cp-2', 'ck_한글', 'cp-3', 'cp,4'])
            if v is not None:
                a[key] = v
        return a

    def op(self, calm, ids):
        r = self.r
        o = {'kind': r.choice(['apply', 'apply', 'undo']), 'attemptId': r.choice(ids),
             'stage': r.choice(CALM) if calm and r.random() < 0.9 else r.choice(STAGES), 'files': []}
        for _ in range(r.choice([0, 1, 1, 2, 3])):
            f = {'path': 'a.txt', 'action': 'write', 'result': r.choice(RESULTS)}
            if r.random() < 0.3:
                f['merged'] = True
            o['files'].append(f)
        for key in ('beforeCheckpoint', 'afterCheckpoint'):
            v = self.cid(['op-1', 'op-2', 'cp-1'])
            if v is not None:
                o[key] = v
        return o

    def write(self, calm, n_att=None, n_ops=None):
        r = self.r
        ids = ['a1', 'a2', 'a3', 'b_é']
        w = {'attempts': [self.attempt(calm, ids) for _ in range(r.randint(0, 3) if n_att is None else n_att)]}
        if r.random() < 0.8:
            w['baseCheckpoint'] = r.choice(['base', '', 'cp-1'])
        if r.random() < 0.8:
            w['ops'] = [self.op(calm, ids) for _ in range(r.randint(0, 4) if n_ops is None else n_ops)]
        if r.random() < 0.15:
            w['undoExpiredAt'] = r.choice(['', self.stamp()])
        k = r.random()
        if k < 0.35:
            w['outcome'] = {'kind': 'applied', 'attemptId': 'a1', 'opId': 'o1', 'at': self.stamp()}
        elif k < 0.6:
            w['outcome'] = {'kind': 'discarded', 'at': self.stamp()}
        elif k < 0.67:
            w['outcome'] = {'kind': 'weird', 'at': self.stamp()}
        return w

    def now(self, hold):
        r = self.r
        if not self.marks or r.random() < 0.1:
            return r.choice([0, T0, JS_MAX, -JS_MAX, T0 + r.randint(-10 * DAY, 10 * DAY)])
        # a third aim past every stamp, so whole records reach the released path
        mark = max(self.marks) if r.random() < 0.35 else r.choice(self.marks)
        return max(-JS_MAX, min(JS_MAX, mark + hold + r.choice([-1, 0, 0, 1, r.randint(-DAY, DAY)])))


def r_case(r):
    calm = r.random() < 0.7
    gen = Gen(r, calm)
    item = {'status': gen.status(calm)}
    if item['status'] == '' and r.random() < 0.5:
        del item['status']
    if r.random() < 0.95:
        item['write'] = gen.write(calm)
    attempt = (r.choice(item['write']['attempts']) if 'write' in item and item['write']['attempts'] and r.random() < 0.7
               else gen.attempt(calm, ['a1', 'a2']))
    hold = r.choice([0, 0, HOLD, HOLD, 1, r.randint(0, 10 * DAY), JS_MAX])
    return {'p': 'R', 'item': item, 'attempt': attempt, 'now': gen.now(hold), 'hold': hold}


def f_case(r, n_att=None, n_ops=None):
    calm = r.random() < 0.7
    gen = Gen(r, calm)
    item = {}
    if r.random() < 0.9:
        item['status'] = gen.status(calm)
    if r.random() < 0.95:
        item['write'] = gen.write(calm, n_att, n_ops)
    return {'p': 'F', 'item': item, 'now': gen.now(0)}


def u_case(r):
    gen = Gen(r)
    w = gen.write(r.random() < 0.3)
    return {'p': 'U', 'write': w}


def gen_cases():
    r = random.Random(args.seed)
    cases = [{'p': 'K'}, {'p': 'H'}]
    # boundaries: one released record, `now` at -1 / 0 / +1 of each stamp + hold
    base_at = iso(T0)
    for hold in (0, HOLD):
        for which in ('completedAt', 'placeRemoved', 'outcome'):
            for d in (-1, 0, 1):
                att = {'id': 'a1', 'status': 'completed', 'completedAt': base_at, 'placeRemoved': {'at': base_at, 'reason': 'no-changes'},
                       'files': [], 'startCheckpoint': 's1', 'afterCheckpoint': 'f1'}
                w = {'attempts': [att], 'ops': [], 'baseCheckpoint': 'base',
                     'outcome': {'kind': 'discarded', 'at': base_at}}
                late = iso(T0 + 1000)
                if which == 'completedAt':
                    att['completedAt'] = late
                elif which == 'placeRemoved':
                    att['placeRemoved']['at'] = late
                else:
                    w['outcome']['at'] = late
                now = T0 + 1000 + hold + d
                cases.append({'p': 'R', 'item': {'status': 'completed', 'write': w}, 'attempt': att, 'now': now, 'hold': hold})
                cases.append({'p': 'F', 'item': {'status': 'completed', 'write': w}, 'now': now})
    # KD-1: a released record whose one stamp is a text only the host Date.parse takes
    for t in KD_STAMPS + BAD_STAMPS:
        for which in ('completedAt', 'placeRemoved', 'outcome'):
            att = {'id': 'a1', 'status': 'stopped', 'completedAt': base_at, 'placeRemoved': {'at': base_at, 'reason': 'x'},
                   'files': [], 'startCheckpoint': 's1', 'afterCheckpoint': 'f1'}
            w = {'attempts': [att], 'ops': [{'kind': 'apply', 'attemptId': 'a1', 'stage': 'done',
                                             'files': [{'path': 'p', 'action': 'write', 'result': 'written'}]}],
                 'outcome': {'kind': 'applied', 'attemptId': 'a1', 'opId': 'o1', 'at': base_at}}
            if which == 'completedAt':
                att['completedAt'] = t
            elif which == 'placeRemoved':
                att['placeRemoved']['at'] = t
            else:
                w['outcome']['at'] = t
            for hold in (0, HOLD):
                cases.append({'p': 'R', 'item': {'status': 'failed', 'write': w}, 'attempt': att, 'now': T0 + 400 * DAY, 'hold': hold})
            cases.append({'p': 'F', 'item': {'status': 'failed', 'write': w}, 'now': T0 + 400 * DAY})
    cases += [u_case(r) for _ in range(args.random)]
    cases += [r_case(r) for _ in range(args.random)]
    cases += [f_case(r) for _ in range(args.random)]
    cases += [f_case(r, n_att=r.randint(4, 12), n_ops=r.randint(4, 12)) for _ in range(args.random // 10)]
    return cases


# ---------------------------------------------------------------- harness encoding (README "Entries")
STATUS_CODE = {s: i for i, s in enumerate(['running', 'completed', 'failed', 'timeout', 'stopped', 'interrupted', 'unknown', 'preparing'])}
STAGE_CODE = {s: i for i, s in enumerate(['preparing', 'writing', 'done', 'partial', 'failed', 'interrupted'])}
RESULT_CODE = {s: i for i, s in enumerate(RESULTS)}
KIND_CODE = {'apply': 0, 'undo': 1}
OUTCOME_CODE = {'applied': 0, 'discarded': 1}


def hx(s):
    return s.encode('utf-8').hex() or '-'


def status(s):
    return -1 if not s else STATUS_CODE.get(s, 8)


def ints(v):
    return ','.join(str(x) for x in v) if v else '_'


def texts(v):
    return ','.join(hx(x) for x in v) if v else '_'


def opt(t):
    return '0 -' if t is None else f'1 {hx(t)}'


def b(v):
    return '1' if v else '0'


def outcome(w):
    o = w.get('outcome')
    return (-1, None) if o is None else (OUTCOME_CODE.get(o['kind'], 2), o.get('at'))


def ops_fields(w):
    ops = w.get('ops') or []
    ends, res, merged, k = [], [], [], 0
    for o in ops:
        for f in o['files']:
            res.append(RESULT_CODE[f['result']]); merged.append(1 if f.get('merged') else 0)
        k += len(o['files']); ends.append(k)
    return ops, ends, res, merged


def att_flags(a):
    pr = a.get('placeRemoved')
    return {'status': status(a.get('status')), 'place': 'place' in a, 'pid': bool(a.get('pid')),
            'unknown': bool(a.get('resultUnknown')), 'completed': a.get('completedAt'),
            'removed_at': pr.get('at') if pr else None, 'reason': 1 if pr and pr.get('reason') == 'no-changes' else 0,
            'files_len': len(a['files']) if 'files' in a else -1, 'files_error': bool(a.get('filesError')),
            'blocked': bool(a.get('blocked'))}


def harness_line(cs):
    p = cs['p']
    if p in ('K', 'H'):
        return p
    if p == 'U':
        w = cs['write']
        ops, ends, res, _ = ops_fields(w)
        return (f"U {b(w.get('undoExpiredAt'))} {ints([KIND_CODE.get(o['kind'], 2) for o in ops])} "
                f"{ints([STAGE_CODE.get(o['stage'], 6) for o in ops])} {ints(ends)} {ints(res)}")
    item = cs['item']
    w = item.get('write')
    if p == 'R':
        a = att_flags(cs['attempt'])
        others = w['attempts'] if w else []
        kind, at = outcome(w) if w else (-1, None)
        return ' '.join(str(x) for x in [
            'R', status(item.get('status')), b(w), a['status'], b(a['place']), b(a['pid']), b(a['unknown']),
            opt(a['completed']), opt(a['removed_at']), a['reason'], a['files_len'], b(a['files_error']), b(a['blocked']),
            kind, opt(at), ints([status(o.get('status')) for o in others]), ints([1 if o.get('pid') else 0 for o in others]),
            ints([1 if o.get('resultUnknown') else 0 for o in others]),
            ints([STAGE_CODE.get(o['stage'], 6) for o in (w.get('ops') or [])] if w else []), cs['now'], cs['hold']])
    w = w or {'attempts': []}
    fl = [att_flags(a) for a in w['attempts']]
    ops, ends, res, merged = ops_fields(w)
    kind, at = outcome(w)
    return ' '.join(str(x) for x in [
        'F', status(item.get('status')), b('write' in item), hx(w.get('baseCheckpoint') or ''), kind, hx(at or ''),
        b(w.get('undoExpiredAt')), ints([a['status'] for a in fl]), ints([int(a['place']) for a in fl]),
        ints([int(a['pid']) for a in fl]), ints([int(a['unknown']) for a in fl]),
        texts([a['completed'] or '' for a in fl]), texts([a['removed_at'] or '' for a in fl]),
        ints([a['reason'] for a in fl]), ints([a['files_len'] for a in fl]), ints([int(a['files_error']) for a in fl]),
        ints([int(a['blocked']) for a in fl]), texts([a['id'] for a in w['attempts']]),
        texts([a.get('startCheckpoint') or '' for a in w['attempts']]),
        texts([a.get('afterCheckpoint') or '' for a in w['attempts']]),
        ints([KIND_CODE.get(o['kind'], 2) for o in ops]), ints([STAGE_CODE.get(o['stage'], 6) for o in ops]),
        texts([o['attemptId'] for o in ops]), texts([o.get('beforeCheckpoint') or '' for o in ops]),
        texts([o.get('afterCheckpoint') or '' for o in ops]), ints(ends), ints(res), ints(merged), cs['now']])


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
        extra, err = g.build_llvm_objects(sol['ll'], 'ckptkeep', str(out))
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
              f'KD-1 (host Date.parse takes a non-ISO stamp) judged by spec: {sum(kd.values())} {kd}')
        for lane, cs, want, got in diffs[:10]:
            print('  DIFF', lane, json.dumps(cs, ensure_ascii=False)[:600], '\n    want', want[:200], '\n    got ', got[:200])
        failed |= bool(diffs)
    return failed


# ---------------------------------------------------------------- mutants (q_mutants style: string edits of root.pruv)
MUTANTS = [
    ('keep_100', 'ensures result == 100\n{\n  return 100;', 'ensures result == 100\n{\n  return 101;'),
    ('hold_ms', 'return 6 * 60 * 60 * 1000;', 'return 6 * 60 * 1000;'),
    ('undo_last', "if op_kind[i - 1] == UNDO && op_stage[i - 1] == DONE {\n      return i;", "if op_kind[i - 1] == UNDO && op_stage[i - 1] == DONE {\n      return i - 1;"),
    ('undo_expired', 'if undo_expired {\n    return len(op_kind);', 'if undo_expired {\n    return 0;'),
    ('touched_deleted', 'if file_result[f] == WRITTEN || file_result[f] == DELETED {', 'if file_result[f] == WRITTEN {'),
    ('ended_hi', 'return COMPLETED <= status && status <= STOPPED;', 'return COMPLETED <= status && status <= 5;'),
    ('past_le', 'Some(t) => { return t <= now - hold; }', 'Some(t) => { return t < now - hold; }'),
    ('past_hold', 'Some(t) => { return t <= now - hold; }', 'Some(t) => { return t <= now; }'),
    ('settled_pid', 'if !ended(att_status[k]) || att_pid[k] != 0 || att_unknown[k] != 0 {', 'if !ended(att_status[k]) || att_unknown[k] != 0 {'),
    ('settled_stage', 'if s == PREPARING || s == WRITING || s == INTERRUPTED {', 'if s == PREPARING || s == WRITING {'),
    ('hold_outcome', '|| !removed_past || (hold > 0 && outcome_kind >= 0 && !outcome_past) || !settled {', '|| !removed_past || !settled {'),
    ('no_changes', '|| (removed_reason == NO_CHANGES && files_len == 0 && !files_error && !blocked);', '|| (removed_reason == NO_CHANGES && files_len <= 0 && !files_error && !blocked);'),
    # (`item_status < -1` is an equivalent mutant: an absent status is not ended, so `released` already keeps it)
    ('kept_status', 'let kept: bool = item_status < 0', 'let kept: bool = item_status < 2'),
    ('undo_merged', 'if file_result[f] == WRITTEN && file_merged[f] == 0 {', 'if file_result[f] == WRITTEN {'),
    ('undo_id', 'if op_kind[j] == APPLY && string_eq(vec_get::<String>(op_attempt, j), id) {', 'if op_kind[j] == APPLY {'),
    ('push_empty', 'if len(id) > 0 {\n    out = ', 'if len(id) >= 0 {\n    out = '),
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
            status = f'rejected ({code})' if code in VERIFY_CODES else f'BROKEN ({str(err)[:120]})'
        else:
            res, rerr = compare(exe, cases, expect, lanes=('pruv',))
            status = 'detected (runner failed)' if rerr else f'detected ({len(res[0])} cases)' if res[0] else 'SURVIVED'
        results.append({'mutant': name, 'status': status})
        print(f'mutant {name}: {status}', flush=True)
    (WORK / 'mutants.json').write_text(json.dumps(results, indent=1))
    return any(r['status'] == 'SURVIVED' or r['status'].startswith('BROKEN') for r in results)


# ---------------------------------------------------------------- perf (smoke, loaded)
def run_perf():
    failed = False
    cases_txt = WORK / 'cases.txt'
    if not cases_txt.exists():
        (WORK / 'cases.txt').write_text('\n'.join(harness_line(cs) for cs in gen_cases()) + '\n')
    for _, backend in LANES:
        exe, err = build(backend, f'rs_{backend}')
        if err:
            print(f'rs/{backend}: compile/verify failed: {err}'); failed = True; continue
        rows = {}
        for calls in args.cells.split(','):
            p = subprocess.run([str(exe), 'perf', str(args.rounds), calls, str(cases_txt)], capture_output=True, text=True,
                               timeout=1800)
            if p.returncode:
                print(f'rs/{backend}: perf failed {p.stderr[-500:]}'); failed = True; break
            for line in p.stdout.splitlines():
                j = json.loads(line)
                rows[(j['lane'], j['n'])] = j
        print(f'\nrs/{backend} perf, smoke, loaded (median ns per call over {args.rounds} rounds; ratio = Pruv / hand; allocs per round)')
        for (lane, n), j in rows.items():
            if lane.endswith('_pruv'):
                h = rows[(lane[:-5] + '_hand', n)]
                print(f"  {lane[:-5]:<10} {n:<9} pruv {j['per_call_ns']:>8} hand {h['per_call_ns']:>8} "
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
