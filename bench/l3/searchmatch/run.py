"""LMAP-X runner: generated cases (boundaries + random) judged by Node on the Lair source at 657ef63e, hand Rust and
Pruv compared on rs/rust and rs/llvm (searchTokens / matchScore / pathMatchScore take or return Vec<String>: R-6f-9 and
LG-27 are rs/rust only, so the three entries wait on rs/llvm, asserted as the exact codegen/unsupported_type error, and
the core above the ENTRIES line is compiled there); the CHOSEONG / JONGSEONG / COMPOUND tables of root.pruv and the hand
checked against the TS lines; mutants of root.pruv; a small perf cell (M/L) against hand.
usage: run.py [--only cases|mutants|perf] [--seed N] [--random N] [--rounds N] [--lair-copy DIR]"""
import os
import sys
sys.dont_write_bytecode = True
import argparse, importlib.util, json, random, re, shutil, subprocess
from pathlib import Path
HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
LAIR = Path(os.environ.get('LAIR_REPO', str(Path.home() / 'Projects/lair')))
LAIR_COMMIT = '657ef63e'
MATCH = 'src/logic/search-match.ts'
spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
c = importlib.util.module_from_spec(spec); spec.loader.exec_module(c)

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['cases', 'mutants', 'perf'])
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=4000)
ap.add_argument('--rounds', type=int, default=9)
ap.add_argument('--sizes', default='2000,20000', help='perf n for the M and L cells')
ap.add_argument('--lair-copy', help=f'a folder holding {MATCH} at LAIR_COMMIT (lanes without the Lair repo)')
args = ap.parse_args()

WORK.mkdir(exist_ok=True)
g, run = c.configure(WORK)
ROOT, MANIFEST = HERE / 'root.pruv', HERE / 'pruv.json'
MARK = '// ---------------------------------------------------------------- ENTRIES'
# rs/llvm: an entry with Vec<String> in its signature has no C ABI (R-6f-9 / LG-27 are rs/rust only).
LLVM_WAIT = ('unsupported_type', 'host entry crate::search_tokens has owned collections in its signature, which have no C ABI')

