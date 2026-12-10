"""LMAP-BG runner: generated cases (boundaries + random) judged by Node on the text helpers of
src/backend/migrate/work-rules.ts at Lair dc75b4738 (with src/backend/common-rules.ts), hand Rust and Pruv compared on
rs/rust and rs/llvm; mutants of root.pruv; small perf cells (M 8 KB / L 2 MB) against hand.
usage: run.py [--only cases|mutants|structure|perf|hand] [--seed N] [--random N] [--rounds M,L] [--sizes M,L] [--lair-copy DIR]"""
import os
import sys
sys.dont_write_bytecode = True
import argparse, hashlib, importlib.util, json, random, re, shutil, subprocess
from pathlib import Path
HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
LAIR = Path(os.environ.get('LAIR_REPO', str(Path.home() / 'Projects/lair')))
LAIR_COMMIT = 'dc75b4738'
EDIT_FILE = 'src/backend/migrate/work-rules.ts'
EDIT_SHA256 = '347b92367d8cff069b1f37f6ba9252df83201a2b73076ef696981677e32a92e5'
COMMON_FILE = 'src/backend/common-rules.ts'
COMMON_SHA256 = 'b4e6b234e4d4a7ba265fc99ab8ac44491025b9b2ba89dce633a828e25e100e80'
spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
c = importlib.util.module_from_spec(spec); spec.loader.exec_module(c)

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['cases', 'mutants', 'structure', 'perf', 'hand'], help='hand: judge hand Rust only (no compiler)')
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=3000)
ap.add_argument('--rounds', default='501,21', help='perf rounds for the M and L cells')
ap.add_argument('--sizes', default='8192,2097152', help='perf rule file bytes for the M and L cells')
ap.add_argument('--lair-copy', help=f'a folder holding {EDIT_FILE} and {COMMON_FILE} at {LAIR_COMMIT}')
args = ap.parse_args()

WORK.mkdir(exist_ok=True)
g, run = c.configure(WORK)

# Known differences (README.md): KD-1, JS `\s` / `trim()` read Unicode spaces (U+00A0, U+FEFF, U+2028, ...); the port
# reads ASCII spaces. A case where TS and the spec judge differ and the port gives the spec answer is KD-1.


# ---------------------------------------------------------------- the judge's Lair copy (LMAP-O form)
STUBS = ("const wire = (key) => key;\n"
         "class WireError extends Error { constructor(wire, message) { super(message); this.wire = wire; } }\n")
ATRIM = "const atrim = (s) => s.replace(/^[\\t\\n\\v\\f\\r ]+|[\\t\\n\\v\\f\\r ]+$/g, '');\n"
WS = r'[\t\n\v\f\r ]'
# The Lair ranges read at LAIR_COMMIT: (first line, last line, sha256 of the lines joined by '\n'), 1-based. Each is
# asserted by number and hash, so a different file cannot pass. The first range of each file is its import lines
# (checked, not judged).
COMMON_RANGES = [
    (3, 4, 'f549cc749806c47902f76125b8766930c81ba270b3bbaeb8bf7ce15ce2a4c236'),      # imports
    (6, 108, 'fe93e1baf75f8204b715ce680159904c26da076f0eb339c5735a4a83c96c3611'),    # judged
]
EDIT_RANGES = [
    (16, 16, 'ff20a096e61a732c8b609ad51bada5e3a21babb89a7fdb9220e8917dab11805a'),    # import
    (28, 28, 'cadd566c31a4ba2cc8f356dcc0ceaa9ef82d0a1ecff215d6c24ae24d058e0367'),    # judged
    (78, 78, '9daaad15904cfef4d55b479e2566e786ed0d974377e3913e14f58fb143113998'),    # judged
    (83, 146, '9fa40f8fc8d48a984d483f29c77b79d2bdab52880dc359a1851318aa0c1883d8'),   # judged
]
# spec edits (KD-1), made on the loaded text: `\s` inside the regex literal that reads the start marker becomes the
# ASCII class, and every `<receiver>.trim()` / `<receiver>?.trim()` becomes `atrim(<receiver>)`.
MARKER_REGEX = re.compile(r'/\^?<!--\\s[^\n]*?lair:rules:start[^\n]*?/(?=[;.)])')


