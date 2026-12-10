"""LMAP-BG runner: generated cases (boundaries + random) judged by Node on the text helpers of
src/backend/migrate/work-rules.ts at Lair 7afd7290 (with src/backend/common-rules.ts), hand Rust and Pruv compared on
rs/rust and rs/llvm; mutants of root.pruv; small perf cells (M 8 KB / L 2 MB) against hand.
usage: run.py [--only cases|mutants|perf|hand] [--seed N] [--random N] [--rounds M,L] [--sizes M,L] [--lair-copy DIR]"""
import os
import sys
sys.dont_write_bytecode = True
import argparse, hashlib, importlib.util, json, random, re, shutil, subprocess
from pathlib import Path
HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
LAIR = Path(os.environ.get('LAIR_REPO', str(Path.home() / 'Projects/lair')))
LAIR_COMMIT = '7afd7290'
EDIT_FILE = 'src/backend/migrate/work-rules.ts'
EDIT_SHA256 = '347b92367d8cff069b1f37f6ba9252df83201a2b73076ef696981677e32a92e5'
COMMON_FILE = 'src/backend/common-rules.ts'
COMMON_SHA256 = 'b4e6b234e4d4a7ba265fc99ab8ac44491025b9b2ba89dce633a828e25e100e80'
spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
c = importlib.util.module_from_spec(spec); spec.loader.exec_module(c)

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['cases', 'mutants', 'perf', 'hand'], help='hand: judge hand Rust only (no compiler)')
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
COMMON_EDITS = [
    (r"const RULES_START = /^<!--\s*lair:rules:start\s+v1\s+hash=([a-f\d]{12})\b.*-->\s*$/;",
     rf"const RULES_START = /^<!--{WS}*lair:rules:start{WS}+v1{WS}+hash=([a-f\d]{{12}})\b.*-->{WS}*$/;"),
    ("if (lines[j].trim() === RULES_END)", "if (atrim(lines[j]) === RULES_END)"),
    ("if (lines[0]?.trim() !== '---')", "if (atrim(lines[0]) !== '---')"),
    ("if (lines[i].trim() === '---')", "if (atrim(lines[i]) === '---')"),
    ("a.block.startText.trim() !== b.block.startText.trim()", "atrim(a.block.startText) !== atrim(b.block.startText)"),
]
EDIT_EDITS = [
    ("const flat = (text: string): string => text.replace(/\\r\\n?/g, '\\n').trim();",
     "const flat = (text: string): string => atrim(text.replace(/\\r\\n?/g, '\\n'));"),
    ("body.trim() !== ''", "atrim(body) !== ''"),
    ("if (before.trim() === '')", "if (atrim(before) === '')"),
    (r"/<!--\s*lair:rules:start/", rf"/<!--{WS}*lair:rules:start/"),
    ("[...body.trim().slice(", "[...atrim(body).slice("),
]
# The judged lines of work-rules.ts (1-based), each asserted against the file at LAIR_COMMIT.
EDIT_LINES = [28, 78] + list(range(83, 147))
EDIT_FIRST = {28: 'const EXCERPT_LIMIT = 200;', 78: 'const LINE_BREAK = /\\r\\n|\\n|\\r/;',
              83: 'function newlineOf(text: string): string {',
              146: "const excerptOf = (body: string): string => [...body.trim().slice(0, EXCERPT_LIMIT * 2)].slice(0, EXCERPT_LIMIT).join('');"}
EXPORTS = ('export { newlineOf, lineCount, flat, contains, commentOf, bodyOf, appendPiece, blockLinesOf, replaceWithLink, '
           'keepBlockOnly, hasMarker, excerptOf };\n')


def source(rel, sha):
    if args.lair_copy:
        text = (Path(args.lair_copy) / rel).read_text()
    else:
        text = subprocess.run(['git', '-C', str(LAIR), 'show', f'{LAIR_COMMIT}:{rel}'], capture_output=True,
                              text=True, check=True).stdout
    assert hashlib.sha256(text.encode()).hexdigest() == sha, f'Lair source changed: {rel}'
    return text.split('\n')


