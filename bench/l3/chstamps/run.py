"""LMAP-DZ runner: generated cases (boundaries + random) judged by Node on the Lair source lines at b64726c5, hand Rust and
Pruv compared on rs/rust and rs/llvm; mutants of root.pruv; the structure check against hand; smoke perf cells.
usage: run.py [--only cases|mutants|structure|perf] [--seed N] [--random N] [--rounds N] [--sizes M,L] [--iso N]
              [--lair-copy DIR]"""
import sys
sys.dont_write_bytecode = True
import argparse, importlib.util, json, os, random, re, shutil, subprocess
from pathlib import Path
HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
LIB = HERE.parent / 'lib'
LAIR = Path('/Users/spica4345/Projects/lair')
LAIR_COMMIT = 'b64726c5'
SRC = 'src/backend/change-stamps.ts'
spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
c = importlib.util.module_from_spec(spec); spec.loader.exec_module(c)

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['cases', 'mutants', 'structure', 'perf'])
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=3000)
ap.add_argument('--rounds', type=int, default=9)
ap.add_argument('--sizes', default='10000,1000000', help='perf fold_stamps op counts for the M and L cells')
ap.add_argument('--iso', type=int, default=100000, help='perf arm_delay ISO stamp count (L cell)')
ap.add_argument('--lair-copy', help=f'a folder holding {SRC} at LAIR_COMMIT (lanes without the Lair repo)')
args = ap.parse_args()

WORK.mkdir(exist_ok=True)
ROOT = HERE / 'root.pruv'
MAX = 2147483647
SAFE = 9007199254740991

