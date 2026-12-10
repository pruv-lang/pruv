"""LG-TIME-F runner: generated cases (100k instants, ISO texts, boundaries + random) judged by Node on the Lair source at
17101ad5, hand Rust and Pruv compared on rs/rust and rs/llvm (every entry runs on both); mutants of root.pruv and of the
isotime lib; a small perf cell (M/L calls) of iso_from_ms / ms_from_iso against hand.
usage: run.py [--only cases|mutants|perf] [--seed N] [--random N] [--rounds N] [--lair-copy DIR]"""
import sys
sys.dont_write_bytecode = True
import argparse, importlib.util, json, os, random, re, shutil, subprocess
from pathlib import Path
HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
LIB = HERE.parent / 'lib'
LAIR = Path(os.environ.get('LAIR_REPO', str(Path.home() / 'Projects/lair')))
LAIR_COMMIT = '17101ad5'
spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
c = importlib.util.module_from_spec(spec); spec.loader.exec_module(c)
LANES = c.PAIRS

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['cases', 'mutants', 'perf'])
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=100000, help='random instants for toISOString and its parse')
ap.add_argument('--rounds', type=int, default=9)
ap.add_argument('--cells', default='10000,1000000', help='perf cells: calls per round (M, L)')
ap.add_argument('--lair-copy', help='a folder holding the two src/ files at LAIR_COMMIT (lanes without the Lair repo)')
args = ap.parse_args()

WORK.mkdir(exist_ok=True)
g, run = c.configure(WORK)
ROOT, HAND = HERE / 'root.pruv', HERE / 'hand/isotime.rs'

# The exact source lines judged, per file, in order; each asserted once against the file at LAIR_COMMIT:
# limit-now.ts lines 11-15 (evidenceAlive) and 97-104 (RESET_NEAR_MS, resetIsNear), budget-display.ts lines 19-23
# (budgetShownMinutes). RESET_NEAR_MS is not exported, so lair.ts appends one export line (EXPORTS) with it and
# `parseIso`, the host Date.parse as the judge of the ISO entries.
LIMIT = 'src/logic/limit-now.ts'
BUDGET = 'src/logic/budget-display.ts'
PIECES = [
    (LIMIT, r'''/** 요청 전용 창의 증거가 아직 살아 있나. 길이나 받은 시각을 모르면 살아 있다고 보지 않는다. */
export function evidenceAlive(window: LimitWindow, now: number): boolean {
  const checked = Date.parse(window.checkedAt);
  return typeof window.minutes === 'number' && Number.isFinite(checked) && checked + window.minutes * 60_000 > now;
}'''),
    (LIMIT, r'''/** 원래 초기화가 이 시간 안이면 초기화권을 아낄 수 있다고 눈에 띄게 알린다(docs/notes/codex-reset-credits-2026-11-03.md). */
const RESET_NEAR_MS = 48 * 60 * 60 * 1000;

/** 원래 초기화 예정이 곧인가. 시각을 모르거나 지났으면 거짓이다. 안내용이고 한도 판정에 쓰지 않는다. */
export function resetIsNear(resetsAt: string | undefined, now = Date.now()): boolean {
  const at = resetsAt ? Date.parse(resetsAt) : NaN;
  return Number.isFinite(at) && at > now && at - now <= RESET_NEAR_MS;
}'''),
    (BUDGET, r'''/** 표시 분: 쓴 실행 시간 + 지금 소비 중인 구간(activeSince)부터 now(밀리초 시각)까지. */
export function budgetShownMinutes(budget: RequestBudget, now: number): number {
  const running = budget.activeSince ? Math.max(0, now - Date.parse(budget.activeSince)) : 0;
  return Math.floor((budget.used.activeMs + (Number.isFinite(running) ? running : 0)) / 60000);
}'''),
]
EXPORTS = 'export { RESET_NEAR_MS };\nexport const parseIso = (s: string): number => Date.parse(s);'
# spec.ts: the port's rule (README KD-1): Date.parse only on the two ISO forms of R-6k-1, NaN on every other text.
# The field ranges are checked here too: V8 reads an out-of-range ISO-shaped text (`0001-01-32`) again as a legacy date.
ISO_PARSE = (r"function isoParse(s: string): number { return /^\d{4}-(0[1-9]|1[0-2])-(0[1-9]|[12]\d|3[01])"
             r"(T([01]\d|2[0-4]):[0-5]\d:[0-5]\d(\.\d{3})?(Z|[+-]([01]\d|2[0-3]):[0-5]\d))?$/.test(s) ? Date.parse(s) : NaN; }")
