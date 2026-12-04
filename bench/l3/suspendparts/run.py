"""LMAP-AS runner: generated cases (boundaries + random) judged by Node on the Lair source at 6b68cbdf, hand Rust and
Pruv compared on rs/rust and rs/llvm (every entry runs on both); mutants of root.pruv; a small perf cell (M/L) against
hand.
usage: run.py [--only cases|mutants|perf] [--seed N] [--random N] [--rounds N] [--lair-copy DIR]"""
import sys
sys.dont_write_bytecode = True
import argparse, importlib.util, json, random, re, shutil, subprocess
from pathlib import Path
HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
LAIR = Path('/Users/spica4345/Projects/lair')
LAIR_COMMIT = '6b68cbdf'
spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
c = importlib.util.module_from_spec(spec); spec.loader.exec_module(c)
# rs/rust only: rs/llvm has no host form for the read `Option<String>` entry params of `suspend_config` yet (it refuses
# the module with codegen/unsupported_type, R-6f-15; lane L follow-up LGOPTSTR-L1), so its lane is owed until then.
LANES = [(cc, b) for cc, b in c.PAIRS if b == 'rust']

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['cases', 'mutants', 'perf'])
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=3000)
ap.add_argument('--rounds', type=int, default=9)
ap.add_argument('--cells', default='100:131072,100000:8388608', help='perf cells <tabs>:<text bytes> (M, L)')
ap.add_argument('--lair-copy', help='a folder holding the two src/ files at LAIR_COMMIT (lanes without the Lair repo)')
args = ap.parse_args()

WORK.mkdir(exist_ok=True)
g, run = c.configure(WORK)
ROOT, MANIFEST, HAND = HERE / 'root.pruv', HERE / 'pruv.json', HERE / 'hand/suspendparts.rs'