def receiver_start(s, end):
    """The start of the member / call / index chain that ends at s[end]."""
    j = end
    while j > 0 and s[j - 3:j] != '...':
        ch = s[j - 1]
        if ch in ')]':
            opener, depth = '(' if ch == ')' else '[', 0
            while True:
                j -= 1
                depth += (s[j] == ch) - (s[j] == opener)
                if depth == 0:
                    break
        elif ch.isalnum() or ch in '_.?':
            j -= 1
        else:
            break
    return j


def spec_edit(body, regexes, trims):
    """The judged text with the KD-1 edits; the number of edited regex literals and trim calls is asserted."""
    body, n = MARKER_REGEX.subn(lambda m: m.group(0).replace('\\s', WS), body)
    assert n == regexes, ('regex literals', n)
    hits = 0
    while True:
        m = re.search(r'\??\.trim\(\)', body)
        if not m:
            break
        j = receiver_start(body, m.start())
        body = body[:j] + f'atrim({body[j:m.start()]})' + body[m.end():]
        hits += 1
    assert hits == trims, ('trim calls', hits)
    return body


EXPORTS = ('export { newlineOf, lineCount, flat, contains, commentOf, bodyOf, appendPiece, blockLinesOf, replaceWithLink, '
           'keepBlockOnly, hasMarker, excerptOf };\n')


def source(rel, sha, ranges):
    """The lines of a Lair file at LAIR_COMMIT, with the whole file and every range asserted by hash."""
    if args.lair_copy:
        text = (Path(args.lair_copy) / rel).read_text()
    else:
        text = subprocess.run(['git', '-C', str(LAIR), 'show', f'{LAIR_COMMIT}:{rel}'], capture_output=True,
                              text=True, check=True).stdout
    assert hashlib.sha256(text.encode()).hexdigest() == sha, f'Lair source changed: {rel}'
    lines = text.split('\n')
    for a, b, h in ranges:
        assert hashlib.sha256('\n'.join(lines[a - 1:b]).encode()).hexdigest() == h, (rel, a, b)
    return lines


def judged(lines, ranges):
    """The judged ranges (all but the import range) as one text."""
    return ''.join('\n'.join(lines[a - 1:b]) + '\n' for a, b, _ in ranges[1:])


def lair_copy():
    """common.ts / common-spec.ts: lines 6-108 of common-rules.ts (as LMAP-AB). edit.ts: the judged ranges of
    work-rules.ts importing common.ts; spec.ts: the same with the KD-1 edits importing common-spec.ts."""
    cl = source(COMMON_FILE, COMMON_SHA256, COMMON_RANGES)
    cbody = judged(cl, COMMON_RANGES)
    dst = WORK / 'lair'
    if dst.exists():
        shutil.rmtree(dst)
    dst.mkdir()
    chead = cl[2] + '\ntype WireText = string;\n' + STUBS
    (dst / 'common.ts').write_text(chead + cbody)
    sbody = spec_edit(cbody, 1, 5)
    assert '.trim()' not in sbody and '\\s' not in sbody
    (dst / 'common-spec.ts').write_text(chead + ATRIM + sbody)

    el = source(EDIT_FILE, EDIT_SHA256, EDIT_RANGES)
    ebody = judged(el, EDIT_RANGES)
    imp = "import { RULES_END, findBlock, normalizeBody } from './{}';\n"
    (dst / 'edit.ts').write_text(imp.replace('{}', 'common.ts') + ebody + EXPORTS)
    sbody = spec_edit(ebody, 1, 4)
    # AT_REFERENCE (line 144) is copied but not judged; every judged `\s` / `trim()` is edited.
    assert '.trim()' not in sbody and '\\s' not in sbody.replace(el[143], '')
    (dst / 'spec.ts').write_text(imp.replace('{}', 'common-spec.ts') + ATRIM + sbody + EXPORTS)
    return dst


# ---------------------------------------------------------------- cases
END = '<!-- lair:rules:end -->'


def normalize(b):
    return re.sub(r'\r\n?', '\n', b).rstrip('\n')


def marker(h):
    return f'<!-- lair:rules:start v1 hash={h} — managed by Lair shared rules -->'


H = '0123456789ab'
START_NEAR = [marker(H), f'<!--lair:rules:start v1 hash={H}-->', f'<!--\tlair:rules:start\tv1\thash={H}\t-->\t',
              f' <!-- lair:rules:start v1 hash={H} -->', f'<!-- lair:rules:start v1 hash={H}0 -->',
              f'<!-- lair:rules:start v2 hash={H} -->', f'<!-- lair:rules:start v1 hash={H} -->',
              f'<!-- lair:rules:start v1 hash={H} -->　', '<!-- lair:rules:start', '<!--lair:rules:start',
              '<!-- lair:rules:start', '<!--﻿lair:rules:start x', 'x <!--  lair:rules:start y']
