"""LMAP-QS runner: generated cases (boundaries + random) judged by Node on the Lair source at 5f14b25b, hand Rust and
Pruv compared on rs/rust and rs/llvm; mutants of root.pruv; perf cells against hand (smoke; the PC Linux gate runs them).
The Pruv entries take the turn tree flattened into row Vecs (LMAPQS-G1, the harness converts); each returns one text.
usage: run.py [--only cases|mutants|perf] [--seed N] [--random N] [--rounds N] [--sizes M,L] [--lair-copy DIR]"""
import sys
sys.dont_write_bytecode = True
import argparse, importlib.util, json, os, random, re, shutil, subprocess
from pathlib import Path
HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
sys.path.insert(0, str(REPO / 'tests'))
import llvm_lto  # noqa: E402
WORK = HERE / 'work'
LAIR = Path(os.environ.get('LAIR_REPO', str(Path.home() / 'Projects/lair')))
LAIR_COMMIT = '5f14b25b'
SRC = 'src/backend/handoff.ts'
TEXT_SRC = 'src/shared/engine-text.ts'
HEAD_SRC = 'src/shared/reply-blocks.ts'
spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
c = importlib.util.module_from_spec(spec); spec.loader.exec_module(c)

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['cases', 'mutants', 'perf'])
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=2000)
ap.add_argument('--rounds', type=int, default=9)
ap.add_argument('--sizes', default='200,2000', help='perf n (turns) for the M and L cells')
ap.add_argument('--mutant', action='append', help='run only these mutants')
ap.add_argument('--lair-copy', help='a folder holding the three Lair files at LAIR_COMMIT (lanes without the Lair repo)')
args = ap.parse_args()

WORK.mkdir(exist_ok=True)
g, run = c.configure(WORK)
ROOT, MANIFEST, HAND = HERE / 'root.pruv', HERE / 'pruv.json', HERE / 'hand/handoffbuild.rs'
LABELS = json.loads((HERE / 'labels.json').read_text())

# The judged lines of handoff.ts, 1-based inclusive, each with the text its first line starts with. Left out: the imports
# and `const T` (1-19, the prelude stands in), summaryInput / restart / imported parts (254-270, 291-333) and the rest
# after buildHandoff (README "Pieces"). Interfaces inside 69-253 are type-only; Node strips them.
RANGES = [(21, 67, 'export const HANDOFF_LIMIT'), (69, 253, 'function firstLine'), (271, 290, 'function restartDocLines'),
          (334, 409, 'function pickRecent')]
# engine-text.ts: the `handoff.en` table body and the two NO_TRANSLATE marks; reply-blocks.ts: REPORT_HEADINGS.en
EN_OPEN, EN_FIRST = 1077, 1078
NO_TRANSLATE_LINE = (38, "handoffOpen: '<lair-context>', handoffClose: '</lair-context>'")
HEADINGS_LINE = (14, "  en: { verified: 'Verified', unverified: 'Not verified', remaining: 'Remaining' },")

PRELUDE = '''// host stand-ins (judge.mjs header) and the byte helpers of spec.ts (README KD-1)
const existsSync = (p: string) => !p.startsWith('/gone');
const asyncReplyDisplay = (t: string) => t;
const originLabel = (e: string, _l?: string) => e;
const clipNotice = (atts: any, _l?: string) => atts.clipNotice ?? '';
const withJosa = (n: string, _j?: string) => n;
export const REPORT_HEADINGS = { en: { verified: 'Verified', unverified: 'Not verified', remaining: 'Remaining' } };
const NO_TRANSLATE = { handoffOpen: '<lair-context>', handoffClose: '</lair-context>' };
const B = (s: string) => Buffer.byteLength(s);
const HEAD = (s: string, n: number) => { const b = Buffer.from(s); if (n >= b.length) return s; let i = Math.max(n, 0);
  while (i > 0 && (b[i] & 0xc0) === 0x80) i--; return b.subarray(0, i).toString(); };
const TAIL = (s: string, n: number) => { const b = Buffer.from(s); if (n >= b.length) return s; let i = b.length - n;
  while (i < b.length && (b[i] & 0xc0) === 0x80) i++; return b.subarray(i).toString(); };
'''
# spec.ts: the byte rule (README KD-1). Every edit must match exactly once.
SPEC_EDITS = [
    ('return line.length > 200 ? `${line.slice(0, 199)}…` : line;', 'return B(line) > 200 ? `${HEAD(line, 199)}…` : line;'),
    ("item.detail.replace(/\\s+/g, ' ').trim().slice(0, TOOL_RESULT_CHARS)", "HEAD(item.detail.replace(/\\s+/g, ' ').trim(), TOOL_RESULT_CHARS)"),
    ('return line.length > limit ? `${line.slice(0, limit - 1)}…` : line;', 'return B(line) > limit ? `${HEAD(line, limit - 1)}…` : line;'),
    ('const tail = limit - head - note(block.length).length;', 'const tail = limit - head - B(note(B(block)));'),
    ('if (tail <= 0) return block.slice(0, limit);', 'if (tail <= 0) return HEAD(block, limit);'),
    ('return `${block.slice(0, head)}${note(block.length - head - tail)}${block.slice(-tail)}`;',
     'return `${HEAD(block, head)}${note(B(block) - head - tail)}${TAIL(block, tail)}`;'),
    ('decisions.add(line.length > RETAIN_LINE_CHARS ? `${line.slice(0, RETAIN_LINE_CHARS - 1)}…` : line);',
     'decisions.add(B(line) > RETAIN_LINE_CHARS ? `${HEAD(line, RETAIN_LINE_CHARS - 1)}…` : line);'),
    ("const docs = restartDocLines(documents, language).join('\\n').length;", "const docs = B(restartDocLines(documents, language).join('\\n'));"),
    ('return block + NOTE_RESERVE < HANDOFF_LIMIT - prefix.length - CLOSE.length - 2;', 'return block + NOTE_RESERVE < HANDOFF_LIMIT - B(prefix) - B(CLOSE) - 2;'),
    ('if (picked.length && used + block.length + 2 > limit)', 'if (picked.length && used + B(block) + 2 > limit)'),
    ('if (block.length > limit) { block = clip(block, limit, language); clipped = true; }', 'if (B(block) > limit) { block = clip(block, limit, language); clipped = true; }'),
    ('used += block.length + 2;', 'used += B(block) + 2;'),
    ('const bodyLimit = HANDOFF_LIMIT - prefix.length - CLOSE.length - 2;', 'const bodyLimit = HANDOFF_LIMIT - B(prefix) - B(CLOSE) - 2;'),
    ('if (retained.length + NOTE_RESERVE >= bodyLimit)', 'if (B(retained) + NOTE_RESERVE >= bodyLimit)'),
    ('recentLimit: bodyLimit - retained.length - NOTE_RESERVE', 'recentLimit: bodyLimit - B(retained) - NOTE_RESERVE'),
    ('body.length > SUMMARY_LIMIT', 'B(body) > SUMMARY_LIMIT'),
    ('if (recentLimit - block.length >= SUMMARY_MIN_RECENT)', 'if (recentLimit - B(block) >= SUMMARY_MIN_RECENT)'),
    ('recent = pickRecent(turns, recentLimit - block.length, unknown', 'recent = pickRecent(turns, recentLimit - B(block), unknown'),
]
LIMIT_NAMES = ['HANDOFF_LIMIT', 'RETAIN_LINE_CHARS', 'TOOL_COUNT', 'TOOL_RESULT_CHARS', 'FILE_COUNT', 'NOTE_RESERVE', 'SUMMARY_LIMIT',
               'SUMMARY_MIN_RECENT', 'CLIP_HEAD', 'ASKED_CHARS', 'ASKED_COUNT', 'RESTART_LAST_LIMIT']


