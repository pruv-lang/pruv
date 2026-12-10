"""LMAP-X runner (re-pinned to Lair dc75b4738 by LMAP-ADE): generated cases (fixed + boundaries + random) judged by Node
on the Lair source, hand Rust and Pruv compared on rs/rust and rs/llvm; the CHOSEONG / JONGSEONG / COMPOUND tables of
root.pruv and the hand checked against the TS literals; structure check; mutants of root.pruv; a perf smoke (time,
allocations, peak heap, max RSS) against hand.
usage: run.py [--only cases|mutants|perf] [--seed N] [--random N] [--rounds N] [--k N] [--lair-copy DIR]"""
import os
import sys
sys.dont_write_bytecode = True
import argparse, hashlib, importlib.util, json, random, re, shutil, subprocess
from pathlib import Path
HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
LAIR = Path(os.environ.get('LAIR_REPO', str(Path.home() / 'Projects/lair')))
LAIR_COMMIT = 'dc75b4738'
MATCH = 'src/logic/search-match.ts'
spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
c = importlib.util.module_from_spec(spec); spec.loader.exec_module(c)

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['cases', 'mutants', 'perf'])
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=4000)
ap.add_argument('--rounds', type=int, default=9)
ap.add_argument('--k', type=int, default=5, help='alternating perf repetitions per cell')
ap.add_argument('--sizes', default='2000,20000', help='perf n for the M and L cells')
ap.add_argument('--lair-copy', help=f'a folder holding {MATCH} at LAIR_COMMIT (lanes without the Lair repo)')
args = ap.parse_args()

WORK.mkdir(exist_ok=True)
g, run = c.configure(WORK)
ROOT, MANIFEST = HERE / 'root.pruv', HERE / 'pruv.json'

# The judged lines of MATCH at LAIR_COMMIT: (first line, last line, sha256 of the lines joined by '\n', no final one).
# The whole file; asserted by number and hash, so a different file cannot pass.
RANGES = [
    (1, 128, '61f0e6242c2a4ac5b95bf32c78bf25dbfbc48c49bf64dd13f088cef8daefaa59'),
]
# spec.ts: the port's rules (README KD rows) as JS-syntax edits of the loaded text, each with its asserted hit count.
# KD-1: no NFC step; KD-2: ASCII lower-casing; KD-3: ASCII `\s`.
ASCII_WS = '[\\t\\n\\v\\f\\r ]'
SPEC_REGEX = [
    (r"\.normalize\('NFC'\)", '', 1),
    (r'\.toLocaleLowerCase\(\)', '.replace(/[A-Z]+/g, u => u.toLowerCase())', 1),
    (r'\\s', ASCII_WS, 1),
]


def source_text():
    if args.lair_copy:
        return (Path(args.lair_copy) / MATCH).read_text()
    return subprocess.run(['git', '-C', str(LAIR), 'show', f'{LAIR_COMMIT}:{MATCH}'], capture_output=True, text=True,
                          check=True).stdout


def judged_text():
    """the judged ranges of MATCH at LAIR_COMMIT, asserted by number and hash"""
    lines = source_text().split('\n')
    parts, count = [], 0
    for a, b, h in RANGES:
        w = '\n'.join(lines[a - 1:b])
        assert hashlib.sha256(w.encode()).hexdigest() == h, (a, b)
        parts.append(w)
        count += b - a + 1
    print(f'source: {count} lines in {len(RANGES)} ranges of {MATCH} match {LAIR_COMMIT} (number, hash)')
    return '\n'.join(parts) + '\n'


LAIR_TEXT = judged_text()


def lair_copy():
    """match.ts: the judged text; spec.ts: the same text with the SPEC_REGEX edits."""
    dst = WORK / 'lair'
    if dst.exists():
        shutil.rmtree(dst)
    dst.mkdir()
    (dst / 'match.ts').write_text(LAIR_TEXT)
    s = LAIR_TEXT
    for pat, new, hits in SPEC_REGEX:
        s, n = re.subn(pat, lambda _: new, s)
        assert n == hits, (pat, n)
    (dst / 'spec.ts').write_text(s)
    return dst


