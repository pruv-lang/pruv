"""LMAP-Z runner: generated cases (boundaries + random) judged by Node on the Lair source at dc75b4738, hand Rust and
Pruv compared on rs/rust and rs/llvm (the whole module on both since LG-LLVM-2 and LG-28); mutants of root.pruv; a
small perf cell (M/L) against hand.
usage: run.py [--only cases|mutants|perf] [--seed N] [--random N] [--rounds N] [--lair-copy DIR]"""
import os
import sys
sys.dont_write_bytecode = True
import argparse, importlib.util, json, random, re, shutil, subprocess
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
VEC_ENTRIES = ['split_reply_suggestions', 'split_reply_memory']

# The import lines of reply-blocks.ts (lines 4-6) and the exact lines they stand for (LMAP-O form, asserted).
IMPORTS = [
    "import type { AgentReport } from '../shared/contracts';",
    "import { hasCandidatePrefix } from '../shared/common-memory';",
    "import { MEMORY_DELIM, NEXT_DELIM, REPORT_DELIM, REPORT_HEADINGS } from '../shared/reply-blocks';",
]
SHARED_LINES = {   # file: {line number: exact text}
    SHARED: {
        5: "export const NEXT_DELIM = '<<<LAIR_NEXT>>>';",
        6: "export const REPORT_DELIM = '<<<LAIR_REPORT>>>';",
        9: "export const MEMORY_DELIM = '<<<LAIR_MEMORY>>>';",
        12: "export const REPORT_HEADINGS: Readonly<Record<'ko' | 'en', Readonly<Record<keyof AgentReport, string>>>> = {",
        13: "  ko: { verified: '확인함', unverified: '확인 못 함', remaining: '남은 일' },",
        14: "  en: { verified: 'Verified', unverified: 'Not verified', remaining: 'Remaining' },",
        15: '};',
    },
    MEMORY: {
        72: "export const CANDIDATE_LINE = /^\\s*(?:[-*•·]\\s+)?(?:\\*\\*|__)?\\s*(전역|프로젝트|이 대화|대화|규칙|global|project|session|conversation|rules)\\s*(?:\\[\\s*~\\s*([^\\]]*?)\\s*\\])?\\s*(?:\\*\\*|__)?\\s*[:：]\\s*(?:\\*\\*|__)?\\s*(.*)$/i;",
        75: 'export function hasCandidatePrefix(line: string): boolean {',
        76: '  return CANDIDATE_LINE.test(line);',
        77: '}',
    },
}
ASPACE = '[\\t\\n\\v\\f\\r ]'
# spec.ts: the port's rules (README KD rows), each edit counted.
SPEC_EDITS = [   # (old, new, count); `re:` = a regex on the source text
    ("[^\\\\w\\\\s<`]", "[^\\\\w\\\\t\\\\n\\\\v\\\\f\\\\r <`]", 1),                 # KD-1: JUNK's class
    ('\\\\s', ASPACE.replace('\\', '\\\\'), 9),                                      # KD-1: `\s` in string-built regexes
    ('re:(?<!\\\\)\\\\s', ASPACE, 21),                                                # KD-1: `\s` in regex literals
    ('.trim()', ".replace(/^[\\t\\n\\v\\f\\r ]+|[\\t\\n\\v\\f\\r ]+$/g, '')", 9),    # KD-1: trim()
    ('.trimEnd()', ".replace(/[\\t\\n\\v\\f\\r ]+$/, '')", 3),                       # KD-1: trimEnd()
    ('content.slice(0, 200)', 'content.slice(0, /[\\uD800-\\uDBFF]/.test(content[199]) ? 199 : 200)', 1),  # KD-2
]


def source(path):
    if args.lair_copy:
        return (Path(args.lair_copy) / path).read_text()
    return subprocess.run(['git', '-C', str(LAIR), 'show', f'{LAIR_COMMIT}:{path}'], capture_output=True, text=True,
                          check=True).stdout