SPEC_EDITS = [('Date.parse(', 'isoParse(', 4)]


def source_text(path):
    if args.lair_copy:
        return (Path(args.lair_copy) / path).read_text()
    return subprocess.run(['git', '-C', str(LAIR), 'show', f'{LAIR_COMMIT}:{path}'], capture_output=True, text=True,
                          check=True).stdout


def lair_copy():
    """lair.ts (the judged lines as of LAIR_COMMIT + EXPORTS), spec.ts (lair.ts + SPEC_EDITS + isoParse)"""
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
    s = '\n\n'.join(w for _, w in PIECES) + '\n\n' + EXPORTS + '\n'
    (dst / 'lair.ts').write_text(s)
    for old, new, k in SPEC_EDITS:
        assert s.count(old) == k, old
        s = s.replace(old, new)
    (dst / 'spec.ts').write_text(s + ISO_PARSE + '\n')
    return dst


# ---------------------------------------------------------------- cases
ISO_MIN, ISO_MAX, DAY = -62167219200000, 253402300799999, 86400000
JS_MAX = 8640000000000000


def hx(s):
    return s.encode('utf-8').hex() or '-'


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


def zone_text(off):
    """an offset in minutes as `+HH:MM` / `-HH:MM`"""
    return f"{'-' if off < 0 else '+'}{abs(off) // 60:02}:{abs(off) % 60:02}"


def edge_instants():
    out = {ISO_MIN, ISO_MIN + 1, ISO_MAX, ISO_MAX - 1, 0, -1, 1, DAY - 1, DAY, -DAY, 1733360000123}
    for y in (0, 1, 3, 4, 99, 100, 101, 399, 400, 401, 1582, 1600, 1899, 1900, 1968, 1969, 1970, 1971, 1999, 2000, 2024,
              2038, 2100, 2400, 9998, 9999):
        leap = y % 4 == 0 and (y % 100 != 0 or y % 400 == 0)
        for m, d in ((1, 1), (2, 28), (2, 29), (3, 1), (12, 31)):
            if (m, d) == (2, 29) and not leap:
                continue
            base = days_from_civil(y, m, d) * DAY
            for t in (0, 1, 999, 1000, 59999, 3599999, DAY - 1):
                for e in (-1, 0, 1):
                    out.add(base + t + e)
    return sorted(v for v in out if ISO_MIN <= v <= ISO_MAX)


# Texts Node's Date.parse takes that the port refuses (README KD-1) and texts both refuse
KD_TEXTS = ['2020-01-01T10:00Z', '2020-01-01T10:00:00.1Z', '2020-01-01T10:00:00.12Z', '2020-01-01T10:00:00.1234Z',
            '2020-01-01t10:00:00Z', '2020-01-01T10:00:00z', '2020-01-01T10:00:00+1400', '2020-01-01 10:00:00Z',
            '2020', '2020-01', '+010000-01-01T00:00:00Z', '+002020-01-01T00:00:00.000Z', '-000001-01-01T00:00:00Z',
            ' 2020-01-01T00:00:00Z', '2020-01-01T00:00:00', '2020-01-01T00:00', 'Thu, 01 Jan 1970 00:00:00 GMT',
            'Jan 1 2020', '1/2/2020', '2020-01-01T00:00:00 Z', '2020-01-01T00:00:00.000+09', '2020-01-01Z',
            '2020-1-1', '2020-01-01T1:00:00Z']
BAD_TEXTS = ['', 'x', '0001-01-32', '2021-06-32T00:00:00Z', '2021-13-01T00:00:00Z', '2020-00-01', '2020-13-01', '2020-01-00', '2020-01-32', '2020-01-01T25:00:00Z',
             '2020-01-01T24:00:01Z', '2020-01-01T24:01:00Z', '2020-01-01T24:00:00.001Z', '2020-01-01T23:60:00Z',
             '2020-01-01T23:59:60Z', '2020-01-01T00:00:00+24:00', '2020-01-01T00:00:00+23:60', '2020-01-01T00:00:00+14:60',
             '2020-01-01T00:00:00Zx', '2020-01-01T00:00:00.000Zx', '2020/01/01', '2020-01-01T00-00-00Z',
             '2020-01-01T00:00:00,000Z', '2020-01-é1', '２０２０-01-01', '2020-01-01T00:00:00.000+0900x',
             '2020-01-01T00:00:00.00aZ', '9999-12-31T23:59:59.999+00:0a']