# The exact source lines judged, per file, in order; each asserted once against the file at LAIR_COMMIT:
# tab-suspend.ts lines 6-51 (constants, suspendConfig, the types, planSuspend; createSuspender at 64 not ported) and
# reply-parts.ts lines 5-17 (the whole file but its doc comment). The four tab-suspend constants are not exported, so
# lair.ts appends one export line for them (EXPORTS).
SUSPEND = 'src/desktop/browser/tab-suspend.ts'
PARTS = 'src/remote/reply-parts.ts'
PIECES = [
    (SUSPEND, r'''/** 환경 변수가 없거나 잘못되면 쓰는 기본값: 안 보이는 살아 있는 탭 5개(모든 프로젝트 합), 예산을 넘을 때는 마지막으로 보이거나 쓰인 지 5분, 예산 안이어도 15분 */
const DEFAULT_BUDGET = 5;
const DEFAULT_AFTER_MS = 5 * 60 * 1000;
const DEFAULT_IDLE_MS = 15 * 60 * 1000;
/** 사건 뒤 판정을 묶어서 한 번 하기까지 기다리는 시간 */
const BATCH_MS = 250;
/** 예산을 넘는데 보호 때문에 못 고른 채로 남았을 때 다시 보는 간격(보호가 풀리는 사건을 놓쳐도 따라잡는 안전망) */
const RETRY_MS = 30_000;

export interface SuspendConfig { budget: number; afterMs: number; idleMs: number }

/** 시험용 환경 변수(만들 때 한 번만 읽는다). 정수 0 이상이 아니면 기본값. */
export function suspendConfig(env: Record<string, string | undefined>): SuspendConfig {
  const whole = (raw: string | undefined, fallback: number): number => raw !== undefined && /^\d{1,9}$/.test(raw.trim()) ? Number(raw.trim()) : fallback;
  return { budget: whole(env.LAIR_BROWSER_LIVE_BUDGET, DEFAULT_BUDGET), afterMs: whole(env.LAIR_BROWSER_SUSPEND_AFTER_MS, DEFAULT_AFTER_MS), idleMs: whole(env.LAIR_BROWSER_IDLE_SUSPEND_MS, DEFAULT_IDLE_MS) };
}

/** 안 보이는 살아 있는 탭 하나. blocked 는 보호 목록에 하나라도 걸린 것, agent 는 에이전트가 주인이거나 같이 쓰는 탭. */
export interface SuspendInput { id: string; lastUsed: number; agent: boolean; blocked: boolean }

export interface SuspendPlan {
  /** 지금 정지할 탭(고른 순서) */
  suspend: string[];
  /** 아직 때가 안 된 재울 후보가 있으면 그중 가장 이른 시각, 보호 때문에 못 재운 탭이 남았으면 느린 재확인 시각, 둘 다 없으면 null */
  recheckAt: number | null;
}

/**
 * 예산을 넘은 만큼(최소 afterMs 지난 것)과 숨은 지 idleMs 지난 것을 고른다. 순서: 같이 쓰지 않는 사람 탭의 오래된 것 → 에이전트 탭의 오래된 것.
 * 보호된 탭은 고르지 않으므로 보호 탭만 남으면 예산을 잠시 넘기거나 오래 숨은 채로 남고, 느린 재확인으로 따라잡는다.
 */
export function planSuspend(idle: readonly SuspendInput[], config: SuspendConfig, now: number): SuspendPlan {
  const order = idle.filter(tab => !tab.blocked).sort((a, b) => Number(a.agent) - Number(b.agent) || a.lastUsed - b.lastUsed);
  let excess = idle.length - config.budget;
  const suspend: string[] = [];
  let recheckAt: number | null = null;
  const later = (at: number): void => { recheckAt = recheckAt === null ? at : Math.min(recheckAt, at); };
  for (const tab of order) {
    const idleDue = tab.lastUsed + config.idleMs;
    const due = excess > 0 ? Math.min(idleDue, tab.lastUsed + config.afterMs) : idleDue;
    if (due <= now) { suspend.push(tab.id); excess--; } else later(due);
  }
  // 보호 때문에 못 재운 탭이 예산을 넘기거나 숨은 시간이 지났으면 느린 재확인(보호가 풀리는 사건을 놓쳐도 따라잡는 안전망)
  if (excess > 0 || idle.some(tab => tab.blocked && tab.lastUsed + config.idleMs <= now)) later(now + RETRY_MS);
  return { suspend, recheckAt };
}'''),
    (PARTS, r'''export const REPLY_PART_MIN = 65536;
export const REPLY_PART_SIZE = 32768;

export function replyParts(id: string, text: string): string[] | null {
  if (text.length <= REPLY_PART_MIN) return null;
  const n = Math.ceil(text.length / REPLY_PART_SIZE);
  const parts: string[] = [];
  // 대리 쌍 중간에서 잘려도 JSON.stringify 가 외톨이 대리를 이스케이프하고 받는 쪽이 이어 붙이면 원문이 복원된다.
  for (let i = 0; i < n; i++) {
    parts.push(JSON.stringify({ t: 'reply-part', id, i, n, d: text.slice(i * REPLY_PART_SIZE, (i + 1) * REPLY_PART_SIZE) }));
  }
  return parts;
}'''),
]
EXPORTS = 'export { DEFAULT_BUDGET, DEFAULT_AFTER_MS, DEFAULT_IDLE_MS, RETRY_MS };'
# spec.ts: the port's rule (README KD-1): `trim()` of the ASCII white space only (JS also trims NBSP, U+2028, BOM, ...).
ASCII_TRIM = r"raw.replace(/^[\t\n\v\f\r ]+|[\t\n\v\f\r ]+$/g, '')"
SPEC_EDITS = [
    (r'/^\d{1,9}$/.test(raw.trim()) ? Number(raw.trim())', rf'/^\d{{1,9}}$/.test({ASCII_TRIM}) ? Number({ASCII_TRIM})'),
]


