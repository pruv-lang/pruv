"""LMAP-AW runner: generated cases (boundaries + random) judged by Node on the Lair source at b90b6c53, hand Rust and
Pruv compared on rs/rust and rs/llvm (every entry runs on both); mutants of root.pruv; perf cells (M/L) against hand.
usage: run.py [--only cases|mutants|perf] [--seed N] [--random N] [--rounds N] [--cells ...] [--lair-copy DIR]"""
import sys
sys.dont_write_bytecode = True
import argparse, importlib.util, json, random, re, shutil, subprocess
from pathlib import Path
HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
LAIR = Path('/Users/spica4345/Projects/lair')
LAIR_COMMIT = 'b90b6c53'
spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
c = importlib.util.module_from_spec(spec); spec.loader.exec_module(c)

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['cases', 'mutants', 'perf'])
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=3000)
ap.add_argument('--rounds', type=int, default=9)
ap.add_argument('--k', type=int, default=3, help='perf repetitions (alternating hand/Pruv processes)')
ap.add_argument('--cells', default='codex:65536,codex:8388608,count:1000:10,count:100000:1000,tidy:100000',
                help='perf cells: codex:<text bytes> (M 64 KB, L 8 MB), count:<tabs>:<projects> (M, L), tidy:<tabs> (L)')
ap.add_argument('--lair-copy', help='a folder holding the three src/ files at LAIR_COMMIT (lanes without the Lair repo)')
args = ap.parse_args()

WORK.mkdir(exist_ok=True)
g, run = c.configure(WORK)
ROOT, MANIFEST, HAND = HERE / 'root.pruv', HERE / 'pruv.json', HERE / 'hand/plantidy.rs'

