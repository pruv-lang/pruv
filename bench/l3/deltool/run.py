"""LMAP-FM runner: generated cases (boundaries + random records over every mode / value kind / stamp mix: valid, invalid,
empty and absent stamps) judged by Node on the Lair source at d4ba65e3, hand Rust and Pruv compared on rs/rust and
rs/llvm (every entry runs on both); mutants of root.pruv; a smoke perf cell (1,000,000 calls) of remaining_ms,
delegation_minutes and requested_mask against hand.
usage: run.py [--only cases|mutants|perf] [--seed N] [--random N] [--rounds N] [--lair-copy DIR]"""
import sys
sys.dont_write_bytecode = True
import argparse, importlib.util, json, os, random, re, shutil, subprocess
from pathlib import Path
HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
LIB = HERE.parent / 'lib'
LAIR = Path('/Users/spica4345/Projects/lair')
LAIR_COMMIT = 'd4ba65e3'
spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
c = importlib.util.module_from_spec(spec); spec.loader.exec_module(c)
LANES = c.PAIRS

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['cases', 'mutants', 'perf'])
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=20000, help='random cases per entry (W, Q, M, G, D)')
ap.add_argument('--rounds', type=int, default=5)
ap.add_argument('--calls', type=int, default=1000000, help='perf calls per round')
ap.add_argument('--lair-copy', help='a folder holding the three src/ files at LAIR_COMMIT (lanes without the Lair repo)')
args = ap.parse_args()

WORK.mkdir(exist_ok=True)
g, run = c.configure(WORK)
ROOT, HAND = HERE / 'root.pruv', HERE / 'hand/deltool.rs'

