"""LMAP-CW runner: generated cases (boundaries + random) judged by Node on Lair src/backend/accounts.ts at a5814a70,
hand Rust and Pruv compared on rs/rust and rs/llvm; mutants of root.pruv; the fn structure against hand; a smoke perf
cell (M/L calls) against hand.
usage: run.py [--only cases|mutants|structure|perf] [--seed N] [--random N] [--rounds N] [--lair-copy DIR]"""
import os
import sys
sys.dont_write_bytecode = True
import argparse, importlib.util, json, random, re, subprocess
from pathlib import Path
HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
LAIR = Path(os.environ.get('LAIR_REPO', str(Path.home() / 'Projects/lair')))
LAIR_COMMIT = 'a5814a70'
LAIR_FILES = ['src/backend/accounts.ts']
spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
c = importlib.util.module_from_spec(spec); spec.loader.exec_module(c)

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['cases', 'mutants', 'structure', 'perf'])
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=4000)
ap.add_argument('--rounds', type=int, default=9)
ap.add_argument('--sizes', default='10000,1000000', help='calls in the M and L perf cells')
ap.add_argument('--lair-copy', help='a dir that already holds LAIR_FILES at LAIR_COMMIT (lanes without the Lair repo)')
args = ap.parse_args()

WORK.mkdir(exist_ok=True)
g, run = c.configure(WORK)


# ---------------------------------------------------------------- cases
def lair_copy():
    if args.lair_copy:
        return Path(args.lair_copy).resolve()
    dst = WORK / 'lair'
    for f in LAIR_FILES:
        p = subprocess.run(['git', '-C', str(LAIR), 'show', f'{LAIR_COMMIT}:{f}'], capture_output=True, text=True)
        if p.returncode:
            raise RuntimeError(p.stderr)
        (dst / f).parent.mkdir(parents=True, exist_ok=True)
        (dst / f).write_text(p.stdout)
    return dst


def check_cuts(lair):
    """LMAP-O form: every piece the judge runs is a run of consecutive lines of one Lair file."""
    p = subprocess.run(['node', str(HERE / 'judge.mjs'), str(lair), '-', '--print-cuts'], capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-2000:])
    files = [(lair / f).read_text().split('\n') for f in LAIR_FILES]
    cuts = json.loads(p.stdout)
    for piece in cuts:
        lines = piece.split('\n')
        hit = any(src[i:i + len(lines)] == lines for src in files for i in range(len(src)))
        assert hit, f'judge piece is not a run of Lair lines: {lines[0]}'
    return len(cuts), sum(len(x.split('\n')) for x in cuts)


HEX = '0123456789abcdef'
ID = 'acc_0123456789abcdef'
# JS trim() set (white space + line terminators) and a few that are not in it.
SPACES = ['\t', '\n', '\x0b', '\x0c', '\r', ' ', '\xa0', ' ', ' ', ' ', ' ', ' ', ' ',
          ' ', ' ', '　', '﻿']
NOT_SPACES = ['​', '᠎', '\x85', '⁠', '‌', '‧', '‪', '⁞', '、', 'ᚁ']
CONTROLS = ['\x00', '\x01', '\x1f', '\x7f', '\x80', '\x85', '\x9f', ' ', ' ']
FIXED_IDS = [ID, 'acc_ffffffffffffffff', 'acc_0000000000000000', 'acc_0123456789abcde', 'acc_0123456789abcdef0',
             'acc_0123456789ABCDEF', 'acc_0123456789abcdeg', 'Acc_0123456789abcdef', 'acc-0123456789abcdef',
             'acx_0123456789abcdef', 'ccc_0123456789abcdef', 'aac_0123456789abcdef', ID + '\n', '\n' + ID, ' ' + ID, '',
             'acc_', 'acc_012345678/abcdef', 'acc_012345678:abcdef', 'acc_012345678`abcdef', 'acc_0123456789abcd가',
             'acc_0123456789abcé', 'acc_０123456789abcdef', '﻿' + ID]
