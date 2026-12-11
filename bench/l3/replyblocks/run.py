"""LMAP-ADQ runner: generated cases (boundaries + random, then the fixed list) judged by Node on the Lair source at
dc75b4738, hand Rust and Pruv compared on rs/rust and rs/llvm; mutants of root.pruv; a small perf smoke (time,
allocations, peak heap, max RSS) against hand; a structure check (fns and types of root.pruv and the hand).
usage: run.py [--only cases|mutants|perf] [--seed N] [--random N] [--rounds N] [--lair-copy DIR]"""
import os
import sys
sys.dont_write_bytecode = True
import argparse, hashlib, importlib.util, json, random, re, shutil, subprocess
from pathlib import Path
HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
LAIR = Path(os.environ.get('LAIR_REPO', str(Path.home() / 'Projects/lair')))
LAIR_COMMIT = 'dc75b4738'
BLOCKS, SHARED, MEMORY = 'src/logic/reply-blocks.ts', 'src/shared/reply-blocks.ts', 'src/shared/common-memory.ts'
spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
c = importlib.util.module_from_spec(spec); spec.loader.exec_module(c)

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['cases', 'mutants', 'perf'])
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=3000)
ap.add_argument('--rounds', type=int, default=9)
ap.add_argument('--sizes', default='2000,20000', help='perf n for the M and L cells')
ap.add_argument('--lair-copy', help='a folder holding the three source files at LAIR_COMMIT (lanes without the Lair repo)')
args = ap.parse_args()

WORK.mkdir(exist_ok=True)
g, run = c.configure(WORK)
ROOT, MANIFEST, HAND = HERE / 'root.pruv', HERE / 'pruv.json', HERE / 'hand/replyblocks.rs'
OUTIMPL = 'impl Out for sol::pruv_owned::PruvText { fn text(self) -> String { self.into_string() } }'

# The judged lines at LAIR_COMMIT: (file, first line, last line, sha256 of the lines joined by '\n'). Each range is
# asserted by number and hash, so a different file cannot pass. IMPORT_RANGE (the three import lines) is replaced in the
# lair copy by SHARED_RANGES, the constants those imports name (host glue; no other module is loaded).
IMPORT_RANGE = (BLOCKS, 4, 6, '608dabdc4580559630d57438d92638aa6676f3f384d4514b6da7079f8b1e3151')
HEAD_RANGE = (BLOCKS, 1, 3, '13f8b97b2f478be72bd174922c920193b624f8b2ed8011124b40255030df22c4')
BODY_RANGE = (BLOCKS, 7, 190, '2b2d4401bd5d7e90c2dd235f3213ddfa2491d185ad3cf7fd880d247bf0dc6f84')
SHARED_RANGES = [
    (SHARED, 5, 6, '3dfb54b601d3a8f0c719440e0ae3d0526a72cf22df135ac561ff781904174daf'),
    (SHARED, 9, 9, '45573af87429a8b1e955830927d797e006d330af3e846ba1ac5a7a423581d054'),
    (SHARED, 12, 15, '75935da45d7f4c0fd98195ed202867337671007b2f0e613ed4faf35081acdc82'),
    (MEMORY, 72, 72, '5b0e8b1f3a007f0ad6a2eb301555f7b8104cc24cf0f560dd7ed8d6d09a1f5199'),
    (MEMORY, 75, 77, 'd014d63d31132fc7c41a1483ead1023bcc6e97a726fc5e3a271a9285f896328d'),
]
ASPACE = '[\\t\\n\\v\\f\\r ]'
TRIM = ".replace(/^[\\t\\n\\v\\f\\r ]+|[\\t\\n\\v\\f\\r ]+$/g, '')"
TRIM_END = ".replace(/[\\t\\n\\v\\f\\r ]+$/, '')"
# spec.ts: the port's rules (README KD rows) as JS-syntax regex edits on the loaded text: (regex, replacement, hits).
SPEC_EDITS = [
    # KD-1: `\s` inside a negated class that is built from a string (first, before the general string row)
    (r'(?<=\[\^\\\\w)\\\\s', ASPACE[1:-1].replace('\\', '\\\\'), 1),
    (r'\\\\s', ASPACE.replace('\\', '\\\\'), 9),               # KD-1: `\s` in string-built regexes
    (r'(?<!\\)\\s', ASPACE, 21),                                     # KD-1: `\s` in regex literals
    (r'\.trim\(\)', TRIM, 9),                                          # KD-1: trim()
    (r'\.trimEnd\(\)', TRIM_END, 3),                                   # KD-1: trimEnd()
    # KD-2: a cut at N units that would split a surrogate pair cuts one unit earlier
    (r'(\w+)\.slice\(0, 200\)', r'\1.slice(0, /[\uD800-\uDBFF]/.test(\1[199]) ? 199 : 200)', 1),
]