# The exact source lines judged, in order; each block asserted once against its file at LAIR_COMMIT:
# contracts.ts 1085-1087, delegation-write-limits.ts 4, tool.ts 37-79 (workerMinutes .. delegationMinutes).
TOOL = 'src/backend/delegation/tool.ts'
CON = 'src/shared/contracts.ts'
DWL = 'src/shared/delegation-write-limits.ts'
PIECES = [
    (CON, r'''export const DELEGATION_TIMEOUT_DEFAULT = 15;
export const CHECK_TIMEOUT_DEFAULT = 30;
export const DELEGATION_TIMEOUT_MAX = 120;'''),
    (DWL, r'''export const WRITE_TIMEOUT_DEFAULT = 30;'''),
    (TOOL, r'''/** 작업자 모드(조사·생성·쓰기·실제 확인)의 기본 제한 시간(분). */
export const workerMinutes = (item: Pick<Delegation, 'mode' | 'timeoutMinutes'>): number => item.timeoutMinutes
  ?? (item.mode === 'write' ? WRITE_TIMEOUT_DEFAULT : item.mode === 'check' ? CHECK_TIMEOUT_DEFAULT : DELEGATION_TIMEOUT_DEFAULT);
/** 도구 위임에서 메인이 명시한 원래 입력(target·role·mode·folder·timeoutMinutes). 다시 맡기기가 이 명시를 유지한다. 적은 칸만 담는다. */
export function requestedInput(args: Record<string, unknown>, given: { target?: DelegateTargetInput; role?: RoleId }): NonNullable<Delegation['requested']> {
  const mode = args.mode === 'research' || args.mode === 'generate' || args.mode === 'write' || args.mode === 'check' ? args.mode : undefined;
  return { ...(given.target ? { target: given.target } : {}), ...(given.role ? { role: given.role } : {}), ...(mode ? { mode } : {}),
    ...(typeof args.directory === 'string' && args.directory ? { folder: args.directory } : {}),
    ...(typeof args.timeoutMinutes === 'number' ? { timeoutMinutes: args.timeoutMinutes } : {}) };
}
/** 위임의 남은 시간(ms). 마감 시각이 없는 옛 기록은 시작 시각 + 제한 시간으로 센다. 0 이하면 시간이 모두 지난 것이다. */
export const remainingMs = (item: Pick<Delegation, 'mode' | 'timeoutMinutes' | 'deadlineAt' | 'createdAt'>): number => {
  const deadline = item.deadlineAt ? Date.parse(item.deadlineAt) : Date.parse(item.createdAt) + workerMinutes(item) * 60_000;
  return deadline - Date.now();
};
// 아래 세 개도 service.ts 에서 글자 그대로 옮겼다(줄 수 자리). export 만 더했다.
/** 쓰기 준비(기준 스냅숏·사본)가 위임 마감을 넘겼다. */
export class PreparationTimeoutError extends Error { constructor() { super('준비가 제한 시간 안에 끝나지 않았어.'); this.name = 'PreparationTimeoutError'; } }
/** 마감 시각(ISO)까지만 사는 취소 신호. 마감이 없거나 읽을 수 없으면 신호만 있고 울리지 않는다. clear 로 타이머를 거둔다. */
export function deadlineGuard(deadlineAt: string | undefined): { signal: AbortSignal; deadline?: number; clear: () => void } {
  const controller = new AbortController();
  const deadline = deadlineAt ? Date.parse(deadlineAt) : NaN;
  if (!Number.isFinite(deadline)) return { signal: controller.signal, clear: () => undefined };
  const timer = setTimeout(() => controller.abort(new PreparationTimeoutError()), Math.max(0, deadline - Date.now()));
  timer.unref?.();
  return { signal: controller.signal, deadline, clear: () => clearTimeout(timer) };
}
/** 준비 작업이 취소 신호를 못 봐도 마감에는 끝나도록 신호와 겨룬다. 작업은 뒤에서 마저 끝나도 결과는 버린다. */
export function raceDeadline<T>(work: Promise<T>, signal: AbortSignal): Promise<T> {
  if (signal.aborted) { work.catch(() => undefined); return Promise.reject(signal.reason); }
  return new Promise<T>((resolve, reject) => {
    const onAbort = (): void => { work.catch(() => undefined); reject(signal.reason); };
    signal.addEventListener('abort', onAbort, { once: true });
    work.then(value => { signal.removeEventListener('abort', onAbort); resolve(value); }, error => { signal.removeEventListener('abort', onAbort); reject(error); });
  });
}
/** 위임 제한 시간(분) 검사: 없으면 모드 기본(조사·생성 15, 쓰기·실제 확인 30), 있으면 1~120 정수. 도구와 직접 요청이 함께 쓴다. */
export function delegationMinutes(mode: WorkerModeId, value: unknown, language: InstructionLanguage): { minutes: number; error?: undefined } | { minutes: number; error: string } {
  const fallback = workerMinutes({ mode, timeoutMinutes: undefined });
  if (value === undefined) return { minutes: fallback };
  if (typeof value !== 'number' || !Number.isInteger(value) || value < 1 || value > DELEGATION_TIMEOUT_MAX) return { minutes: fallback, error: engineText(ENGINE_TEXT.delegateResults, language).timeoutRange(DELEGATION_TIMEOUT_MAX) };
  return { minutes: value };
}'''),
]
# stub prelude (not Lair lines): the two text imports of `delegationMinutes`; the message is the host's
PRELUDE = ("const ENGINE_TEXT = { delegateResults: 0 };\n"
           "const engineText = (_t: unknown, _l: unknown) => ({ timeoutRange: (max: number) => `range ${max}` });\n")
# spec.ts: the port's rule (README KD-1): Date.parse only on the ISO forms of R-6k-1, NaN on every other text.
ISO_PARSE = (r"function isoParse(s: string): number { return /^\d{4}-(0[1-9]|1[0-2])-(0[1-9]|[12]\d|3[01])"
             r"(T([01]\d|2[0-4]):[0-5]\d:[0-5]\d(\.\d{3})?(Z|[+-]([01]\d|2[0-3]):[0-5]\d))?$/.test(s) ? Date.parse(s) : NaN; }")
SPEC_EDITS = [('Date.parse(', 'isoParse(', 3)]


def source_text(path):
    if args.lair_copy:
        return (Path(args.lair_copy) / path).read_text()
    return subprocess.run(['git', '-C', str(LAIR), 'show', f'{LAIR_COMMIT}:{path}'], capture_output=True, text=True,
                          check=True).stdout


def lair_copy():
    """lair.ts (prelude + the judged lines as of LAIR_COMMIT), spec.ts (lair.ts + SPEC_EDITS + isoParse)"""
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
    s = PRELUDE + '\n'.join(w for _, w in PIECES) + '\n'
    (dst / 'lair.ts').write_text(s)
    for old, new, k in SPEC_EDITS:
        assert s.count(old) == k, old
        s = s.replace(old, new)
    (dst / 'spec.ts').write_text(s + ISO_PARSE + '\n')
    return dst


