"""LMAP-DZ / LMAP-ABO runner: generated cases (boundaries + random + fixed) judged by Node on the pinned Lair source ranges,
hand Rust and Pruv compared on rs/rust and rs/llvm; mutants of root.pruv; the structure check against hand; smoke perf.
usage: run.py [--only cases|mutants|structure|perf] [--seed N] [--random N] [--rounds N] [--sizes M,L] [--iso N]
              [--lair-copy DIR]"""
# Judged Lair source (lines and hashes: RANGES below). src/backend/change-stamps.ts: ExpiryEdge, createChangeStamps.
# src/shared/common-memory.ts: EXPIRY_TIMER_MAX_DELAY_MS.
import sys
sys.dont_write_bytecode = True
import argparse, hashlib, importlib.util, json, os, platform, random, re, shutil, subprocess
from pathlib import Path
HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
LIB = HERE.parent / 'lib'
REPO = HERE.parents[2]
sys.path.insert(0, str(REPO / 'tests'))
import llvm_lto  # noqa: E402
LAIR = Path(os.environ.get('LAIR_REPO', Path.home() / 'Projects/lair'))
LAIR_COMMIT = 'dc75b4738'
SRC = 'src/backend/change-stamps.ts'
COMMON = 'src/shared/common-memory.ts'
HAND = HERE / 'hand/chstamps.rs'
# (path, first line, last line, sha256 of those lines joined by '\n'), asserted on the source before the judge runs.
RANGES = [
    (COMMON, 10, 10, '5abc4b1ce2d59d1760f3e64b60bdd903c2d6ec72751806aa475219185608519c'),
    (SRC, 11, 18, '20194cf665fc95e7b90cddcccfdd1dddc9e5e5b10f34dd84d0b3f6ff91888971'),
    (SRC, 20, 60, '6a9ecd159708e4f5d568981243139d4579c7801a43c5bc988caa3e176d8caf97'),
]
spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
c = importlib.util.module_from_spec(spec); spec.loader.exec_module(c)

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['cases', 'mutants', 'structure', 'perf'])
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=3000)
ap.add_argument('--rounds', type=int, default=9)
ap.add_argument('--sizes', default='10000,1000000', help='perf fold_stamps op counts for the M and L cells')
ap.add_argument('--iso', type=int, default=100000, help='perf arm_delay ISO stamp count (L cell)')
ap.add_argument('--lair-copy', help=f'a folder holding {SRC} and {COMMON} at LAIR_COMMIT (lanes without the Lair repo)')
args = ap.parse_args()

WORK.mkdir(exist_ok=True)
ROOT = HERE / 'root.pruv'
MAX = 2147483647
SAFE = 9007199254740991

# the type change-stamps.ts imports and the judged ranges only annotate with
EXTRA = 'type ChangeStampFields = any;\n'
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
    blocks, texts = [], {}
    for path, first, last, digest in RANGES:
        if path not in texts:
            if args.lair_copy:
                texts[path] = (Path(args.lair_copy) / path).read_text(encoding='utf-8')
            else:
                texts[path] = subprocess.run(['git', '-C', str(LAIR), 'show', f'{LAIR_COMMIT}:{path}'], capture_output=True,
                                             text=True, check=True).stdout
        block = '\n'.join(texts[path].split('\n')[first - 1:last])
        if hashlib.sha256(block.encode()).hexdigest() != digest:
            raise RuntimeError(f'{path} {first}-{last} differs from {LAIR_COMMIT}')
        blocks.append(block)
    count = sum(last - first + 1 for _, first, last, _ in RANGES)
    print(f'source: {count} lines in {len(RANGES)} ranges match {LAIR_COMMIT} (number, sha256)', flush=True)
    assert blocks[0].startswith('export ')
    s = EXTRA + '\n'.join([blocks[0][len('export '):], *blocks[1:]]) + '\n'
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