def source(path):
    if args.lair_copy:
        return (Path(args.lair_copy) / path).read_text()
    return subprocess.run(['git', '-C', str(LAIR), 'show', f'{LAIR_COMMIT}:{path}'], capture_output=True, text=True,
                          check=True).stdout


def lair_copy():
    """blocks.ts: reply-blocks.ts with its imports swapped for the shared ranges; spec.ts: blocks.ts with SPEC_EDITS."""
    dst = WORK / 'lair'
    if dst.exists():
        shutil.rmtree(dst)
    dst.mkdir()
    texts = {path: source(path).split('\n') for path in (BLOCKS, SHARED, MEMORY)}

    def cut(r):
        path, a, b, h = r
        lines = texts[path][a - 1:b]
        assert hashlib.sha256('\n'.join(lines).encode()).hexdigest() == h, (path, a, b)
        return lines
    cut(IMPORT_RANGE)
    parts = cut(HEAD_RANGE) + [line for r in SHARED_RANGES for line in cut(r)] + cut(BODY_RANGE)
    ranges = [HEAD_RANGE, IMPORT_RANGE, BODY_RANGE, *SHARED_RANGES]
    print(f'source: {sum(b - a + 1 for _, a, b, _ in ranges)} lines in {len(ranges)} ranges match {LAIR_COMMIT} (number, sha256)')
    s = '\n'.join(parts) + '\n'
    (dst / 'blocks.ts').write_text(s)
    for pat, new, n in SPEC_EDITS:
        literal = '\\1' not in new
        s, k = re.subn(pat, (lambda _: new) if literal else new.replace('\\u', '\\\\u'), s)
        assert k == n, (pat, k)
    (dst / 'spec.ts').write_text(s)
    return dst


# ---------------------------------------------------------------- cases
def hx(s):
    return s.encode('utf-8').hex()


DELIMS = ['<<<LAIR_NEXT>>>', '<<<LAIR_REPORT>>>', '<<<LAIR_MEMORY>>>']
DELIM_FORMS = DELIMS + [
    '<<<LAIR_NEXT', '<<<<LAIR_REPORT>>>>>', '<<< LAIR_MEMORY >>>', '</<<<LAIR_REPORT>>>', 'x<<<LAIR_NEXT>>>',
    '!!!!<<<LAIR_NEXT>>>', '!!!!!<<<LAIR_NEXT>>>', '<x<<<LAIR_NEXT>>>', '<<<<<<<< HEAD', '<<<LAIR_next>>>', '<<<LAIR_NEXTX>>>',
    '<<LAIR_NEXT>>>', '  <<<LAIR_REPORT>>>  ', '\t<<<LAIR_MEMORY>>>', '<<<LAIR_NEXT>>> x', '`<<<LAIR_NEXT>>>', '<<<LAIR_NEXT>>>>',
    '😀<<<LAIR_NEXT>>>', 'é<<<LAIR_REPORT>>>', ' <<<LAIR_NEXT>>>', '<<<LAIR_NEXT>>>　', '<<< LAIR_NEXT>>>',
    '<<<LAIR_NEXT>>>\r', '"<<<LAIR_MEMORY>>>', '<<<\tLAIR_REPORT\t>>>',
]
PARTS = ['<', '<<', '<<<', '<<<L', '<<<LAIR_', '<<<LAIR_NE', '<<<LAIR_REPORT', '<<<LAIR_REPORT>', '<<<LAIR_MEMORY>>',
         '</<<<LAIR', '<<<<', '<<<<<', '<<< LAIR', '<<<X', '<<<lair', 'x<<<', '<<<LAIR_NEXT>>>x', '<pl', '</', '</p',
         '<plan', '</plan', '<p', '<<< ', ' <<<LA']