# ---------------------------------------------------------------- tables (LMAP-N form: the TS literals against the ports)
def ts_tables():
    s = LAIR_TEXT
    cho = re.search(r"const CHOSEONG = '([^']*)';", s).group(1)
    jong = re.search(r"const JONGSEONG = '([^']*)';", s).group(1)
    comp = re.findall(r"'(.)': '(.)(.)'", re.search(r'const COMPOUND[^{]*\{([^}]*)\}', s).group(1))
    return {'cho': [ord(x) for x in cho], 'jong': [ord(x) for x in jong], 'key': [ord(k) for k, _, _ in comp],
            'front': [ord(a) for _, a, _ in comp], 'back': [ord(b) for _, _, b in comp]}


def port_tables(src, fns):
    """the one array literal in each named fn body, as ints (hex or decimal)"""
    out = {}
    for key, fn in fns.items():
        body = re.search(r'fn ' + fn + r'\(.*?\n\}', src, re.S).group(0)
        lits = re.findall(r'= \[([^\]]*)\];', body)
        assert len(lits) == 1, (fn, len(lits))
        out[key] = [int(x.strip(), 0) for x in lits[0].split(',') if x.strip()]
    return out


def check_tables():
    want = ts_tables()
    fns = {'cho': 'cho_index', 'jong': 'jong_at', 'key': 'compound_row', 'front': 'compound_front', 'back': 'compound_back'}
    ok = True
    for name, src in (('root.pruv', ROOT.read_text()), ('hand', (HERE / 'hand/searchmatch.rs').read_text())):
        got = port_tables(src, fns)
        for k in fns:
            if got[k] != want[k]:
                print(f'TABLE MISMATCH {name} {k}: {got[k]} != {want[k]}'); ok = False
    print(f"tables: CHOSEONG {len(want['cho'])}, JONGSEONG {len(want['jong'])}, COMPOUND {len(want['key'])} rows; "
          f"root.pruv and hand {'match' if ok else 'DIFFER'} the TS literals")
    return not ok


# ---------------------------------------------------------------- cases
def hx(s):
    return s.encode('utf-8').hex()


def syl(cho, jung, jong):
    return chr(0xAC00 + (cho * 21 + jung) * 28 + jong)


TABLE = ts_tables()
CHO, JONG = TABLE['cho'], TABLE['jong']
COMP = {k: (f, b) for k, f, b in zip(TABLE['key'], TABLE['front'], TABLE['back'])}
UWS = [' ', ' ', '　', '﻿', ' ', ' ']    # JS \s, not ASCII (KD-3)
ULOW = ['İ', 'K', 'É', 'Ι', 'Ö']             # toLocaleLowerCase outside ASCII (KD-2)
NFD = ['한', '가', 'é', '뱁']   # NFC changes these (KD-1)
ASCII = 'abcxyzABCXYZ019-_./ '
KO = '설정패치닭기달값갑삶살마가나다검색대화파일목록'


def rand_syl(r):
    return syl(r.randrange(19), r.randrange(21), r.randrange(28))


def rand_piece(r):
    k = r.random()
    if k < 0.35:
        return ''.join(r.choice(ASCII) for _ in range(r.randint(1, 6)))
    if k < 0.6:
        return ''.join(r.choice(KO) for _ in range(r.randint(1, 4)))
    if k < 0.75:
        return ''.join(rand_syl(r) for _ in range(r.randint(1, 3)))
    if k < 0.82:
        return ''.join(chr(r.choice(CHO + JONG[1:])) for _ in range(r.randint(1, 3)))
    if k < 0.87:
        return r.choice(UWS + ULOW + NFD)
    if k < 0.92:
        return r.choice(['😀', '𝒜', 'é', '中'])
    return r.choice(['/', '/', '.', ' '])


def rand_text(r, n=None):
    return ''.join(rand_piece(r) for _ in range(n if n is not None else r.randint(0, 8)))


