"""LMAP-AW runner: generated cases (boundaries + random) judged by Node on the Lair source at the pinned commit, hand Rust and
Pruv compared on rs/rust and rs/llvm (every entry runs on both); mutants of root.pruv; perf cells (M/L) against hand.
usage: run.py [--only cases|mutants|perf] [--seed N] [--random N] [--rounds N] [--cells ...] [--lair-copy DIR]"""
import os
import sys
sys.dont_write_bytecode = True
import argparse, hashlib, importlib.util, json, random, re, shutil, subprocess
from pathlib import Path
HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
LAIR = Path(os.environ.get('LAIR_REPO', str(Path.home() / 'Projects/lair')))
LAIR_COMMIT = 'dc75b4738'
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

# The judged lines at LAIR_COMMIT, in the order lair.ts holds them: (file, first line, last line, sha256 of the lines
# joined by '\n'). Each range is asserted by number and hash, so a different file cannot pass. engine-import.ts: the plan
# limits and the two plan types; plan.ts: PlanStatus, fit, codexPlan (the import is replaced by the pieces above; plain,
# statusOf, ClaudePlanTracker, opencodePlan and qwenPlan are not ported); tab-tidy.ts: LAST_TAB_LIMIT, the two types,
# planTidy, countByProject (createLastTabs and createTurnTidy are not ported). `fit` and LAST_TAB_LIMIT are not exported,
# so lair.ts appends one export line for them (EXPORTS).
LIMITS = 'src/shared/engine-import.ts'
PLAN = 'src/backend/engine-import/plan.ts'
TIDY = 'src/desktop/browser/tab-tidy.ts'
RANGES = [
    (LIMITS, 7, 14, '02f0fb582520c6b84ab6ae13e134b7032a2818090ddcaf5ca2f39c3b85210110'),
    (PLAN, 6, 6, '9ae41e7f3a814662c388840c7e2dd15e5dbdad688d3f76125fa928a488c66f28'),
    (PLAN, 16, 27, '6ce209f39b9466d4abe730c0df28c04c880ee2998a5209158f0a62e30820c47a'),
    (PLAN, 160, 164, '4a1d9ad868ae4ba72d969a9d061695155ccc4a0bf93f13f359789d238bdc8366'),
    (TIDY, 10, 34, '64c46271ffa6a1412dd1477932befb28a0199575f83e907f687a0f4742c17657'),
]
EXPORTS = 'export { fit, LAST_TAB_LIMIT };'
# kd1.ts: the port's rule (README KD-1): `trim()` and `\s` of the ASCII white space only (JS also has NBSP, U+2028,
# BOM, U+3000, ...). spec.ts: kd1.ts and KD-2: a 200-unit cut that would end between the two halves of a pair leaves the
# whole pair out (JS keeps the lone high half, which UTF-8 cannot hold). JS-syntax regex edits (one pass each), with the
# hit count asserted: (pattern, replacement for the match, hits).
WS = r'[\t\n\v\f\r ]'
KD1_EDITS = [
    (r'\.trim\(\)', lambda m: rf".replace(/^{WS}+|{WS}+$/g, '')", 3),
    (r'\\s(?=\+/)', lambda m: WS, 1),
]
KD2_EDITS = [
    (r'\w+\.slice\(0, LAST_PLAN_LIMITS\.text\)',
     lambda m: '(s => /[\\ud800-\\udbff]$/.test(s) ? s.slice(0, -1) : s)(' + m.group(0) + ')', 1),
]


def source_text(path):
    if args.lair_copy:
        return (Path(args.lair_copy) / path).read_text()
    return subprocess.run(['git', '-C', str(LAIR), 'show', f'{LAIR_COMMIT}:{path}'], capture_output=True, text=True,
                          check=True).stdout