def git_lines(path):
    if args.lair_copy:
        return (Path(args.lair_copy) / path).read_text().split('\n')
    return subprocess.run(['git', '-C', str(LAIR), 'show', f'{LAIR_COMMIT}:{path}'], capture_output=True, text=True,
                          check=True).stdout.split('\n')


def lair_copy():
    dst = WORK / 'lair'
    if dst.exists():
        shutil.rmtree(dst)
    dst.mkdir()
    lines = git_lines(SRC)
    parts = []
    for a, b, head in RANGES:
        assert lines[a - 1].startswith(head), (a, head, lines[a - 1][:60])
        parts.append('\n'.join(lines[a - 1:b]))
    body = '\n\n'.join(parts) + '\n'
    text = git_lines(TEXT_SRC)
    assert NO_TRANSLATE_LINE[1] in text[NO_TRANSLATE_LINE[0] - 1], text[NO_TRANSLATE_LINE[0] - 1]
    assert text[EN_OPEN - 1] == '  }, en: {' and text[EN_FIRST - 1].startswith('    intro:'), (text[EN_OPEN - 1], text[EN_FIRST - 1][:40])
    assert 'handoff: {' in '\n'.join(text[EN_OPEN - 120:EN_OPEN]), 'the en block is not handoff.en'
    end = next(i for i in range(EN_FIRST, len(text)) if text[i] == '  } },')
    en = '\n'.join(text[EN_FIRST - 1:end])
    heads = git_lines(HEAD_SRC)
    assert heads[HEADINGS_LINE[0] - 1] == HEADINGS_LINE[1], heads[HEADINGS_LINE[0] - 1]
    table = f'export const HANDOFF_EN = {{\n{en}\n}};\nconst T = (_l: string) => HANDOFF_EN;\n'
    tail = '\nexport { turnBlock, clip, retainedLines };\n'
    print(f'source: {sum(b - a + 1 for a, b, _ in RANGES)} lines in {len(RANGES)} ranges of {SRC} + handoff.en ({end - EN_FIRST + 1} lines '
          f'of {TEXT_SRC}) at {LAIR_COMMIT}')
    (dst / 'lair.ts').write_text(PRELUDE + table + body + tail)
    for old, new in SPEC_EDITS:
        assert body.count(old) == 1, (old, body.count(old))
        body = body.replace(old, new)
    (dst / 'spec.ts').write_text(PRELUDE + table + body + tail)
    return dst


def check_limits():
    src = '\n'.join(git_lines(SRC))
    want = {}
    for m in re.finditer(r'(?:export )?const (\w+) = ([0-9_]+);', src):
        if m.group(1) in LIMIT_NAMES:
            want[m.group(1)] = int(m.group(2).replace('_', ''))
    assert sorted(want) == sorted(LIMIT_NAMES), want
    ok = True
    for name, text in (('root.pruv', ROOT.read_text()), ('hand', HAND.read_text())):
        got = {}
        for m in re.finditer(r'pub const (\w+): (?:i64|usize) = ([0-9_]+);', text):
            if m.group(1) in want:
                got[m.group(1)] = int(m.group(2).replace('_', ''))
        if got != want:
            print(f'LIMITS MISMATCH {name}: {got} != {want}'); ok = False
    print(f"limits: {', '.join(f'{k} {v}' for k, v in want.items())}; root.pruv and hand {'match' if ok else 'DIFFER'}")
    return not ok