def source_text(path):
    if args.lair_copy:
        return (Path(args.lair_copy) / path).read_text()
    return subprocess.run(['git', '-C', str(LAIR), 'show', f'{LAIR_COMMIT}:{path}'], capture_output=True, text=True,
                          check=True).stdout


def lair_copy():
    """lair.ts (the judged lines as of LAIR_COMMIT + EXPORTS), spec.ts (lair.ts + SPEC_EDITS)"""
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
    for old, new in SPEC_EDITS:
        assert s.count(old) == 1, old
        s = s.replace(old, new)
    (dst / 'spec.ts').write_text(s)
    return dst


# ---------------------------------------------------------------- cases
def hx(s):
    return s.encode('utf-8').hex()


def recipe(chunks):
    """a text as (piece, count) chunks -> the case form `<hex>*<count>` joined by `,` (harness.rs text_of)"""
    chunks = [(p, k) for p, k in chunks if p and k]
    return ','.join(f'{hx(p)}*{k}' for p, k in chunks) or '-'


# suspendConfig raw values: digits at the 1..9 bounds, signs, decimals, ASCII and Unicode white space (KD-1 for NBSP,
# U+2028, BOM, U+3000), non-ASCII digits (\d is ASCII without the u flag)
RAWS = ['', '5', '0', '00', '000000000', '0000000000', '999999999', '1000000000', '123456789', '1234567890', ' 7', '7 ',
        '\t7\n', '\v9\f', '\r\n42\r\n', ' ', '-1', '+1', '1.5', '1e3', '0x10', '12 34', '١٢', '７', '\u00a07', '7\u00a0',
        '\u20288', '\ufeff8', '\u30009', '\u200b5', 'abc', '5a', 'Infinity', '300000', '900000', '30000', '1\x00']

NOW = 1_800_000_000_000
OFFS = [0, 1, 299_999, 300_000, 300_001, 899_999, 900_000, 900_001, 30_000, 1_000, 5_000_000, -1, -300_000]


def p_case(lu, ag, bl, budget=5, after=300_000, idle=900_000, now=NOW):
    return {'p': 'P', 'lu': lu, 'ag': [int(x) for x in ag], 'bl': [int(x) for x in bl], 'budget': budget, 'after': after,
            'idle': idle, 'now': now}


def p_pins():
    out = [p_case([], [], [])]
    for budget in (-1, 0, 1, 5):
        out.append(p_case([], [], [], budget=budget))
    for off in OFFS:
        for budget in (0, 1, 5):
            for ag in (0, 1):
                for bl in (0, 1):
                    out.append(p_case([NOW - off], [ag], [bl], budget=budget))
    # six tabs over a budget of five, ties in lastUsed (stability), agent tabs last
    six = [NOW - 300_000] * 6
    out += [p_case(six, [0] * 6, [0] * 6), p_case(six, [1, 0, 1, 0, 1, 0], [0] * 6),
            p_case(six, [0] * 6, [0, 0, 1, 0, 0, 0]), p_case([NOW - 299_999] * 6, [0] * 6, [0] * 6),
            p_case([NOW - k * 100_000 for k in range(12)], [k % 2 for k in range(12)], [k % 5 == 0 for k in range(12)]),
            p_case([NOW - 900_000] * 3, [0, 1, 0], [1, 1, 1]), p_case([NOW - 899_999] * 3, [0, 1, 0], [1, 1, 1]),
            p_case([NOW - 1] * 7, [0] * 7, [1] * 7), p_case([NOW - 1] * 7, [0] * 7, [1] * 7, budget=7)]
    # configured times of 0 and the 1e9 - 1 config bound, `now` and lastUsed negative
    out += [p_case([NOW] * 3, [0] * 3, [0] * 3, after=0, idle=0), p_case([NOW] * 3, [0] * 3, [0] * 3, budget=0, after=0),
            p_case([0, -5, 3], [0, 1, 0], [0, 0, 0], budget=1, after=999_999_999, idle=999_999_999, now=-1),
            p_case([-10, -20, -30], [0, 0, 1], [0, 1, 0], budget=0, after=5, idle=10, now=-15)]
    return out