GOOD_TEXTS = ['2020-02-30', '2021-02-29', '2020-04-31', '2020-02-31T12:00:00Z', '2020-01-01T24:00:00Z',
              '2020-01-01T24:00:00.000Z', '2020-01-01T24:00:00+05:30', '9999-12-31T24:00:00Z', '0000-01-01T00:00:00+23:59',
              '9999-12-31T23:59:59.999-23:59', '0000-01-01', '9999-12-31', '0000-01-01T00:00:00.000Z',
              '2020-01-01T00:00:00+14:00', '2020-01-01T00:00:00-12:00', '2020-01-01T00:00:00+00:00', '2020-01-01T00:00:00-00:00']


def r_text(r):
    """a text from one random instant, in one of the two ISO forms (or the date alone), sometimes mutated"""
    ms = r.randint(ISO_MIN, ISO_MAX) if r.random() < 0.5 else r.randint(1_500_000_000_000, 2_000_000_000_000)
    k = r.random()
    if k < 0.15:
        t = iso(ms)[:10]
    else:
        zone = 'Z' if r.random() < 0.5 else zone_text(r.choice([0, 1, -1, 540, -480, 330, 1439, -1439, r.randint(-1439, 1439)]))
        t = iso(ms, frac=r.random() < 0.6, zone=zone)
    if r.random() < 0.1:
        i = r.randrange(len(t))
        t = t[:i] + r.choice('0123456789-:T.Z+ xé') + t[i + 1:]
    return t


def any_text(r):
    k = r.random()
    if k < 0.75:
        return r_text(r)
    return r.choice(KD_TEXTS + BAD_TEXTS + GOOD_TEXTS)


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


def clamp_now(v):
    return max(-JS_MAX, min(JS_MAX, v))


MINUTES = [0, 1, -1, 5, 60, 300, 1440, 10080, 43200, 200_000_000_000, 200_000_000_001, -200_000_000_000,
           -200_000_000_001, 1_000_000_000_000, -1_000_000_000_000, 150_000_000_000, 144_000_000_000]


def a_case(r):
    t = any_text(r)
    at = py_parse(t)
    mins = [0, 0] if r.random() < 0.1 else [1, r.choice(MINUTES) if r.random() < 0.7 else r.randint(-100000, 100000)]
    if at is None or r.random() < 0.1:
        now = r.choice([0, JS_MAX, -JS_MAX, r.randint(-JS_MAX, JS_MAX)])
    else:
        now = clamp_now(at + mins[1] * 60000 + r.choice([-1, 0, 1, -60000, 60000, r.randint(-10**9, 10**9)]))
    return {'p': 'A', 'text': hx(t), 'minutes': mins, 'now': now}


def n_case(r):
    if r.random() < 0.08:
        return {'p': 'N', 'at': r.choice([[0, '-'], [1, '-']]), 'now': r.randint(-JS_MAX, JS_MAX)}
    t = any_text(r)
    at = py_parse(t)
    if at is None or r.random() < 0.05:
        now = r.randint(-JS_MAX, JS_MAX)
    else:
        now = clamp_now(at - r.choice([0, 1, -1, 172_800_000, 172_799_999, 172_800_001, r.randint(-10**9, 3 * 10**8)]))
    return {'p': 'N', 'at': [1, hx(t)], 'now': now}


ACTIVE = [0, 1, 59999, 60000, 60001, -1, -59999, -60000, -60001, 2**48, -2**48, 2**48 - 1, 3_599_999, 3_600_000]


def b_case(r):
    active = r.choice(ACTIVE) if r.random() < 0.5 else r.randint(0, 10**10)
    if r.random() < 0.15:
        since = r.choice([[0, '-'], [1, '-']])
        at = None
    else:
        t = any_text(r)
        since, at = [1, hx(t)], py_parse(t)
    if at is None or r.random() < 0.05:
        now = r.choice([0, JS_MAX, -JS_MAX, r.randint(-JS_MAX, JS_MAX)])
    else:
        k = r.choice([0, 1, 2, 59, 60, 1440, r.randint(0, 10**6), -1])
        now = clamp_now(at + k * 60000 - active % 60000 + r.choice([-1, 0, 1, 0, r.randint(-60000, 60000)]))
    return {'p': 'B', 'active': active, 'since': since, 'now': now}