def fixed_cases():
    """hand-picked cases of the Op / Event shape, on top of the generators"""
    F = []
    add = lambda start, edge, ops: F.append({'p': 'S', 'start': start, 'edge': edge, 'ops': ops})
    at = T0 + 1000
    t = iso(at)
    read = lambda now: op('f', now, nk=1, text=t)
    add(0, 1, [])
    for edge in (0, 1):
        # one op of each kind on a fresh state (x and l have no timer yet: the host skips them)
        for k in 'merfxld':
            add(0, edge, [op(k, T0, nk=1, text=t)])
        # fields twice: one arm; memoryChanged(true) then fields: both keys
        add(7, edge, [read(T0), read(T0)])
        add(7, edge, [op('e', T0), read(T0)])
        # start 0 and the largest start the domain takes
        ops = [op('m', T0), op('r', T0), read(T0)]
        add(0, edge, ops)
        add(SAFE - len(ops), edge, ops)
    # fire after dispose / while closed / due exactly at the instant / not due by 1 ms, then a read
    add(3, 1, [read(T0), op('d', T0), op('l', at), read(at)])
    add(3, 1, [read(T0), op('x', at, closed=1, nk=1, text=t), read(at)])
    add(3, 1, [read(T0), op('x', at, nk=1, text=t), read(at)])
    add(3, 1, [read(T0), op('x', at - 1, nk=1, text=t), read(at - 1)])
    # arm delays at the clamp edges: at - now + 50 = -1, 0, 1, MAX-1, MAX, MAX+1
    for d in (-1, 0, 1, MAX - 1, MAX, MAX + 1):
        F.append({'p': 'D', 'has': 1, 'text': t, 'now': at + 50 - d})
    # next() absent, empty, each ISO form, a KD-1 text
    F.append({'p': 'D', 'has': 0, 'text': '', 'now': T0})
    F.append({'p': 'D', 'has': 1, 'text': '', 'now': T0})
    for form in (0, 1, 2, 3):
        F.append({'p': 'D', 'has': 1, 'text': iso(T0, form), 'now': T0})
    F.append({'p': 'D', 'has': 1, 'text': 'Jan 1 2026', 'now': T0})
    return F


def gen_cases():
    r = random.Random(args.seed)
    return gen_d(r) + edge_stamps() + [gen_s(r) for _ in range(args.random)] + fixed_cases()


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
        clang = os.environ.get('PRUV_CLANG') or shutil.which('clang') or 'clang'
        extra = llvm_lto.bench_link_args(clang, sol['ll'], REPO / 'pruvc/runtime.c', 'chstamps', rustc=g.RUSTC)
    harness = out / 'main.rs'
    harness.write_text((HERE / 'harness.rs').read_text().replace('@SOL@', sol['rs'])
                       .replace('@HAND@', str(HAND)))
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
    print(f'judged: {len(cases)} cases ({len(fixed_cases())} fixed) {kinds}; D with a timer {timers}; S log words {dict(sorted(logs.items()))}')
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
    ('empty_text', '  if !has_next || len(next_at) == 0 {\n    return None;', '  if !has_next {\n    return None;'),
    ('fire_gt', 'return now >= at_ms;', 'return now > at_ms;'),
    ('fields_swap', 'Event::Fields(common_memory, edges, rules));', 'Event::Fields(edges, common_memory, rules));'),
    ('rules_zero', 'let mut rules: i64 = start;', 'let mut rules: i64 = 0;'),
    ('arm_after_dispose', '          if !disposed {', '          if true {'),
    ('fields_keep_stale', '        if stale {\n          stale = false;\n', '        if stale {\n'),
    ('memory_no_stale', '      Op::Memory => {\n        common_memory = common_memory + 1;\n        stale = true;\n',
     '      Op::Memory => {\n        common_memory = common_memory + 1;\n'),
    ('edge_no_count', '      Op::MemoryEdge => {\n        common_memory = common_memory + 1;\n        edges = edges + 1;\n',
     '      Op::MemoryEdge => {\n        common_memory = common_memory + 1;\n'),
    ('fire_no_stale', '          stale = true;\n          out = vec_push::<Event>(move out, Event::Notify);',
     '          out = vec_push::<Event>(move out, Event::Notify);'),
    ('fire_disposed_off', '        if disposed {\n          out = vec_push::<Event>(move out, Event::StopDisposed);',
     '        if false {\n          out = vec_push::<Event>(move out, Event::StopDisposed);'),
    ('fire_closed_off', '} else if closed {', '} else if false {'),
    ('fire_swap', '} else if fire_due(at, now) {', '} else if fire_due(now, at) {'),
    ('rearm_keep_stale', '          stale = false;\n          out = vec_push::<Event>(move out, Event::Arm);\n        }\n      }\n      Op::Dispose',
     '          out = vec_push::<Event>(move out, Event::Arm);\n        }\n      }\n      Op::Dispose'),
    ('dispose_off', '        disposed = true;', '        disposed = false;'),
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