# ---------------------------------------------------------------- cases
def hx(s):
    return s.encode('utf-8').hex() if s else '-'


def b(v):
    return str(int(bool(v)))


def lst(items):
    return [str(len(items))] + items


def rec(items, f):
    return [str(len(items))] + [x for i in items for x in f(i)]


def nb(s):
    return len(s.encode())


def head_b(s, n):
    e = s.encode()
    if n >= len(e):
        return s
    i = max(n, 0)
    while i > 0 and (e[i] & 0xC0) == 0x80:
        i -= 1
    return e[:i].decode()


def gone(path):
    return path.startswith('/gone')


def target(a):
    """the field the host picks for the approval kind (askedLines' `??` chain; hand `Approval.target`)"""
    f, k = a['f'], a['kind']
    if k in (1, 4):
        return f.get('command') or ''
    if k == 2:
        v = f.get('origin')
        return (v if v is not None else f.get('url')) or ''
    if k == 3:
        return f.get('reason') or ''
    if k == 5:
        return f"{f.get('server', '')} {f.get('message', '')}"
    if k == 6:
        for key in ('reason', 'details', 'cwd'):
            if f.get(key) is not None:
                return f[key]
    return ''


def appr_toks(a):
    answers = {q: x for q, x in a['qs'] if x is not None}   # answers[question]: a repeated question reads the last one
    out = [str(a['kind']), hx(AKIND[a['kind']]), str(a['status']), b(a['auto']), hx(target(a)), str(len(a['qs']))]
    for q, _ in a['qs']:
        ans = answers.get(q)
        out += [hx(q), b(ans is not None), hx(ans or '')]
    return out


def turn_toks(t):
    o = [hx(t['prompt'])]
    o += rec(t['atts'], lambda a: [hx(a['name']), hx(a['path']), b(a['copy']), b(gone(a['path']))])
    o += [hx(t['clip']), b(t['delivery'] is not None), str(t['delivery'] or 0)]
    o += rec(t['refs'], lambda x: [hx(x['title']), b(x['missing'])])
    o += rec(t['steers'], lambda s: [str(s['status']), b(s['cancelled']), b(s['delivery']), hx(s['text']), hx(s['clip'])])
    o += [b(t['app_exit']), b(t['pending']), str(t['status']), b(t['error'] is not None), hx(t['error'] or ''), hx(t['reply']),
          b(t['engine'] is not None), hx(t['engine'] or '')]
    o += rec(t['approvals'], appr_toks)
    o += rec(t['tools'], lambda x: [hx(x['kind']), hx(x['title']), str(x['status']), b(x['detail'] is not None), hx(x['detail'] or '')])
    o += rec(t['changes'], lambda ch: [hx(ch['path']), str(ch['kind']), str(ch['added']), str(ch['removed'])])
    o += [str(t['dropped']), b(t['report'] is not None)]
    if t['report']:
        for k in 'vur':
            o += lst([hx(x) for x in t['report'][k]])
    return o


def harness_line(cs):
    p = cs['p']
    t = [p]
    if p == 'B':
        s = cs['src']
        t += [b(cs['delta']), b(s is not None), hx(s['engine'] if s else ''), str(s['after'] if s else 0), hx(s['text'] if s else ''),
              b(s and s['summary']), str(s['skipped'] if s else 0), hx(cs['unknown'])]
        t += rec(cs['turns'], turn_toks)
    elif p == 'T':
        t += [hx(cs['unknown'])] + turn_toks(cs['turn'])
    elif p == 'C':
        t += [hx(cs['block']), str(cs['limit'])]
    elif p == 'R':
        t += rec(cs['turns'], turn_toks)
    elif p == 'U':
        t += turn_toks(cs['turn'])
    else:
        t += [b(cs['new'])] + rec(cs['docs'], lambda d: [hx(d['name']), hx(d['path']), b(d['result']), b(d['copy']), b(gone(d['path']))])
    return ' '.join(t)


AKIND = ['question', 'command', 'browser-origin', 'browser-handoff', 'mcp-tool', 'elicitation', 'file-change']
TOOL_KINDS = ['command', 'file-change', 'tool', 'web-search', 'image', 'agent', 'reasoning', 'plan']
# ASCII whitespace only (README KD-2); U+2028 only inside a line (the RETAIN `.` walk), never in one-line texts
WORDS = ['fix', 'the', 'save', 'button', 'tests', 'src/ui/a.tsx', '한글', '설정을', '저장', 'café', 'naïve', '😀', '…', '—', '"q"', "it's",
         '<b>', '#1', 'a\tb', '12,345']
RETAINS = ['DECISION: keep the old API', 'DECISION:', 'decision: lower case', 'DECISION no colon', '배포는 A로 확정', '이 방식으로 정함', '로 정함',
           '로확정', '절대 하지 마', '하지마', '이 폴더 밖 금지', '명시된 제약', '명시0123456789제약', '명시 0123456789제약', '명시😀😀😀😀😀제약',
           '명시😀😀😀😀😀a제약', '명시는 없음', '제약 명시', '명시é😀é😀é😀제약', '명시 한글을 열 자 넘게 적고 제약']
RETAINS_U = RETAINS + ['명시 제약', '명시 a b 제약', 'x DECISION: y']
CTX = ['<lair-context>\nold DECISION: x\n</lair-context>\n', '  <LAIR-Context>a</lair-CONTEXT>  ', '<lair-context>never closed DECISION: y\n',
       'x<lair-context>a</lair-context>', '\n\t<lair-context></lair-context>', '<lair-context>a</lair-context><lair-context>b</lair-context> ']