def gen_cases():
    r = random.Random(args.seed)
    cases = [{'p': 'C'}]
    cases += [{'p': 'I', 'ms': ms} for ms in edge_instants()]
    for _ in range(args.random):
        cases.append({'p': 'I', 'ms': r.randint(ISO_MIN, ISO_MAX) if r.random() < 0.8
                      else r.randint(1_500_000_000_000, 2_000_000_000_000)})
    texts = KD_TEXTS + BAD_TEXTS + GOOD_TEXTS
    for ms in edge_instants()[::7]:
        for off in (0, 1, -1, 1439, -1439):
            texts += [iso(ms, zone=zone_text(off)), iso(ms, frac=False, zone=zone_text(off)), iso(ms, frac=False)]
    texts += [r_text(r) for _ in range(20000)]
    cases += [{'p': 'Q', 'text': hx(t)} for t in texts]
    cases += [a_case(r) for _ in range(8000)]
    cases += [{'p': 'A', 'text': hx(t), 'minutes': m, 'now': 0} for t in ('', '2020-01-01') for m in ([0, 0], [1, 1])]
    cases += [n_case(r) for _ in range(8000)]
    cases += [b_case(r) for _ in range(8000)]
    return cases


def harness_line(cs):
    p = cs['p']
    if p == 'C':
        return 'C'
    if p == 'I':
        return f"I {cs['ms']}"
    if p == 'Q':
        return f"Q {cs['text']}"
    if p == 'A':
        return f"A {cs['text']} {cs['minutes'][0]} {cs['minutes'][1]} {cs['now']}"
    if p == 'N':
        return f"N {cs['at'][0]} {cs['at'][1]} {cs['now']}"
    return f"B {cs['active']} {cs['since'][0]} {cs['since'][1]} {cs['now']}"


OUTIMPL = 'impl Txt for sol::pruv_owned::PruvText { fn utf8(&self) -> &[u8] { self.as_slice() } }'


def build(backend, tag, root=None, lib=None):
    """root / lib: optional mutant root.pruv and lib folder. Returns (exe, err)."""
    root, lib = root or ROOT, lib or LIB
    out = WORK / tag
    out.mkdir(exist_ok=True)
    sol = g.compile_pruv('rs', str(root), str(out), backend, ['--lib', str(lib)])
    if sol['rc']:
        return None, sol['errors'] or sol['stderr']
    extra = []
    if sol['ll']:
        extra, err = g.build_llvm_objects(sol['ll'], 'isotime', str(out))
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
    (WORK / 'cases.json').write_text(json.dumps(cases))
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


def show_case(cs):
    t = dict(cs)
    for k in ('text',):
        if k in t and t[k] != '-':
            t[k] = bytes.fromhex(t[k]).decode()
    return t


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
              f'KD-1 (host Date.parse takes a non-ISO text) judged by spec: {sum(kd.values())} {kd}')
        for lane, cs, want, got in diffs[:10]:
            print('  DIFF', lane, str(show_case(cs))[:300], '\n    want', want[:200], '\n    got ', got[:200])
        failed |= bool(diffs)
    return failed