# ---------------------------------------------------------------- structure (types, fns, per-fn shape)
def run_structure():
    """root.pruv against the hand: the same types (member names) and fns in file order, and per fn the same count of
    loops, ifs, matches, match arms, equality tests and pushes. The hand's ISO parser is the lib's `ms_from_iso`."""
    def code(path):
        text = re.sub(r'//[^\n]*', '', path.read_text(encoding='utf-8'))
        return re.sub(r'(?m)^\s*(requires|ensures|invariant|decreases)\b[^\n]*\n', '', text)

    def types(src):
        out = []
        for kind, name, body in re.findall(r'^(?:pub )?(struct|enum) (\w+) \{(.*?)\}', src, re.M | re.S):
            body = re.sub(r'\([^)]*\)', '', body)
            out.append((kind, name, tuple(re.sub(r'^pub ', '', m.strip()).split(':')[0] for m in body.split(',')
                                          if m.strip())))
        return out

    def fns(src):
        starts = list(re.finditer(r'^(?:pub )?fn (\w+)', src, re.M))
        ends = [m.start() for m in starts[1:]] + [len(src)]
        return [(m.group(1), src[m.start():end]) for m, end in zip(starts, ends)
                if m.group(1) not in ('days_from_civil', 'digits', 'iso_parse')]

    forms = (r'\b(?:while|for)\s', r'\bif\s', r'\bmatch\s', r'=>', r'[=!]=', r'\.push\(|\bvec_push\b')
    hand, root = code(HAND), code(HERE / 'root.pruv')
    diffs = 0
    ht, rt = types(hand), types(root)
    if ht != rt:
        diffs += 1
        print(f'types differ:\n  hand {ht}\n  root {rt}')
    hf, rf = fns(hand), fns(root)
    if [n for n, _ in hf] != [n for n, _ in rf]:
        diffs += 1
        print(f'fns differ:\n  hand {[n for n, _ in hf]}\n  root {[n for n, _ in rf]}')
    for (name, h), (_, g) in zip(hf, rf):
        a, b = [[len(re.findall(f, body)) for f in forms] for body in (h, g)]
        if a != b:
            diffs += 1
            print(f'  {name}: hand loop/if/match/arm/eq/push {a}, root {b}')
    print(f'structure diff vs hand: {diffs} ({len(hf)} fns, {len(ht)} types)', flush=True)
    return bool(diffs)


# ---------------------------------------------------------------- perf (smoke)
def memory(exe, lane, n_fold, n_iso):
    """one run of one lane in its own process: allocations, peak heap bytes, max RSS KiB"""
    p = subprocess.Popen([str(exe), 'mem', lane, str(n_fold), str(n_iso)], stdout=subprocess.PIPE, text=True)
    out = p.stdout.read()
    _, status, usage = os.wait4(p.pid, 0)
    p.returncode = os.waitstatus_to_exitcode(status)
    if p.returncode:
        raise RuntimeError(f'mem {lane} exited {p.returncode}')
    j = json.loads(out)
    j['rss_kib'] = usage.ru_maxrss // 1024 if sys.platform == 'darwin' else usage.ru_maxrss
    return j


def run_perf():
    m, big = (int(x) for x in args.sizes.split(','))
    # (cell, lane, perf run's n_fold / n_iso, memory run's n_fold / n_iso)
    cells = [(f'fold n={m}', 'fold', (m, 1), (m, 1)), (f'fold n={big}', 'fold', (big, args.iso), (big, 1)),
             ('fold tiny (one Fields op)', 'tiny', (big, args.iso), (1, 1)),
             (f'arm n={args.iso}', 'arm', (big, args.iso), (1, args.iso))]
    for _, backend in c.PAIRS:
        exe, err = build(backend, f'rs_{backend}')
        if err:
            print(f'rs/{backend}: compile/verify failed: {err}'); continue
        runs = {}
        for key in dict.fromkeys(cell[2] for cell in cells):
            p = subprocess.run([str(exe), 'perf', str(args.rounds), str(key[0]), str(key[1])],
                               capture_output=True, text=True, timeout=1800, check=True)
            runs[key] = {j['lane']: j for j in map(json.loads, p.stdout.splitlines())}
        print(f'\nrs/{backend} perf, smoke ({platform.system()}; median ns over {args.rounds} rounds; ratio = Pruv / hand)')
        for name, lane, key, mem_key in cells:
            h, s = runs[key][f'{lane}_hand'], runs[key][f'{lane}_pruv']
            hm, sm = (memory(exe, f'{lane}_{side}', *mem_key) for side in ('hand', 'pruv'))
            print(f"  {name:<26} ns/item pruv {s['per_call_ns']:9.3f} hand {h['per_call_ns']:9.3f} "
                  f"time {s['median_ns'] / max(h['median_ns'], 1):6.3f}; allocs {sm['allocs']}/{hm['allocs']}; "
                  f"peak heap B {sm['peak_bytes']}/{hm['peak_bytes']}; max RSS KiB {sm['rss_kib']}/{hm['rss_kib']} "
                  f"({sm['rss_kib'] / hm['rss_kib']:.3f}){'' if s['check'] == h['check'] else '  CHECK MISMATCH'}", flush=True)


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