def lair_copy():
    # lair.ts (the judged ranges as of LAIR_COMMIT + EXPORTS), kd1.ts (+ KD1_EDITS), spec.ts (+ KD2_EDITS)
    dst = WORK / 'lair'
    if dst.exists():
        shutil.rmtree(dst)
    dst.mkdir()
    texts, parts, count = {}, [], 0
    for path, a, b, h in RANGES:
        if path not in texts:
            texts[path] = source_text(path).split('\n')
        w = '\n'.join(texts[path][a - 1:b])
        assert hashlib.sha256(w.encode()).hexdigest() == h, (path, a, b)
        parts.append(w)
        count += b - a + 1
    print(f'source: {count} lines in {len(RANGES)} ranges match {LAIR_COMMIT} (number, sha256)')
    s = '\n\n'.join(parts) + '\n\n' + EXPORTS + '\n'
    (dst / 'lair.ts').write_text(s)
    for name, edits in (('kd1.ts', KD1_EDITS), ('spec.ts', KD2_EDITS)):
        for pat, new, want in edits:
            s, hits = re.subn(pat, new, s)
            assert hits == want, (name, pat, hits)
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


# fixed boundary cases, appended after the seeded ones (counted apart; they do not move the random stream)
def fixed_cases():
    n_items = lambda n: [[(f'item {k}', 1)] for k in range(n)]
    two = ['t1', 't2']
    out = [f_case([], []), f_case([[(' ', 1)], [('\t', 2)], [('', 0)]], [0, 1, 2]),
           f_case(n_items(30), [-1] * 30), f_case(n_items(31), [2] * 31),
           f_case([[('a', 200)]], [0]), f_case([[('a', 201)]], [1]), f_case([[('a', 199), (E, 1)]], [2])]
    out += [x_case([(t, 1)] if t else []) for t in ('', '\r\n', '- ', '1. a')]
    out += [t_case([], [], 1, 't1'), t_case(two, [1, 1], 0, ''), t_case(two, [0, 0], 0, ''), t_case(two, [0, 0], 1, 'zz'),
            t_case(two, [0, 0], 1, 't2'), t_case(two, [0, 1], 1, 't2')]
    out += [{'p': 'P', 'keys': [one(k) for k in ks]} for ks in ([], ['a'], ['a', 'b', 'a', 'a'])]
    return out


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
    return cases + fixed_cases()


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


# LMAPPLAN204-G1: rs/llvm refuses `fit` (an `Option<LastPlan>` entry result holding a Vec of records). They sit last in
# root.pruv behind CUT; rs/llvm must give exactly REFUSAL on the whole file and builds the part above CUT.
CUT = '// ==== LMAPPLAN204-G1 (rs/llvm cut)'
REFUSAL = ('codegen', 'unsupported_type', 'host entry crate::fit has owned collections in its signature, which have no C ABI')


def cut_for_llvm(root, out):
    full = out / 'full'
    full.mkdir(exist_ok=True)
    sol = g.compile_pruv('rs', str(root), str(full), 'llvm', ['--manifest', str(manifest(root))])
    got = [(e.get('stage'), e.get('code'), e.get('message')) for e in sol['errors'] or []]
    assert sol['rc'] and got == [REFUSAL], ('LMAPPLAN204-G1: the rs/llvm refusal changed', sol['rc'], got, sol['stderr'][-500:])
    parts = Path(root).read_text().split(CUT)
    assert len(parts) == 2, 'one cut marker'
    cut = out / 'cut'
    cut.mkdir(exist_ok=True)
    (cut / 'root.pruv').write_text(parts[0])
    return cut / 'root.pruv'