FILL = ['a', 'a', 'b', ' ', '한', '😀', 'é', '\t', '  ']


def longish(r, lo, hi, pool=FILL, first=''):
    """a one-line text of lo..hi bytes, mixed widths so the cut lands on and between char boundaries"""
    want = r.randint(lo, hi)
    s = first
    while nb(s) < want:
        s += r.choice(pool)
    return s


def line(r, uni=True):
    k = r.random()
    if k < 0.25:
        return r.choice(RETAINS_U if uni else RETAINS)
    if k < 0.29:
        return longish(r, 490, 512, ['a', '한', '😀', 'é', 'b'], r.choice(['DECISION: ', '금지 ', '명시된 제약 ']))
    s = ' '.join(r.choice(WORDS) for _ in range(r.randint(1, 8)))
    if r.random() < 0.15:
        s = r.choice(RETAINS) + ' ' + s
    if r.random() < 0.15:
        s = r.choice(['  ', '\t', ' \r', '\r']) + s + r.choice([' ', '\t\t', '', '\r'])
    return s


def text(r, n=(0, 4), uni=True):
    return '\n'.join(line(r, uni) for _ in range(r.randint(*n)))


def one(r):
    """a one-line-ish text for oneLine / toolSummary (no U+2028)"""
    k = r.random()
    if k < 0.15:
        return ''
    if k < 0.3:
        return longish(r, 280, 320, FILL + ['\n'])
    if k < 0.4:
        return r.choice(['  rm  -rf\t/tmp/x  ', '\n\nnpm test\n', ' 한 글 ', 'https://example.com/a?b=c'])
    return ' '.join(r.choice(WORDS) for _ in range(r.randint(1, 6)))


def filler(r, size):
    ko = r.random() < 0.4
    parts, n = [], 0
    while n < size:
        s = (f'한글 문단 {n}: 설정 화면의 저장 동작을 확인했다.' if ko and r.random() < 0.7 else f'line {n}: read the code and ran the tests, all passed.')
        parts.append(s)
        n += nb(s) + 1
    return '\n'.join(parts)


ATT_NAMES = ['a.png', '설계.pdf', 'notes 1.md', '😀.txt', '']
ATT_PATHS = ['/Users/me/a.png', '/gone/x.pdf', '/Users/me/설계.pdf', '/tmp/a b.md', '/gone/한.txt', '/Users/me/a.png']


def att(r):
    return {'name': r.choice(ATT_NAMES), 'path': r.choice(ATT_PATHS), 'copy': r.random() < 0.5}


def approval(r, kind=None):
    kind = r.randrange(7) if kind is None else kind
    f = {}
    if kind in (1, 4) and r.random() < 0.85:
        f['command'] = one(r)
    elif kind == 2:
        if r.random() < 0.6:
            f['origin'] = one(r)
        if r.random() < 0.6:
            f['url'] = one(r)
    elif kind == 3 and r.random() < 0.85:
        f['reason'] = one(r)
    elif kind == 5:
        if r.random() < 0.8:
            f['server'] = r.choice(['github', '', 'srv 한'])
        if r.random() < 0.8:
            f['message'] = one(r)
    elif kind == 6:
        for k in ('reason', 'details', 'cwd'):
            if r.random() < 0.4:
                f[k] = one(r)
    qs = []
    if kind == 0:
        n = r.choice([0, 1, 1, 2, 3, 12])
        for _ in range(n):
            q = r.choice(['Continue?', 'Which DB?', '계속할까?', '  two\nlines ', '']) if r.random() < 0.7 else one(r)
            qs.append([q, None if r.random() < 0.3 else one(r)])
    return {'kind': kind, 'status': r.choice([0, 1, 1, 2, 3, 4]), 'auto': r.random() < 0.3, 'f': f, 'qs': qs}


def gen_turn(r, big=0):
    many = r.random() < 0.08
    t = {'prompt': (r.choice(CTX) if r.random() < 0.1 else '') + text(r), 'atts': [att(r) for _ in range(r.choice([0, 0, 0, 1, 2, 3]))],
         'clip': r.choice([''] * 6 + ['[Video scene 0:01]', '[장면 1개: 0:02]']),
         'delivery': r.choice([0, 1, 3]) if r.random() < 0.15 else None,
         'refs': [{'title': r.choice(['Plan', '계획 대화', '', 'x']), 'missing': r.random() < 0.3} for _ in range(r.choice([0, 0, 0, 1, 2]))],
         'steers': [{'status': r.randrange(5), 'cancelled': r.random() < 0.2, 'delivery': r.random() < 0.15, 'text': text(r, (0, 2)),
                     'clip': r.choice(['', '', '', '[scene]'])} for _ in range(r.choice([0, 0, 0, 1, 2, 3]))],
         'app_exit': r.random() < 0.07, 'pending': r.random() < 0.07, 'status': r.choice([0, 0, 0, 0, 0, 1, 2, 3, 4]),
         'error': None if r.random() < 0.7 else r.choice(['', 'boom', '  multi\nline error', '\n\nlate first', longish(r, 190, 215, FILL + ['\n'])]),
         'reply': (r.choice(CTX) if r.random() < 0.05 else '') + text(r, (0, 6)),
         'engine': None if r.random() < 0.3 else r.choice(['Claude', 'Codex', 'Gemini', '', '엔진']),
         'approvals': [approval(r) for _ in range(r.choice([0, 0, 0, 1, 2, 3]))] + ([approval(r, 0) for _ in range(4)] if many else []),
         'tools': [{'kind': r.choice(TOOL_KINDS), 'title': one(r), 'status': r.randrange(3),
                    'detail': None if r.random() < 0.4 else one(r)} for _ in range(r.choice([0, 0, 1, 2, 4]) if not many else r.randint(19, 25))],
         'changes': [{'path': r.choice(['src/a.ts', '문서/설계.md', 'b c.txt']), 'kind': r.randrange(4), 'added': r.randint(0, 2000),
                      'removed': r.randint(0, 99)} for _ in range(r.choice([0, 0, 1, 3]) if not many else r.randint(19, 25))],
         'dropped': r.choice([0, 0, 0, 1, 5]),
         'report': None if r.random() < 0.6 else {k: [r.choice(['unit tests', '빌드', 'e2e; partial', '']) for _ in range(r.choice([0, 1, 2]))] for k in 'vur'}}
    if r.random() < 0.08:
        t['prompt'] = r.choice(['', '   ', '\n', r.choice(CTX)])
    if r.random() < 0.1:
        t['reply'] = r.choice(['', '  ', r.choice(CTX)])
    if big:
        t['reply'] += '\n' + filler(r, big)
    return t