FIXED_NAMES = (
    ['', ' ', 'a', ' a ', 'a b', 'ab', 'A', '가', '😀', 'x' * 40, 'x' * 41, '가' * 40, '가' * 41, '😀' * 40, '😀' * 41,
     ' ' + 'x' * 40 + ' ', '\t' + '가' * 40 + '\n', 'é' * 40, 'é' * 20, 'é' * 21, 'x' * 39 + '😀',
     'x' * 40 + '😀', 'a​b', '​', 'a　', '　　', '﻿a﻿', '\xa0a\xa0', 'a\xa0b', 'a b c',
     'a ', ' a', 'a b', 'a‧b', 'a‪b', '\x85a', 'a\x85', '  x ']
    + [s + 'name' + s for s in SPACES] + ['name' + s + 'x' for s in SPACES] + [s + 'n' + s for s in NOT_SPACES]
    + ['na' + k + 'me' for k in CONTROLS] + [k + 'n' for k in CONTROLS] + ['n' + k for k in CONTROLS]
    + ['¡', ' ¡', 'Â ', '₀', ' ₀', '₨', 'Ä', 'ä', 'ÿ', ' x ']
)
DATA_DIRS = ['/Users/x/.lair', '/Users/x/.lair/', '', '/', 'a', 'a/', '/a//', '/a/./b', '/a/../b', '//a', 'a//b',
             '.', './', '..', '/a/b/', '/데이터/폴더', '/a b/c']


def rid(r):
    k = r.random()
    s = 'acc_' + ''.join(r.choice(HEX) for _ in range(16))
    if k < 0.75:
        return s
    i = r.randrange(len(s))
    return s[:i] + r.choice('Ag_-/:`\n 가0') + s[i + (k < 0.9):]


ALPHA = list('abcxyzABCXYZ019_-.') + ['가', '나', '계정', '😀', 'É', 'é', 'K', 'ß', 'İ', 'ı', 'Σ'] + SPACES[:3] + [' ', '　',
                                                                                                            '\x07', ' ']


def rname(r, lo=0, hi=44):
    return ''.join(r.choice(ALPHA) for _ in range(r.randint(lo, hi)))


def variant(r, s):
    """The same name with another case and maybe edge spaces (case-folded duplicates)."""
    t = ''.join(ch.upper() if r.random() < 0.5 else ch.lower() for ch in s) if r.random() < 0.8 else s
    if r.random() < 0.3:
        t = r.choice(SPACES) + t + r.choice(SPACES)
    return t