# ---------------------------------------------------------------- cases
DAY = 86400000
JS_MAX = 8640000000000000
T0 = 1_764_900_000_000  # 2025-12-05, where real stamps sit
SAFE = 2 ** 53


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


# Stamps Node's Date.parse takes that the port refuses (README KD-1), stamps both refuse, and odd ones both take
KD_STAMPS = ['2025-12-05T10:00Z', '2025-12-05T10:00:00.1Z', '2025-12-05 10:00:00Z', 'Fri, 05 Dec 2025 10:00:00 GMT',
             '2025-12-05T10:00:00', '+002025-12-05T10:00:00.000Z', 'Dec 5 2025']
BAD_STAMPS = ['x', 'not a date', '2025-13-01T00:00:00Z', '2025-12-05T25:00:00Z', '2025-12-05T10:00:00.000Zx', '한글']
ODD_STAMPS = ['2025-12-05', '2025-12-05T24:00:00Z', '2025-02-30T00:00:00Z', '0000-01-01T00:00:00.000Z',
              '9999-12-31T23:59:59.999Z', '2025-12-05T10:00:00+09:00', '2025-12-05T10:00:00.000-13:00']
MODES = ['research', 'generate', 'write', 'check']
MODE_TEXTS = MODES + ['command', 'weird', '', 'WRITE']
U = {'t': 'u'}


def n(v):
    return {'t': 'n', 'v': v}


def x(v):
    return {'t': 'x', 'v': v}


def stamp(r, marks):
    k = r.random()
    if k < 0.75:
        ms = T0 + r.randint(-3 * DAY, 3 * DAY)
        z = r.random()
        t = iso(ms) if z < 0.6 else iso(ms, frac=False) if z < 0.8 else iso(ms + 9 * 3600000, zone='+09:00')
        marks.append(ms)
    elif k < 0.85:
        t = r.choice(KD_STAMPS)
    elif k < 0.93:
        t = r.choice(BAD_STAMPS)
    else:
        t = r.choice(ODD_STAMPS)
    return t


def opt_stamp(r, marks):
    k = r.random()
    return U if k < 0.15 else x('') if k < 0.22 else x(None) if k < 0.25 else x(stamp(r, marks))


def now(r, marks, extra=0):
    if not marks or r.random() < 0.15:
        return r.choice([0, T0, JS_MAX, -JS_MAX, T0 + r.randint(-10 * DAY, 10 * DAY)])
    return max(-JS_MAX, min(JS_MAX, r.choice(marks) + extra + r.choice([-1, 0, 0, 1, r.randint(-DAY, DAY)])))


def mode_tag(r, absent=True):
    k = r.random()
    if absent and k < 0.1:
        return U
    return x(r.choice(MODE_TEXTS))


def stored_timeout(r):
    k = r.random()
    if k < 0.35:
        return U
    if k < 0.42:
        return x(None)
    return n(r.choice([1, 15, 30, 120, 180, 0, -1, r.randint(-200, 400), r.randint(-10 ** 9, 10 ** 9), 10 ** 9, -10 ** 9]))


def any_value(r):
    """an `unknown` tool value: absent, integers (small, edge, huge), other numbers, non-numbers"""
    k = r.random()
    if k < 0.1:
        return U
    if k < 0.6:
        return n(r.choice([0, 1, 2, 15, 30, 60, 119, 120, 121, 180, -1, -120, r.randint(-300, 300),
                           10 ** 20, -10 ** 20, SAFE, SAFE + 2, 2 ** 63, r.randint(1, 120)]))
    if k < 0.8:
        return n(r.choice([1.5, 0.5, 119.999, 120.0001, -0.5, 'NaN', 'Inf', '-Inf', '-0', 1e-300]))
    return x(r.choice(['30', '', None, True, False, [30], {'v': 30}, 'abc']))


def w_case(r):
    item = {'mode': mode_tag(r), 'timeoutMinutes': stored_timeout(r)}
    return {'p': 'W', 'item': item, 'now': 0}