def build(backend, tag, root=None):
    """root: optional mutant root.pruv. Returns (exe, err)."""
    root = root or ROOT
    out = WORK / tag
    out.mkdir(exist_ok=True)
    cfg = []
    if backend == 'llvm':
        root = cut_for_llvm(root, out)
        cfg = ['--cfg', 'g1_cut']
    sol = g.compile_pruv('rs', str(root), str(out), backend, ['--manifest', str(manifest(root))])
    if sol['rc']:
        return None, sol['errors'] or sol['stderr']
    extra = []
    if sol['ll']:
        extra, err = g.build_llvm_objects(sol['ll'], 'plantidy', str(out))
        if err:
            raise RuntimeError(err)
    harness = out / 'main.rs'
    harness.write_text((HERE / 'harness.rs').read_text().replace('@SOL@', sol['rs']).replace('@HAND@', str(HAND)))
    exe = out / 'runner'
    p = subprocess.run([g.RUSTC, '-O', '--edition', '2021', *cfg, str(harness), '-o', str(exe), *extra], capture_output=True, text=True)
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


def compare(exe, cases, expect, lanes=('hand', 'pruv'), cut=False):
    """cut: the Pruv F / X cells must print `wait` (rs/llvm, LMAPPLAN204-G1) and are counted apart"""
    p = subprocess.run([str(exe), 'cases', str(WORK / 'cases.txt')], capture_output=True, text=True, timeout=1200)
    if p.returncode:
        return None, p.stderr[-500:]
    got = p.stdout.split('\n')[:-1]
    assert len(got) == len(cases)
    diffs, kd, waits = [], [], 0
    for cs, e, line in zip(cases, expect, got):
        h, s = line.split('\t')
        ts, kd1, want = e.split('\t')
        if ts != kd1:
            kd.append(f"KD-1:{cs['p']}")
        if kd1 != want:
            kd.append(f"KD-2:{cs['p']}")
        res = {'hand': h, 'pruv': s}
        for lane in lanes:
            if cut and lane == 'pruv' and cs['p'] in ('F', 'X') and res[lane] == 'wait':
                waits += 1
                continue
            if res[lane] != want:
                diffs.append((lane, cs, want, res[lane]))
    assert not cut or waits == sum(cs['p'] in ('F', 'X') for cs in cases), waits
    return (diffs, kd, waits), None


def run_cases(cases, expect):
    failed = False
    for _, backend in c.PAIRS:
        exe, err = build(backend, f'rs_{backend}')
        if err:
            print(f'rs/{backend}: compile/verify failed: {err}'); failed = True; continue
        res, err = compare(exe, cases, expect, cut=backend == 'llvm')
        if err:
            print(f'rs/{backend}: runner failed: {err}'); failed = True; continue
        diffs, kd, waits = res
        by, kinds, per = {}, {}, {}
        for lane, cs, _, _ in diffs:
            by[f"{lane}:{cs['p']}"] = by.get(f"{lane}:{cs['p']}", 0) + 1
        for k in kd:
            kinds[k] = kinds.get(k, 0) + 1
        for cs in cases:
            per[cs['p']] = per.get(cs['p'], 0) + 1
        print(f'rs/{backend}: {len(cases)} cases ({len(fixed_cases())} fixed) {per}, {len(diffs)} unexplained differences {by}; '
              f'TS != spec cells judged by the KD rows: {kinds}'
              + (f'; {waits} Pruv F / X cells wait (LMAPPLAN204-G1, rs/llvm refusal asserted)' if waits else ''))
        for lane, cs, want, got in diffs[:10]:
            print('  DIFF', lane, json.dumps(cs)[:300], '\n    want', want[:200], '\n    got ', got[:200])
        failed |= bool(diffs)
    return failed