END_NEAR = [END, '  ' + END + '  ', '\t' + END, END + 'x', '﻿' + END, END + ' ', '<!-- lair:rules:end-->']
PLAIN = ['', '', '', ' ', '\t', '  \t', 'a', 'rule one', '- keep it short', '한글 줄', '---', 'title: x', ' ',
         '　', '😀', '﻿', 'x y', '​', 'a‏b', '⁠', '⁤⁥', '⁦⁩⁪',
         '‪‮ ', '\U000e0000\U000e007f\U000e0080', ' ‐', '-->', '<!--', '<!-- x -->']
NL = ['\n', '\r\n', '\r']


def join(r, lines, uniform):
    nl = r.choice(NL)
    out = []
    for k, ln in enumerate(lines):
        if k:
            out.append(nl if uniform else r.choice(NL))
        out.append(ln)
    return ''.join(out)


def body_lines(r):
    return [r.choice(PLAIN) if r.random() < 0.6 else r.choice(['x', 'y z', 'rule ' + str(r.randint(0, 9))])
            for _ in range(r.randint(0, 5))]


def block_lines(r):
    body = body_lines(r)
    start = marker(H) if r.random() < 0.6 else r.choice(START_NEAR)
    end = END if r.random() < 0.7 else r.choice(END_NEAR)
    return [start] + body + [end]


def text_lines(r):
    lines = []
    if r.random() < 0.2:
        lines += ['---', 'title: x', '---']
    for _ in range(r.randint(0, 4)):
        lines.append(r.choice(PLAIN))
    nb = r.choices([0, 1, 2], [0.3, 0.55, 0.15])[0]
    for _ in range(nb):
        at = r.randint(0, len(lines))
        lines[at:at] = block_lines(r)
    for _ in range(r.randint(0, 2)):
        k = r.random()
        item = r.choice(START_NEAR) if k < 0.3 else r.choice(END_NEAR) if k < 0.5 else r.choice(PLAIN)
        lines.insert(r.randint(0, len(lines)), item)
    for _ in range(r.choices([0, 1, 2, 3], [0.5, 0.25, 0.15, 0.1])[0]):
        lines.append('')
    return lines


def text(r):
    t = join(r, text_lines(r), r.random() < 0.6)
    if r.random() < 0.15:
        t = r.choice(['﻿', ' ', '\n', '\r\n', ' ', '\t\n']) + t
    if r.random() < 0.2:
        t += r.choice(['\n', '\r\n', '\r', '\n\r', '\r\r\n', ' ', ' ', '\n\n\n', '\r\n\n'])
    return t


def piece(r):
    b = join(r, body_lines(r), r.random() < 0.5)
    if r.random() < 0.4:
        b = ''.join(r.choice([' \n', '\t\r\n', '\n', '\r', '  \t\n', ' x\n', ' \n'])
                    for _ in range(r.randint(1, 3))) + b
    if r.random() < 0.4:
        b += ''.join(r.choice(NL + ['\r\n\r', '\n\r', ' ']) for _ in range(r.randint(1, 3)))
    return b


FROMS = ['', 'CLAUDE.md', 'docs/rules.md', 'a-->b', '-->', '-->x', '--', '->', '- ->', 'a\nb', 'a\rb', '\r\n',
         'x\n', 'a -- > b', '한/규칙.md', ' ', ' ', 'a--->', '<!--', '--!>', '-- >']
LINKS = ['', 'See @AGENTS.md', '@AGENTS.md', 'x\r\ny', ' ', '한 줄', '﻿x']
LONG = ['a' * 199 + '😀' + 'b', '😀' * 199 + 'ab', '😀' * 199 + 'a😀', '😀' * 200 + 'x', '😀' * 201,
        'a' * 200, 'a' * 201, ' ' * 5 + '한' * 300 + ' ', ' ' + 'x' * 250, 'x' * 198 + '\U000e0001' * 3,
        '\n\n' + 'é' * 230 + '\r\n']