# The exact source lines judged (asserted once each): change-stamps.ts:10-60 (ExpiryEdge and createChangeStamps).
LINES = [
    'export interface ExpiryEdge {\n'
    '  /** 지금 이후 가장 먼저 끝나는 기억의 시각(ISO). */\n'
    '  next(): string | undefined;\n'
    '  /** 번호를 올린 뒤 스냅숏을 다시 알린다. */\n'
    '  notify(): void;\n'
    '  /** 닫는 중이면 참. 경계 타이머의 해제 경로다: 닫는 중에 깨어나면 저장소를 읽지 않고 다시 걸지 않는다(타이머는 unref 라 종료를 붙들지 않는다). */\n'
    '  closed(): boolean;\n'
    '}',
    'export function createChangeStamps(start: number = Date.now(), edge?: ExpiryEdge) {\n'
    '  let commonMemory = 0;\n'
    '  // commonMemory 중 경계가 올린 횟수. 끝남을 스스로 처리하는 새 화면은 (commonMemory - edges) 만 쓰기 번호로 본다.\n'
    '  let edges = 0;\n'
    '  let rules = start;\n'
    '  // 경계 타이머는 하나뿐이다. 기억이 바뀌면 표지만 세우고, 다음 fields() 에서 한 번 다시 건다(바뀔 때마다 질의하지 않는다).\n'
    '  let timer: ReturnType<typeof setTimeout> | undefined;\n'
    '  let stale = true;\n'
    '  let disposed = false;\n'
    '  const disarm = () => { if (timer) clearTimeout(timer); timer = undefined; };\n'
    '  const arm = () => {\n'
    '    stale = false;\n'
    '    disarm();\n'
    '    if (!edge || disposed || edge.closed()) return;\n'
    '    let next: string | undefined;\n'
    '    try { next = edge.next(); } catch { return; }\n'
    '    const at = next ? Date.parse(next) : NaN;\n'
    '    if (!Number.isFinite(at)) return;\n'
    '    timer = setTimeout(() => {\n'
    '      timer = undefined;\n'
    '      if (disposed || edge.closed()) return;\n'
    '      // 상한(약 24.8일)으로 깨어났으면 번호를 올리지 않고 다시 건다.\n'
    '      if (Date.now() >= at) { commonMemory++; edges++; stale = true; try { edge.notify(); } catch { /* 알림 실패는 다음 바뀜에서 다시 알린다 */ } }\n'
    '      else arm();\n'
    '    }, Math.min(EXPIRY_TIMER_MAX_DELAY_MS, Math.max(0, at - Date.now() + 50)));\n'
    '    timer.unref?.();\n'
    '  };\n'
    '  return {\n'
    '    /** 공통 기억이 바뀌었다. 화면이 후보 상태와 기억 패널을 다시 받는다. edge 가 참이면 끝나는 경계만 바뀐 것이라 경계 횟수로 센다(새 화면은 다시 받지 않는다). */\n'
    '    memoryChanged(edge?: boolean): void { commonMemory++; if (edge) edges++; stale = true; },\n'
    '    /** 공통 규칙·지시 파일·기억 파일이 바뀌었다. 화면이 보는 중인 규칙 패널을 다시 읽는다. */\n'
    '    rulesChanged(): void { rules++; },\n'
    '    /** 규칙 번호는 늘 싣는다. 경계 타이머는 기억이 바뀐 뒤 처음 부를 때만 다시 건다. */\n'
    '    fields(): ChangeStampFields {\n'
    '      if (stale) arm();\n'
    '      return { ...(commonMemory ? { commonMemoryStamp: commonMemory } : {}), ...(edges ? { commonMemoryEdges: edges } : {}), rulesStamp: rules };\n'
    '    },\n'
    '    /** 종료 확정 때 부른다. 경계 타이머를 풀고 다시 걸지 않는다. */\n'
    '    dispose(): void { disposed = true; disarm(); },\n'
    '  };\n'
    '}',
]
# common-memory.ts:10 (imported by the file; given here as the same value) and the imported type
EXTRA = 'const EXPIRY_TIMER_MAX_DELAY_MS = 2147483647;\ntype ChangeStampFields = any;\n'
# spec.ts: the port's rule (README.md "Intent / bug / accident")
ISO_PARSE = (r"function isoParse(s: string): number { return /^\d{4}-(0[1-9]|1[0-2])-(0[1-9]|[12]\d|3[01])"
             r"(T([01]\d|2[0-4]):[0-5]\d:[0-5]\d(\.\d{3})?(Z|[+-]([01]\d|2[0-3]):[0-5]\d))?$/.test(s) ? Date.parse(s) : NaN; }")
KD1 = [('next ? Date.parse(next) : NaN', 'next ? isoParse(next) : NaN')]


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
    (dst / 'stamps.ts').write_text(s)
    for old, new in KD1:
        assert s.count(old) == 1, old
        s = s.replace(old, new)
    (dst / 'spec.ts').write_text(s + ISO_PARSE + '\n')
    return dst


# ---------------------------------------------------------------- cases
def days_from_civil(y, m, d):
    y -= m <= 2
    era = y // 400
    yoe = y - era * 400
    doy = (153 * (m + (-3 if m > 2 else 9)) + 2) // 5 + d - 1
    return era * 146097 + yoe * 365 + yoe // 4 - yoe // 100 + doy - 719468