def q_case(r):
    k = r.random()
    mode = U if k < 0.15 else x(r.choice(MODE_TEXTS)) if k < 0.85 else x(r.choice([1, None, True, ['write'], {'m': 'write'}]))
    k = r.random()
    folder = (U if k < 0.3 else x('') if k < 0.4 else x(r.choice(['src', 'a/b c', '한글/폴더', '/abs/path', ' ']))
              if k < 0.85 else x(r.choice([5, None, True, ['src']])))
    tm = any_value(r)
    given = {'target': x({'engine': 'codex', 'model': 'm'}) if r.random() < 0.5 else U,
             'role': x(r.choice(['research', 'implement', 'review'])) if r.random() < 0.5 else U}
    return {'p': 'Q', 'args': {'mode': mode, 'directory': folder, 'timeoutMinutes': tm}, 'given': given, 'now': 0}


def m_case(r):
    marks = []
    item = {'mode': mode_tag(r), 'timeoutMinutes': stored_timeout(r), 'deadlineAt': opt_stamp(r, marks),
            'createdAt': x(stamp(r, marks))}
    t = item['timeoutMinutes']
    extra = 0 if t['t'] != 'n' or r.random() < 0.5 else t['v'] * 60000
    return {'p': 'M', 'item': item, 'now': now(r, marks, extra)}


def g_case(r):
    marks = []
    return {'p': 'G', 'at': opt_stamp(r, marks), 'now': now(r, marks)}


def d_case(r):
    mode = r.choice(MODE_TEXTS) if r.random() < 0.3 else r.choice(MODES)
    return {'p': 'D', 'mode': mode, 'value': any_value(r), 'now': 0}


def gen_cases():
    r = random.Random(args.seed)
    cases = [{'p': 'C', 'now': 0}]
    base = iso(T0)
    # boundaries: deadline -1 / 0 / +1 ms of now; createdAt + minutes for each mode default and stored minutes
    for d in (-1, 0, 1):
        cases.append({'p': 'G', 'at': x(base), 'now': T0 + d})
        cases.append({'p': 'M', 'item': {'mode': x('research'), 'timeoutMinutes': U, 'deadlineAt': x(base),
                                         'createdAt': x(base)}, 'now': T0 + d})
        for mode in MODE_TEXTS + [None]:
            for tm in (U, x(None), n(1), n(120), n(0)):
                mins = tm['v'] if tm['t'] == 'n' else 30 if mode in ('write', 'check') else 15
                item = {'mode': U if mode is None else x(mode), 'timeoutMinutes': tm, 'createdAt': x(base)}
                for dl in (U, x(''), x(None)):
                    cases.append({'p': 'M', 'item': {**item, 'deadlineAt': dl}, 'now': T0 + mins * 60000 + d})
    for at in [U, x(''), x(None)] + [x(s) for s in KD_STAMPS + BAD_STAMPS + ODD_STAMPS]:
        for nw in (0, T0, JS_MAX, -JS_MAX):
            cases.append({'p': 'G', 'at': at, 'now': nw})
            cases.append({'p': 'M', 'item': {'mode': x('write'), 'timeoutMinutes': U, 'deadlineAt': at, 'createdAt': x(base)},
                          'now': nw})
            cases.append({'p': 'M', 'item': {'mode': x('check'), 'timeoutMinutes': n(10 ** 9), 'deadlineAt': U,
                                             'createdAt': at if at['t'] == 'x' and at['v'] else x(base)}, 'now': nw})
    for mode in MODE_TEXTS:
        for v in [U, n(0), n(1), n(120), n(121), n(-0.0), n('-0'), n(1.5), n('NaN'), n('Inf'), x('30'), x(None), n(10 ** 20)]:
            cases.append({'p': 'D', 'mode': mode, 'value': v, 'now': 0})
    cases += [w_case(r) for _ in range(args.random)]
    cases += [q_case(r) for _ in range(args.random)]
    cases += [m_case(r) for _ in range(args.random)]
    cases += [g_case(r) for _ in range(args.random)]
    cases += [d_case(r) for _ in range(args.random)]
    return cases


# ---------------------------------------------------------------- harness encoding (README "Entries")
def hx(s):
    return s.encode('utf-8').hex() or '-'


def b(v):
    return '1' if v else '0'


def mode_code(t):
    """the host's mode code: the four worker modes 0..3, 'command' 4, any other text / non-text / absent 5"""
    if t['t'] == 'x' and isinstance(t['v'], str):
        return MODES.index(t['v']) if t['v'] in MODES else 4 if t['v'] == 'command' else 5
    return 5