def lair_copy():
    """blocks.ts: reply-blocks.ts with its imports swapped for the asserted lines; spec.ts: blocks.ts with SPEC_EDITS."""
    dst = WORK / 'lair'
    if dst.exists():
        shutil.rmtree(dst)
    dst.mkdir()
    lines = source(BLOCKS).split('\n')
    assert lines[3:6] == IMPORTS, lines[3:6]
    fixed = []
    for f, want in SHARED_LINES.items():
        got = source(f).split('\n')
        for n, w in want.items():
            assert got[n - 1] == w, (f, n, got[n - 1])
            fixed.append(w)
    s = '\n'.join(lines[:3] + fixed + lines[6:])
    (dst / 'blocks.ts').write_text(s)
    for old, new, n in SPEC_EDITS:
        if old.startswith('re:'):
            k = len(re.findall(old[3:], s))
            assert k == n, (old, k)
            s = re.sub(old[3:], lambda _: new, s)
        else:
            assert s.count(old) == n, (old, s.count(old))
            s = s.replace(old, new)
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


def gen_cases():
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
    """root: optional mutant root.pruv. Returns (exe, err, txt_waits); txt_waits is always False now (the harness
    keeps the switch for the Swait / Mwait fields)."""
    root = root or ROOT
    out = WORK / tag
    out.mkdir(exist_ok=True)
    full = g.compile_pruv('rs', str(root), str(out), backend, ['--manifest', str(manifest(root))])
    waits = False
    sol = full
    if sol['rc']:
        return None, sol['errors'] or sol['stderr'], False
    extra = []
    if sol['ll']:
        extra, err = g.build_llvm_objects(sol['ll'], 'replyblocks', str(out))
        if err:
            raise RuntimeError(err)
    txt = out / 'txt.rs'                  # the same module again by name only, so it is not compiled (and linked) twice
    txt.write_text('pub use super::sol::*;\n')
    harness = out / 'main.rs'
    harness.write_text((HERE / 'harness.rs').read_text().replace('@SOL@', sol['rs']).replace('@TXT@', str(txt))
                       .replace('@HAND@', str(HAND)).replace('@TXTWAIT@', 'true' if waits else 'false')
                       .replace('@OUTIMPL@', OUTIMPL if backend == 'llvm' else ''))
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


def same(got, want):
    """field by field; a `Swait` / `Mwait` field (rs/llvm Vec<String> entries) counts as a wait. (equal, waits)"""
    if got == want:
        return True, 0
    gw, ww = got.split(' '), want.split(' ')
    if len(gw) != len(ww) or len(gw) != 4:
        return False, 0
    waits = 0
    for a, b in zip(gw, ww):
        if a in ('Swait', 'Mwait'):
            waits += 1
        elif a != b:
            return False, 0
    return True, waits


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
        if ts != want:                    # only KD-1 / KD-2 make the spec column differ (judge.mjs)
            kd.append(cs['p'])
        res = {'hand': h, 'pruv': s}
        for lane in lanes:
            ok, w = same(res[lane], want)
            waits += w if lane == 'pruv' else 0
            if not ok or (lane == 'hand' and w):
                diffs.append((lane, cs, want, res[lane]))
    return (diffs, kd, waits), None