FENCES = ['```', '~~~', '````', '``', '```js', ' ``` ', '~~~~', '``` ', '`` `']
PLAN = ['<plan>', '</plan>', ' <plan> ', '<PLAN>', '<plan>x', ' <plan>']
CHIPS = ['- 다음 묶음 진행해', '* 테스트 돌려', '• README 고쳐', '· 합쳐 줘', '▪ 하나', '◦ 둘', '-- 대시', '-x', '1. 번호 칩',
         '2) 둘째', '3.셋째', '10. 열', '"따옴표 칩"', "'홑'", '“둥근”', '‘홑둥근’', '「낫」', '『겹낫』', '"한쪽만',
         '- "둘 다"', 'a<br>b', '</br>', '<br/>', '<BR >', '<br />', '<br>x</br>', '<b>굵게</b>', '# 제목', '###### 여섯',
         '####### 일곱', '#붙음', 'x' * 60, 'x' * 61, '한' * 60, '한' * 61, '😀' * 30, '😀' * 31, '`코드`', '같은 칩', '같은 칩',
         '-', '1.', '""', '-  ', ' 칩', '칩　', '- 칩\r']
HEADS = ['확인함: cargo test 통과', '확인 못 함: 화면', '확인못함: 붙임', '확인  못  함 : 띄움', '남은 일: 합치기', '남은일：전각',
         'Verified: ok', 'VERIFIED: up', 'not verified: low', 'NotVerified:x', 'Remaining: r', 'remaining :  sp',
         '**확인함**: 굵게', '**확인함:** 안굵게', '__Verified__: u', '**Verified:** v', '- 확인함: 글머리', '* Remaining: s',
         '1. 남은 일: n', '• 확인함: d', '확인함:', '확인함: **굵은** 글', '확인함: `코드` 글', '확인함: **a** **b**', '확인함: ****',
         '확인함: `a`b`', '확인함: ``', '확인함: **줄\r바꿈**', '확인함: x y', 'Verified : nb', '확인함　: 전각빈칸',
         '확인함: ' + 'a' * 200, '확인함: ' + 'a' * 201, '확인함: ' + 'a' * 199 + '😀', '확인함: ' + 'a' * 198 + '😀',
         '확인함: ' + '한' * 205, '확인함: ' + 'a' * 199 + '😀b', '확인함:  앞', 'Verifiedx: no', '확인: no']
REPORT_LINES = ['- 이어지는 글머리', '* 별 글머리', '1. 번호 글머리', '  - 들여쓴 글머리', '그냥 줄', '짧은 앞줄', 'x' * 120,
                'x' * 121, '😀' * 60, '😀' * 61, '-붙은', '- **굵은** 항목', '- `코드` 항목', '- nb']
MEMS = ['전역: 한국어로 답', '프로젝트: 규칙', '대화: 이번만', '이 대화: 여기', '규칙: 커밋 전 확인', 'global: g', 'PROJECT: p',
        'session : s', 'conversation：c', 'rules:r', '- 전역: 글머리', '* **프로젝트**: 굵게', '__대화__: 밑줄', '전역[~2026-12-02]: 기한',
        '전역 [ ~ 2026-12-02 18:00 ] : 띄움', '전역[~]: 빈', '전역[2026]: 물결없음', '전역[~x: 닫힘없음', '전역: x\r', '전역: a ',
        '  전역: 들여씀', ' 전역: nb', '전역　: 전각', '전역', '전역 글', 'globalx: no', 'x LAIR_MEMORY x',
        '<<<LAIR_MEMOR', '▪ 전역: 네모', '-전역: 붙음', '**전역:** 굵은콜론', '전역:']