# ---------------------------------------------------------------- mutants (q_mutants style: string edits)
# (file, name, old, new): file `root` is root.pruv, `lib` is bench/l3/lib/isotime.pruv
MUTANTS = [
    ('root', 'alive_gt', 'return checked + m * 60000 > now;', 'return checked + m * 60000 >= now;'),
    ('root', 'alive_big', 'if m > 200000000000 {\n    return true;', 'if m > 200000000000 {\n    return false;'),
    ('root', 'alive_none', '    None => { return false; },\n    Some(v) => { m = v; }', '    None => { return true; },\n    Some(v) => { m = v; }'),
    ('root', 'near_after', 'return at > now && at - now', 'return at >= now && at - now'),
    ('root', 'near_le', 'at - now <= reset_near_ms()', 'at - now < reset_near_ms()'),
    ('root', 'near_ms', 'return 48 * 60 * 60 * 1000;', 'return 47 * 60 * 60 * 1000;'),
    ('root', 'run_max', 'if now - at > 0 {', 'if now - at < 0 {'),
    ('root', 'floor_neg', 'return 0 - (0 - sum + 59999) / 60000;', 'return 0 - (0 - sum) / 60000;'),
    ('lib', 'leap100', 'let doe: i64 = yoe * 365 + yoe / 4 - yoe / 100 + doy;', 'let doe: i64 = yoe * 365 + yoe / 4 + doy;'),
    ('lib', 'mar_shift', 'let mut m: i64 = mp + 3;', 'let mut m: i64 = mp + 2;'),
    ('lib', 'hour25', 'h < 0 || h > 24 ||', 'h < 0 || h > 25 ||'),
    ('lib', 'h24_frac', 'if h == 24 && (mi != 0 || s != 0 || f != 0) {', 'if h == 24 && (mi != 0 || s != 0) {'),
    ('lib', 'off_hour', 'oh < 0 || oh > 23', 'oh < 0 || oh > 24'),
    ('lib', 'off_sign', 'if sign == 45 {\n      off = 0 - off;', 'if sign == 43 {\n      off = 0 - off;'),
    ('lib', 'frac_dot', 'text[19] != 46', 'text[19] != 44'),
    ('lib', 'day31', 'd < 1 || d > 31', 'd < 1 || d > 30'),
    ('lib', 'len25', 'n != 24 && n != 25', 'n != 24 && n != 26'),
    ('lib', 'zone_z', 'if text[zone] != 90 {', 'if text[zone] != 122 {'),
    ('lib', 'digit_hi', 'if c < 48 || c > 57 {', 'if c < 48 || c > 58 {'),
    ('lib', 'sec_out', 'out = string_push_int_pad(move out, s, 2);', 'out = string_push_int_pad(move out, mi, 2);'),
]


VERIFY_CODES = {'ensures', 'assert', 'requires', 'invariant_entry', 'invariant_preserved', 'decreases'}


def run_mutants(cases, expect):
    mdir = WORK / 'mutants'
    mdir.mkdir(exist_ok=True)
    results = []
    srcs = {'root': ROOT.read_text(), 'lib': (LIB / 'isotime.pruv').read_text()}
    for file, name, old, new in MUTANTS:
        assert srcs[file].count(old) == 1, name
        d = mdir / name
        if d.exists():
            shutil.rmtree(d)
        (d / 'lib').mkdir(parents=True)
        (d / 'root.pruv').write_text(srcs['root'].replace(old, new) if file == 'root' else srcs['root'])
        (d / 'lib/isotime.pruv').write_text(srcs['lib'].replace(old, new) if file == 'lib' else srcs['lib'])
        exe, err = build('rust', f'mut_{name}', d / 'root.pruv', d / 'lib')
        if err:
            # only a verifier diagnostic kills; a compiler that did not run or crashed is BROKEN, not a kill
            code = err[0].get('code') if isinstance(err, list) and err and isinstance(err[0], dict) else None
            status = f'rejected ({code})' if code in VERIFY_CODES else f'BROKEN ({str(err)[:120]})'
        else:
            res, rerr = compare(exe, cases, expect, lanes=('pruv',))
            status = 'detected (runner failed)' if rerr else f'detected ({len(res[0])} cases)' if res[0] else 'SURVIVED'
        results.append({'mutant': name, 'file': file, 'status': status})
        print(f'mutant {file}:{name}: {status}', flush=True)
    (WORK / 'mutants.json').write_text(json.dumps(results, indent=1))
    return any(r['status'] == 'SURVIVED' or r['status'].startswith('BROKEN') for r in results)


# ---------------------------------------------------------------- perf
def run_perf():
    failed = False
    for _, backend in LANES:
        exe, err = build(backend, f'rs_{backend}')
        if err:
            print(f'rs/{backend}: compile/verify failed: {err}'); failed = True; continue
        rows = {}
        for calls in args.cells.split(','):
            p = subprocess.run([str(exe), 'perf', str(args.rounds), calls], capture_output=True, text=True, timeout=1800)
            if p.returncode:
                print(f'rs/{backend}: perf failed {p.stderr[-500:]}'); failed = True; break
            for line in p.stdout.splitlines():
                j = json.loads(line)
                rows[(j['lane'], j['n'])] = j
        print(f'\nrs/{backend} perf (median ns per call over {args.rounds} rounds; ratio = Pruv / hand; allocs per round)')
        for (lane, n), j in rows.items():
            if lane.endswith('_pruv'):
                h = rows[(lane[:-5] + '_hand', n)]
                print(f"  {lane[:-5]:<6} {n:<9} pruv {j['per_call_ns']:>8} hand {h['per_call_ns']:>8} "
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