def gen_cases():
    r = random.Random(args.seed)
    cases = [{'k': 'v', 's': s} for s in FIXED_IDS] + [{'k': 'n', 's': s} for s in FIXED_NAMES + FIXED_IDS]
    for e in range(10):
        cases += [{'k': 'h', 'd': d, 'e': e, 'id': i} for d in DATA_DIRS for i in (ID, 'acc_ABCDEF0123456789', '')]

    def chk(e, raw, accs, login=None, ex=None, exl=False, other=None, emptyLogin=False, noLogins=False):
        return {'k': 'c', 'e': e, 'raw': raw, 'accs': accs, 'login': login, 'ex': ex, 'exl': exl, 'other': other,
                'emptyLogin': emptyLogin, 'noLogins': noLogins}
    a = [[1, ID, 'Work'], [1, 'acc_1111111111111111', '개인'], [0, 'acc_2222222222222222', 'Home']]
    cases += [
        chk(1, 'work', a), chk(1, ' WORK ', a), chk(1, 'Work', a, ex=ID), chk(1, 'Work', a, ex='acc_9999999999999999'),
        chk(1, 'home', a), chk(0, 'home', a), chk(0, 'HOME', a, ex='acc_2222222222222222'), chk(1, '개인', a),
        chk(1, '개인 ', a, ex='acc_1111111111111111'), chk(1, '', a), chk(1, ' ', a), chk(1, 'x' * 41, a),
        chk(1, 'Main', [], login='main'), chk(1, 'Main', [], login='main', exl=True), chk(1, 'Main', [], login=' main'),
        chk(1, 'Main', [], other='main'), chk(1, 'Main', [], emptyLogin=True), chk(1, 'Main', [], noLogins=True),
        chk(1, 'Work', a, login='work', ex=ID), chk(1, 'Work', a, login='work', ex=ID, exl=True), chk(1, 'É', [[1, ID, 'é']]),
        chk(1, 'é', [[1, ID, 'É']]), chk(1, 'k', [[1, ID, 'K']]), chk(1, 'k', [], login='K'), chk(1, 'İ', [[1, ID, 'i̇']]),
        chk(1, 'ß', [[1, ID, 'SS']]), chk(1, 'a', [[1, ID, 'A'], [1, ID, 'a']], ex=ID), chk(1, 'a', [[1, ID, 'A']], ex=''),
        chk(1, 'a', [[1, '', 'A']], ex=''), chk(9, 'x', [[9, ID, 'X']]), chk(9, 'x', [[8, ID, 'X']]),
    ]
    for _ in range(args.random):
        k = r.random()
        if k < 0.15:
            cases.append({'k': 'v', 's': rid(r)})
        elif k < 0.4:
            cases.append({'k': 'n', 's': rname(r)})
        elif k < 0.5:
            cases.append({'k': 'h', 'd': r.choice(DATA_DIRS + ['/u/' + rname(r, 1, 6).replace('\x07', '')]),
                          'e': r.randrange(10), 'id': rid(r)})
        else:
            e = r.randrange(10)
            accs = [[e if r.random() < 0.7 else r.randrange(10), rid(r), rname(r, 1, 12)] for _ in range(r.randint(0, 8))]
            raw = variant(r, r.choice(accs)[2]) if accs and r.random() < 0.5 else rname(r, 0, 14)
            login = (variant(r, raw) if r.random() < 0.5 else rname(r, 0, 10)) if r.random() < 0.5 else None
            ex = (r.choice(accs)[1] if accs and r.random() < 0.7 else rid(r)) if r.random() < 0.4 else None
            cases.append(chk(e, raw, accs, login, ex, r.random() < 0.3, rname(r, 1, 6) if r.random() < 0.3 else None,
                             r.random() < 0.2, r.random() < 0.1))
    return cases


def build(backend, src, tag, manifest):
    out = WORK / tag
    out.mkdir(exist_ok=True)
    built = g.compile_pruv('rs', str(src), str(out), backend, ['--manifest', str(manifest)])
    if built['rc']:
        return None, built['errors'] or built['stderr']
    extra = []
    if built['ll']:
        extra, err = g.build_llvm_objects(built['ll'], 'acctname', str(out))
        if err:
            raise RuntimeError(err)
    harness = out / 'main.rs'
    harness.write_text((HERE / 'harness.rs').read_text().replace('@SOL@', built['rs'])
                       .replace('@HAND@', str(HERE / 'hand' / 'acctname.rs')))
    exe = out / 'runner'
    p = subprocess.run([g.RUSTC, '-O', '--edition', '2021', str(harness), '-o', str(exe), *extra], capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-2000:])
    return exe, None


def build_backend(backend):
    return build(backend, HERE / 'root.pruv', f'rs_{backend}', HERE / 'pruv.json')


def compare(exe, expect, lanes=('hand', 'pruv')):
    p = subprocess.run([str(exe), 'cases', str(WORK / 'cases.txt')], capture_output=True, text=True, timeout=600)
    if p.returncode:
        return None, p.stderr[-500:]
    got = p.stdout.splitlines()
    if len(got) != len(expect):
        return None, f'{len(got)} answers for {len(expect)} cases'
    diffs = []
    for i, (e, line) in enumerate(zip(expect, got)):
        h, s = line.split('|')
        for lane, ans in (('hand', h), ('pruv', s)):
            if lane in lanes and ans != e:
                diffs.append((lane, i, e, ans))
    return diffs, None


def kd_tag(case, spec, lair):
    if spec == lair:
        return None
    return {'c': 'KD-2', 'h': 'KD-3'}.get(case['k'], 'UNKNOWN')