BODY = ['본문 한 줄', 'The body line.', '', '', '  ', '\t', ' ', '　', '﻿', 'trailing  ', 'x ', '😀 이모지',
        '<b>tag</b>', '<', 'a < b', '<<<', 'LAIR_NEXT', '- 목록', '# 제목', '\r', '끝\r']
POOLS = [(DELIM_FORMS, 10), (PARTS, 3), (FENCES, 3), (PLAN, 3), (CHIPS, 12), (HEADS, 12), (REPORT_LINES, 6), (MEMS, 10),
         (BODY, 14)]


def rand_line(r):
    pool = r.choices([p for p, _ in POOLS], [w for _, w in POOLS])[0]
    return r.choice(pool)


def join(r, lines):
    out = ''
    for k, ln in enumerate(lines):
        if k:
            out += '\r\n' if r.random() < 0.15 else '\n'
        out += ln
    return out


# LMAP-XJ: chip lists with blank lines between bulleted chips (Lair dc75b4738 chipBlock).
def chip_gap_texts():
    head = '<<<LAIR_NEXT>>>'
    bodies = []
    for marker in ('- c%d', '%d. c', '* c%d', '• c%d'):
        for chips in range(1, 6):
            for blanks in range(1, 4):
                bodies.append(('\n' * (blanks + 1)).join(marker % i for i in range(chips)))
    bodies += [
        '- a\n\nb', '- a\n\n- b\n\nc\n- d', '- a\n\n<br>\n- b', '- a\n\n- b\n<br>\n- c', '<br>- a\n\n- b', '<br>\n\n- a\n\n- b',
        'a\n\n- b', '- a\nb\n\n- c', 'a\n- b\n\n- c', '- a\n\n- a\n\n- a\n\n- b', '- a\n- a\n- a\n\n- b', '- a\n\n- a\n\n- b\n\n- c',
        '- a\n- b\n- c\n\n- d', '- a\n- b\n\n- c\n- d', '- a\n\n- `x`', '- a\n\n- ' + 'x' * 61, '- a\n\n-', '- a\n\n1.', '- a\n\n1.x',
        '-', '1.', '1.x', '1) x', '1) x\n\n2) y', '1.x\n\n- y', '-x\n\n-y', '• x\n\n◦ y', '◦ y\n\n• x\n\n· z\n\n▪ w',
        '-\u3000x\n\n-\u3000y', '1.\u3000x\n\n2.\u3000y', '- x\n\n\u3000- y', '- a\r\n\r\n- b\r\n\r\n- c\r\n', '- a\n  \t\n- b',
        '- a\n\n\n\nbody', '- a\n\n- b\n\n', '- "a"\n\n"b"', '"- a"\n\n- b', '',
    ]
    for code in range(32):
        c = chr(code)
        bodies += [c, '- a' + c + 'b\n\n- c', '- a\n\n' + c + '\n- b', '- a\n\n-' + c + 'b', c + '- a\n\n- b']
    return ['body\n' + head + '\n' + b for b in bodies] + ['', head, 'body\n' + head]


def gap_chips(r):
    """chip lines with 0..3 blank lines between them, sometimes a non-bullet or <br> line after a gap"""
    marker = r.choice(['- ', '* ', '• ', '◦ ', '%d. ', '%d) ', '-', ''])
    out = []
    for i in range(r.randint(1, 5)):
        if i:
            out += [r.choice(['', '  '])] * r.choice([0, 1, 1, 2, 3])
        if r.random() < 0.15:
            out.append(r.choice(['<br>', 'plain line', '</br>- x', '`x`']))
        m = marker % (i + 1) if '%d' in marker else marker
        out.append(m + r.choice(['a', 'b', 'a', '다음', '"q"']))
    return out