# The exact source lines judged (the whole file, asserted once each, in order).
MATCH_LINES = [
    '// 입력창 @ 고르기·명령 팔레트·빠른 열기가 함께 쓰는 찾기 규칙(순수 함수).\n// 띄어쓰기로 나뉜 낱말은 순서와 무관하게 모두 맞아야 하고, 한글 초성·조합 중인 마지막 글자도 맞는다.',
    "const CHOSEONG = 'ㄱㄲㄴㄷㄸㄹㅁㅂㅃㅅㅆㅇㅈㅉㅊㅋㅌㅍㅎ';\nconst SYLLABLE_FIRST = 0xac00;\nconst SYLLABLE_LAST = 0xd7a3;",
    '/** 질의를 낱말로 나눈다: NFC → 소문자 → 공백으로 나눠 빈 것을 버린다. 질의당 한 번만 부른다. */\nexport function searchTokens(query: string): string[] {\n  return normalized(query).split(/\\s+/).filter(Boolean);\n}',
    "/** 비ASCII 글자가 있을 때만 NFC 로 바꾸고 소문자로 만든다. */\nfunction normalized(text: string): string {\n  return (/[^\\x00-\\x7f]/.test(text) ? text.normalize('NFC') : text).toLocaleLowerCase();\n}",
    "// 받침 순서(0 은 받침 없음)와 겹받침의 두 조각. 입력기는 '패치'를 치는 중에 '팿'처럼 다음 글자의 초성을 받침으로 잠깐 붙여 둔다.\nconst JONGSEONG = ' ㄱㄲㄳㄴㄵㄶㄷㄹㄺㄻㄼㄽㄾㄿㅀㅁㅂㅄㅅㅆㅇㅈㅊㅋㅌㅍㅎ';\nconst COMPOUND: Record<string, string> = { 'ㄳ': 'ㄱㅅ', 'ㄵ': 'ㄴㅈ', 'ㄶ': 'ㄴㅎ', 'ㄺ': 'ㄹㄱ', 'ㄻ': 'ㄹㅁ', 'ㄼ': 'ㄹㅂ', 'ㄽ': 'ㄹㅅ', 'ㄾ': 'ㄹㅌ', 'ㄿ': 'ㄹㅍ', 'ㅀ': 'ㄹㅎ', 'ㅄ': 'ㅂㅅ' };",
    'const isSyllable = (code: number) => code >= SYLLABLE_FIRST && code <= SYLLABLE_LAST;\nconst choOf = (code: number) => (isSyllable(code) ? Math.floor((code - SYLLABLE_FIRST) / 588) : -1);\nconst jongOf = (code: number) => (code - SYLLABLE_FIRST) % 28;\n/** 받침 앞(초성+중성)이 같은가. */\nconst sameHead = (a: number, b: number) => Math.floor((a - SYLLABLE_FIRST) / 28) === Math.floor((b - SYLLABLE_FIRST) / 28);',
    '/**\n * 조합 중일 수 있는 마지막 음절 mine 이 글 음절 code(다음 글자 next)와 맞는가.\n * 받침이 없으면 받침 무관, 받침이 있으면 그 받침이 다음 글자 초성으로 넘어간 꼴(팿 → 패치, 닭 → 달기)이나 겹받침의 앞 조각(달 → 닭)도 맞는다.\n */\nfunction sameLast(mine: number, code: number, next: number): boolean {\n  if (!isSyllable(code) || !sameHead(mine, code)) return false;\n  const j = jongOf(mine);\n  if (j === 0) return true;\n  const have = jongOf(code);\n  const pair = COMPOUND[JONGSEONG[have]];\n  if (pair && JONGSEONG.indexOf(pair[0]) === j) return true;\n  const split = COMPOUND[JONGSEONG[j]];\n  const rest = split ? JONGSEONG.indexOf(split[0]) : 0;\n  const moved = split ? split[1] : JONGSEONG[j];\n  return have === rest && choOf(next) === CHOSEONG.indexOf(moved);\n}',
    '/** 토큰의 k 번째 글자가 글 글자 code(다음 글자 next)와 같은가. 초성은 그 초성의 음절과, 마지막 글자는 sameLast 규칙으로 맞는다. */\nfunction same(token: string, k: number, code: number, next: number): boolean {\n  const mine = token.charCodeAt(k);\n  if (mine === code) return true;\n  const cho = CHOSEONG.indexOf(token[k]);\n  if (cho >= 0) return choOf(code) === cho;\n  return k === token.length - 1 && isSyllable(mine) && sameLast(mine, code, next);\n}',
    '/** k 번째 글자가 네이티브 indexOf 로 비교해도 되는 평범한 글자인가(초성도, 마지막 한글 음절도 아님). */\nconst plain = (token: string, k: number) => CHOSEONG.indexOf(token[k]) < 0 && !(k === token.length - 1 && isSyllable(token.charCodeAt(k)));',
    '/** from 이후 글 text 에서 토큰 k 번째 글자가 처음 맞는 자리. 없으면 -1. */\nfunction charIndex(text: string, token: string, k: number, from: number): number {\n  if (plain(token, k)) return text.indexOf(token[k], from);\n  for (let at = from; at < text.length; at += 1) if (same(token, k, text.charCodeAt(at), text.charCodeAt(at + 1))) return at;\n  return -1;\n}',
    '/** 토큰이 글 안에서 이어 맞는 첫 자리. 없으면 -1. 자모·조합 글자가 없으면 네이티브 indexOf 로 끝낸다. */\nfunction indexOfToken(text: string, token: string): number {\n  let simple = true;\n  for (let k = 0; k < token.length && simple; k += 1) simple = plain(token, k);\n  if (simple) return text.indexOf(token);\n  for (let start = 0; start + token.length <= text.length; start += 1) {\n    let k = 0;\n    while (k < token.length && same(token, k, text.charCodeAt(start + k), text.charCodeAt(start + k + 1))) k += 1;\n    if (k === token.length) return start;\n  }\n  return -1;\n}',
    '/** 낱말 하나의 점수: 부분 일치면 1000 - 위치, 아니면 순서대로 흩어진 일치(연속이면 가산), 안 맞으면 -1. */\nfunction tokenScore(text: string, token: string): number {\n  const at = indexOfToken(text, token);\n  if (at !== -1) return 1000 - at;\n  let from = 0, total = 0, streak = 0;\n  for (let k = 0; k < token.length; k += 1) {\n    const index = charIndex(text, token, k, from);\n    if (index === -1) return -1;\n    streak = index === from ? streak + 1 : 0;\n    total += 1 + streak;\n    from = index + 1;\n  }\n  return total;\n}',
    '/** 낱말 점수의 합. 낱말이 하나라도 안 맞으면 -1, 낱말이 없으면 0. 낱말 순서와 무관하다. */\nexport function matchScore(tokens: readonly string[], text: string): number {\n  if (!tokens.length) return 0;\n  const target = normalized(text);\n  let total = 0;\n  for (const token of tokens) {\n    const value = tokenScore(target, token);\n    if (value < 0) return -1;\n    total += value;\n  }\n  return total;\n}',
    "/** 경로 점수의 합. 파일 이름 안의 일치, 붙은 일치, 짧은 경로를 앞에 둔다. 하나라도 안 맞으면 -1, 낱말이 없으면 0. */\nexport function pathMatchScore(tokens: readonly string[], path: string): number {\n  if (!tokens.length) return 0;\n  const lower = normalized(path);\n  const name = lower.slice(lower.lastIndexOf('/') + 1);\n  let total = 0;\n  for (const token of tokens) {\n    const idx = indexOfToken(name, token);\n    if (idx >= 0) {\n      total += 1000 - idx * 2 - lower.length * 0.01 + (idx === 0 ? 100 : 0);\n      continue;\n    }\n    let score = 0, at = 0, run = 0;\n    for (let k = 0; k < token.length; k += 1) {\n      const found = charIndex(lower, token, k, at);\n      if (found < 0) return -1;\n      run = found === at ? run + 1 : 0;\n      score += 10 + run * 5 - Math.min(found - at, 10);\n      at = found + 1;\n    }\n    total += score - lower.length * 0.01;\n  }\n  return total;\n}\n",
]
# spec.ts: the port's rules (README KD rows). KD-1 + KD-2: no NFC step and ASCII lower-casing; KD-3: ASCII `\s`.
SPEC_EDITS = [
    ("return (/[^\\x00-\\x7f]/.test(text) ? text.normalize('NFC') : text).toLocaleLowerCase();",
     "return text.replace(/[A-Z]+/g, u => u.toLowerCase());"),
    ('split(/\\s+/)', 'split(/[\\t\\n\\v\\f\\r ]+/)'),
]