def judged_cases():
    cases = gen_cases()
    (WORK / 'cases.json').write_text(json.dumps(cases))
    lair = lair_copy()
    pieces, lines = check_cuts(lair)
    print(f'judge: {pieces} pieces, {lines} lines, each a run of lines of the Lair copy at {LAIR_COMMIT}')
    p = subprocess.run(['node', str(HERE / 'judge.mjs'), str(lair), str(WORK / 'cases.json')], capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-2000:])
    rows = [x.split('\t') for x in p.stdout.splitlines()]
    assert len(rows) == len(cases), (len(rows), len(cases))
    (WORK / 'cases.txt').write_text('\n'.join(r[2] for r in rows) + '\n')
    expect = [r[0] for r in rows]
    kds = {}
    for case, (s, l, _) in zip(cases, rows):
        t = kd_tag(case, s, l)
        if t:
            kds[t] = kds.get(t, 0) + 1
    assert 'UNKNOWN' not in kds, 'spec and Lair differ outside KD-2 / KD-3'
    kinds = {}
    for case, e in zip(cases, expect):
        key = case['k'] + ':' + (e if e in ('T', 'F', 'N', 'E1', 'E2') else e[0])
        kinds[key] = kinds.get(key, 0) + 1
    print(f'judge: {len(cases)} cases, answers {dict(sorted(kinds.items()))}; spec vs Lair (known differences) {kds}')
    return cases, expect


def show_err(err):
    for e in (err if isinstance(err, list) else [err]):
        print('  ', json.dumps(e)[:400] if not isinstance(e, dict) else
              f"{e.get('line')} {e.get('code')} {e.get('message', '')[:110]} {json.dumps(e.get('counterexample', {}))[:240]}")


def run_cases(cases, expect):
    failed = False
    for _, backend in c.PAIRS:
        exe, err = build_backend(backend)
        if err:
            print(f'rs/{backend}: compile/verify failed:'); failed = True; show_err(err); continue
        diffs, err = compare(exe, expect)
        if err:
            print(f'rs/{backend}: runner failed: {err}'); failed = True; continue
        by = {}
        for d in diffs:
            by[d[0]] = by.get(d[0], 0) + 1
        print(f'rs/{backend}: {len(cases)} cases, {len(diffs)} unexplained differences {by} (ports judged against spec)')
        for d in diffs[:12]:
            print('  DIFF', d, json.dumps(cases[d[1]], ensure_ascii=False)[:240])
        failed |= bool(diffs)
    return failed


# ---------------------------------------------------------------- mutants (string edits of root.pruv)
MUTANTS = [
    ('id_len_21', [('if len(value) != 20 {', 'if len(value) != 21 {', 1)]),
    ('hex_upper_ok', [('return (c >= 48 && c <= 57) || (c >= 97 && c <= 102);', 'return (c >= 48 && c <= 57) || (c >= 65 && c <= 102);', 1)]),
    ('name_max_41', [('      if count > 40 {', '      if count > 41 {', 1)]),
    ('no_nbsp_trim', [('if c == 194 && k + 1 < hi && t[k + 1] == 160 {', 'if c == 194 && k + 1 < hi && t[k + 1] == 161 {', 1)]),
    ('no_u2028_reject', [('(value[k + 2] == 168 || value[k + 2] == 169)', '(value[k + 2] == 169)', 1)]),
    ('c1_to_9e', [('value[k + 1] <= 159 {', 'value[k + 1] <= 158 {', 1)]),
    ('del_ok', [('if c < 32 || c == 127 {', 'if c < 32 {', 1)]),
    ('no_fold', [('    return c + 32;\n', '    return c;\n', 1),
                 ('ensures (c >= 65 && c <= 90) ==> result == c + 32', 'ensures (c >= 65 && c <= 90) ==> result == c', 1)]),
    ('ignore_engine', [('if acc_engine[i] == engine && eq_fold', 'if eq_fold', 1)]),
    ('except_ignored', [('          if !skip {', '          if true {', 1)]),
    ('login_always', [('      if !except_login {\n', '      if true {\n', 1)]),
    ('home_no_slash', [('  if len(data_dir) > 0 && data_dir[len(data_dir) - 1] != 47 {', '  if len(data_dir) > 0 && data_dir[len(data_dir) - 1] == 0 {', 1)]),
    ('engine_swap', [('  if engine == 2 {\n    return "grok";', '  if engine == 2 {\n    return "agy";', 1)]),
]