# The exact source lines judged, per file, in order; each asserted once against the file at LAIR_COMMIT:
# engine-import.ts lines 7-14 (LAST_PLAN_LIMITS and the two plan types), plan.ts line 6 (PlanStatus), lines 16-27 (fit)
# and 160-164 (codexPlan; the import at line 3 is replaced by the pieces above, plain / statusOf / ClaudePlanTracker /
# opencodePlan / qwenPlan are not ported) and tab-tidy.ts lines 10-34 (LAST_TAB_LIMIT, the two types, planTidy,
# countByProject; createLastTabs at 37 and createTurnTidy are not ported). `fit` and LAST_TAB_LIMIT are not exported,
# so lair.ts appends one export line for them (EXPORTS).
LIMITS = 'src/shared/engine-import.ts'
PLAN = 'src/backend/engine-import/plan.ts'
TIDY = 'src/desktop/browser/tab-tidy.ts'
PIECES = [
    (LIMITS, r'''/** 마지막으로 기록된 계획의 상한: 항목 수와 항목당 글자 수 */
export const LAST_PLAN_LIMITS = { items: 30, text: 200 } as const;

/** 마지막으로 기록된 계획의 항목 하나. 상태를 모르면 칸이 없다. */
export interface LastPlanItem { text: string; status?: 'pending' | 'in_progress' | 'completed' }

/** 바깥 기록에서 읽은 마지막 계획(docs/notes/tool-migration-2026-11-03.md M4 설계). at 은 마지막으로 반영한 기록 시각, more 는 상한 때문에 뺀 항목 수 */
export interface LastPlan { at?: string; items: LastPlanItem[]; more?: number }'''),
    (PLAN, r'''type PlanStatus = NonNullable<LastPlanItem['status']>;'''),
    (PLAN, r'''/** 항목 목록에 상한을 걸어 LastPlan 으로. 글은 trim, 빈 글 항목은 뺀다. 항목이 없으면 undefined */
function fit(entries: Array<{ text: string; status?: PlanStatus }>, at: string | undefined): LastPlan | undefined {
  const items: LastPlanItem[] = [];
  for (const entry of entries) {
    const text = entry.text.trim();
    if (!text) continue;
    items.push({ text: text.length > LAST_PLAN_LIMITS.text ? text.slice(0, LAST_PLAN_LIMITS.text) : text, ...(entry.status ? { status: entry.status } : {}) });
  }
  if (items.length === 0) return undefined;
  const more = items.length - LAST_PLAN_LIMITS.items;
  return { ...(at ? { at } : {}), items: more > 0 ? items.slice(0, LAST_PLAN_LIMITS.items) : items, ...(more > 0 ? { more } : {}) };
}'''),
    (PLAN, r'''/** Codex 계획 글을 줄 단위 항목으로(상태 없음). 줄 앞뒤 공백과 맨 앞 목록 표지(- * 숫자.)를 뗀다. 항목이 없으면 undefined */
export function codexPlan(text: string, at: string | undefined): LastPlan | undefined {
  const entries = text.split(/\r?\n/).map(line => ({ text: line.trim().replace(/^(?:[-*]|\d+\.)\s+/, '').trim() }));
  return fit(entries, at);
}'''),
    (TIDY, r'''/** 시도별 마지막으로 쓴 탭을 기억하는 상한(시도 열쇠 수) */
const LAST_TAB_LIMIT = 500;

/** 닫을 수 있는지 살필 탭 하나. blocked 는 남길 이유(keep·고정·넘겨받음·보임·내려받기 …)가 하나라도 걸린 것. */
export interface TidyInput { id: string; projectKey: string; humanGen: number; blocked: boolean }

/** 닫기로 한 후보. 닫기 직전에 humanGen 이 그대로인지 다시 본다. */
export interface TidyPlan { id: string; projectKey: string; humanGen: number }

/** 후보: 남길 이유가 없고 이 시도가 마지막으로 쓴 탭(결과 탭)이 아닌 것 */
export function planTidy(tabs: Iterable<TidyInput>, lastTabId: string | null): TidyPlan[] {
  const plan: TidyPlan[] = [];
  for (const tab of tabs) {
    if (tab.blocked || tab.id === lastTabId) continue;
    plan.push({ id: tab.id, projectKey: tab.projectKey, humanGen: tab.humanGen });
  }
  return plan;
}

/** 닫은 탭을 프로젝트 키마다 센다(알림 사건 하나가 프로젝트 하나). */
export function countByProject(closed: Iterable<{ projectKey: string }>): Array<{ projectKey: string; count: number }> {
  const counts = new Map<string, number>();
  for (const tab of closed) counts.set(tab.projectKey, (counts.get(tab.projectKey) ?? 0) + 1);
  return [...counts].map(([projectKey, count]) => ({ projectKey, count }));
}'''),
]
EXPORTS = 'export { fit, LAST_TAB_LIMIT };'
# kd1.ts: the port's rule (README KD-1): `trim()` and `\s` of the ASCII white space only (JS also has NBSP, U+2028,
# BOM, U+3000, ...). spec.ts: kd1.ts and KD-2: a 200-unit cut that would end between the two halves of a pair leaves the
# whole pair out (JS keeps the lone high half, which UTF-8 cannot hold).
WS = r'[\t\n\v\f\r ]'
def ascii_trim(x):
    return rf"{x}.replace(/^{WS}+|{WS}+$/g, '')"
KD1_EDITS = [
    ('const text = entry.text.trim();', f"const text = {ascii_trim('entry.text')};"),
    (r"line.trim().replace(/^(?:[-*]|\d+\.)\s+/, '').trim()",
     ascii_trim(ascii_trim('line') + rf".replace(/^(?:[-*]|\d+\.){WS}+/, '')")),
]
KD2_EDITS = [
    ('text.slice(0, LAST_PLAN_LIMITS.text)',
     '(s => /[\\ud800-\\udbff]$/.test(s) ? s.slice(0, -1) : s)(text.slice(0, LAST_PLAN_LIMITS.text))'),
]


def source_text(path):
    if args.lair_copy:
        return (Path(args.lair_copy) / path).read_text()
    return subprocess.run(['git', '-C', str(LAIR), 'show', f'{LAIR_COMMIT}:{path}'], capture_output=True, text=True,
                          check=True).stdout


def lair_copy():
    """lair.ts (the judged lines as of LAIR_COMMIT + EXPORTS), kd1.ts (+ KD1_EDITS), spec.ts (+ KD2_EDITS)"""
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
    for name, edits in (('kd1.ts', KD1_EDITS), ('spec.ts', KD2_EDITS)):
        for old, new in edits:
            assert s.count(old) == 1, old
            s = s.replace(old, new)
        (dst / name).write_text(s)
    return dst


# ---------------------------------------------------------------- cases
def hx(s):
    return s.encode('utf-8').hex() or '-'


def recipe(chunks):
    """a text as (piece, count) chunks -> the case form `<hex>*<count>` joined by `,` (harness.rs text_of)"""
    chunks = [(p, k) for p, k in chunks if p and k]
    return ','.join(f'{hx(p)}*{k}' for p, k in chunks) or '-'