def r_tabs(r):
    n = r.choice([0, 1, 2, 3, 4, 5, 6, 7, 8, 10, 12]) if r.random() < 0.8 else r.randint(13, 70)
    base = NOW + r.choice([0, 0, -1, 7])
    pool = [base - r.choice(OFFS) for _ in range(r.randint(1, 4))]
    lu = [r.choice(pool) if r.random() < 0.4 else base - r.randint(-1000, 2_000_000) for _ in range(n)]
    ag = [int(r.random() < 0.35) for _ in range(n)]
    bl = [int(r.random() < r.choice([0, 0.2, 0.6])) for _ in range(n)]
    budget = r.choice([-1, 0, 1, 2, 3, 5, 5, 8, n, n - 1])
    after = r.choice([300_000, 300_000, 0, 1, 60_000, 1_000_000])
    idle = r.choice([900_000, 900_000, 0, 1, 200_000, 3_000_000])
    return p_case(lu, ag, bl, budget, after, idle, base)


# replyParts texts as chunks: the 65536 / 32768 unit bounds in ASCII, 2-, 3- and 4-byte chars (a 4-byte char is two
# units), a pair cut at a part end (KD-2), JSON escapes (`"` `\` the controls, U+2028 and DEL stay raw)
E = '😀'
R_PINS = [
    [('a', 65536)], [('a', 65537)], [('a', 65535)], [('a', 98304)], [('a', 98305)], [('a', 131072)], [('a', 131073)],
    [('é', 65536)], [('é', 65537)], [('가', 65537)], [('가', 98305)], [(E, 32768)], [(E, 32769)], [(E, 49153)],
    [('a', 65535), (E, 1)], [('a', 65534), (E, 1)], [('a', 1), (E, 40000)], [('a', 32767), (E, 1), ('a', 40000)],
    [('a', 32766), (E, 1), ('a', 40000)], [('a', 32768), (E, 1), ('a', 40000)], [('a', 65535), (E, 1), ('a', 100)],
    [('a', 1), (E, 32768)], [('a', 1), (E, 32767), ('b', 1)], [('a', 32767), (E, 2), ('a', 32767), (E, 1), ('a', 5)],
    [('"\\', 40000)], [('\x00\x01\x08\t\n\x0b\x0c\r\x1f\x7f', 7000)], [('\u2028\u2029\ufeff', 30000)],
    [('ab"c\\d\ne', 13108)], [('a', 32767), ('\n', 1), ('a', 40000)], [('a', 32767), ('"', 1), ('a', 40000)],
    [('\U0010ffff', 32769)], [('a', 1), ('\U00010000', 40000)], [('a', 1), ('\U0001f3fb\U0001f44d', 20000)],
]
IDS = ['', 'r1', 'reply-01J9ZK', 'a"b', 'a\\b', 'x\ny', '\x00', '\x1f', '한글', E, '\u2028', 'tab\tid', '\x7f']