def block_text(r):
    """a reply that looks like the real thing: body, then 0..3 blocks, each a delimiter and its kind of lines"""
    lines = [rand_line(r) if r.random() < 0.3 else r.choice(BODY) for _ in range(r.randint(0, 5))]
    for _ in range(r.randint(0, 3)):
        d = r.randrange(3)
        lines.append(r.choice([DELIMS[d]] * 4 + DELIM_FORMS))
        pool = [CHIPS, HEADS + REPORT_LINES, MEMS][d]
        if d == 0 and r.random() < 0.5:
            lines += gap_chips(r)
            continue
        for _ in range(r.randint(0, 6)):
            lines.append(r.choice(pool) if r.random() < 0.75 else rand_line(r))
    return join(r, lines)


def gen_texts(r):
    texts = ['', '\n', '\r\n', ' ', 'a', '<', '<<<', '<<<LAIR_NEXT>>>', '<plan>', '```\n<<<LAIR_NEXT>>>\n- a',
             'a\n<<<LAIR_NEXT>>>\n- 하나\n- 둘\n- 셋\n- 넷', 'a\n<<<LAIR_REPORT>>>\n확인함: x\n남은 일: y',
             'a\n<<<LAIR_REPORT>>>\n앞줄 하나\n앞줄 둘\n확인함: x', 'a\n<<<LAIR_REPORT>>>\n앞줄 하나\n앞줄 둘\n앞줄 셋\n확인함: x',
             'a\n<<<LAIR_REPORT>>>\n앞줄\n그냥 줄', 'a\n<<<LAIR_MEMORY>>>\n전역: x\n<<<LAIR_MEMOR\n프로젝트: y',
             'a\n<<<LAIR_NEXT>>>\n- x\n<<<LAIR_NEXT>>>\n- y', 'a\n<<<LAIR_REPORT>>>\n확인함: 1\n<<<LAIR_REPORT>>>\n남은 일: 2',
             'a\n<<<LAIR_REPORT>>>\n확인함: 1\n<<<LAIR_REPORT>>>\n본문만', '~~~\n<<<LAIR_NEXT>>>\n~~~\n<<<LAIR_NEXT>>>\n- 칩',
             '````\n```\n<<<LAIR_NEXT>>>\n````\n<<<LAIR_NEXT>>>\n- c', '```\n~~~\n<<<LAIR_NEXT>>>',
             '<plan>\n계획\n</plan>\n본문', '```\n<plan>\n```\n</plan>', 'x\n<pl', 'x\n</plan', 'x\n<', 'x\n<<<LAIR_NE',
             'x\n```\n<<<LAIR_NE', 'x  \n\n<<<LAIR_NE', 'a\r\n<<<LAIR_NEXT>>>\r\n- b\r\n', '확인함: 본문\n<<<LAIR_REPORT>>>',
             'a\n<<<LAIR_REPORT>>>\n- 확인함: x\n  - 이어짐\n- 그냥\n남은 일: y\n\n뒤 본문',
             '```\n```js\n<plan>\nx', '```\n``` \n<plan>\nx', 'a\n<pl\nb', 'a\n</plan\n', 'a\n<<<LAIR_NEXT>>>\nb',
             'a\n<<<LAIR_REPORT>>>\n' + 'x' * 120 + '\n확인함: y', 'a\n<<<LAIR_REPORT>>>\n' + 'x' * 121 + '\n확인함: y',
             'a\n<<<LAIR_REPORT>>>\n' + '😀' * 60 + '\n확인함: y', 'a\n<<<LAIR_MEMORY>>>\n전역: a\u2029b',
             'a\n<<<LAIR_MEMORY>>>\n전역: a\u2028b', 'a\n<<<LAIR_REPORT>>>\n확인함: **a\u2029b**',
             'a\n<<<LAIR_MEMORY>>>\nrules: x', 'a\n<<<LAIR_MEMORY>>>\nRULES : x\nconversation：y']
    lead_cases = []
    for k in range(6):          # every report field and 0..6+ items
        lines = ['본문', '<<<LAIR_REPORT>>>'] + [HEADS[[0, 1, 4, 6, 8, 10][k]]] + ['- 항목 %d' % i for i in range(k + 2)]
        lead_cases.append('\n'.join(lines))
    texts += lead_cases
    texts += chip_gap_texts()
    for _ in range(args.random):
        if r.random() < 0.7:
            texts.append(block_text(r))
        else:
            texts.append(join(r, [rand_line(r) for _ in range(r.randint(0, 10))]))
    return texts