def lair_copy():
    """common.ts / common-spec.ts: lines 6-108 of common-rules.ts (as LMAP-AB). edit.ts: EDIT_LINES of work-rules.ts
    importing common.ts; spec.ts: the same with EDIT_EDITS importing common-spec.ts."""
    cl = source(COMMON_FILE, COMMON_SHA256)
    assert cl[2] == "import { createHash } from 'node:crypto';", cl[2]
    assert cl[3] == "import { wire, WireError, type WireText } from '../shared/i18n/wire';", cl[3]
    assert cl[107] == '}' and cl[108] == '', cl[107:]
    cbody = '\n'.join(cl[5:108]) + '\n'
    dst = WORK / 'lair'
    if dst.exists():
        shutil.rmtree(dst)
    dst.mkdir()
    chead = cl[2] + '\ntype WireText = string;\n' + STUBS
    (dst / 'common.ts').write_text(chead + cbody)
    sbody = cbody
    for old, new in COMMON_EDITS:
        assert sbody.count(old) == 1, old
        sbody = sbody.replace(old, new)
    assert '.trim()' not in sbody and '\\s' not in sbody
    (dst / 'common-spec.ts').write_text(chead + ATRIM + sbody)

    el = source(EDIT_FILE, EDIT_SHA256)
    assert el[15] == "import { COMMON_RULES_LIMIT, RULES_END, findBlock, normalizeBody, removeBlock } from '../common-rules';", el[15]
    for n, want in EDIT_FIRST.items():
        assert el[n - 1] == want, (n, el[n - 1])
    assert el[146] == '' and el[147].startswith('/** '), el[146:148]
    ebody = '\n'.join(el[n - 1] for n in EDIT_LINES) + '\n'
    imp = "import { RULES_END, findBlock, normalizeBody } from './{}';\n"
    (dst / 'edit.ts').write_text(imp.replace('{}', 'common.ts') + ebody + EXPORTS)
    sbody = ebody
    for old, new in EDIT_EDITS:
        assert sbody.count(old) == 1, old
        sbody = sbody.replace(old, new)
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
    return cases


def harness_line(cs):
    return ' '.join([cs['p'], cs['a'] or '~', cs['b'] or '~', cs['d'] or '~', '1' if cs['f'] else '0'])


# ---------------------------------------------------------------- build
def short(err):
    if isinstance(err, list) and err:
        e = err[0]
        return f"{e.get('code')}: {e.get('file')}:{e.get('line')}: {str(e.get('message', ''))[:200]}"
    return str(err)[-400:]


STUB = ''.join(f'pub fn {sig} {{ unreachable!() }}\n' for sig in [
    'newline_crlf(_: &str) -> bool', 'line_count(_: &str) -> i64', 'flat(_: &str) -> String',
    'contains(_: &str, _: &str) -> bool', 'comment_of(_: &str) -> Option<String>', 'body_of(_: &str) -> String',
    'append_piece(_: &str, _: bool, _: &str, _: &str) -> String', 'block_lines_of(_: &str) -> Vec<String>',
    'replace_with_link(_: &str, _: &str) -> String', 'keep_block_only(_: &str) -> String',
    'has_marker(_: &str) -> bool', 'excerpt_of(_: &str) -> String', 'hidden_count(_: &str) -> i64'])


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
    ('lf_every', '} else if i == from || i > next {', '} else {'),
    ('crlf_tie', 'return crlf > lf;', 'return crlf >= lf;'),
    ('count_cut1', 'if len(text) >= 2 && text[len(text) - 2] == 13 && text[len(text) - 1] == 10 {', 'if false {'),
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


# ---------------------------------------------------------------- perf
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
        print(f'\nrs/{backend} perf (median ns; rounds {args.rounds}; ratio = Pruv / hand; allocs per round)')
        for (lane, n), j in sorted(rows.items(), key=lambda kv: (kv[0][1], kv[0][0])):
            if lane.endswith('_pruv'):
                h = rows[(lane[:-5] + '_hand', n)]
                ok = 'ok' if j['check'] == h['check'] else 'CHECK DIFFERS'
                print(f"  {lane[:-5]:<9} bytes={j['bytes']:<9} pruv {j['median_ns']:>11} hand {h['median_ns']:>11} "
                      f"ratio {j['median_ns'] / max(h['median_ns'], 1):6.3f} allocs {j['allocs_per_round']}/{h['allocs_per_round']} {ok}")


failed = False
if args.only in (None, 'cases', 'mutants', 'hand'):
    cases, expect = judged_cases()
    if args.only in (None, 'cases', 'hand'):
        failed |= run_cases(cases, expect)
    if args.only in (None, 'mutants'):
        failed |= run_mutants(cases, expect)
if args.only in (None, 'perf'):
    run_perf()
sys.exit(1 if failed else 0)