def one(s):
    return recipe([(s, 1)])


E = '😀'
# fit texts: trim (ASCII and the KD-1 Unicode spaces), empty after trim, the 200-unit cut in 1-, 2-, 3- and 4-byte
# chars, a pair at units 199/200 (KD-2), text that is exactly 200 units
F_TEXTS = [
    [('', 0)], [(' ', 1)], [('\t\n\v\f\r ', 3)], [('a', 1)], [(' a ', 1)], [('\t\n\v\f\r a b \r\n', 1)],
    [(' ', 1)], [('a ', 1)], [('　x', 1)], [('﻿x﻿', 1)], [(' ', 1)], [('\x1c', 1), ('a', 1)],
    [('a', 199)], [('a', 200)], [('a', 201)], [(' ', 5), ('a', 201), (' ', 5)], [('é', 200)], [('é', 201)],
    [('가', 199)], [('가', 201)], [(E, 99)], [(E, 100)], [(E, 101)], [('a', 199), (E, 1)], [('a', 198), (E, 1)],
    [('a', 199), (E, 1), ('b', 1)], [('a', 198), (E, 2)], [('\U0010ffff', 100), ('x', 1)], [('a', 1), (E, 100)],
    [('가', 150), (E, 30)], [('a b ', 100)], [('x', 5000)],
]


def f_case(texts, st, at='T1'):
    return {'p': 'F', 'texts': [recipe(t) for t in texts], 'st': st, 'at': at}


def f_pins(r):
    out = [f_case([], []), f_case([], [], ''), f_case([[('a', 1)]], [-1], '')]
    for t in F_TEXTS:
        for code in (-1, 2):
            out.append(f_case([t], [code]))
    # item counts at the 30 bound, with empty entries mixed in (they do not count)
    for n in (1, 29, 30, 31, 32, 45, 60):
        texts = [[(f'item {k}', 1)] for k in range(n)]
        out.append(f_case(texts, [k % 4 - 1 for k in range(n)]))
        mixed = []
        for k in range(n):
            mixed.append(texts[k])
            if k % 3 == 0:
                mixed.append([(' ', k % 2)])
        out.append(f_case(mixed, [r.randint(-1, 2) for _ in mixed], r.choice(['', 'T1', '2026-12-04T00:00:00Z'])))
    out.append(f_case([[(' ', 1)]] * 40, [0] * 40))
    out.append(f_case([[('a', 201)]] * 31, [1] * 31))
    return out


# codexPlan lines: each marker form with and without its white space, markers that do not strip, CR forms, a marker
# followed by the KD-1 spaces
X_LINES = ['- a', '* a', '1. a', '12. a', '007. x', '1.a', '1 a', '-a', '- ', '-', '*', '1.', '1. ', ' 1. a', '-  a  ',
           '-\ta', '- - a', '* * b', '1. 2. c', '+ a', '• a', 'a.', '0. x', '١. x', '１. x', '- a', '-  a',
           ' - a', '-　a', '1. a', '.1 a', '-1. a', '1.. a', '1.\x0ba', '-\x0c\x0ba', '. a', '.\ta', '- . a', 'plain', '',
           ' ', '\t', '\r', 'a\rb', '- ' + 'a' * 201, '- ' + 'a' * 199 + E, '1.  ' + E * 101, 'a' * 300]
X_TEXTS = [
    [('', 0)], [('\n', 1)], [('\r\n', 1)], [('\r', 1)], [('\n', 40)], [('\r\n', 40)], [('a\r\r\nb', 1)], [('a\n\rb', 1)],
    [('a\r\nb\nc\r', 1)], [('- a\n', 30)], [('- a\n', 31)], [('1. x\r\n', 32)], [('- \n', 50)], [('x\n\n', 40)],
    [('- a\n', 29), ('- ', 1), ('\n', 1), ('b', 1)],
]


def x_case(chunks, at='T1'):
    return {'p': 'X', 'text': recipe(chunks), 'at': at}


IDS = ['', 't1', 't2', 'tab-10', 'tab-1', 'T1', '한', 'a b', E, 't1 ']
KEYS = ['', '/Users/me/a', '/Users/me/a/', '/Users/me/A', '/Users/me/b', 'a', 'ab', '프로젝트', E, ' a']