def fixed_texts():
    """boundaries named one by one (no random input)"""
    nx, rep, mem = DELIMS
    items = {nx: '- 칩', rep: '확인함: x', mem: '전역: x'}
    other = {nx: '- 다른 칩', rep: '남은 일: y', mem: '프로젝트: y'}
    texts = ['']
    for d in DELIMS:
        texts += [d, f'a\r\n{d}\r\n{items[d]}\r\n', f'a\r{d}\r{items[d]}', f'a\n{d}\r{items[d]}', f'a\n{d}\n{items[d]}\r',
                  f'a\n{d}\r', f'a\n{d}\n{items[d]}\n{d}\n{other[d]}', f'a\n{d}\n{items[d]}\n{d}\n본문만']
        for f in ('```', '~~~'):
            texts += [f'a\n{f}\n{d}\n{items[d]}\n{f}', f'a\n{f}\n{d}\n{f}\n{d}\n{items[d]}', f'a\n{f}\n{d}\n{items[d]}']
    for mark in DELIMS + ['<plan>', '</plan>']:
        texts += ['x\n' + mark[:k] for k in range(1, len(mark) + 1)]
    for chip in ('x' * 60, 'x' * 61, '한' * 60, '한' * 61, '😀' * 30, '😀' * 31):
        texts.append(f'a\n{nx}\n- {chip}\n- 뒤')
    texts += [f'a\n{nx}\n- 1\n- 2\n- 3', f'a\n{nx}\n- 1\n- 2\n- 3\n- 4', f'a\n{nx}\n- 같은\n- 같은\n- 다른', f'a\n{nx}\n- 1\n- 1\n- 1\n- 2']
    for item in ('a' * 199, 'a' * 200, 'a' * 201, 'a' * 198 + '😀', 'a' * 199 + '😀', 'a' * 200 + '😀'):
        texts.append(f'a\n{rep}\n확인함: {item}')
    for head in ('확인함', '확인 못 함', '남은 일', 'Verified', 'Not verified', 'Remaining'):
        for n in (6, 7):
            texts.append('\n'.join(['a', rep] + [f'{head}: {i}' for i in range(n)]))
    for word in ('전역', '프로젝트', '이 대화', '대화', '규칙', 'global', 'project', 'session', 'conversation', 'rules'):
        texts.append(f'a\n{mem}\n{word}: 기억\n뒤 본문')
    return texts


FIXED = 0   # set by gen_cases


def gen_cases():
    global FIXED
    r = random.Random(args.seed)
    cases = []
    for t in gen_texts(r):
        cases.append({'p': 'S', 't': hx(t)})
        cases.append({'p': 'D', 't': hx(t)})
        cases.append({'p': 'V', 't': hx(t), 's': 1})
        if r.random() < 0.3:
            cases.append({'p': 'V', 't': hx(t), 's': 0})
        if t:                    # the live view: the text cut somewhere, streaming
            cut = r.randint(0, len(t))
            cases.append({'p': 'V', 't': hx(t[:cut]), 's': 1})
    before = len(cases)
    for t in fixed_texts():
        cases += [{'p': 'S', 't': hx(t)}, {'p': 'D', 't': hx(t)}, {'p': 'V', 't': hx(t), 's': 1}, {'p': 'V', 't': hx(t), 's': 0}]
    FIXED = len(cases) - before
    return cases