def r_text(r):
    alpha = ['a', 'Z', ' ', '\n', '"', '\\', '\t', '\x01', '\x1f', '\x7f', 'é', '가', '\u2028', E, '\U0010ffff', '\U00010000',
             '\U0001f3fb\U0001f44d', 'abc', '{"k": 1}']
    target = r.choice([65536, 65537, 65538, 98304, 98305, 131072, r.randint(60000, 140000), r.randint(65000, 70000)])
    chunks, units = [], 0
    while units < target:
        p = r.choice(alpha)
        u = len(p.encode('utf-16-le')) // 2
        k = r.randint(1, max(1, min(r.choice([1, 3, 50, 5000, 40000]), (target - units) // u + 1)))
        chunks.append((p, k))
        units += u * k
    if r.random() < 0.3:          # trim back near the bound
        chunks[-1] = (chunks[-1][0], max(1, chunks[-1][1] - r.randint(0, 3)))
    return chunks


def gen_cases():
    r = random.Random(args.seed)
    cases = [{'p': 'C'}]
    unset = [0, '-']
    for raw in RAWS:
        for k in range(3):
            env = [unset, unset, unset]
            env[k] = [1, hx(raw) or '-']
            cases.append({'p': 'E', 'env': env})
    cases.append({'p': 'E', 'env': [unset, unset, unset]})
    cases += p_pins()
    for chunks in R_PINS:
        for id in (IDS[2], r.choice(IDS)):
            cases.append({'p': 'R', 'id': hx(id) or '-', 'text': recipe(chunks)})
    cases += [{'p': 'R', 'id': hx(id) or '-', 'text': recipe([('a', 65537)])} for id in IDS]
    cases += [{'p': 'R', 'id': '-', 'text': recipe(ch)} for ch in ([], [('a', 1)], [(E, 1)], [('x', 1000)])]
    for _ in range(args.random):
        k = r.random()
        if k < 0.2:
            env = []
            for _ in range(3):
                if r.random() < 0.3:
                    env.append(unset)
                    continue
                raw = r.choice(RAWS) if r.random() < 0.5 else (
                    r.choice(['', ' ', '\t', '\u00a0']) + ''.join(r.choice('0123456789') for _ in range(r.randint(0, 11)))
                    + r.choice(['', ' ', '\n', '\u3000', 'x']))
                env.append([1, hx(raw) or '-'])
            cases.append({'p': 'E', 'env': env})
        elif k < 0.95:
            cases.append(r_tabs(r))
        else:
            cases.append({'p': 'R', 'id': hx(r.choice(IDS)) or '-', 'text': recipe(r_text(r))})
    return cases


def harness_line(cs):
    p = cs['p']
    t = [p]
    if p == 'E':
        for set_, raw in cs['env']:
            t += [str(set_), raw]
    elif p == 'P':
        t += [str(len(cs['lu']))] + [str(x) for x in cs['lu']] + [str(len(cs['ag']))] + [str(x) for x in cs['ag']]
        t += [str(len(cs['bl']))] + [str(x) for x in cs['bl']]
        t += [str(cs[k]) for k in ('budget', 'after', 'idle', 'now')]
    elif p == 'R':
        t += [cs['id'], cs['text']]
    return ' '.join(t)


def manifest(root):
    """pruvc wants the manifest's root to be the input file, so a copied root.pruv gets its own pruv.json."""
    root = Path(root)
    if root == ROOT:
        return MANIFEST
    m = root.parent / 'pruv.json'
    m.write_text(json.dumps({**json.loads(MANIFEST.read_text()), 'root': root.name}))
    return m


GLUE_RUST = '''fn sol_i(v: &[i64]) -> Vec<i64> { v.to_vec() }
fn sol_b(v: &[bool]) -> Vec<bool> { v.to_vec() }'''
GLUE_LLVM = '''fn sol_i(v: &[i64]) -> sol::pruv_owned::PruvOwned<i64> { sol::pruv_owned::PruvOwned::from_slice(v) }
fn sol_b(v: &[bool]) -> sol::pruv_owned::PruvOwned<bool> { sol::pruv_owned::PruvOwned::from_slice(v) }'''
OUTIMPL = 'impl Ints for sol::pruv_owned::PruvOwned<i64> { fn ints(self) -> Vec<i64> { self.as_slice().to_vec() } }'


def build(backend, tag, root=None):
    """root: optional mutant root.pruv. Returns (exe, err)."""
    root = root or ROOT
    out = WORK / tag
    out.mkdir(exist_ok=True)
    sol = g.compile_pruv('rs', str(root), str(out), backend, ['--manifest', str(manifest(root))])
    if sol['rc']:
        return None, sol['errors'] or sol['stderr']
    extra = []
    if sol['ll']:
        extra, err = g.build_llvm_objects(sol['ll'], 'suspendparts', str(out))
        if err:
            raise RuntimeError(err)
    harness = out / 'main.rs'
    harness.write_text((HERE / 'harness.rs').read_text().replace('@SOL@', sol['rs']).replace('@HAND@', str(HAND))
                       .replace('@SOLGLUE@', GLUE_LLVM if sol['ll'] else GLUE_RUST)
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
    p = subprocess.run(['node', str(HERE / 'judge.mjs'), str(lair), str(WORK / 'cases.json')], capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-2000:])
    expect = p.stdout.split('\n')[:-1]
    assert len(expect) == len(cases), (len(expect), len(cases))
    (WORK / 'cases.txt').write_text('\n'.join(harness_line(cs) for cs in cases) + '\n')
    return cases, expect


def kd_kind(cs):
    """the KD row a case belongs to when lair.ts and spec.ts differ (only KD-1 edits spec.ts)"""
    return 'KD-1' if cs['p'] == 'E' else '?'


def cut_pair(cs, want):
    """KD-2 cell: a part ends inside a surrogate pair (both columns hold the same `\\udXXX` escapes)"""
    return cs['p'] == 'R' and re.search(r'\\ud[89ab][0-9a-f]{2}"\}', want) is not None


def compare(exe, cases, expect, lanes=('hand', 'pruv')):
    p = subprocess.run([str(exe), 'cases', str(WORK / 'cases.txt')], capture_output=True, text=True, timeout=1200)
    if p.returncode:
        return None, p.stderr[-500:]
    got = p.stdout.split('\n')[:-1]
    assert len(got) == len(cases)
    diffs, kd, cut = [], [], 0
    for cs, e, line in zip(cases, expect, got):
        h, s = line.split('\t')
        ts, want = e.split('\t')
        if ts != want:
            kd.append(kd_kind(cs))
        cut += cut_pair(cs, want)
        res = {'hand': h, 'pruv': s}
        for lane in lanes:
            if res[lane] != want:
                diffs.append((lane, cs, want, res[lane]))
    return (diffs, kd, cut), None


def short(cs):
    t = dict(cs)
    if 'text' in t and len(t['text']) > 120:
        t['text'] = t['text'][:120] + '...'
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
        diffs, kd, cut = res
        by, kinds, per = {}, {}, {}
        for lane, cs, _, _ in diffs:
            by[f"{lane}:{cs['p']}"] = by.get(f"{lane}:{cs['p']}", 0) + 1
        for k in kd:
            kinds[k] = kinds.get(k, 0) + 1
        for cs in cases:
            per[cs['p']] = per.get(cs['p'], 0) + 1
        print(f'rs/{backend}: {len(cases)} cases {per}, {len(diffs)} unexplained differences {by}; KD judged by spec: '
              f'{len(kd)} {kinds}; KD-2 cut-pair cells (same bytes in both columns): {cut}')
        for lane, cs, want, got in diffs[:10]:
            print('  DIFF', lane, str(short(cs))[:300], '\n    want', want[:200], '\n    got ', got[:200])
        failed |= bool(diffs) or '?' in kinds
    return failed


# ---------------------------------------------------------------- mutants (q_mutants style: string edits of root.pruv)
MUTANTS = [
    ('budget_5', 'ensures result == 5\n{\n  return 5;', 'ensures result == 5\n{\n  return 6;'),
    ('whole_len9', 'if hi - lo < 1 || hi - lo > 9 {', 'if hi - lo < 1 || hi - lo > 8 {'),
    ('whole_empty', 'if hi - lo < 1 || hi - lo > 9 {', 'if hi - lo < 0 || hi - lo > 9 {'),
    ('whole_digit', 'if c < 48 || c > 57 {', 'if c < 48 || c > 58 {'),
    ('trim_end', 'while hi > lo && is_space(r[hi - 1])', 'while hi > lo && r[hi - 1] == 32'),
    ('space_set', 'return b == 32 || (b >= 9 && b <= 13);', 'return b == 32 || (b >= 9 && b <= 12);'),
    ('whole_none', '    None => { return fallback; },', '    None => { return 0; },'),
    ('sort_agent', 'if x != y {\n    return x;', 'if x != y {\n    return y;'),
    ('sort_stable', 'vec_get::<i64>(last_used, a) > vec_get::<i64>(last_used, b)',
     'vec_get::<i64>(last_used, a) >= vec_get::<i64>(last_used, b)'),
    ('merge_tie', '(i < mid && !sorts_after(', '(i < mid && sorts_after('),
    ('excess_n', 'let mut excess: i64 = n - budget;', 'let mut excess: i64 = len(order) - budget;'),
    ('excess_gt', 'if excess > 0 {\n      let after_due', 'if excess >= 0 {\n      let after_due'),
    ('due_min', 'if after_due < idle_due {', 'if after_due > idle_due {'),
    ('due_le', 'if due <= now {', 'if due < now {'),
    ('later_min', 'if at < v {', 'if at > v {'),
    ('overdue_le', 'vec_get::<i64>(last_used, k) + idle_ms <= now {\n      overdue', 'vec_get::<i64>(last_used, k) + idle_ms < now {\n      overdue'),
    ('retry_excess', 'if excess > 0 || overdue {', 'if excess > 1 || overdue {'),
    ('part_min', 'if total <= reply_part_min() {', 'if total < reply_part_min() {'),
    ('ceil', 'let n: i64 = (total + size - 1) / size;', 'let n: i64 = (total + size) / size;'),
    ('utf16_astral', 'if c >= 240 {\n      units = units + 2;', 'if c >= 240 {\n      units = units + 1;'),
    ('esc_set', 'if c < 32 || c == 34 || c == 92 {', 'if c < 31 || c == 34 || c == 92 {'),
    ('esc_f', '} else if c == 12 {', '} else if c == 11 {'),
    ('cut_high', '          if unit < end {\n            cp', '          if unit + 1 < end {\n            cp'),
    ('low_mask', 'low = 56320 + ((cp - 65536) & 1023);', 'low = 56320 + ((cp - 65536) & 511);'),
    ('part_n', 'out = string_push_int(move out, n);', 'out = string_push_int(move out, i);'),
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
    for _, backend in LANES:
        exe, err = build(backend, f'rs_{backend}')
        if err:
            print(f'rs/{backend}: compile/verify failed: {err}'); continue
        rows = {}
        for cell in args.cells.split(','):
            tabs, nbytes = cell.split(':')
            p = subprocess.run([str(exe), 'perf', str(args.rounds), tabs, nbytes], capture_output=True, text=True, timeout=1800)
            if p.returncode:
                print(f'rs/{backend}: perf failed {p.stderr[-500:]}'); break
            for line in p.stdout.splitlines():
                j = json.loads(line)
                rows[(j['lane'], j['n'])] = j
        print(f'\nrs/{backend} perf (median ns per call over {args.rounds} rounds; ratio = Pruv / hand; allocs per round)')
        for (lane, n), j in rows.items():
            if lane.endswith('_pruv'):
                h = rows[(lane[:-5] + '_hand', n)]
                print(f"  {lane[:-5]:<6} {n:<16} pruv {j['per_call_ns']:>14} hand {h['per_call_ns']:>14} "
                      f"ratio {j['median_ns'] / max(h['median_ns'], 1):6.3f} allocs {j['allocs_per_round']}/{h['allocs_per_round']}"
                      f"{'' if j['check'] == h['check'] else '  CHECK MISMATCH'}")


def check_structure():
    """the fn names of root.pruv and the hand, in file order (same pieces, same order)"""
    pat = re.compile(r'^(?:pub )?fn (\w+)', re.M)
    pv, hd = pat.findall(ROOT.read_text()), pat.findall(HAND.read_text())
    print(f'structure: {len(pv)} fns in root.pruv, {len(hd)} in hand, '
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
    run_perf()
sys.exit(1 if failed else 0)