def t_case(ids, bl, has, last):
    return {'p': 'T', 'ids': [one(x) for x in ids], 'bl': [int(x) for x in bl], 'has': int(has), 'last': hx(last)}


def t_pins():
    out = []
    for has in (0, 1):
        for last in ('', 't1', 'zz'):
            out.append(t_case([], [], has, last))
            out.append(t_case(['t1'], [0], has, last))
            out.append(t_case(['t1'], [1], has, last))
            out.append(t_case(['', 't1', 't2', 't1'], [0, 0, 0, 0], has, last))
            out.append(t_case(['', 't1', 't2', 't1'], [1, 0, 1, 0], has, last))
    out.append(t_case(IDS, [0] * len(IDS), 1, 't1'))
    out.append(t_case(IDS, [0] * len(IDS), 1, 't1 '))
    out.append(t_case(IDS, [1] * len(IDS), 0, ''))
    return out


def p_pins():
    out = [{'p': 'P', 'keys': []}, {'p': 'P', 'keys': [one('')]}, {'p': 'P', 'keys': [one(k) for k in KEYS]},
           {'p': 'P', 'keys': [one(k) for k in KEYS + KEYS[::-1] + KEYS]}, {'p': 'P', 'keys': [one('a')] * 50}]
    out.append({'p': 'P', 'keys': [one(f'k{j % 7}') for j in range(200)]})
    return out


def r_text(r, alpha, n_max):
    chunks = []
    for _ in range(r.randint(0, n_max)):
        chunks.append((r.choice(alpha), r.choice([1, 1, 1, 2, 3, 30, 100, 201])))
    return chunks


F_ALPHA = ['a', 'Z', ' ', '\t', '\n', '\r', 'é', '가', E, '\U0010ffff', ' ', '　', '﻿', ' ', 'word ', '1. ']


def gen_cases():
    r = random.Random(args.seed)
    cases = [{'p': 'L'}]
    cases += f_pins(r)
    for line in X_LINES:
        cases.append(x_case([(line, 1)]))
        cases.append(x_case([(line, 1), ('\r\n', 1), (line, 1)], ''))
    cases += [x_case(t) for t in X_TEXTS] + [x_case([('\n'.join(X_LINES), 1)])]
    cases += t_pins() + p_pins()
    for _ in range(args.random):
        k = r.random()
        if k < 0.3:
            n = r.choice([0, 1, 2, 3, 5, 10, 29, 30, 31, 33, 50])
            texts = [r_text(r, F_ALPHA, 4) for _ in range(n)]
            cases.append(f_case(texts, [r.randint(-1, 2) for _ in range(n)], r.choice(['', 'T1'])))
        elif k < 0.6:
            lines = [r.choice(X_LINES) if r.random() < 0.5 else ''.join(p * q for p, q in r_text(r, F_ALPHA[:9], 3))
                     for _ in range(r.choice([0, 1, 2, 5, 29, 30, 31, 35, 60]))]
            ends = [r.choice(['\n', '\n', '\r\n', '\r\r\n', '\n\n']) for _ in lines]
            text = ''.join(l + e for l, e in zip(lines, ends))
            text = text[:len(text) - r.randint(0, 1)]
            cases.append(x_case([(text, 1)], r.choice(['', 'T1'])))
        elif k < 0.8:
            n = r.choice([0, 1, 2, 3, 5, 8, 12, 30])
            ids = [r.choice(IDS) for _ in range(n)]
            p = r.choice([0, 0.2, 0.6, 1])
            cases.append(t_case(ids, [r.random() < p for _ in range(n)], r.random() < 0.6, r.choice(IDS + ['zz'])))
        else:
            n = r.choice([0, 1, 2, 3, 5, 10, 40])
            pool = r.sample(KEYS, r.randint(1, len(KEYS)))
            cases.append({'p': 'P', 'keys': [one(r.choice(pool)) for _ in range(n)]})
    return cases


def harness_line(cs):
    p = cs['p']
    t = [p]
    if p == 'F':
        t += [str(len(cs['texts']))] + cs['texts'] + [str(len(cs['st']))] + [str(x) for x in cs['st']]
    elif p == 'X':
        t += [cs['text']]
    elif p == 'T':
        t += [str(len(cs['ids']))] + cs['ids'] + [str(len(cs['bl']))] + [str(x) for x in cs['bl']] + [str(cs['has']), cs['last']]
    elif p == 'P':
        t += [str(len(cs['keys']))] + cs['keys']
    return ' '.join(t)