def harness_line(cs):
    w = [cs['p'], cs['t'] or '-']
    if cs['p'] == 'V':
        w.append(str(cs['s']))
    return ' '.join(w)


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
        extra, err = g.build_llvm_objects(sol['ll'], 'replyblocks', str(out))
        if err:
            raise RuntimeError(err)
    harness = out / 'main.rs'
    harness.write_text((HERE / 'harness.rs').read_text().replace('@SOL@', sol['rs']).replace('@HAND@', str(HAND))
                       .replace('@OUTIMPL@', OUTIMPL if backend == 'llvm' else ''))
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
        if ts != want:                    # only KD-1 / KD-2 make the spec column differ (judge.mjs)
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
        for lane, cs, _, _ in diffs:
            by[lane + cs['p']] = by.get(lane + cs['p'], 0) + 1
        kinds = {}
        for k in kd:
            kinds[k] = kinds.get(k, 0) + 1
        print(f'rs/{backend}: {len(cases)} cases ({len(cases) - FIXED} generated + {FIXED} fixed), {len(diffs)} unexplained differences {by}; KD judged by spec: '
              f'{len(kd)} {kinds}')
        for d in diffs[:8]:
            print('  DIFF', str(d)[:600])
        failed |= bool(diffs)
    return failed


# ---------------------------------------------------------------- mutants (q_mutants style: string edits of root.pruv)
MUTANTS = []   # filled below the case code so the edits sit next to each other


def run_mutants(cases, expect):
    mdir = WORK / 'mutants'
    mdir.mkdir(exist_ok=True)
    results = []
    src = ROOT.read_text()
    for name, old, new in MUTANTS:
        assert src.count(old) == 1, (name, src.count(old))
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
def memory(exe, n, lane):
    """allocations and peak heap of one lane run, and the max RSS (KB) of that process"""
    p = subprocess.Popen([str(exe), 'mem', str(n), lane], stdout=subprocess.PIPE, text=True)
    out = p.stdout.read()
    _, status, usage = os.wait4(p.pid, 0)
    p.returncode = os.waitstatus_to_exitcode(status)
    assert p.returncode == 0, (n, lane, p.returncode)
    rss = usage.ru_maxrss // 1024 if sys.platform == 'darwin' else usage.ru_maxrss
    return {**json.loads(out), 'rss_kb': rss}


def run_perf():
    for _, backend in c.PAIRS:
        exe, err = build(backend, f'rs_{backend}')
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
        print(f'\nrs/{backend} perf, smoke (median ns over {args.rounds} rounds; ratio = Pruv / hand; Pruv/hand allocs, '
              f'peak heap bytes, max RSS KB)')
        for (lane, n), j in sorted(rows.items(), key=lambda kv: (kv[0][1], kv[0][0])):
            if lane.endswith('_pruv'):
                name = lane[:-5]
                h = rows[(name + '_hand', n)]
                mp, mh = memory(exe, n, lane), memory(exe, n, name + '_hand')
                print(f"  {name:<8} n={n:<8} pruv {j['median_ns']:>12} hand {h['median_ns']:>12} "
                      f"ratio {j['median_ns'] / max(h['median_ns'], 1):6.3f} allocs {mp['allocs']}/{mh['allocs']} "
                      f"heap {mp['peak_heap']}/{mh['peak_heap']} rss {mp['rss_kb']}/{mh['rss_kb']}"
                      f"{'' if j['check'] == h['check'] else '  CHECK MISMATCH'}")


# The listed Pruv-only pieces: a Vec of views cannot be a parameter (LMAPPLAN211-G1), so the line list is
# Vec<Span> read through line_at; is_some is contract-only (LMAPAAS-L1), so is_open stands for open.is_some().
PRUV_ONLY_FNS, PRUV_ONLY_TYPES = {'line_at', 'is_open'}, {'Span'}