def to_cho(ch):
    o = ord(ch)
    return chr(CHO[(o - 0xAC00) // 588]) if 0xAC00 <= o <= 0xD7A3 else ch


def last_rules(r, ch, nxt):
    """the last-syllable forms a typist has mid-composition: no final, the compound's front piece, the next initial"""
    o = ord(ch) - 0xAC00
    if not (0 <= o <= 11171):
        return ch
    base, jong = o - o % 28, o % 28
    opts = [chr(0xAC00 + base)]
    if JONG[jong] in COMP:
        opts.append(chr(0xAC00 + base + JONG.index(COMP[JONG[jong]][0])))
    no = nxt and 0xAC00 <= ord(nxt) <= 0xD7A3 and (ord(nxt) - 0xAC00) // 588
    if nxt and no is not False and jong == 0:
        moved = CHO[no]
        if moved in JONG:
            opts.append(chr(0xAC00 + base + JONG.index(moved)))
    if nxt and no is not False and JONG[jong] in JONG and jong:          # rest + moved -> compound
        for k, (f, b) in COMP.items():
            if f == JONG[jong] and b == CHO[no]:
                opts.append(chr(0xAC00 + base + JONG.index(k)))
    return r.choice(opts)


def derive(r, text):
    """a token taken from text: a slice, maybe with initials, a mid-composition last syllable, or scattered"""
    if not text or r.random() < 0.15:
        return rand_text(r, r.randint(0, 2))
    a = r.randrange(len(text))
    b = min(len(text), a + r.randint(1, 5))
    t = list(text[a:b])
    k = r.random()
    if k < 0.3:
        t = [to_cho(ch) if r.random() < 0.5 else ch for ch in t]
    elif k < 0.6:
        t[-1] = last_rules(r, t[-1], text[b] if b < len(text) else '')
    elif k < 0.75:
        t = [ch for ch in text[a:] if r.random() < 0.4][:5] or t
    elif k < 0.85:
        t = [ch.upper() for ch in t]
    return ''.join(t)


def rand_path(r):
    segs = [rand_text(r, r.randint(1, 3)).replace('/', '') or 'x' for _ in range(r.randint(0, 5))]
    p = '/'.join(segs)
    if r.random() < 0.5:
        p = '/' + p
    if r.random() < 0.3:
        p += r.choice(['.md', '.ts', '/', '.MD'])
    return p


PINS_M = [
    ([], 'anything'), ([], ''), (['a'], ''), ([''], ''), ([''], 'abc'), (['A'], 'a'), (['a'], 'A'),
    (['팿'], '패치'), (['팿'], '패'), (['팿'], '팻치'), (['팿'], '패치기'), (['닭'], '달기'), (['닭'], '달'), (['닭'], '닭'),
    (['닭'], '달가'), (['달'], '닭'), (['갑'], '값'), (['갑'], '갑'), (['값'], '갑서'), (['값'], '갑'), (['삶'], '살마'),
    (['ㄱ'], '가'), (['ㄱㄴ'], '가나'), (['ㄱㄴ'], '가x나'), (['ㄲ'], '가'), (['ㄱ'], 'ㄱ'), (['ㄳ'], '값'),
    (['abc'], 'abc'), (['abc'], 'xaxbxc'), (['abc'], 'abxc'), (['abc'], 'cba'), (['a', 'b'], 'ab'), (['a', 'z'], 'ab'),
    (['a'], 'b' * 999 + 'a'), (['a'], 'b' * 1000 + 'a'), (['a'], 'b' * 1001 + 'a'), (['a'], 'b' * 1500 + 'a'),
    (['😀'], 'x😀'), (['😀'], 'x'), (['설정'], '설정 열기'), (['ㅅㅈ'], '설정'), (['설저'], '설정'),
    (['가'], '가'), (['힣'], '힣'), (['각'], '가'), (['가'], '각'),
]
PINS_P = [
    ([], '/a/b'), (['b'], '/a/b'), (['a'], '/a/b'), (['x'], '/a/b'), (['md'], 'readme.md'), (['re'], 'readme.md'),
    (['name'], 'name'), (['a'], 'a/'), (['a'], 'a/b'), (['ab'], 'a/b'), ([''], '/x/y'), (['ㅅㅈ'], '/docs/설정.md'),
    (['팿'], '/x/패치.md'), (['ab', 'cd'], '/ab/cd'), (['abc'], 'a' + 'x' * 30 + 'b' + 'c'), (['srclogic'], '/src/logic/x.ts'),
    (['A'], '/A/b'), (['a'], '/A/b'), (['b'], '/' + 'z' * 600 + '/b'),
]
PINS_T = ['', ' ', '   ', 'a', ' a ', 'A b\tC', 'ab  cd', '\t\n\v\f\r', 'ÉCOLE', 'İx', 'a b', 'a　b', '﻿a',
          '설정 ㅅㅈ', '패치 팿', 'ABC😀DEF', 'MiXeD/Path.MD']


def fixed_cases():
    """boundaries random generators rarely make (counted separately)"""
    m = lambda t, *k: {'p': 'M', 't': hx(t), 'k': [hx(x) for x in k]}
    p = lambda t, *k: {'p': 'P', 't': hx(t), 'k': [hx(x) for x in k]}
    out = [{'p': 'T', 't': hx(t)} for t in ('', ' \t\n\v\f\r ', '\u00a0\u3000\ufeff\u2028')]
    out += [m('abc', 'abc'), m('ab', 'abc'), m('b' * 1000 + 'a', 'a'), m('b' * 1001 + 'a', 'a'), m('가', 'ㄱ')]
    for key, (front, _) in COMP.items():          # the front piece of every COMPOUND row matches the whole final
        out.append(m(syl(0, 0, JONG.index(key)), syl(0, 0, JONG.index(front))))
    out += [m('패치', '팿'), m('x패', '팿'), m('x갑', '값'), m('가', '각'), p('abc', 'b'), p('a/b/', 'a'), p('a/b/', ''),
            p('x/name.md', 'name'), p('', 'a'), p(''), p('', '')]
    return out


FIXED = len(fixed_cases())


def gen_cases():
    r = random.Random(args.seed)
    cases = []
    for t in PINS_T:
        cases.append({'p': 'T', 't': hx(t)})
    for key, (front, back) in COMP.items():         # every COMPOUND row: front piece kept, back piece moved on
        whole, rest = syl(0, 0, JONG.index(key)), syl(0, 0, JONG.index(front))
        for t in (rest + syl(CHO.index(back), 0, 0), rest + syl((CHO.index(back) + 1) % 19, 0, 0), rest, whole):
            cases.append({'p': 'M', 't': hx(t), 'k': [hx(whole)]})
        cases.append({'p': 'M', 't': hx(whole), 'k': [hx(rest)]})
    for k, t in PINS_M:
        cases.append({'p': 'M', 't': hx(t), 'k': [hx(x) for x in k]})
    for k, t in PINS_P:
        cases.append({'p': 'P', 't': hx(t), 'k': [hx(x) for x in k]})
    for _ in range(args.random):
        kind = r.random()
        if kind < 0.2:
            cases.append({'p': 'T', 't': hx(rand_text(r))})
        elif kind < 0.6:
            text = rand_text(r)
            toks = [derive(r, text) for _ in range(r.choice([0, 1, 1, 1, 2, 2, 3]))]
            cases.append({'p': 'M', 't': hx(text), 'k': [hx(x) for x in toks]})
        else:
            path = rand_path(r)
            low = path.lower()
            toks = [derive(r, low if r.random() < 0.7 else path) for _ in range(r.choice([0, 1, 1, 2, 3]))]
            cases.append({'p': 'P', 't': hx(path), 'k': [hx(x) for x in toks]})
    return cases + fixed_cases()          # after the random ones, so the seeded stream is the same as before


def harness_line(cs):
    return ' '.join([cs['p'], cs['t'] or '-'] + [x or '-' for x in cs.get('k', [])])


def manifest(root):
    """pruvc wants the manifest's root to be the input file, so a copied root.pruv gets its own pruv.json."""
    root = Path(root)
    if root == ROOT:
        return MANIFEST
    m = root.parent / 'pruv.json'
    m.write_text(json.dumps({**json.loads(MANIFEST.read_text()), 'root': root.name}))
    return m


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
        extra, err = g.build_llvm_objects(sol['ll'], 'searchmatch', str(out))
        if err:
            raise RuntimeError(err)
    harness = out / 'main.rs'
    harness.write_text((HERE / 'harness.rs').read_text().replace('@SOL@', sol['rs'])
                       .replace('@HAND@', str(HERE / 'hand/searchmatch.rs')))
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
    p = subprocess.run([str(exe), 'cases', str(WORK / 'cases.txt')], capture_output=True, text=True, timeout=600)
    if p.returncode:
        return None, p.stderr[-500:]
    got = p.stdout.split('\n')[:-1]
    assert len(got) == len(cases)
    diffs, kd = [], []
    for cs, e, line in zip(cases, expect, got):
        h, s = line.split('\t')
        ts, want = e.split('\t')
        if ts != want:                    # only KD-1 / KD-2 / KD-3 make the spec column differ (judge.mjs)
            kd.append(cs['p'])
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
        by = {}
        for _, cs, _, _ in diffs:
            by[cs['p']] = by.get(cs['p'], 0) + 1
        kinds = {}
        for k in kd:
            kinds[k] = kinds.get(k, 0) + 1
        print(f'rs/{backend}: {len(cases)} cases ({FIXED} fixed), {len(diffs)} unexplained differences {by}; '
              f'KD judged by spec: {len(kd)} {kinds}')
        for d in diffs[:10]:
            print('  DIFF', str(d)[:400])
        failed |= bool(diffs)
    return failed


# ---------------------------------------------------------------- mutants (q_mutants style: string edits of root.pruv)
MUTANTS = [
    ('cho_588', 'return Some(usize((i64(c) - SYLLABLE_FIRST) / 588));', 'return Some(usize((i64(c) - SYLLABLE_FIRST) / 587));'),
    ('jong_28', 'return usize((i64(code) - SYLLABLE_FIRST) % 28);', 'return usize((i64(code) - SYLLABLE_FIRST) % 27);'),
    ('head_28', '== (i64(b) - SYLLABLE_FIRST) / 28;', '== (i64(b) - SYLLABLE_FIRST) / 29;'),
    ('jong_zero', '  if j == 0 {\n    return true;', '  if j == 1 {\n    return true;'),
    ('pair_front', 'if jong_index(compound_front(pair)) == Some(j) {', 'if pair > 0 && jong_index(compound_front(pair)) == Some(j) {'),
    ('moved_back', 'moved = compound_back(split);', 'moved = compound_front(split);'),
    ('rest_front', 'rest = jong_index(compound_front(split));', 'rest = jong_index(compound_back(split));'),
    ('back_table', '[12613, 12616, 12622, 12593', '[12613, 12616, 12621, 12593'),
    ('cho_table', '12616, 12617, 12618, 12619', '12616, 12618, 12617, 12619'),
    ('same_last_k', 'return k + 1 == len(token) && is_syllable(mine)', 'return k + 2 >= len(token) && is_syllable(mine)'),
    ('plain_last', '!(k + 1 == len(token) && is_syllable(u16(token[k])))', '!(k + 2 == len(token) && is_syllable(u16(token[k])))'),
    ('cho_any', '      return cho_of(Some(code)) == Some(cho);',
     '      match cho_of(Some(code)) {\n        Some(x) => { return x >= cho; }\n        None => { return false; }\n      }'),
    ('next_past', '  if at < len(text) {\n    return Some(u16(text[at]));', '  if at + 1 < len(text) {\n    return Some(u16(text[at]));'),
    ('hit_1000', 'return Some(1000 - i64(at));', 'return Some(1001 - i64(at));'),
    ('streak_reset', 'streak = 0;', 'streak = 1;'),
    ('miss_neg', 'if value < 0 {', 'if value < -1 {'),
    ('no_tokens', '  if len(tokens) == 0 {\n    return Some(0);\n', '  if len(tokens) == 0 {\n    return Some(1);\n'),
    ('path_idx2', 'f64(1000 - i64(idx) * 2)', 'f64(1000 - i64(idx) * 3)'),
    ('path_len', 'f64(i64(n)) * 0.01 + f64(bonus)', 'f64(i64(n)) * 0.02 + f64(bonus)'),
    ('bonus_100', 'bonus = 100;', 'bonus = 10;'),
    ('path_gap10', 'gap = 10;', 'gap = 9;'),
    ('run_5', 'run * 5 -', 'run * 4 -'),
    ('slash', 'u16(lower[name - 1]) != 47', 'u16(lower[name - 1]) != 46'),
    ('lower_z', 'if lower && u >= 65 && u <= 90 {', 'if lower && u >= 65 && u < 90 {'),
    ('token_lower', 's = string_push_char(move s, i64(c) + 32);', 's = string_push_char(move s, i64(c) + 33);'),
    ('space_cr', '  return b == 32 || (b >= 9 && b <= 13);', '  return b == 32 || (b >= 9 && b <= 12);'),
    ('unit_none_zero', '    return Some(u16(text[at]));\n  }\n  return None;', '    return Some(u16(text[at]));\n  }\n  return Some(0);'),
    ('neg_hit_kept', '        if value < 0 {\n          return None;\n        }\n', ''),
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
    """per cell: K alternating repetitions, one process per lane (so max RSS is per lane); medians"""
    failed = False
    for _, backend in c.PAIRS:
        exe, err = build(backend, f'rs_{backend}')
        if err:
            print(f'rs/{backend}: compile/verify failed: {err}'); failed = True; continue
        print(f'\nrs/{backend} perf (median over K={args.k} alternating repetitions of {args.rounds} rounds; '
              'ratio = Pruv / hand; allocs per round; peak heap bytes; max RSS raw)')
        for n in args.sizes.split(','):
            got = {}
            for k in range(args.k):
                for lane in (('hand', 'pruv') if k % 2 == 0 else ('pruv', 'hand')):
                    for what in ('match', 'path', 'tokens'):
                        p = subprocess.run([str(exe), 'perf', str(args.rounds), n, what, lane], capture_output=True,
                                           text=True, timeout=1800)
                        if p.returncode:
                            raise RuntimeError(p.stderr[-500:])
                        got.setdefault((what, lane), []).append(json.loads(p.stdout))
            for what in ('match', 'path', 'tokens'):
                h, s = (sorted(got[(what, x)], key=lambda j: j['median_ns'])[args.k // 2] for x in ('hand', 'pruv'))
                hr, sr = (max(j['max_rss_raw'] for j in got[(what, x)]) for x in ('hand', 'pruv'))
                same = s['check'] == h['check']
                failed |= not same
                print(f"  {what:<7} n={n:<7} pruv {s['median_ns']:>11} hand {h['median_ns']:>11} "
                      f"ratio {s['median_ns'] / max(h['median_ns'], 1):6.3f} allocs {s['allocs_per_round']}/{h['allocs_per_round']} "
                      f"heap {s['peak_heap_bytes']}/{h['peak_heap_bytes']} rss {sr}/{hr} ({sr / hr:5.3f})"
                      f"{'' if same else '  CHECK MISMATCH'}", flush=True)
    return failed


def check_structure():
    """root.pruv against the hand: the same fns and the same types (structs / enums with their member names) in file
    order, and per fn the same count of loops, reservations and pushes."""
    hand = re.sub(r'(?m)//[^\n]*', '', (HERE / 'hand/searchmatch.rs').read_text())
    root = re.sub(r'(?m)^\s*//[^\n]*', '', ROOT.read_text())

    def fns(src):
        return re.findall(r'^\s*(?:pub )?fn (\w+)', src, re.M)

    def types(src):
        out = []
        for kind, name, body in re.findall(r'^(?:pub )?(struct|enum) (\w+) \{(.*?)\}', src, re.M | re.S):
            body = re.sub(r'\([^)]*\)', '', body)
            out.append((kind, name, tuple(re.sub(r'^pub ', '', m.strip()).split(':')[0] for m in body.split(',') if m.strip())))
        return out

    def body(src, name):
        m = re.search(rf'^(?:pub )?fn {name}\b', src, re.M)
        return src[m.start():src.index('\n}\n', m.start())]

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
        h = tuple(len(re.findall(p, body(hand, name))) for p in (r'\b(?:while|for) ', r'with_capacity\(', r'\.push(?:_str)?\('))
        r = tuple(len(re.findall(p, body(root, name))) for p in
                  (r'\b(?:while|for) ', r'arr_reserve\(|vec_reserve::', r'vec_push::|arr_push\(|string_push_(?:str|char)\('))
        if h != r:
            diffs += 1
            print(f'  {name}: hand loops/reservations/pushes {h}, root {r}')
    print(f'structure diff vs hand: {diffs} ({len(hf)} fns, {len(ht)} types)')
    return bool(diffs)


failed = check_tables()
failed |= check_structure()
if args.only in (None, 'cases', 'mutants'):
    cases, expect = judged_cases()
    if args.only in (None, 'cases'):
        failed |= run_cases(cases, expect)
    if args.only in (None, 'mutants'):
        failed |= run_mutants(cases, expect)
if args.only in (None, 'perf'):
    failed |= run_perf()
sys.exit(1 if failed else 0)