# ---------------------------------------------------------------- mutants (q_mutants style: string edits of root.pruv)
MUTANTS = [
    ('items_30', 'vec_truncate::<LastPlanItem>(inout items, i64(last_plan_items()));', 'vec_truncate::<LastPlanItem>(inout items, 29);'),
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
    ('fit_code', 'text: move item, status: e.status });',
     'text: move item, status: Some(PlanStatus::Pending) });'),
    ('status_drop', 'text: move item, status: e.status });', 'text: move item, status: None });'),
    ('more_gt', 'if len(items) > last_plan_items() {', 'if len(items) > last_plan_items() + 1 {'),
    ('more_value', 'Some(LastPlan { items: move items, more: more });', 'Some(LastPlan { items: move items, more: more - 1 });'),
    ('marker_star', '(t[m] == 45 || t[m] == 42)', '(t[m] == 45 || t[m] == 43)'),
    ('marker_dot', 't[m] != 46 {', 't[m] != 44 {'),
    ('marker_digits', 'if m == lo || m >= hi || t[m] != 46', 'if m >= hi || t[m] != 46'),
    ('marker_space', 'if m >= hi || !is_space(t[m]) {\n    return lo;', 'if m >= hi {\n    return lo;'),
    ('split_lf', 'while end < n && text[end] != 10', 'while end < n && text[end] != 13'),
    ('split_next', 'start = end + 1;', 'start = end + 2;'),
    ('tidy_last', 'if string_eq(tab.id, last) {\n          keep = true;', 'if string_eq(tab.id, last) {\n          keep = tab.blocked;'),
    ('tidy_none_last', 'if string_eq(tab.id, last) {\n          keep = true;\n        }\n', ''),
    ('tidy_blocked', 'let mut keep: bool = tab.blocked;', 'let mut keep: bool = false;'),
    ('count_find', 'while j < len(counts)\n', 'while j + 1 < len(counts)\n'),
    ('count_inc', 'slot.count = slot.count + 1;', 'slot.count = slot.count;'),
    ('count_key', 'project_key: copy_text(vec_get::<String>(closed, k))', 'project_key: copy_text(vec_get::<String>(closed, 0))'),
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
            if backend == 'llvm' and cell.startswith('codex:'):
                print(f'rs/llvm: {cell} waits (LMAPPLAN204-G1)')
                continue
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
    """root.pruv against the hand: the same fns and the same types (structs / enums with their member names) in file
    order, per fn the same count of loops and pushes, and the rs/llvm cut at the same place."""
    hand_raw, root_raw = HAND.read_text(), ROOT.read_text()
    hand = re.sub(r'(?m)//[^\n]*$', '', hand_raw)
    root = re.sub(r'(?m)^\s*//[^\n]*', '', root_raw)

    def fns(src):
        return re.findall(r'^\s*(?:pub )?fn (\w+)', src, re.M)

    def types(src):
        out = []
        for kind, name, body in re.findall(r'^(?:pub )?(struct|enum) (\w+) \{(.*?)\}', src, re.M | re.S):
            body = re.sub(r'\([^)]*\)', '', body)
            out.append((kind, name, tuple(re.sub(r'^pub ', '', m.strip()).split(':')[0] for m in body.split(',') if m.strip())))
        return out

    def body(src, name):
        return re.search(rf'^(?:pub )?fn {name}\b.*?(?=^(?:pub )?(?:fn|struct|enum) |\Z)', src, re.M | re.S).group(0)

    diffs = 0
    hf, rf = fns(hand), fns(root)
    if hf != rf:
        diffs += 1
        print(f'fns differ: hand {hf}\n  root {rf}')
    ht, rt = types(hand), types(root)
    if ht != rt:
        diffs += 1
        print(f'types differ: hand {ht}\n  root {rt}')
    for name in hf:
        if name not in rf:
            continue
        h = tuple(len(re.findall(p, body(hand, name))) for p in (r'\bwhile ', r'\.push\('))
        r = tuple(len(re.findall(p, body(root, name))) for p in (r'\bwhile ', r'vec_push::'))
        if h != r:
            diffs += 1
            print(f'  {name}: hand loops/pushes {h}, root {r}')
    below = [fns(x.split(CUT)[-1]) if x.count(CUT) == 1 else None for x in (hand_raw, root_raw)]
    if below != [['fit', 'codex_plan']] * 2:
        diffs += 1
        print(f'fns below the cut: hand {below[0]}, root {below[1]}')
    print(f'structure diff vs hand: {diffs} ({len(hf)} fns, {len(ht)} types)')
    return bool(diffs)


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