def shape(path):
    """fn names and types (kind, name, member names), in file order"""
    src = path.read_text()
    fns = re.findall(r'^(?:pub )?fn (\w+)', src, re.M)
    types = [(kind, name, re.findall(r'^\s*(?:pub )?(\w+)', body, re.M))
             for kind, name, body in re.findall(r'^(?:pub )?(struct|enum) (\w+) \{\n(.*?)^\}', src, re.M | re.S)]
    return fns, types


def check_structure():
    (pf, pt), (hf, ht) = shape(ROOT), shape(HAND)
    pf = [f for f in pf if f not in PRUV_ONLY_FNS]
    pt = [t for t in pt if t[1] not in PRUV_ONLY_TYPES]
    diff = [x for x in pf + pt if x not in hf + ht] + [x for x in hf + ht if x not in pf + pt]
    same = pf == hf and pt == ht
    print(f'structure: {len(hf)} fns and {len(ht)} types in hand; root.pruv without {sorted(PRUV_ONLY_FNS)} / '
          f'{sorted(PRUV_ONLY_TYPES)}: ' + ('0 differences (same names and members in the same order)' if same else f'DIFFER {diff or "order"}'))
    return not same


MUTANTS += [
    ('cr_strip', 'if hi > lo && t[hi - 1] == 13 {', 'if hi > lo && t[hi - 1] == 12 {'),
    ('delim_3', '  if p - s < 3 {\n    return None;', '  if p - s < 2 {\n    return None;'),
    ('fence_len', 'f.run >= o.run', 'f.run > o.run'),
    ('plan_fence', ' && f.run == size {', ' {'),
    ('plan_len', 'return len(line) > 1 && (is_prefix_of', 'return len(line) > 0 && (is_prefix_of'),
    ('stream_last', '(streaming && k == n - 1 && is_plan_prefix', '(streaming && k + 2 >= n && is_plan_prefix'),
    ('stream_fenced', 'if streaming && !sc.fenced && len(line) > 0', 'if streaming && len(line) > 0'),
    ('chip_60', 'units(chip) > 60', 'units(chip) > 61'),
    ('chip_tick', 'has_byte(chip, 96)', 'has_byte(chip, 95)'),
    ('chip_gap_count', 'if !bulleted || count >= 3 {', 'if !bulleted || count >= 4 {'),
    ('chip_gap_bullet', 'if gap && chip_bullet_end(line) == 0 {', 'if gap && false {'),
    ('chips_3', 'vec_truncate::<String>(inout items, 3);', 'vec_truncate::<String>(inout items, 2);'),
    ('heading_6', 'p > 0 && p <= 6 &&', 'p > 0 && p <= 7 &&'),
    ('lead_2', 'len(lead) < 2 &&', 'len(lead) < 3 &&'),
    ('lead_120', 'units(line) <= 120 {', 'units(line) <= 119 {'),
    ('cut_200', 'if units(t) <= 200 {', 'if units(t) <= 199 {'),
    ('items_6', 'if len(out) < 6 {', 'if len(out) < 5 {'),
    ('u2029', '(s[p + 2] == 168 || s[p + 2] == 169)', '(s[p + 2] == 168 || s[p + 2] == 170)'),
    ('cand_rules', 'if eq_at_ci(s, p, "rules") {', 'if eq_at_ci(s, p, "rulez") {'),
    ('fullwidth_colon', '  if eq_at(s, p, "：") {\n    return Some(p + 3);', '  if eq_at(s, p, ";") {\n    return Some(p + 1);'),
    ('last_block', '        suggestions = move got;\n', '        if len(suggestions) == 0 {\n          suggestions = move got;\n        }\n'),
    ('keep_lead', 'vec_push::<bool>(move dropped, !listed(lead, k));', 'vec_push::<bool>(move dropped, true);'),
]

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