def run_mutants(cases, expect):
    src = (HERE / 'root.pruv').read_text()
    mdir = WORK / 'mutants'
    mdir.mkdir(exist_ok=True)
    (mdir / 'pruv.json').write_text((HERE / 'pruv.json').read_text())
    results = []
    for name, edits in MUTANTS:
        m = src
        for old, new, count in edits:
            assert m.count(old) == count, (name, old, m.count(old))
            m = m.replace(old, new)
        (mdir / 'root.pruv').write_text(m)
        exe, err = build('rust', mdir / 'root.pruv', f'mut_{name}', mdir / 'pruv.json')
        if err:
            code = err[0].get('code') if isinstance(err, list) and err else str(err)[:60]
            status = f'rejected ({code})'
        else:
            res, rerr = compare(exe, expect, lanes=('pruv',))
            status = 'detected (runner failed)' if rerr else f'detected ({len(res)} cases)' if res else 'SURVIVED'
        results.append({'mutant': name, 'status': status})
        print(f'mutant {name}: {status}', flush=True)
    (WORK / 'mutants.json').write_text(json.dumps(results, indent=1))
    return any(r['status'] == 'SURVIVED' for r in results)


# ---------------------------------------------------------------- structure (fn names and order against hand)
def run_structure():
    pruv = re.findall(r'^(?:pub )?fn (\w+)', (HERE / 'root.pruv').read_text(), re.M)
    hand = re.findall(r'^(?:pub )?fn (\w+)', (HERE / 'hand' / 'acctname.rs').read_text(), re.M)
    pub_p = re.findall(r'^pub fn (\w+)', (HERE / 'root.pruv').read_text(), re.M)
    pub_h = re.findall(r'^pub fn (\w+)', (HERE / 'hand' / 'acctname.rs').read_text(), re.M)
    same = pruv == hand and pub_p == pub_h
    print(f'structure: {len(pruv)} fns, {len(pub_p)} pub; diff vs hand = {0 if same else 1}'
          + ('' if same else f'\n  pruv {pruv} {pub_p}\n  hand {hand} {pub_h}'))
    return not same


# ---------------------------------------------------------------- perf (smoke only)
def run_perf():
    for _, backend in c.PAIRS:
        exe, err = build_backend(backend)
        if err:
            print(f'rs/{backend}: off ({json.dumps(err)[:160]})'); continue
        rows = {}
        for n in args.sizes.split(','):
            p = subprocess.run([str(exe), 'perf', str(args.rounds), n], capture_output=True, text=True, timeout=1800)
            if p.returncode:
                print(f'rs/{backend}: perf failed {p.stderr[-500:]}'); break
            for line in p.stdout.splitlines():
                j = json.loads(line)
                rows[(j['lane'], j['n'])] = j
        print(f'\nrs/{backend} perf, smoke, loaded (median ns over {args.rounds} rounds; 8 accounts; ratio = Pruv / hand)')
        for (lane, n), j in sorted(rows.items(), key=lambda kv: (kv[0][1], kv[0][0])):
            if lane.endswith('_pruv'):
                h = rows[(lane[:-5] + '_hand', n)]
                ok = 'same' if j['check'] == h['check'] else 'CHECK DIFFERS'
                print(f"  {lane[:-5]:<6} calls={n:<8} pruv {j['median_ns']:>12} hand {h['median_ns']:>12} "
                      f"ratio {j['median_ns'] / max(h['median_ns'], 1):6.3f} allocs {j['allocs_per_round']}/{h['allocs_per_round']} {ok}")


failed = False
if args.only in (None, 'structure'):
    failed |= run_structure()
if args.only in (None, 'cases', 'mutants'):
    cases, expect = judged_cases()
    if args.only in (None, 'cases'):
        failed |= run_cases(cases, expect)
    if args.only in (None, 'mutants'):
        failed |= run_mutants(cases, expect)
if args.only in (None, 'perf'):
    run_perf()
sys.exit(1 if failed else 0)