def quiet_turn(prompt='hi', reply='ok', **kw):
    t = {'prompt': prompt, 'atts': [], 'clip': '', 'delivery': None, 'refs': [], 'steers': [], 'app_exit': False, 'pending': False, 'status': 0,
         'error': None, 'reply': reply, 'engine': 'Claude', 'approvals': [], 'tools': [], 'changes': [], 'dropped': 0, 'report': None}
    t.update(kw)
    return t


def src(r, n):
    if r.random() < 0.4:
        return None
    return {'engine': r.choice(['Claude', 'Codex', '엔진']), 'after': r.choice([-1, 0, 1, n // 2, max(n - 1, 0), n + 5]),
            'text': r.choice(['', '   ', '## Goal\nfix the page\n', filler(r, 5000), filler(r, r.randint(15_990, 17_000)), '  ' + filler(r, 40_000)]),
            'summary': r.random() < 0.5, 'skipped': r.choice([0, 0, 2])}


def gen_B(r):
    n = r.choice([1, 1, 2, 3, 5, 8, 12, 20, 40])
    total = r.choice([0, 0, 40_000, 70_000, 79_000, 85_000, 120_000, 250_000])
    turns = [gen_turn(r, int(total / n * r.uniform(0.3, 1.7)) if total else 0) for _ in range(n)]
    return {'p': 'B', 'delta': r.random() < 0.3, 'src': src(r, n), 'unknown': r.choice(['codex', 'Lair', '코덱스']), 'turns': turns}


def docs_case(r, new, count, delta, ko):
    """documents whose restart field is `delta` bytes past the largest that fits"""
    docs = [{'name': r.choice(['plan.md', '설계.pdf', 'a']), 'path': r.choice(['/Users/me/p.md', '/gone/x', '/tmp/한.txt']),
             'result': r.random() < 0.4, 'copy': r.random() < 0.5} for _ in range(count)]
    L = LABELS

    def doc_len(ds):
        lines = []
        for d in ds[:120]:
            kind = L['file_result'] if d['result'] else L['file_copy'] if d['copy'] else L['file_reference']
            lines.append(f"{L['doc_line']}{d['name']}: {d['path']} ({kind}{L['file_gone'] if gone(d['path']) else ''}{L['paren_close']})")
        return sum(nb(x) for x in lines) + len(lines) - 1
    prefix = len('<lair-context>') + 1 + nb(L['intro'])
    fixed = 400 if new else 16_000 + 400 + 2 * 4_000 + 600
    most = 80_000 - 2 - len('</lair-context>') - prefix - 160 - fixed - 1    # largest doc length that fits
    need = most + delta - doc_len(docs)
    if ko:                                    # widen with 3-byte chars, then pad the rest in ASCII
        docs[0]['name'] += '한' * (need // 3)
        need -= 3 * (need // 3)
    docs[0]['name'] += 'x' * need
    assert doc_len(docs) == most + delta
    return {'p': 'D', 'new': new, 'docs': docs}


def gen_cases():
    r = random.Random(args.seed)
    cases = []
    # clip: limits around the head share, the note length and the char widths of the cut
    for blk in ['a' * 7000, '한' * 3000, '😀' * 3000, 'é' * 5000, 'ab한😀' * 1200, 'x' * 100]:
        for limit in [0, 1, 2, 3, 30, 59, 60, 61, 62, 65, 99, 200, 2999, 3000, 6000, 6001, 6002, 6003, 6005]:
            if limit < nb(blk):
                cases.append({'p': 'C', 'block': blk, 'limit': limit})
    # restartDocumentsFit at the edge (bytes), new work or not, 1 / 119 / 120 / 121 documents
    cases.append({'p': 'D', 'new': False, 'docs': []})
    for new in (False, True):
        for count in (1, 119, 120, 121):
            for delta in (-1, 0, 1):
                for ko in (False, True):
                    cases.append(docs_case(r, new, count, delta, ko))
    # retained lines: dedupe of cut lines against kept `…` lines, exact 499 / 500 / 501 bytes, duplicates across turns
    for w in ['a', '한', '😀', 'é']:
        for size in (499, 500, 501, 502, 503, 504):
            base = 'DECISION: '
            long = base
            while nb(long) < size:
                long += w
            cut = head_b(long, 499) + '…'
            cases.append({'p': 'R', 'turns': [quiet_turn(long + '\n' + long, cut), quiet_turn(cut, long)]})
    cases.append({'p': 'R', 'turns': [quiet_turn('', ''), quiet_turn(CTX[0], CTX[1])]})
    cases.append({'p': 'R', 'turns': [quiet_turn('a', 'b', atts=[{'name': 'n', 'path': p, 'copy': i % 2 == 0} for i, p in enumerate(ATT_PATHS)])]})
    # turn blocks: delivery 0 with no prompt, steers of every status, every approval kind and status, 10 / 11 questions
    for d in (None, 0, 2):
        for prompt in ('', 'x'):
            for na in (0, 1):
                cases.append({'p': 'T', 'unknown': 'codex', 'turn': quiet_turn(prompt, '', delivery=d, atts=[att(r) for _ in range(na)], status=r.randrange(5))})
    for st in range(5):
        for canc in (False, True):
            for dv in (False, True):
                s = {'status': st, 'cancelled': canc, 'delivery': dv, 'text': ' steer text ', 'clip': '[c]'}
                cases.append({'p': 'T', 'unknown': 'u', 'turn': quiet_turn(steers=[s])})
                cases.append({'p': 'U', 'turn': quiet_turn(' p ', steers=[s, dict(s, text='')])})
    for kind in range(7):
        for status in range(5):
            for auto in (False, True):
                a = approval(r, kind)
                a.update(status=status, auto=auto)
                cases.append({'p': 'T', 'unknown': 'codex', 'turn': quiet_turn(approvals=[a])})
    for nq, na in ((10, 1), (9, 3), (11, 0), (0, 12)):
        qs = [[f'q{i}', 'yes'] for i in range(nq)]
        aps = [{'kind': 0, 'status': 1, 'auto': False, 'f': {}, 'qs': qs}] + [{'kind': 1, 'status': 2, 'auto': False, 'f': {'command': f'c{i}'}, 'qs': []} for i in range(na)]
        cases.append({'p': 'T', 'unknown': 'codex', 'turn': quiet_turn(approvals=aps)})
    cases.append({'p': 'T', 'unknown': 'codex', 'turn': quiet_turn(approvals=[{'kind': 0, 'status': 1, 'auto': False, 'f': {},
                                                                              'qs': [['same', None], ['same', 'later'], ['other', None]]}])})
    # buildHandoff: the retained zone at the limit (TOO_LARGE), a single turn over the limit, the summary paths
    for k in (150, 155, 158, 159, 160, 161, 162, 170):
        lines = [longish(r, 495, 500, ['a', 'b', 'c', 'd'], f'DECISION: {i} ') for i in range(k)]
        cases.append({'p': 'B', 'delta': False, 'src': None, 'unknown': 'codex', 'turns': [quiet_turn('\n'.join(lines), 'ok')]})
    # firstLine at 200 bytes: the error's first line 198..203 bytes, ASCII or ending in a 3-byte char
    for size in range(198, 204):
        for w in ('a', '한'):
            err = 'e' * (size - nb(w)) + w
            cases.append({'p': 'T', 'unknown': 'codex', 'turn': quiet_turn('go', '', status=2, error=' ' + err + '\nsecond line')})
    # SUMMARY_MIN_RECENT: recentLimit - B(summary block) swept across exactly 10000 (a Python mirror of layout)
    k, width = 118, 470
    dec = [f'DECISION: {i:04d} '.ljust(width, 'x') for i in range(k)]
    prefix = len('<lair-context>') + 1 + nb(LABELS['intro'])
    body_limit = 80_000 - prefix - len('</lair-context>') - 2
    retained = nb(LABELS['retained_head']) + 1 + sum(nb(x) for x in dec) + k - 1 + 2
    recent_limit = body_limit - retained - 160
    head = nb(LABELS['summary_head_pre'] + 'Claude ' + LABELS['made_by_summary'] + LABELS['summary_head_close']) + 1
    at = recent_limit - 10_000 - head - 2                 # summary text length where the room left is exactly 10000
    assert 0 < at <= 16_000, at
    for size in range(at - 6, at + 7):
        turns = [quiet_turn('\n'.join(dec), 'ok')] + [quiet_turn(f't{i}', filler(r, 3_000)) for i in range(3)]
        cases.append({'p': 'B', 'delta': False, 'unknown': 'codex', 'turns': turns,
                      'src': {'engine': 'Claude', 'after': 0, 'text': 's' * size, 'summary': True, 'skipped': 0}})
    for size in (79_000, 79_600, 79_700, 79_800, 100_000):
        for ko in (False, True):
            cases.append({'p': 'B', 'delta': ko, 'src': None, 'unknown': 'codex', 'turns': [quiet_turn('go', ('한' if ko else 'a') * (size // (3 if ko else 1)))]})
    for after in (-1, 0, 2, 3, 9):
        for txt in ('summary text', filler(r, 17_000), filler(r, 60_000)):
            for skipped in (0, 4):
                turns = [quiet_turn(f't{i}', filler(r, 9_000)) for i in range(12)]
                cases.append({'p': 'B', 'delta': False, 'unknown': 'codex', 'turns': turns,
                              'src': {'engine': 'Claude', 'after': after, 'text': txt, 'summary': skipped == 0, 'skipped': skipped}})
    for _ in range(args.random):
        k = r.random()
        if k < 0.12:
            cases.append(gen_B(r))
        elif k < 0.42:
            cases.append({'p': 'T', 'unknown': r.choice(['codex', '엔진', '']), 'turn': gen_turn(r)})
        elif k < 0.55:
            blk = text(r, (1, 40)) + filler(r, r.choice([10, 500, 3000, 20_000]))
            limit = r.choice([r.randint(0, 80), r.randint(0, nb(blk) - 1), r.randint(5990, 6010), 16_000])
            if limit < nb(blk):
                cases.append({'p': 'C', 'block': blk, 'limit': limit})
        elif k < 0.75:
            cases.append({'p': 'R', 'turns': [gen_turn(r) for _ in range(r.randint(1, 6))]})
        elif k < 0.88:
            cases.append({'p': 'U', 'turn': gen_turn(r)})
        else:
            cases.append(docs_case(r, r.random() < 0.5, r.choice([1, 2, 5, 60, 120, 125]), r.randint(-300, 300), r.random() < 0.5))
    return cases


def manifest(root):
    root = Path(root)
    if root == ROOT:
        return MANIFEST
    m = root.parent / 'pruv.json'
    m.write_text(json.dumps({**json.loads(MANIFEST.read_text()), 'root': root.name}))
    return m


GLUE_RUST = '''use sol as el;
type S = String;
fn s(x: &str) -> S { x.to_string() }
type L<T> = Vec<T>;
fn lst<T>(v: Vec<T>) -> L<T> { v }'''
GLUE_LLVM = '''use sol::pruv_elements as el;
use sol::pruv_owned::PruvOwned;
type S = PruvOwned<u8>;
fn s(x: &str) -> S { PruvOwned::<u8>::from_str(x) }
type L<T> = PruvOwned<T>;
fn lst<T: sol::pruv_owned::PruvElement>(v: Vec<T>) -> L<T> { let mut l = PruvOwned::with_capacity(v.len()); for x in v { l.push(x); } l }
impl Back for PruvOwned<u8> { fn back(self) -> String { self.into_string().unwrap() } }'''


def labels_rust():
    lit = lambda v: json.dumps(v, ensure_ascii=False)
    hand = ', '.join(f'{k}: {lit(v)}' for k, v in LABELS.items())
    sol = ', '.join(f'{k}: s({lit(v)})' for k, v in LABELS.items())
    return (f"fn hand_labels() -> Labels<'static> {{ Labels {{ {hand} }} }}\n"
            f'fn sol_labels() -> el::Labels {{ el::Labels {{ open: s("<lair-context>"), close: s("</lair-context>"), {sol} }} }}')


def build(backend, tag, root=None):
    """root: optional mutant root.pruv. Returns (exe, err)."""
    root = root or ROOT
    out = WORK / tag
    out.mkdir(exist_ok=True)
    sol = g.compile_pruv('rs', str(root), str(out), backend,
                         ['--manifest', str(manifest(root)), '--proof-cache', str(WORK / 'proof'), '--module-cache', str(WORK / 'modules')])
    if sol['rc']:
        return None, sol['errors'] or sol['stderr']
    extra = []
    if sol['ll']:
        extra = llvm_lto.bench_link_args(g.CLANG, sol['ll'], REPO / 'pruvc/runtime.c', 'gen')
    harness = out / 'main.rs'
    harness.write_text((HERE / 'harness.rs').read_text().replace('@SOL@', sol['rs']).replace('@HAND@', str(HAND))
                       .replace('@SOLGLUE@', GLUE_LLVM if sol['ll'] else GLUE_RUST).replace('@LABELS@', labels_rust()))
    exe = out / 'runner'
    p = subprocess.run([g.RUSTC, '-O', '--edition', '2021', str(harness), '-o', str(exe), *extra], capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-3000:])
    return exe, None


def judged_cases():
    cases = gen_cases()
    (WORK / 'cases.json').write_text(json.dumps(cases))
    lair = lair_copy()
    p = subprocess.run(['node', str(HERE / 'judge.mjs'), str(lair), str(WORK / 'cases.json'), str(HERE / 'labels.json')],
                       capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-2000:])
    expect = p.stdout.split('\n')[:-1]
    assert len(expect) == len(cases), (len(expect), len(cases))
    (WORK / 'cases.txt').write_text('\n'.join(harness_line(cs) for cs in cases) + '\n')
    return cases, expect


def compare(exe, cases, expect, lanes=('hand', 'pruv')):
    p = subprocess.run([str(exe), 'cases', str(WORK / 'cases.txt')], capture_output=True, text=True, timeout=1200)
    if p.returncode:
        return None, p.stderr[-800:]
    got = p.stdout.split('\n')[:-1]
    assert len(got) == len(cases), (len(got), len(cases))
    diffs, kd = [], []
    for cs, e, line in zip(cases, expect, got):
        h, s = line.split('\t')
        ts, want = e.split('\t')
        if ts != want:                    # the byte rule of spec.ts (KD-1)
            kd.append(cs['p'])
        res = {'hand': h, 'pruv': s}
        for lane in lanes:
            if res[lane] != want:
                diffs.append((lane, cs, want, res[lane]))
    return (diffs, kd), None


def show(x):
    if x in ('TOO_LARGE', '0', '1', '-'):
        return x
    t = bytes.fromhex(x).decode('utf-8', 'replace')
    return repr(t[:300] + (' ... ' + t[-200:] if len(t) > 500 else t[300:]))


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
        print(f'rs/{backend}: {len(cases)} cases {per}, {len(diffs)} unexplained differences {by}; KD judged by spec: {len(kd)} {kinds}')
        for d in diffs[:6]:
            print('  DIFF', d[0], d[1]['p'], '\n    want', show(d[2]), '\n    got ', show(d[3]))
        if diffs:
            (WORK / f'diffs_{backend}.json').write_text(json.dumps([{'lane': d[0], 'case': d[1], 'want': d[2], 'got': d[3]} for d in diffs[:20]]))
        failed |= bool(diffs)
    return failed


# ---------------------------------------------------------------- mutants (string edits of root.pruv)
MUTANTS = [
    ('tool_count', 'pub const TOOL_COUNT: i64 = 20;', 'pub const TOOL_COUNT: i64 = 19;'),
    ('retain_chars', 'pub const RETAIN_LINE_CHARS: i64 = 500;', 'pub const RETAIN_LINE_CHARS: i64 = 501;'),
    ('note_reserve', 'pub const NOTE_RESERVE: i64 = 160;', 'pub const NOTE_RESERVE: i64 = 161;'),
    ('summary_min', 'pub const SUMMARY_MIN_RECENT: i64 = 10000;', 'pub const SUMMARY_MIN_RECENT: i64 = 10001;'),
    ('clip_head', 'pub const CLIP_HEAD: i64 = 2000;', 'pub const CLIP_HEAD: i64 = 1999;'),
    ('asked_count', 'pub const ASKED_COUNT: i64 = 10;', 'pub const ASKED_COUNT: i64 = 11;'),
    ('first_line_200', 'if e - a > 200 {', 'if e - a > 201 {'),
    ('tool_kind_agent', 'string_eq(k, "agent")', 'string_eq(k, "agents")'),
    ('pending_question', 'if !pending && is_question(kind)', 'if is_question(kind)'),
    ('tools_empty', '  if tools_text_empty(lo, hi, tools) { return move o; }\n', ''),
    ('tool_sep','o = push(move o, " / ");', 'o = push(move o, " | ");'),
    ('file_count', 'let end: i64 = min_i(hi, lo + FILE_COUNT);', 'let end: i64 = min_i(hi, lo + FILE_COUNT + 1);'),
    ('steer_unknown', 'if steer_unknown(st) || s.cancelled', 'if steer_unknown(st)'),
    ('expired', 'ApprovalStatus::Expired => { o = push(move o, l.ask_closed_no_answer); }', 'ApprovalStatus::Expired => { o = push(move o, l.ask_not_answered); }'),
    ('auto', 'if a.auto {', 'if !a.auto {'),
    ('user_text_delivery', 'if !s.delivery && !s.cancelled && steer_received(st)', 'if !s.cancelled && steer_received(st)'),
    ('summary_after', 'if pick.start > 0 && has_source && source_after >= 0 && ba < bb {', 'if pick.start > 0 && has_source && ba < bb {'),
    ('covers', 'covers = min_i(pick.start, clamp(source_after, 0, ROOM) + 1);', 'covers = min_i(pick.start, clamp(source_after, 0, ROOM));'),
]


def run_mutants(cases, expect):
    mdir = WORK / 'mutants'
    mdir.mkdir(exist_ok=True)
    results = []
    src = ROOT.read_text()
    for name, old, new in MUTANTS:
        if args.mutant and name not in args.mutant:
            continue
        assert src.count(old) >= 1, name
        d = mdir / name
        d.mkdir(exist_ok=True)
        (d / 'root.pruv').write_text(src.replace(old, new, 1))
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


# ---------------------------------------------------------------- perf (smoke; one process per lane so RSS is per lane)
def run_perf():
    allrows = {}
    for _, backend in c.PAIRS:
        exe, err = build(backend, f'rs_{backend}')
        if err:
            print(f'rs/{backend}: compile/verify failed: {err}'); continue
        rows = {}
        for n in args.sizes.split(','):
            for lane in ('hand', 'pruv'):
                p = subprocess.run([str(exe), 'perf', str(args.rounds), n, lane], capture_output=True, text=True, timeout=3000)
                if p.returncode:
                    print(f'rs/{backend}: perf failed {p.stderr[-500:]}'); break
                for line in p.stdout.splitlines():
                    j = json.loads(line)
                    rows[(j['cell'], j['n'], j['lane'])] = j
        allrows[backend] = {f'{k[0]}|{k[1]}|{k[2]}': v for k, v in rows.items()}
        print(f'\nrs/{backend} perf (median ns over {args.rounds} rounds; ratio = Pruv / hand; allocs per round; peak heap bytes of the Rust allocator; RSS raw)')
        for (cell, n, lane), j in sorted(rows.items(), key=lambda kv: (kv[0][1], kv[0][0])):
            if lane != 'pruv':
                continue
            h = rows[(cell, n, 'hand')]
            if cell == '_rss':
                print(f"  rss                   n={n:<6} pruv {j['max_rss_raw']:>12} hand {h['max_rss_raw']:>12} ratio {j['max_rss_raw'] / max(h['max_rss_raw'], 1):6.3f}")
                continue
            print(f"  {cell:<21} n={n:<6} pruv {j['median_ns']:>12} hand {h['median_ns']:>12} ratio {j['median_ns'] / max(h['median_ns'], 1):6.3f} "
                  f"allocs {j['allocs_per_round']}/{h['allocs_per_round']} heap {j['peak_heap_bytes']}/{h['peak_heap_bytes']} "
                  f"heap ratio {j['peak_heap_bytes'] / max(h['peak_heap_bytes'], 1):6.3f}"
                  f"{'' if j['check'] == h['check'] else '  CHECK MISMATCH'}")
    (WORK / 'perf.json').write_text(json.dumps(allrows, indent=1))


failed = check_limits() if args.only != 'perf' else False
if args.only in (None, 'cases', 'mutants'):
    cases, expect = judged_cases()
    if args.only in (None, 'cases'):
        failed |= run_cases(cases, expect)
    if args.only in (None, 'mutants'):
        failed |= run_mutants(cases, expect)
if args.only in (None, 'perf'):
    run_perf()
sys.exit(1 if failed else 0)