def manifest(root):
    """pruvc wants the manifest's root to be the input file, so a copied root.pruv gets its own pruv.json."""
    root = Path(root)
    if root == ROOT:
        return MANIFEST
    m = root.parent / 'pruv.json'
    m.write_text(json.dumps({**json.loads(MANIFEST.read_text()), 'root': root.name}))
    return m


GLUE_RUST = '''impl CountView for Vec<sol::ProjectCount> {
    fn counts(&self) -> Vec<(String, i64)> { self.iter().map(|p| (p.key.clone(), p.count)).collect() }
    fn stats(&self) -> (u64, u64) { (self.len() as u64, self.iter().map(|p| p.count as u64).sum()) }
}
fn sol_i(v: &[i64]) -> Vec<i64> { v.to_vec() }
fn sol_b(v: &[bool]) -> Vec<bool> { v.to_vec() }'''
GLUE_LLVM = '''impl CountView for sol::pruv_owned::PruvOwned<sol::pruv_elements::ProjectCount> {
    fn counts(&self) -> Vec<(String, i64)> { self.as_slice().iter().map(|p| (String::from_utf8(p.key.as_slice().to_vec()).unwrap(), p.count)).collect() }
    fn stats(&self) -> (u64, u64) { let s = self.as_slice(); (s.len() as u64, s.iter().map(|p| p.count as u64).sum()) }
}
fn sol_i(v: &[i64]) -> sol::pruv_owned::PruvOwned<i64> { sol::pruv_owned::PruvOwned::from_slice(v) }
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
        extra, err = g.build_llvm_objects(sol['ll'], 'plantidy', str(out))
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


def compare(exe, cases, expect, lanes=('hand', 'pruv')):
    p = subprocess.run([str(exe), 'cases', str(WORK / 'cases.txt')], capture_output=True, text=True, timeout=1200)
    if p.returncode:
        return None, p.stderr[-500:]
    got = p.stdout.split('\n')[:-1]
    assert len(got) == len(cases)
    diffs, kd = [], []
    for cs, e, line in zip(cases, expect, got):
        h, s = line.split('\t')
        ts, kd1, want = e.split('\t')
        if ts != kd1:
            kd.append(f"KD-1:{cs['p']}")
        if kd1 != want:
            kd.append(f"KD-2:{cs['p']}")
        res = {'hand': h, 'pruv': s}
        for lane in lanes:
            if res[lane] != want:
                diffs.append((lane, cs, want, res[lane]))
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
        by, kinds, per = {}, {}, {}
        for lane, cs, _, _ in diffs:
            by[f"{lane}:{cs['p']}"] = by.get(f"{lane}:{cs['p']}", 0) + 1
        for k in kd:
            kinds[k] = kinds.get(k, 0) + 1
        for cs in cases:
            per[cs['p']] = per.get(cs['p'], 0) + 1
        print(f'rs/{backend}: {len(cases)} cases {per}, {len(diffs)} unexplained differences {by}; '
              f'TS != spec cells judged by the KD rows: {kinds}')
        for lane, cs, want, got in diffs[:10]:
            print('  DIFF', lane, json.dumps(cs)[:300], '\n    want', want[:200], '\n    got ', got[:200])
        failed |= bool(diffs)
    return failed


# ---------------------------------------------------------------- mutants (q_mutants style: string edits of root.pruv)
MUTANTS = [
    ('items_30', 'vec_truncate::<String>(inout items, last_plan_items());', 'vec_truncate::<String>(inout items, 29);'),
    ('text_200', 'utf16_cut(t, lo, hi, last_plan_text())', 'utf16_cut(t, lo, hi, 199)'),
    ('tab_500', 'ensures result == 500\n{\n  return 500;', 'ensures result == 500\n{\n  return 501;'),
    ('space_set', 'return b == 32 || (b >= 9 && b <= 13);', 'return b == 32 || (b >= 9 && b <= 12);'),
    ('digit_set', 'return b >= 48 && b <= 57;', 'return b >= 48 && b <= 56;'),
    ('trim_start', 'while k < hi && is_space(t[k])\n', 'while k < hi && t[k] == 32\n'),
    ('trim_end', 'while k > lo && is_space(t[k - 1])', 'while k > lo && t[k - 1] == 32'),
    ('cut_astral', 'if units + 2 > limit {', 'if units + 1 > limit {'),
    ('cut_lead', '} else if c < 128 || c >= 192 {', '} else if c < 128 || c >= 191 {'),
    ('cut_le', 'if units + 1 > limit {', 'if units + 1 >= limit {'),
    ('fit_skip', 'if len(item) > 0 {', 'if len(item) >= 0 {'),
    ('fit_code', 'codes = vec_push::<i64>(move codes, vec_get::<i64>(statuses, k));', 'codes = vec_push::<i64>(move codes, -1);'),
    ('more_gt', 'if more > 0 {\n    vec_truncate', 'if more > 1 {\n    vec_truncate'),
    ('more_value', 'statuses: move codes, more: more });', 'statuses: move codes, more: more - 1 });'),
    ('marker_star', '(t[m] == 45 || t[m] == 42)', '(t[m] == 45 || t[m] == 43)'),
    ('marker_dot', 't[m] != 46 {', 't[m] != 44 {'),
    ('marker_digits', 'if m == lo || m >= hi || t[m] != 46', 'if m >= hi || t[m] != 46'),
    ('marker_space', 'if m >= hi || !is_space(t[m]) {\n    return lo;', 'if m >= hi {\n    return lo;'),
    ('split_lf', 'while end < n && text[end] != 10', 'while end < n && text[end] != 13'),
    ('split_next', 'start = end + 1;', 'start = end + 2;'),
    ('tidy_last', '(has_last && string_eq(', '(string_eq('),
    ('tidy_blocked', 'if !(vec_get::<bool>(blocked, k) ||', 'if !(false ||'),
    ('count_find', 'if at < len(counts) {\n      match', 'if at + 1 < len(counts) {\n      match'),
    ('count_inc', 'c.count = c.count + 1;', 'c.count = c.count;'),
    ('count_key', 'ProjectCount { key: copy_text(vec_get::<String>(closed, k))', 'ProjectCount { key: copy_text(vec_get::<String>(closed, 0))'),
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
    for _, backend in c.PAIRS:
        exe, err = build(backend, f'rs_{backend}')
        if err:
            print(f'rs/{backend}: compile/verify failed: {err}'); continue
        reps = {}
        for cell in args.cells.split(','):
            for k in range(args.k):
                # hand and Pruv alternate, the first lane flips every repetition (one process per lane so RSS is per lane)
                for lane in (('hand', 'pruv') if k % 2 == 0 else ('pruv', 'hand')):
                    p = subprocess.run([str(exe), 'perf', str(args.rounds), cell, lane], capture_output=True, text=True, timeout=1800)
                    if p.returncode:
                        print(f'rs/{backend}: perf failed {p.stderr[-500:]}'); break
                    for line in p.stdout.splitlines():
                        j = json.loads(line)
                        reps.setdefault((j['lane'], j['n']), []).append(j)
        rows = {}
        for key, js in reps.items():
            by_t = sorted(js, key=lambda j: j.get('median_ns', j.get('max_rss_raw', 0)))
            rows[key] = dict(by_t[len(by_t) // 2])
            if 'max_rss_raw' in rows[key]:
                rows[key]['max_rss_raw'] = max(j['max_rss_raw'] for j in js)
        print(f'\nrs/{backend} perf (median over K={args.k} alternating repetitions of {args.rounds} rounds; ratio = Pruv / hand; allocs per round; peak heap bytes; RSS raw)')
        for (lane, n), j in rows.items():
            if lane == 'rss_pruv':
                h = rows[('rss_hand', n)]
                print(f"  rss    {n:<20} pruv {j['max_rss_raw']:>12} hand {h['max_rss_raw']:>12} ratio {j['max_rss_raw'] / max(h['max_rss_raw'], 1):6.3f}", flush=True)
            elif lane.endswith('_pruv'):
                h = rows[(lane[:-5] + '_hand', n)]
                print(f"  {lane[:-5]:<6} {n:<20} pruv {j['per_call_ns']:>14} hand {h['per_call_ns']:>14} "
                      f"ratio {j['median_ns'] / max(h['median_ns'], 1):6.3f} allocs {j['allocs_per_round']}/{h['allocs_per_round']} "
                      f"heap {j['peak_heap_bytes']}/{h['peak_heap_bytes']}"
                      f"{'' if j['check'] == h['check'] else '  CHECK MISMATCH'}", flush=True)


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