def source_text():
    if args.lair_copy:
        return (Path(args.lair_copy) / MATCH).read_text()
    return subprocess.run(['git', '-C', str(LAIR), 'show', f'{LAIR_COMMIT}:{MATCH}'], capture_output=True, text=True,
                          check=True).stdout


def lair_copy():
    """match.ts: the judged lines as of LAIR_COMMIT (git show, or --lair-copy); spec.ts: match.ts with SPEC_EDITS."""
    dst = WORK / 'lair'
    if dst.exists():
        shutil.rmtree(dst)
    dst.mkdir()
    lines = source_text().split('\n')
    for w in MATCH_LINES:
        n = w.count('\n') + 1
        hits = sum(1 for i in range(len(lines)) if '\n'.join(lines[i:i + n]) == w)
        assert hits == 1, (w[:50], hits)
    s = '\n\n'.join(MATCH_LINES) + '\n'
    (dst / 'match.ts').write_text(s)
    for old, new in SPEC_EDITS:
        assert s.count(old) == 1, old
        s = s.replace(old, new)
    (dst / 'spec.ts').write_text(s)
    return dst


# ---------------------------------------------------------------- tables (LMAP-N form: the TS literals against the ports)
def ts_tables():
    s = '\n\n'.join(MATCH_LINES)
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
    return cases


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
    """root: optional mutant root.pruv. Returns (exe, err, txt_waits)."""
    root = root or ROOT
    out = WORK / tag
    out.mkdir(exist_ok=True)
    full = g.compile_pruv('rs', str(root), str(out), backend, ['--manifest', str(manifest(root))])
    waits = False
    if backend == 'llvm':
        errs = full['errors']
        if full['rc'] == 0 or not errs or errs[0].get('code') != LLVM_WAIT[0] or LLVM_WAIT[1] not in json.dumps(errs[0], ensure_ascii=False):
            return None, f'rs/llvm: expected the {LLVM_WAIT} refusal, got rc={full["rc"]} {errs or full["stderr"]}', False
        waits = True
        src = root.read_text()
        assert src.count(MARK) == 1
        pre = out / 'pre'
        pre.mkdir(exist_ok=True)
        (pre / 'root.pruv').write_text(src[:src.index(MARK)])
        sol = g.compile_pruv('rs', str(pre / 'root.pruv'), str(pre), backend, ['--manifest', str(manifest(pre / 'root.pruv'))])
    else:
        sol = full
    if sol['rc']:
        return None, sol['errors'] or sol['stderr'], False
    extra = []
    if sol['ll']:
        extra, err = g.build_llvm_objects(sol['ll'], 'searchmatch', str(out))
        if err:
            raise RuntimeError(err)
    txt = Path(sol['rs'])
    if waits:
        txt = out / 'txt_wait.rs'
        txt.write_text('pub fn search_tokens(_q: &str) -> Vec<String> { vec![] }\n'
                       'pub fn match_score(_k: &Vec<String>, _t: &str) -> i64 { 0 }\n'
                       'pub fn path_match_score(_k: &Vec<String>, _p: &str) -> f64 { 0.0 }\n')
    harness = out / 'main.rs'
    harness.write_text((HERE / 'harness.rs').read_text().replace('@SOL@', sol['rs']).replace('@TXT@', str(txt))
                       .replace('@HAND@', str(HERE / 'hand/searchmatch.rs')).replace('@TXTWAIT@', 'true' if waits else 'false'))
    exe = out / 'runner'
    p = subprocess.run([g.RUSTC, '-O', '--edition', '2021', str(harness), '-o', str(exe), *extra], capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-3000:])
    return exe, None, waits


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
    diffs, kd, waits = [], [], 0
    for cs, e, line in zip(cases, expect, got):
        h, s = line.split('\t')
        ts, want = e.split('\t')
        if ts != want:                    # only KD-1 / KD-2 / KD-3 make the spec column differ (judge.mjs)
            kd.append(cs['p'])
        res = {'hand': h, 'pruv': s}
        for lane in lanes:
            if lane == 'pruv' and res[lane] == 'wait':
                waits += 1
                continue
            if res[lane] != want:
                diffs.append((lane, cs, want, res[lane]))
    return (diffs, kd, waits), None