def kind_value(t):
    """the host's (`typeof` / `Number.isInteger`) kind code and integer: absent 0, integer 1, other number 2, other 3"""
    if t['t'] == 'u':
        return 0, 0
    if t['t'] == 'x':
        return 3, 0
    v = t['v']
    if v == '-0':
        return 1, 0
    if isinstance(v, str) or (isinstance(v, float) and not v.is_integer()):
        return 2, 0
    return 1, max(-SAFE, min(SAFE, int(v)))


def stamp_of(t):
    """(text, present-and-a-string) for a stamp field; null and absent are not present"""
    return (t['v'], True) if t['t'] == 'x' and isinstance(t['v'], str) else ('', False)


def stored(t):
    """a stored timeoutMinutes: (has, value); null / absent are nullish"""
    return (True, t['v']) if t['t'] == 'n' else (False, 0)


def harness_line(cs):
    p = cs['p']
    if p == 'C':
        return 'C'
    if p == 'W':
        has, v = stored(cs['item']['timeoutMinutes'])
        return f"W {mode_code(cs['item']['mode'])} {b(has)} {v}"
    if p == 'Q':
        a, gv = cs['args'], cs['given']
        d = a['directory']
        is_text = d['t'] == 'x' and isinstance(d['v'], str)
        return (f"Q {mode_code(a['mode'])} {b(gv['target']['t'] != 'u')} {b(gv['role']['t'] != 'u')} "
                f"{hx(d['v'] if is_text else '')} {b(is_text)} {kind_value(a['timeoutMinutes'])[0]}")
    if p == 'M':
        it = cs['item']
        dt, dh = stamp_of(it['deadlineAt'])
        ct, _ = stamp_of(it['createdAt'])
        has, v = stored(it['timeoutMinutes'])
        return f"M {hx(dt)} {b(dh)} {hx(ct)} {mode_code(it['mode'])} {b(has)} {v} {cs['now']}"
    if p == 'G':
        dt, dh = stamp_of(cs['at'])
        return f"G {hx(dt)} {b(dh)} {cs['now']}"
    if p == 'D':
        k, v = kind_value(cs['value'])
        return f"D {mode_code(x(cs['mode']))} {k} {v}"
    raise ValueError(p)


def has_kd_stamp(cs):
    return any(s in json.dumps(cs, ensure_ascii=False) for s in (json.dumps(k, ensure_ascii=False) for k in KD_STAMPS))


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
        extra, err = g.build_llvm_objects(sol['ll'], 'deltool', str(out))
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
    for cs, e in zip(cases, expect):
        ts, want = e.split('\t')
        assert ts == want or has_kd_stamp(cs), ('lair and spec differ without a KD-1 stamp', cs, e)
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
    # verifier kills (ensures)
    ('write_default_15', 'if mode == WRITE {\n    return write_timeout_default();', 'if mode == WRITE {\n    return delegation_timeout_default();'),
    ('mask_mode_lt', 'if mode <= CHECK {', 'if mode < CHECK {'),
    ('mask_folder_any', 'if has_folder_text && len(folder) > 0 {', 'if has_folder_text {'),
    ('minutes_max_excl', 'value > delegation_timeout_max()', 'value >= delegation_timeout_max()'),
    # case kills (remaining_ms has no ensures: LMAPEI-C2; guard_delay's past-deadline value)
    ('remaining_off1', 'Some(d) => { return Some(d - now_ms); }', 'Some(d) => { return Some(d - now_ms + 1); }'),
    ('remaining_seconds', '* MINUTE_MS - now_ms', '* 1000 - now_ms'),
    ('remaining_empty_deadline', 'if has_deadline && len(deadline_at) > 0 {', 'if has_deadline {'),
    ('guard_past_never', 'return 0;', 'return -1;'),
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
        p = subprocess.run([str(exe), 'perf', str(args.rounds), str(args.calls), str(cases_txt)], capture_output=True,
                           text=True, timeout=1800)
        if p.returncode:
            print(f'rs/{backend}: perf failed {p.stderr[-500:]}'); failed = True; continue
        for line in p.stdout.splitlines():
            j = json.loads(line)
            rows[j['lane']] = j
        print(f'\nrs/{backend} perf, smoke, loaded (median ns per call over {args.rounds} rounds; ratio = Pruv / hand; allocs per round)')
        for lane, j in rows.items():
            if lane.endswith('_pruv'):
                h = rows[lane[:-5] + '_hand']
                print(f"  {lane[:-5]:<20} {j['calls']:<9} pruv {j['per_call_ns']:>8} hand {h['per_call_ns']:>8} "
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