def civil(ms):
    day, rem = divmod(ms, 86_400_000)
    z = day + 719468
    era = z // 146097
    doe = z - era * 146097
    yoe = (doe - doe // 1460 + doe // 36524 - doe // 146096) // 365
    doy = doe - (365 * yoe + yoe // 4 - yoe // 100)
    mp = (5 * doy + 2) // 153
    d = doy - (153 * mp + 2) // 5 + 1
    m = mp + 3 if mp < 10 else mp - 9
    return yoe + era * 400 + (m <= 2), m, d, rem


def iso(ms, form=0):
    """form 0 `.mmmZ`, 1 seconds `Z`, 2 `+09:00` (same instant), 3 date only (midnight UTC instants)"""
    if form == 2:
        y, m, d, rem = civil(ms + 9 * 3_600_000)
        return f'{y:04d}-{m:02d}-{d:02d}T{rem // 3600000:02d}:{rem // 60000 % 60:02d}:{rem // 1000 % 60:02d}.{rem % 1000:03d}+09:00'
    y, m, d, rem = civil(ms)
    if form == 3:
        return f'{y:04d}-{m:02d}-{d:02d}'
    t = f'{y:04d}-{m:02d}-{d:02d}T{rem // 3600000:02d}:{rem // 60000 % 60:02d}:{rem // 1000 % 60:02d}'
    return t + ('Z' if form == 1 else f'.{rem % 1000:03d}Z')


T0 = days_from_civil(2026, 1, 1) * 86_400_000
# (text, ms) with a known instant: the ISO range ends with the widest offsets, 24:00, every form of one instant
GOOD = [(iso(T0), T0), (iso(T0, 1), T0), (iso(T0, 2), T0), (iso(T0, 3), T0), (iso(T0 + 1), T0 + 1),
        (iso(T0 + 86_399_999), T0 + 86_399_999), ('2026-01-01T24:00:00Z', T0 + 86_400_000),
        ('0000-01-01T00:00:00.000+23:59', days_from_civil(0, 1, 1) * 86_400_000 - 86_340_000),
        ('0000-01-01', days_from_civil(0, 1, 1) * 86_400_000),
        ('9999-12-31T23:59:59.999Z', days_from_civil(10000, 1, 1) * 86_400_000 - 1),
        ('9999-12-31T24:00:00.000-23:59', days_from_civil(10000, 1, 1) * 86_400_000 + 86_340_000),
        ('2024-02-29T12:00:00Z', days_from_civil(2024, 2, 29) * 86_400_000 + 43_200_000)]
KD_TEXTS = ['Jan 1 2026', '2026-01-01T00:00Z', '2026', '2026-01-01 00:00:02Z', 'Thu, 01 Jan 2026 00:00:03 GMT',
            '2026-01-01T00:00:00.1Z', '+002026-01-01T00:00:00Z', '2026-01-01T00:00:00', ' 2026-01-01']
BAD = ['', 'x', '2026-13-01', '2026-01-32', '2026-02-30', '2026-01-01T25:00:00Z', '2026-01-01T24:00:01Z',
       '2026-01-01T00:00:00Zx', '2026/01/01', '２０２６-01-01', 'NaN', 'Infinity']


def d_nows(at):
    ns = [at, at - 1, at + 1, at + 49, at + 50, at + 51, at + 50 - MAX, at + 49 - MAX, at + 51 - MAX, T0, 0, SAFE, -SAFE]
    return [n for n in ns if -SAFE <= n <= SAFE]


def gen_d(r):
    cases = []
    for text, at in GOOD:
        for has in (0, 1):
            cases += [{'p': 'D', 'has': has, 'text': text, 'now': n} for n in d_nows(at)]
    for text in KD_TEXTS + BAD:
        cases += [{'p': 'D', 'has': has, 'text': text, 'now': n} for has in (0, 1) for n in (T0, 0)]
    for _ in range(1000):
        at = r.randint(-62167219200000, 253402300799999) if r.random() < 0.3 else T0 + r.randint(-10**10, 10**10)
        d = r.choice([0, 1, 49, 50, 51, MAX - 50, MAX - 49, MAX, r.randint(-10**10, 10**10)])
        cases.append({'p': 'D', 'has': 1, 'text': iso(at, r.choice([0, 1, 2])), 'now': max(-SAFE, min(SAFE, at + 50 - d))})
    return cases


def op(k, now, closed=0, nk=0, text=''):
    return {'k': k, 'now': now, 'closed': closed, 'nk': nk, 'text': text}


def edge_stamps():
    E = []
    add = lambda start, edge, ops: E.append({'p': 'S', 'start': start, 'edge': edge, 'ops': ops})
    t = iso(T0 + 1000)
    add(0, 0, [])
    add(T0, 0, [op('f', T0), op('m', T0), op('f', T0), op('r', T0), op('e', T0), op('f', T0), op('d', T0), op('f', T0)])
    # arm, fire due / one ms early (re-arm) / at the instant, then the next fields re-arms
    for fire_now in (T0 + 999, T0 + 1000, T0 + 1001):
        add(5, 1, [op('f', T0, nk=1, text=t), op('x', fire_now, nk=1, text=t), op('f', fire_now, nk=1, text=t),
                   op('x', T0 + 2000, nk=0), op('f', T0 + 2000)])
    # far instant: the delay caps at MAX, the capped wake re-arms without a bump; delays at the caps' edges
    far = T0 + 3_000_000_000
    add(1, 1, [op('f', T0, nk=1, text=iso(far)), op('x', T0 + MAX, nk=1, text=iso(far)), op('x', far, nk=1, text=iso(far))])
    for d in (MAX - 51, MAX - 50, MAX - 49, -50, -51, -49):
        add(1, 1, [op('f', T0, nk=1, text=iso(T0 + d)), op('x', T0 + d, nk=1, text=iso(T0 + d))])
    # closed at arm, closed at fire, next() throws / undefined / '' / KD text / bad text
    add(1, 1, [op('f', T0, closed=1, nk=1, text=t), op('m', T0), op('f', T0, nk=1, text=t), op('x', T0, closed=1, nk=1, text=t),
               op('f', T0), op('m', T0), op('f', T0, nk=2), op('m', T0), op('f', T0, nk=0), op('m', T0), op('f', T0, nk=1),
               op('m', T0), op('f', T0, nk=1, text='Jan 1 2026'), op('m', T0), op('f', T0, nk=1, text='x')])
    # dispose: pending cleared, fields after dispose does not arm, the late callback stops at `disposed` (no closed())
    add(1, 1, [op('f', T0, nk=1, text=t), op('d', T0), op('x', T0 + 1000), op('l', T0 + 1000), op('m', T0), op('f', T0, nk=1, text=t),
               op('l', T0 + 1000, closed=1)])
    add(1, 1, [op('m', T0), op('d', T0), op('f', T0, nk=1, text=t)])
    # stale without a change: a second fields does not re-arm; bits 1 / 3; memoryChanged(true) alone
    add(1, 1, [op('f', T0, nk=1, text=t), op('f', T0, nk=1, text=t), op('m', T0), op('f', T0, nk=1, text=t), op('e', T0),
               op('f', T0, nk=1, text=t), op('x', T0 + 2000, nk=1, text=t), op('f', T0 + 2000, nk=1, text=t)])
    # rules at the exact-number top: start + ops = 2^53 - 1
    ops = [op('r', T0)] * 10 + [op('f', T0)]
    add(SAFE - len(ops), 0, ops)
    add(SAFE - len(ops), 1, ops)
    return E


def gen_s(r):
    n = r.choice([0, 1, 2, 3, 5, 8, 12, 20, 30, 40])
    edge = int(r.random() < 0.85)
    start = r.choice([0, 1, T0, T0 + r.randint(0, 10**6), SAFE - n])
    clock = T0 + r.randint(-1000, 1000)
    ops = []
    for _ in range(n):
        k = r.choices('merfxld', [14, 6, 8, 30, 24, 3, 3])[0]
        step = r.choice([0, 0, 1, 49, 50, 51, 999, 1000, 1001, 60_000, MAX - 50, MAX, -1, -1000])
        clock += step
        u = r.random()
        if u < 0.08:
            nk, text = 2, ''
        elif u < 0.16:
            nk, text = 0, ''
        else:
            nk = 1
            w = r.random()
            if w < 0.8:
                text = iso(clock + r.choice([-1000, -51, -50, -1, 0, 1, 49, 50, 999, 1000, 1001, 86_400_000, MAX - 51, MAX - 50,
                                             3_000_000_000]), r.choice([0, 0, 1, 2]))
            else:
                text = r.choice(KD_TEXTS + BAD)
        ops.append(op(k, clock, int(r.random() < 0.1), nk, text))
    return {'p': 'S', 'start': start, 'edge': edge, 'ops': ops}


def gen_cases():
    r = random.Random(args.seed)
    return gen_d(r) + edge_stamps() + [gen_s(r) for _ in range(args.random)]


# ---------------------------------------------------------------- harness lines (README.md "Entries")
def hx(s):
    return 'x' + s.encode('utf-8').hex()


def harness_line(cs):
    if cs['p'] == 'D':
        return f"D {cs['has']} {hx(cs['text'])} {cs['now']}"
    return ' '.join(['S', str(cs['start']), str(cs['edge'])]
                    + [f"{o['k']},{o['now']},{o['closed']},{o['nk']},{hx(o['text'])}" for o in cs['ops']])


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
        extra, err = g.build_llvm_objects(sol['ll'], 'chstamps', str(out))
        if err:
            raise RuntimeError(err)
    harness = out / 'main.rs'
    harness.write_text((HERE / 'harness.rs').read_text().replace('@SOL@', sol['rs'])
                       .replace('@HAND@', str(HERE / 'hand/chstamps.rs')))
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
    (WORK / 'cases.txt').write_text('\n'.join(harness_line(cs) for cs in cases) + '\n')
    kinds, logs = {}, {}
    for cs, e in zip(cases, expect):
        kinds[cs['p']] = kinds.get(cs['p'], 0) + 1
        if cs['p'] == 'S':
            for w in e[1].split(' '):
                logs[w[0]] = logs.get(w[0], 0) + 1
    timers = sum(1 for cs, e in zip(cases, expect) if cs['p'] == 'D' and e[1] != '-1')
    print(f'judged: {len(cases)} cases {kinds}; D with a timer {timers}; S log words {dict(sorted(logs.items()))}')
    return cases, expect


def compare(exe, cases, expect, lanes=('hand', 'pruv')):
    p = subprocess.run([str(exe), 'cases', str(WORK / 'cases.txt')], capture_output=True, text=True, timeout=600)
    if p.returncode:
        return None, p.stderr[-500:]
    got = p.stdout.split('\n')[:-1]
    assert len(got) == len(cases), (len(got), len(cases))
    diffs, kd = [], {}
    for cs, (ts, want), line in zip(cases, expect, got):
        h, s = line.split('\t')
        if ts != want:
            kd[f"KD-1 {cs['p']}"] = kd.get(f"KD-1 {cs['p']}", 0) + 1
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
            print('  DIFF', d[0], 'want', d[2], 'got', d[3], json.dumps(d[1], ensure_ascii=False)[:1500])
        failed |= bool(diffs)
    return failed


# ---------------------------------------------------------------- mutants (string edits of root.pruv)
MUTANTS = [
    ('max_delay', '  return 2147483647;', '  return 2147483646;'),
    ('delay_slack', 'let d: i64 = at_ms - now + 50;', 'let d: i64 = at_ms - now + 49;'),
    ('delay_floor', '  if d < 0 {\n    return 0;', '  if d < 0 - 1 {\n    return 0;'),
    ('empty_text', '  if has_next == 0 || len(next_at) == 0 {\n    return no_at();', '  if has_next == 0 {\n    return no_at();'),
    ('fire_gt', 'return now >= at_ms;', 'return now > at_ms;'),
    ('bits_edges', 'b = b + 2;', 'b = b + 1;'),
    ('rules_zero', 'let mut rules: i64 = start;', 'let mut rules: i64 = 0;'),
    ('arm_after_dispose', '        if !disposed {', '        if true {'),
    ('fields_keep_stale', '      if stale {\n        stale = false;', '      if stale {'),
    ('memory_no_stale', '      common_memory = common_memory + 1;\n      stale = true;\n    } else if op == op_memory_edge()',
     '      common_memory = common_memory + 1;\n    } else if op == op_memory_edge()'),
    ('edge_no_count', '      edges = edges + 1;\n      stale = true;\n    } else if op == op_rules()',
     '      stale = true;\n    } else if op == op_rules()'),
    ('fire_no_stale', '        edges = edges + 1;\n        stale = true;\n        out = vec_push::<i64>(move out, out_notify());',
     '        edges = edges + 1;\n        out = vec_push::<i64>(move out, out_notify());'),
    ('fire_disposed_off', '      if disposed {\n        out = vec_push::<i64>(move out, out_stop_disposed());',
     '      if false {\n        out = vec_push::<i64>(move out, out_stop_disposed());'),
    ('fire_closed_off', '} else if args[3 * i + 2] != 0 {', '} else if false {'),
    ('fire_swap', '} else if fire_due(args[3 * i], args[3 * i + 1]) {', '} else if fire_due(args[3 * i + 1], args[3 * i]) {'),
    ('rearm_keep_stale', '      } else {\n        stale = false;\n        out = vec_push::<i64>(move out, out_arm());',
     '      } else {\n        out = vec_push::<i64>(move out, out_arm());'),
    ('dispose_off', '      disposed = true;', '      disposed = false;'),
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


# ---------------------------------------------------------------- structure (fn names, order, loop / push spots)
def run_structure():
    """the same fns in the same order (hand's iso helpers are the lib's ms_from_iso; root's no_at is hand's i64::MIN) and
    the same count of loops, branches and output pushes in fold_stamps."""
    hand = (HERE / 'hand/chstamps.rs').read_text()
    root = ROOT.read_text()
    hf = [m for m in re.findall(r'^(?:pub )?fn (\w+)', hand, re.M) if m not in ('days_from_civil', 'digits', 'iso_parse')]
    rf = [m for m in re.findall(r'^(?:pub )?fn (\w+)', root, re.M) if m not in ('no_at',)]
    diffs = 0 if hf == rf else 1
    print(f'fns hand {hf}\nfns root {rf}\nfn diff {diffs}')

    def body(src, name):
        i = src.index(f'fn {name}(')
        j = src.find('\nfn ', i + 1)
        k = src.find('\npub fn ', i + 1)
        return src[i:min(x for x in (j, k, len(src)) if x > 0)]
    for f in ('fold_stamps', 'delay_for', 'arm_delay', 'next_at_ms', 'present_bits'):
        hb, rb = body(hand, f), body(root, f)
        h = (hb.count('while '), hb.count('if '), hb.count('out.push('))
        r = (rb.count('while '), rb.count('if '), rb.count('vec_push'))
        print(f'  {f}: hand loops/ifs/pushes {h}, root {r}')
        diffs += h != r
    print(f'structure diff vs hand: {diffs}')
    return bool(diffs)


# ---------------------------------------------------------------- perf (smoke, loaded)
def run_perf():
    sizes = args.sizes.split(',')
    for _, backend in c.PAIRS:
        exe, err = build(backend, f'rs_{backend}')
        if err:
            print(f'rs/{backend}: compile/verify failed: {err}'); continue
        rows = {}
        for n in sizes:
            p = subprocess.run([str(exe), 'perf', str(args.rounds), n, str(args.iso if n == sizes[-1] else 1)],
                               capture_output=True, text=True, timeout=1800)
            if p.returncode:
                print(f'rs/{backend}: perf failed {p.stderr[-500:]}'); break
            for line in p.stdout.splitlines():
                j = json.loads(line)
                if j['n'] > 1:
                    rows[(j['lane'], j['n'])] = j
        print(f'\nrs/{backend} perf, smoke, loaded (median ns over {args.rounds} rounds; ratio = Pruv / hand; allocs per round)')
        for (lane, n), j in sorted(rows.items(), key=lambda kv: (kv[0][0], kv[0][1])):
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