def gen_cases():
    r = random.Random(args.seed)
    cases = []
    add = lambda p, a, b='', d='', f=False: cases.append(
        {'p': p, 'a': a.encode().hex(), 'b': b.encode().hex(), 'd': d.encode().hex(), 'f': f})
    fixed = ['', '﻿', '\n', '\r', '\r\n', '\n\n', '\n\n\n', 'a\n\n\nb', '\r\n\n', '\n\r\n', '\r\r', '\r\n\r\n',
             '\n\r', '﻿\n', 'a', 'a\n', 'a\r', 'a\r\n', 'a\r\r\n', 'a\n\r', '\na', ' ', '\t \n', ' ',
             'a\n\nb\r\n\r\nc\r\n', '\r\n\r\n\n', '\n\n\r\n\r\n\r\n', 'x\n\n\n\n\r\n\r\n']
    for s in START_NEAR:
        for e in END_NEAR[:4]:
            for nl in NL:
                fixed.append(nl.join([s, 'body', e]))
                fixed.append(nl.join(['pre', s, '', e, '', 'post']))
        fixed.append(s)
    for nl in NL:
        good = [marker(H), 'one', '', 'two', '', END]
        fixed += [nl.join(good), nl.join(good + ['']), '﻿' + nl.join(good), '﻿' + nl.join(['x'] + good),
                  nl.join(good + good), nl.join(good[:-1]), nl.join(['x'] + good + ['', 'y'])]
    for t in fixed + LONG + PLAIN:
        for p in 'NCTBLOHXZ':
            add(p, t)
        add('M', t)
        add('W', t, r.choice(LINKS))
        add('K', t, t)
        add('P', t, r.choice(FROMS), piece(r), r.random() < 0.7)
    for fr in FROMS:
        add('M', fr)
        for f in (False, True):
            add('P', 'a\n', fr, 'x', f)
            add('P', '', fr, '', f)
    for t in ['', 'a', 'a\n', 'a\n\n', 'a\r\n\r\n', 'a\n\r', 'a\r\r', 'a\r\n\n\r\n', ' \n', ' ', 'a ', 'x\r\ny\r\n']:
        for pc in ['', '\n', ' \n\t\nx', 'x\r\ny', '\n \n', 'a\n\n', ' \nx', ' x\ny']:
            add('P', t, 'f.md', pc, True)
            add('P', t, '', pc, False)
    for h, b in [('abc', 'b'), ('abc', ' b '), ('a\r\nb', 'a\nb'), ('a\rb', 'a\nb'), ('ab', ''), ('ab', ' \n'),
                 ('ab', ' '), ('a b', ' b'), ('', 'x'), ('x', 'xx'), ('aaab', 'aab'), ('한글', '글'),
                 ('a\nb', 'a\r\nb\r\n'), (' x ', 'x'), (' x', ' x'), ('abc', 'abcd'), ('abcabd', 'abd')]:
        add('K', h, b)
    for _ in range(args.random):
        t = text(r)
        for p in 'NCTBLOHXZ':
            add(p, t)
        add('W', t, r.choice(LINKS))
        add('P', t, r.choice(FROMS), piece(r), r.random() < 0.7)
        add('P', r.choice(['', ' ', '\n', ' ', 'a']), r.choice(FROMS), piece(r), r.random() < 0.7)
        pc = piece(r)
        add('B', pc); add('X', pc); add('Z', pc)
        # contains: a slice of the text (often a hit), a near copy, or another text
        k = r.random()
        if k < 0.5 and t:
            i = r.randrange(len(t)); j = r.randint(i, len(t))
            add('K', t, t[i:j])
        elif k < 0.7:
            add('K', t, t.replace('\n', '\r\n'))
        else:
            add('K', t, text(r))
        add('M', r.choice(FROMS) + r.choice(FROMS))
    n = len(cases)
    fixed_cases(add)
    print(f'cases: {n} generated + {len(cases) - n} fixed', flush=True)
    return cases