def run_cases(cases, expect):
    failed = False
    for _, backend in c.PAIRS:
        exe, err, waits = build(backend, f'rs_{backend}')
        if err:
            print(f'rs/{backend}: compile/verify failed: {err}'); failed = True; continue
        res, err = compare(exe, cases, expect)
        if err:
            print(f'rs/{backend}: runner failed: {err}'); failed = True; continue
        diffs, kd, waits = res
        by = {}
        for lane, cs, _, _ in diffs:
            by[lane + cs['p']] = by.get(lane + cs['p'], 0) + 1
        kinds = {}
        for k in kd:
            kinds[k] = kinds.get(k, 0) + 1
        print(f'rs/{backend}: {len(cases)} cases, {len(diffs)} unexplained differences {by}; KD judged by spec: '
              f'{len(kd)} {kinds}; Pruv fields waiting (Vec<String> entries, no C ABI): {waits}')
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
        print(f'\nrs/{backend} perf (median ns over {args.rounds} rounds; ratio = Pruv / hand; allocs per round)')
        for (lane, n), j in sorted(rows.items(), key=lambda kv: (kv[0][1], kv[0][0])):
            if lane.endswith('_pruv'):
                h = rows[(lane[:-5] + '_hand', n)]
                print(f"  {lane[:-5]:<8} n={n:<8} pruv {j['median_ns']:>12} hand {h['median_ns']:>12} "
                      f"ratio {j['median_ns'] / max(h['median_ns'], 1):6.3f} allocs {j['allocs_per_round']}/{h['allocs_per_round']}"
                      f"{'' if j['check'] == h['check'] else '  CHECK MISMATCH'}")


def check_structure():
    """the fn names of root.pruv and the hand, in file order (same pieces, same order)"""
    pat = re.compile(r'^(?:pub )?fn (\w+)', re.M)
    pv, hd = pat.findall(ROOT.read_text()), pat.findall(HAND.read_text())
    print(f'structure: {len(pv)} fns in root.pruv, {len(hd)} in hand, '
          + ('same names in the same order' if pv == hd else f'DIFFER {pv} != {hd}'))
    return pv != hd


MUTANTS += [
    ('cr_strip', 'if hi > lo && t[hi - 1] == 13 {', 'if hi > lo && t[hi - 1] == 12 {'),
    ('delim_3', '  if p - s < 3 {\n    return 0;', '  if p - s < 2 {\n    return 0;'),
    ('fence_len', 't[lo] == fence_c && r >= fence_n && lo + r == hi', 't[lo] == fence_c && r > fence_n && lo + r == hi'),
    ('plan_fence', 't[tl] == fence_c && r >= fence_n && tl + r == th', 't[tl] == fence_c && r >= fence_n'),
    ('plan_len', 'return hi - lo > 1 && (is_prefix_of', 'return hi - lo > 0 && (is_prefix_of'),
    ('stream_last', '(streaming && k == n - 1 && is_plan_prefix', '(streaming && k >= n - 2 && is_plan_prefix'),
    ('stream_fenced', 'if streaming && !sc.fenced && hi > lo', 'if streaming && hi > lo'),
    ('chip_60', 'units(raw, ql, qh) > 60', 'units(raw, ql, qh) > 61'),
    ('chip_tick', 'has_byte(raw, ql, qh, 96)', 'has_byte(raw, ql, qh, 95)'),
    ('chip_gap_count', 'if !bulleted || count >= 3 {', 'if !bulleted || count >= 4 {'),
    ('chip_gap_bullet', 'if gap && chip_bullet_end(t, lo, hi) == lo {', 'if gap && false {'),
    ('chips_3', 'vec_truncate::<String>(inout items, 3);', 'vec_truncate::<String>(inout items, 2);'),
    ('heading_6', 'p - lo <= 6 && p < hi && is_space(t[p])', 'p - lo <= 7 && p < hi && is_space(t[p])'),
    ('lead_2', 'len(lead) < 2 &&', 'len(lead) < 3 &&'),
    ('lead_120', 'units(t, lo, hi) <= 120 {', 'units(t, lo, hi) <= 119 {'),
    ('cut_200', 'if units(t, lo, hi) <= 200 {', 'if units(t, lo, hi) <= 199 {'),
    ('items_6', 'current == 0 && len(verified) < 6', 'current == 0 && len(verified) < 5'),
    ('u2029', '(t[p + 2] == 168 || t[p + 2] == 169)', '(t[p + 2] == 168 || t[p + 2] == 170)'),
    ('cand_rules', '  while k < 10\n', '  while k < 9\n'),
    ('fullwidth_colon', '  if eq_at(t, p, hi, "：") {\n    return p + 3;', '  if eq_at(t, p, hi, ";") {\n    return p + 1;'),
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