def run_cases(cases, expect):
    failed = False
    for _, backend in c.PAIRS:
        exe, err, _ = build(backend, f'rs_{backend}')
        if err:
            print(f'rs/{backend}: compile/verify failed: {err}'); failed = True; continue
        res, err = compare(exe, cases, expect)
        if err:
            print(f'rs/{backend}: runner failed: {err}'); failed = True; continue
        diffs, kd, waits = res
        by = {}
        for _, cs, _, _ in diffs:
            by[cs['p']] = by.get(cs['p'], 0) + 1
        kinds = {}
        for k in kd:
            kinds[k] = kinds.get(k, 0) + 1
        print(f'rs/{backend}: {len(cases)} cases, {len(diffs)} unexplained differences {by}; KD judged by spec: '
              f'{len(kd)} {kinds}; Pruv cells waiting (Vec<String> entries, no C ABI): {waits}')
        for d in diffs[:10]:
            print('  DIFF', str(d)[:400])
        failed |= bool(diffs)
    return failed


# ---------------------------------------------------------------- mutants (q_mutants style: string edits of root.pruv)
MUTANTS = [
    ('cho_588', 'return (code - SYLLABLE_FIRST) / 588;', 'return (code - SYLLABLE_FIRST) / 587;'),
    ('jong_28', 'return (code - SYLLABLE_FIRST) % 28;', 'return (code - SYLLABLE_FIRST) % 27;'),
    ('head_28', '== (b - SYLLABLE_FIRST) / 28;', '== (b - SYLLABLE_FIRST) / 29;'),
    ('jong_zero', '  if j == 0 {\n    return true;', '  if j == 1 {\n    return true;'),
    ('pair_front', 'if pair >= 0 && jong_index(compound_front(pair)) == j', 'if pair > 0 && jong_index(compound_front(pair)) == j'),
    ('moved_back', 'moved = compound_back(split);', 'moved = compound_front(split);'),
    ('rest_front', 'rest = jong_index(compound_front(split));', 'rest = jong_index(compound_back(split));'),
    ('back_table', '[12613, 12616, 12622, 12593', '[12613, 12616, 12621, 12593'),
    ('cho_table', '12616, 12617, 12618, 12619', '12616, 12618, 12617, 12619'),
    ('same_last_k', 'return k == len(token) - 1 && is_syllable(mine)', 'return k >= len(token) - 2 && is_syllable(mine)'),
    ('plain_last', '!(k == len(token) - 1 && is_syllable(token[k]))', '!(k == len(token) - 2 && is_syllable(token[k]))'),
    ('cho_any', '    return cho_of(code) == cho;', '    return cho_of(code) >= cho;'),
    ('next_past', '  if at < len(text) {\n    return text[at];', '  if at + 1 < len(text) {\n    return text[at];'),
    ('hit_1000', 'return 1000 - at;', 'return 1001 - at;'),
    ('streak_reset', '      streak = 0;', '      streak = 1;'),
    ('miss_neg', '    if value < 0 {', '    if value < -1 {'),
    ('no_tokens', '  if len(tokens) == 0 {\n    return 0;\n', '  if len(tokens) == 0 {\n    return 1;\n'),
    ('path_idx2', 'f64(1000 - idx * 2)', 'f64(1000 - idx * 3)'),
    ('path_len', 'f64(n) * 0.01 + f64(bonus)', 'f64(n) * 0.02 + f64(bonus)'),
    ('bonus_100', 'bonus = 100;', 'bonus = 10;'),
    ('path_gap10', 'if gap > 10 {\n        gap = 10;', 'if gap > 10 {\n        gap = 9;'),
    ('run_5', 'run * 5', 'run * 4'),
    ('slash', 'lower[slash] != 47', 'lower[slash] != 46'),
    ('lower_z', 'if lower && v >= 65 && v <= 90 {', 'if lower && v >= 65 && v < 90 {'),
    ('token_lower', 's = string_push_char(move s, c + 32);', 's = string_push_char(move s, c + 33);'),
    ('space_cr', '  return b == 32 || (b >= 9 && b <= 13);', '  return b == 32 || (b >= 9 && b <= 12);'),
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
        exe, err, _ = build('rust', f'mut_{name}', d / 'root.pruv')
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
        exe, err, waits = build(backend, f'rs_{backend}')
        if err:
            print(f'rs/{backend}: compile/verify failed: {err}'); continue
        rows = {}
        for n in args.sizes.split(','):
            p = subprocess.run([str(exe), 'perf', str(args.rounds), n], capture_output=True, text=True, timeout=1800)
            if p.returncode:
                print(f'rs/{backend}: perf failed {p.stderr[-500:]}'); break
            for line in p.stdout.splitlines():
                j = json.loads(line)
                rows[(j['lane'], j['n'])] = j
        print(f'\nrs/{backend} perf (median ns over {args.rounds} rounds; ratio = Pruv / hand; allocs per round)'
              + ('; Pruv lanes wait (Vec<String> entries, no C ABI)' if waits else ''))
        for (lane, n), j in sorted(rows.items(), key=lambda kv: (kv[0][1], kv[0][0])):
            if lane.endswith('_pruv'):
                h = rows[(lane[:-5] + '_hand', n)]
                print(f"  {lane[:-5]:<8} n={n:<8} pruv {j['median_ns']:>12} hand {h['median_ns']:>12} "
                      f"ratio {j['median_ns'] / max(h['median_ns'], 1):6.3f} allocs {j['allocs_per_round']}/{h['allocs_per_round']}"
                      f"{'' if j['check'] == h['check'] else '  CHECK MISMATCH'}")
            elif waits:
                print(f"  {lane:<12} n={n:<8} hand {j['median_ns']:>12}")


def check_structure():
    """the fn names of root.pruv and the hand, in file order (same pieces, same order)"""
    pat = re.compile(r'^(?:pub )?fn (\w+)', re.M)
    pv, hd = pat.findall(ROOT.read_text()), pat.findall((HERE / 'hand/searchmatch.rs').read_text())
    print(f'structure: {len(pv)} fns in root.pruv, {len(hd)} in hand, '
          + ('same names in the same order' if pv == hd else f'DIFFER {pv} != {hd}'))
    return pv != hd


failed = check_tables()
failed |= check_structure()
if args.only in (None, 'cases', 'mutants'):
    cases, expect = judged_cases()
    if args.only in (None, 'cases'):
        failed |= run_cases(cases, expect)
    if args.only in (None, 'mutants'):
        failed |= run_mutants(cases, expect)
if args.only in (None, 'perf'):
    run_perf()
sys.exit(1 if failed else 0)