def fixed_cases(add):
    """Boundaries the generator rarely makes (counted apart from the generated cases)."""
    every = 'NCTBLOHXZ'
    start, thirteen = marker(H), f'<!-- lair:rules:start v1 hash={H}c -->'
    texts = ['', '\ufeff', '\r', '\n', 'a\r\nb\rc\nd\r\n',
             f'{start}\nbody\n', f'{start}\na\n{END}\n{start}\nb\n{END}\n', f'{start}\n{start}\n{END}\n',
             f'{thirteen}\nbody\n{END}\n', f'{start}\n{END}\n', f'{start}\n\n\n{END}']
    for t in texts:
        for p in every:
            add(p, t)
        add('W', t, 'See @AGENTS.md')
    for before in ['a', 'a\n', 'a\n\n', 'a\r\n', 'a\r\n\r\n']:
        for fr, has in [('', False), ('', True), ('docs/rules.md', True)]:
            add('P', before, fr, 'x\ny', has)
    for t in ['a' * 199 + '\U0001f600', 'a' * 200 + '\U0001f600']:
        add('X', t)
    for t in ['\ufeff', '\u2028']:
        add('Z', t)


def harness_line(cs):
    return ' '.join([cs['p'], cs['a'] or '~', cs['b'] or '~', cs['d'] or '~', '1' if cs['f'] else '0'])


# ---------------------------------------------------------------- build
def short(err):
    if isinstance(err, list) and err:
        e = err[0]
        return f"{e.get('code')}: {e.get('file')}:{e.get('line')}: {str(e.get('message', ''))[:200]}"
    return str(err)[-400:]


STUB = ''.join(f'pub fn {sig} {{ unreachable!() }}\n' for sig in [
    'newline_crlf(_: &str) -> bool', 'line_count(_: &str) -> usize', 'flat(_: &str) -> String',
    'contains(_: &str, _: &str) -> bool', 'comment_of(_: &str) -> Option<String>', 'body_of(_: &str) -> String',
    'append_piece(_: &str, _: &Option<String>, _: &str) -> String', 'block_lines_of(_: &str) -> Vec<String>',
    'replace_with_link(_: &str, _: &str) -> String', 'keep_block_only(_: &str) -> String',
    'has_marker(_: &str) -> bool', 'excerpt_of(_: &str) -> String', 'hidden_count(_: &str) -> usize'])


def build(backend, tag=None, src=None):
    """Compile root.pruv for one back end and link one runner. If the back end rejects the root, every Pruv cell
    waits and the reason is returned."""
    out = WORK / (tag or f'rs_{backend}')
    out.mkdir(exist_ok=True)
    src = src or HERE / 'root.pruv'
    flags = ['--manifest', str(Path(src).with_name('pruv.json'))]
    built = g.compile_pruv('rs', str(src), str(out), backend, flags) if args.only != 'hand' else {'rc': 1, 'errors': 'hand only'}
    extra, wait, sol = [], None, None
    if built['rc']:
        wait = built['errors'] or built['stderr']
    else:
        sol = built['rs']
        if built['ll']:
            extra, err = g.build_llvm_objects(built['ll'], 'ruleedit', str(out))
            if err:
                wait, sol, extra = err, None, []
    stub = out / 'stub.rs'
    stub.write_text(STUB)
    hsrc = ((HERE / 'harness.rs').read_text().replace('@SOL@', sol or str(stub))
            .replace('@HAVE@', 'true' if sol else 'false').replace('@HAND@', str(HERE / 'hand/ruleedit.rs'))
            .replace('@LLVM_OUT@', 'impl Out for sol::pruv_owned::PruvText { fn b(&self) -> &[u8] '
                     '{ self.as_slice() } }' if sol and built['ll'] else ''))
    harness = out / 'main.rs'
    harness.write_text(hsrc)
    exe = out / 'runner'
    p = subprocess.run([g.RUSTC, '-O', '--edition', '2021', str(harness), '-o', str(exe), *extra],
                       capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-3000:])
    return exe, wait


def judged_cases():
    cases = gen_cases()
    (WORK / 'cases.json').write_text(json.dumps(cases))
    lair = lair_copy()
    p = subprocess.run(['node', str(HERE / 'judge.mjs'), str(lair), str(WORK / 'cases.json')], capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-2000:])
    expect = p.stdout.splitlines()
    assert len(expect) == len(cases)
    (WORK / 'cases.txt').write_text('\n'.join(harness_line(cs) for cs in cases) + '\n')
    return cases, expect


def compare(exe, cases, expect, lanes=('hand', 'pruv')):
    p = subprocess.run([str(exe), 'cases', str(WORK / 'cases.txt')], capture_output=True, text=True, timeout=900)
    if p.returncode:
        return None, p.stderr[-800:]
    got = p.stdout.splitlines()
    diffs, kd, waits = [], {}, 0
    for cs, e, line in zip(cases, expect, got):
        ts, sp = e.split('|')
        h, s = line.split('|')
        res = {'hand': h, 'pruv': s}
        if s == 'wait':
            waits += 1
        for lane in lanes:
            if lane == 'pruv' and s == 'wait':
                continue
            if res[lane] == ts:
                continue
            if res[lane] == sp and ts != sp:
                kd[f'KD-1 {lane}'] = kd.get(f'KD-1 {lane}', 0) + 1
                continue
            diffs.append((lane, cs['p'], bytes.fromhex(cs['a']).decode()[:80], bytes.fromhex(cs['b']).decode()[:40],
                          bytes.fromhex(cs['d']).decode()[:40], cs['f'], ts[:100], res[lane][:100]))
    return (diffs, kd, waits), None


def run_cases(cases, expect):
    failed = False
    for _, backend in (c.PAIRS[:1] if args.only == 'hand' else c.PAIRS):
        exe, wait = build(backend)
        if wait:
            print(f'rs/{backend}: root.pruv waits (gap): {short(wait)}')
        res, err = compare(exe, cases, expect)
        if err:
            print(f'rs/{backend}: runner failed: {err}'); failed = True; continue
        diffs, kd, nwait = res
        by = {}
        for d in diffs:
            by[d[0] + ' ' + d[1]] = by.get(d[0] + ' ' + d[1], 0) + 1
        print(f'rs/{backend}: {len(cases)} cases ({nwait} waiting), {len(diffs)} unexplained differences {by}; '
              f'known differences judged by spec: {kd}', flush=True)
        for d in diffs[:8]:
            print('  DIFF', d)
        failed |= bool(diffs)
    return failed


# ---------------------------------------------------------------- mutants (q_mutants style: string edits)
MUTANTS = [
    ('lf_every', '} else if i == 0 || i > next {', '} else {'),
    ('crlf_tie', 'return crlf > lf;', 'return crlf >= lf;'),
    ('count_cut1', 'if end >= 2 && text[end - 2] == 13 && text[end - 1] == 10 {', 'if false {'),
    ('flat_cr', 'if i + 1 < z && text[i + 1] == 10 {', 'if false {'),
    ('blank_skip', 'if is_blank(body) {', 'if len(body) == 0 {'),
    ('comment_arrow', 'from[i + 1] == 45 && from[i + 2] == 62', 'from[i + 1] == 45'),
    ('lead_tab', 'if body[q] == 32 || body[q] == 9 {', 'if body[q] == 32 {'),
    ('pad_two', 'while k < 2', 'while k < 1'),
    ('block_bom', 'if s == 0 {', 'if false {'),
    ('start_ws', 'while p < len(text) && is_space(text[p])', 'while false'),
    ('hidden_feff', 'text[i + 1] == 187 && text[i + 2] == 191', 'text[i + 1] == 187 && text[i + 2] == 190'),
    ('hidden_tag', '(text[i + 2] == 128 || text[i + 2] == 129)', 'text[i + 2] == 128'),
    ('excerpt_cut', 'points < EXCERPT_LIMIT', 'points <= EXCERPT_LIMIT'),
    # the shapes of the re-port: the enum variant and the Option
    # (`Nested` returned as `Multiple` would be equivalent: no export tells the non-`Found` variants apart.)
    ('nested_ignored', 'Some(x) => { return BlockFind::Nested; }', 'Some(x) => {}'),
    ('from_empty_none', 'if comment_ok(f) {\n        push_comment(inout out, f);',
     'if len(f) > 0 && comment_ok(f) {\n        push_comment(inout out, f);'),
]


def run_mutants(cases, expect):
    mdir = WORK / 'mutants'
    mdir.mkdir(exist_ok=True)
    (mdir / 'pruv.json').write_text((HERE / 'pruv.json').read_text())
    results = []
    for name, old, new in MUTANTS:
        src = (HERE / 'root.pruv').read_text()
        assert src.count(old) == 1, (name, src.count(old))
        (mdir / 'root.pruv').write_text(src.replace(old, new))
        exe, wait = build('rust', tag=f'mut_{name}', src=mdir / 'root.pruv')
        if wait:
            status = f'rejected ({short(wait)[:70]})'
        else:
            res, rerr = compare(exe, cases, expect, lanes=('pruv',))
            status = 'detected (runner failed)' if rerr else f'detected ({len(res[0])} cases)' if res[0] else 'SURVIVED'
        results.append({'mutant': name, 'status': status})
        print(f'mutant {name}: {status}', flush=True)
    (WORK / 'mutants.json').write_text(json.dumps(results, indent=1))
    return any(r['status'] == 'SURVIVED' for r in results)


# ---------------------------------------------------------------- structure
def run_structure():
    """root.pruv against the hand: the same types (member names) and fns in file order and, per fn, the same count of
    loops, capacity reservations and pushes. One listed difference: the hand's `find_byte` is a memchr wrapper, a
    builtin in Pruv."""
    hand = re.sub(r'//[^\n]*', '', (HERE / 'hand/ruleedit.rs').read_text())
    root = re.sub(r'(?m)^\s*//[^\n]*', '', (HERE / 'root.pruv').read_text())

    def fns(src):
        return re.findall(r'^(?:pub )?fn (\w+)', src, re.M)

    def types(src):
        out = []
        for kind, name, body in re.findall(r'^(?:pub )?(struct|enum) (\w+) \{(.*?)^\}', src, re.M | re.S):
            body = re.sub(r'\([^)]*\)', '', body)
            out.append((kind, name, tuple(m.strip().removeprefix('pub ').split(':')[0] for m in body.split(',') if m.strip())))
        return out

    def body(src, name):
        return re.search(rf'^(?:pub )?fn {name}\b.*?^}}', src, re.M | re.S).group(0)

    diffs = 0
    hf, rf = [f for f in fns(hand) if f != 'find_byte'], fns(root)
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
        h = tuple(len(re.findall(p, body(hand, name))) for p in
                  (r'\bwhile ', r'::with_capacity\(', r'\.push(?:_str)?\('))
        r = tuple(len(re.findall(p, body(root, name))) for p in
                  (r'\bwhile ', r'string_with_capacity\(|vec_reserve::', r'\b(?:vec_push::<\w+>|string_push_str|string_push_char)\('))
        if h != r:
            diffs += 1
            print(f'  {name}: hand loops/reservations/pushes {h}, root {r}')
    print(f'structure diff vs hand: {diffs} ({len(hf)} fns, {len(ht)} types)')
    return bool(diffs)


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
    rounds = args.rounds.split(',')
    for _, backend in c.PAIRS:
        exe, wait = build(backend)
        if wait:
            print(f'rs/{backend}: perf waits (gap)')
        rows = {}
        for n, rn in zip(args.sizes.split(','), rounds):
            p = subprocess.run([str(exe), 'perf', rn, n], capture_output=True, text=True, timeout=1800)
            if p.returncode:
                print(f'rs/{backend}: perf failed {p.stderr[-500:]}'); break
            for line in p.stdout.splitlines():
                j = json.loads(line)
                rows[(j['lane'], j['n'])] = j
        print(f'\nrs/{backend} perf, smoke (median ns; rounds {args.rounds}; ratio = Pruv / hand; Pruv/hand allocs, '
              f'peak heap bytes, max RSS KB)')
        for (lane, n), j in sorted(rows.items(), key=lambda kv: (kv[0][1], kv[0][0])):
            if lane.endswith('_pruv'):
                h = rows[(lane[:-5] + '_hand', n)]
                mp, mh = memory(exe, n, lane), memory(exe, n, lane[:-5] + '_hand')
                ok = 'ok' if j['check'] == h['check'] else 'CHECK DIFFERS'
                print(f"  {lane[:-5]:<9} bytes={j['bytes']:<9} pruv {j['median_ns']:>11} hand {h['median_ns']:>11} "
                      f"ratio {j['median_ns'] / max(h['median_ns'], 1):6.3f} allocs {mp['allocs']}/{mh['allocs']} "
                      f"heap {mp['peak_heap']}/{mh['peak_heap']} rss {mp['rss_kb']}/{mh['rss_kb']} {ok}")


if args.only == 'structure':
    sys.exit(1 if run_structure() else 0)
failed = run_structure() if args.only in (None, 'cases') else False
if args.only in (None, 'cases', 'mutants', 'hand'):
    cases, expect = judged_cases()
    if args.only in (None, 'cases', 'hand'):
        failed |= run_cases(cases, expect)
    if args.only in (None, 'mutants'):
        failed |= run_mutants(cases, expect)
if args.only in (None, 'perf'):
    run_perf()
sys.exit(1 if failed else 0)
