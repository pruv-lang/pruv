"""LMAP-DB runner: generated cases (boundaries + random) judged by Node on the Lair source at dc75b4738, hand Rust and
Pruv compared on rs/rust and rs/llvm (every entry runs on both); mutants of root.pruv; perf smoke cells (M/L) against hand.
usage: run.py [--only cases|mutants|perf] [--seed N] [--random N] [--cells CALLS:ROUNDS,..] [--lair-copy DIR]"""
import sys
sys.dont_write_bytecode = True
import argparse, hashlib, importlib.util, json, os, random, re, shutil, subprocess
from pathlib import Path
HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
LAIR = Path(os.environ.get('LAIR_REPO', str(Path.home() / 'Projects/lair')))
LAIR_COMMIT = 'dc75b4738'
SOURCE = 'src/backend/app-log.ts'
SOURCE_SHA256 = 'b36299b7c81bc2ae7e713a26af304f76cb5c726f871ff152665920b3f62e057a'
spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
c = importlib.util.module_from_spec(spec); spec.loader.exec_module(c)

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['cases', 'mutants', 'perf'])
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=3000)
ap.add_argument('--cells', default='10000:9,1000000:3', help='perf cells <calls>:<rounds> (M, L)')
ap.add_argument('--backend', choices=['rust', 'llvm'], help='perf on one backend only')
ap.add_argument('--lair-copy', help=f'a folder holding {SOURCE} at LAIR_COMMIT (lanes without the Lair repo)')
args = ap.parse_args()

WORK.mkdir(exist_ok=True)
g, run = c.configure(WORK)
ROOT, MANIFEST, HAND = HERE / 'root.pruv', HERE / 'pruv.json', HERE / 'hand/applogtext.rs'

# The whole file runs (sha256 asserted). Edits are by line number, each line checked by a sha256 prefix, so no Lair
# source line is kept here: (line, prefix, new text from the old line).
def after(extra):
    return lambda line: line + extra


LINE_EDITS = [
    # the two redaction imports become identity fns (the host redacts first)
    (6, '99ef7a88a14eb197', lambda _: 'const redact = (text: string) => ({ text });'),
    (7, '792d8daa3403c3d4', lambda _: 'const redactProviderKeys = (text: string) => text;'),
    # LogSource, unchanged: the judge's SOURCES list mirrors it
    (9, '634dfdefc2b705de', lambda line: line),
    # append records its text and throws while `probe.fail` (the real dropped path runs)
    (63, '5eb26e7e672d26d1', after("\n  probe.out.push(text);\n  if (probe.fail) throw new Error('probe: write failed');\n  return;")),
    # the stamp is `probe.at`
    (96, '330a8410b3569255', lambda _: '    const at = probe.at;'),
    # the stream object shows its state
    (136, '16766aa3913c819c', after('\n    get rest() { return rest; },\n    get oversized() { return oversized; },')),
]
EXPORTS = "export const probe = { at: '', out: [] as string[], fail: false };\nexport { MAX_LINE, readEnd };\n"
# spec.ts: the port's rule (README KD-1): the 2000-unit cut never keeps a lone high surrogate. (line, prefix, old, new)
SPEC_EDITS = [
    (93, '9b0978aada7443e5', 'MAX_LINE)',
     'MAX_LINE - (/[\\uD800-\\uDBFF]/.test(line[MAX_LINE - 1]) ? 1 : 0))'),
]


def edit_lines(lines, edits):
    """apply [(line number, sha256 prefix, fn)] on the pinned lines"""
    out = list(lines)
    for n, prefix, fn in edits:
        assert hashlib.sha256(lines[n - 1].encode()).hexdigest().startswith(prefix), f'{SOURCE}:{n} differs'
        out[n - 1] = fn(lines[n - 1])
    return out


def source_text():
    if args.lair_copy:
        return (Path(args.lair_copy) / SOURCE).read_text()
    return subprocess.run(['git', '-C', str(LAIR), 'show', f'{LAIR_COMMIT}:{SOURCE}'], capture_output=True, text=True,
                          check=True).stdout


def lair_copy():
    """lair.ts (the file at LAIR_COMMIT + LINE_EDITS + EXPORTS), spec.ts (lair.ts + SPEC_EDITS)"""
    dst = WORK / 'lair'
    if dst.exists():
        shutil.rmtree(dst)
    dst.mkdir()
    s = source_text()
    assert hashlib.sha256(s.encode()).hexdigest() == SOURCE_SHA256, f'app-log.ts differs from {LAIR_COMMIT}'
    print(f'source: {SOURCE} at {LAIR_COMMIT} ({s.count(chr(10))} lines, sha256 match)')
    lines = s.split('\n')
    probed = edit_lines(lines, LINE_EDITS)
    (dst / 'lair.ts').write_text('\n'.join(probed) + EXPORTS)
    for n, prefix, old, new in SPEC_EDITS:
        assert hashlib.sha256(lines[n - 1].encode()).hexdigest().startswith(prefix), f'{SOURCE}:{n} differs'
        assert probed[n - 1].count(old) >= 1
        # the last occurrence on the line is the slice bound
        head, _, tail = probed[n - 1].rpartition(old)
        probed[n - 1] = head + new + tail
    (dst / 'spec.ts').write_text('\n'.join(probed) + EXPORTS)
    return dst


# ---------------------------------------------------------------- cases
def hx(s):
    return s.encode('utf-8').hex()


def recipe(chunks):
    """a text as (piece, count) runs -> `<hex>*<count>` joined by `+` (harness.rs text_of), `-` if empty"""
    chunks = [(p, k) for p, k in chunks if p and k]
    return '+'.join(f'{hx(p)}*{k}' for p, k in chunks) or '-'


def one(t):
    return recipe([(t, 1)])


E = '😀'
# the JS trimEnd set beyond ASCII, and look-alikes it does not hold (U+0085, U+200B, U+180E, U+2060)
JS_SPACE = [' ', ' ', ' ', ' ', ' ', ' ', ' ', ' ', ' ', '　', '﻿']
NOT_SPACE = ['\u0085', '​', '᠎', '⁠', '‌', '‧', '‮', '、', '﻾']
ATS = ['2026-12-05 10:11:12.345', '', 'x y', '가나', E]
# lines around MAX_LINE: units vs UTF-8 bytes: 'a' 1/1, '가' 1/3, E 2/4
LONG = [
    [('a', 1999)], [('a', 2000)], [('a', 2001)], [('a', 2100)], [('가', 2000)], [('가', 2001)], [(E, 1000)],
    [(E, 1000), ('a', 1)], [('a', 1999), (E, 1)], [('a', 1998), (E, 1)], [('a', 1997), (E, 2)], [('a', 1999), ('가', 2)],
    [('a', 2000), (' ', 5)], [('a', 2000), ('　', 3)], [('a', 1999), (' ', 1), ('b', 1)], [(E, 999), ('가', 2)],
    [('a', 2001), ('\r\n', 1), ('b', 2001)], [('가', 1999), (E, 1), ('a', 3)], [('x', 4000)], [('a', 1), (E, 1500)],
]
B_PINS = ['', '\n', '\r\n', '\n\n\n', 'a', ' a ', 'a\nb', 'a\r\nb', 'a\r\r\nb', 'a\rb', 'a\n\r\nb\n', '  \n\t\n x',
          '\r', 'a\r', ' ', 'a b', '가나 \t', E + ' ', 'x\x00', '\x00 ']
B_PINS += [f'a{sp}' for sp in JS_SPACE] + [f'{sp}a{sp}{sp}' for sp in JS_SPACE] + [sp for sp in JS_SPACE]
B_PINS += [f'a{sp}' for sp in NOT_SPACE] + [f'a{sp} ' for sp in NOT_SPACE] + ['a   ']
DIRS = ['', '/', '/a', '/a/', '/Users/x/Library/Application Support/Lair', 'rel', 'rel/x/', '/데이터/폴더', '/a b/c',
        '/x/' + E, 'C:', '/logs', '/a/logs/']
S_PINS = [
    [], [''], ['a'], ['a\n'], ['\n'], ['\n\n\n'], ['a\nb'], ['a', 'b\n', 'c'], ['a\r', '\nb'], ['a\r\n'], ['\r\n'],
    ['\r', '\n'], ['\r', '\r\n'], ['a\r\r\n'], ['a\rb\n'], ['', '\n'], ['\n', ''], ['a\n', '', '\nb'], ['x\r', 'y'],
    ['가나\n다', '라\n'], [E + '\r\n' + E], ['  x  \n'], ['\r\r\r\n'], ['\n\r'], ['a\r', '\r', '\n'],
]
S_BIG = [
    [[('a', 2000)]], [[('a', 2001)]], [[('a', 1999), (E, 1)]], [[(E, 1000)]], [[(E, 1000), ('a', 1)]], [[('가', 2001)]],
    [[('a', 1500)], [('a', 501)]], [[('a', 1500)], [('a', 500)]], [[('a', 1500)], [('b\n', 1), ('a', 2001)]],
    [[('x\n', 1), ('a', 2001)], [('\n', 1)]], [[('a', 2001), ('\r', 1)], [('\n', 1)]], [[('a', 1999), ('\r', 1)], [('\n', 1)]],
    [[('a', 700)], [('a', 700)], [('a', 700)], [('a', 700)]], [[('가', 1000)], [('가', 1001)]],
]
T_PINS = ['', 'a', 'a\nb', 'a\n', '\n', '\n\n', ' a \n b \t\n', 'a\r\nb\r\n', 'x　\ny ', '﻿a﻿\n',
          'a\u0085\nb​', '가\n나\n']
R_PINS = [
    (0, ['a\nb', '!', '!']), (1, ['a\nb', 'c', '!']), (4, ['a\nb\nc', 'd\ne', 'f']), (200, ['a\nb\nc', 'd\ne', 'f']),
    (-1, ['a', 'b', 'c']), (3, ['!', '!', '!']), (2, ['!', 'x\ny\nz', '!']), (5, ['', ' \n', 'a\n\nb\n']),
    (3, ['a\nb\nc', 'd', 'e']), (2, ['a\nb\nc', 'd', 'e']), (1, ['!', '!', 'z']), (6, ['a \nb　', '!', 'c\r\nd\r\n']),
]


def r_text(r, alpha, nmax=10):
    runs = []
    for _ in range(r.randint(0, nmax)):
        if r.random() < 0.08:
            runs.append((r.choice(['a', '가', E, ' ']), r.choice([1990, 1999, 2000, 2001, 2050, 1000, 667])))
        else:
            runs.append((''.join(r.choice(alpha) for _ in range(r.choice([1, 2, 5, 20, r.randint(0, 60)]))), 1))
    return runs


ALPHA = ['a', 'b', 'xyz', ' ', '\n', '\n', '\r', '\t', '\r\n', '\n\n', '가', E, '　', ' ', '﻿', '\v',
         ' ', '\u0085', '​', '\x0c']


# backend: over-long text is dropped up to the next line end; elsewhere it goes out as a line
S_NEW = [
    [[('a', 1500)], [('a', 600)], [('tail\nnext\n', 1)]], [[('x\n', 1), ('a', 2001), ('\ny\n', 1)]],
    [[('a\r', 1)], [('\nb\r', 1)], [('\n', 1)]], [[('a\rb\n', 1)]], [[('a\n', 1)]], [[('a', 2001)]],
    [[('a', 2001)], [], []], [[('a', 2001)], [('more', 1)], [('end\nok\n', 1)], [('z', 1)]],
    [[('a', 2001)], [('b', 2001)], [('\n', 1), ('c', 2001)], [('\nd', 1)]], [[('a', 2000), ('\r', 1)], [('\n', 1)]],
    [[('a', 2000), ('\r\n', 1)]], [[('a', 1999), ('\r\n', 1)]], [[('가', 2000), ('\n', 1), (E, 1000), ('\n', 1)]],
    [[('가', 2001), ('\n', 1), (E, 1000), ('a\n', 1)]], [[('a', 1999), (E, 1), ('\n', 1)]],
    [[(' \n\t\n', 1)]], [[('  ', 1)]], [[('a', 2001)], [('\n', 1)], [('b', 1)]],
]
D_PINS = [[3, 4, -1, -2], [-3, -4, 1, 2], [-1, 1, 1], [-2000, -1, -1, 5, 5]]
ODD = [chr(i) for i in range(32)] + ['"', '\\', '\u2028', '\u2029', '\ufeff', '']


def fixed_cases():
    """odd characters as whole texts / chunks, inside lines and at chunk ends, and the empty text"""
    out = []
    for k, c in enumerate(ODD):
        for t in (c, 'a' + c + 'b', c + 'a', 'a' + c):
            out.append({'p': 'B', 'source': k % 5, 'at': hx(ATS[0]), 'text': one(t)})
        for source in range(5):
            for chunks in ([c], ['a' + c, 'b\n'], ['a' + c + '\n', c], [c + '\n', 'x' + c], ['a', c, '\n', c]):
                out.append({'p': 'S', 'source': source, 'chunks': [one(ch) for ch in chunks]})
        out.append({'p': 'T', 'cut': 0, 'junk': '-', 'text': one('a' + c + '\n' + c)})
    return out


def gen_cases():
    r = random.Random(args.seed)
    cases = [{'p': 'C'}]
    cases += [{'p': 'P', 'dir': hx(d) or '-'} for d in DIRS]
    for k, t in enumerate(B_PINS):
        cases.append({'p': 'B', 'source': k % 5, 'at': hx(ATS[k % len(ATS)]) or '-', 'text': one(t)})
    for k, runs in enumerate(LONG):
        cases.append({'p': 'B', 'source': k % 5, 'at': hx(ATS[0]), 'text': recipe(runs)})
        cases.append({'p': 'B', 'source': 2, 'at': hx(ATS[0]), 'text': recipe([('x\r\n', 1)] + runs + [('\n y', 1)])})
    # D ops: writes of n lines, negative = the write fails
    for fails in ([1], [2], [9], [10], [99], [3, 4], [1, 1, 1], [12345], [1000000]):
        cases.append({'p': 'D', 'at': hx(ATS[0]), 'ops': [-n for n in fails] + [1, 1]})
    cases.append({'p': 'D', 'at': '-', 'ops': [-7, 1]})
    cases += [{'p': 'D', 'at': hx(ATS[0]), 'ops': ops} for ops in D_PINS]
    for source in range(5):
        cases += [{'p': 'S', 'source': source, 'chunks': [one(ch) for ch in chs]} for chs in S_PINS]
        cases += [{'p': 'S', 'source': source, 'chunks': [recipe(runs) for runs in chs]} for chs in S_BIG + S_NEW]
    for t in T_PINS:
        for cut in (0, 1):
            cases.append({'p': 'T', 'cut': cut, 'junk': hx('junk 가\n'), 'text': one(t)})
    cases += [{'p': 'R', 'count': n, 'files': [f if f == '!' else one(f) for f in fs]} for n, fs in R_PINS]
    for _ in range(args.random):
        k = r.random()
        if k < 0.35:
            cases.append({'p': 'B', 'source': r.randint(0, 4), 'at': hx(r.choice(ATS)) or '-', 'text': recipe(r_text(r, ALPHA))})
        elif k < 0.7:
            cases.append({'p': 'S', 'source': r.choice([0, 1, 1, 1, 2, 3, 4]),
                          'chunks': [recipe(r_text(r, ALPHA, 4)) for _ in range(r.randint(0, 8))]})
        elif k < 0.85:
            cases.append({'p': 'T', 'cut': r.randint(0, 1), 'junk': hx(r.choice(['j', 'junk\n', '가 ', 'x\r\n\n'])),
                          'text': recipe(r_text(r, ALPHA))})
        elif k < 0.97:
            files = [r.choice(['!', recipe(r_text(r, ALPHA, 6))]) for _ in range(3)]
            cases.append({'p': 'R', 'count': r.choice([0, 1, 2, 3, 5, 10, 50, r.randint(-3, 40)]), 'files': files})
        else:
            ops = [r.choice([-1, -1, 1]) * r.randint(1, 5000) for _ in range(r.randint(1, 5))]
            cases.append({'p': 'D', 'at': hx(r.choice(ATS)) or '-', 'ops': ops})
    fixed = fixed_cases()
    print(f'cases: {len(cases)} generated + {len(fixed)} fixed')
    return cases + fixed


def harness_line(cs):
    p = cs['p']
    if p == 'C':
        return 'C'
    if p == 'P':
        return f"P {cs['dir']}"
    if p == 'B':
        return f"B {cs['source']} {cs['at']} {cs['text']}"
    if p == 'D':
        return f"D {cs['at']} {','.join(f'{n:+d}' for n in cs['ops'])}"
    if p == 'S':
        return ' '.join(['S', str(cs['source'])] + cs['chunks'])
    if p == 'T':
        return f"T {cs['cut']} {cs['text']}"
    return ' '.join(['R', str(cs['count'])] + cs['files'])


def manifest(root):
    """pruvc wants the manifest's root to be the input file, so a copied root.pruv gets its own pruv.json."""
    root = Path(root)
    if root == ROOT:
        return MANIFEST
    m = root.parent / 'pruv.json'
    m.write_text(json.dumps({**json.loads(MANIFEST.read_text()), 'root': root.name}))
    return m


OUTIMPL = 'impl Bytes for sol::pruv_owned::PruvText { fn bytes(&self) -> &[u8] { self.as_slice() } }'


def build(backend, tag, root=None, harness_edit=None):
    """root: optional mutant root.pruv; harness_edit: optional (old, new) of harness.rs. Returns (exe, err)."""
    root = root or ROOT
    out = WORK / tag
    out.mkdir(exist_ok=True)
    sol = g.compile_pruv('rs', str(root), str(out), backend, ['--manifest', str(manifest(root))])
    if sol['rc']:
        return None, sol['errors'] or sol['stderr']
    extra = []
    if sol['ll']:
        extra, err = g.build_llvm_objects(sol['ll'], 'applogtext', str(out))
        if err:
            raise RuntimeError(err)
    harness = out / 'main.rs'
    text = (HERE / 'harness.rs').read_text()
    if harness_edit:
        assert text.count(harness_edit[0]) == 1, harness_edit[0]
        text = text.replace(*harness_edit)
    harness.write_text(text.replace('@SOL@', sol['rs']).replace('@HAND@', str(HAND))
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
    p = subprocess.run(['node', '--max-old-space-size=8192', str(HERE / 'judge.mjs'), str(lair), str(WORK / 'cases.json')],
                       capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-2000:])
    expect = p.stdout.split('\n')[:-1]
    assert len(expect) == len(cases), (len(expect), len(cases))
    (WORK / 'cases.txt').write_text('\n'.join(harness_line(cs) for cs in cases) + '\n')
    return cases, expect


def compare(exe, cases, expect, lanes=('hand', 'pruv')):
    p = subprocess.run([str(exe), 'cases', str(WORK / 'cases.txt')], capture_output=True, text=True, timeout=1800)
    if p.returncode:
        return None, p.stderr[-500:]
    got = p.stdout.split('\n')[:-1]
    assert len(got) == len(cases)
    diffs, kd = [], []
    for cs, e, line in zip(cases, expect, got):
        h, s = line.split('\t')
        ts, want = e.split('\t')
        if ts != want:
            kd.append(f"KD-1:{cs['p']}")      # the only spec edit
        res = {'hand': h, 'pruv': s}
        for lane in lanes:
            if res[lane] != want:
                diffs.append((lane, cs, want, res[lane]))
    return (diffs, kd), None


def short(cs):
    return {k: (v[:120] + '...' if isinstance(v, str) and len(v) > 120 else v) for k, v in cs.items()}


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
              f'KD judged by spec: {len(kd)} {kinds}', flush=True)
        for lane, cs, want, got in diffs[:10]:
            print('  DIFF', lane, str(short(cs))[:300], '\n    want', want[:200], '\n    got ', got[:200])
        failed |= bool(diffs)
    return failed


# ---------------------------------------------------------------- mutants (q_mutants style: string edits of root.pruv)
MUTANTS = [
    ('max_line', '  return 2000;', '  return 1999;'),
    ('file_name', 'return "lair.1.log";', 'return "lair.1.txt";'),
    ('source_push', 's = string_push_str(move s, "speech");', 's = string_push_str(move s, "speach");'),
    ('dir_slash', '} else if data_dir[len(data_dir) - 1] == 47 {', '} else if data_dir[len(data_dir) - 1] == 92 {'),
    ('ws_ascii', 'if c == 32 || (c >= 9 && c <= 13) {', 'if c == 32 || (c >= 9 && c <= 12) {'),
    ('ws_nbsp', 'bytes[end - 2] == 194 && c == 160', 'bytes[end - 2] == 194 && c == 161'),
    ('ws_range', '(c >= 128 && c <= 138)', '(c >= 128 && c <= 137)'),
    ('ws_ls', 'c == 168 || c == 169 || c == 175', 'c == 168 || c == 175'),
    ('ws_feff', 'if a == 239 && b == 187 && c == 191 {', 'if a == 239 && b == 187 && c == 190 {'),
    ('ws_3000', 'if a == 227 && b == 128 && c == 128 {', 'if a == 227 && b == 129 && c == 128 {'),
    ('cut_skip', '  if hi - lo <= max_line() {', '  if hi - lo <= 2 * max_line() {'),
    ('cut_astral', '      if n + 2 > max_line() {', '      if n + 1 > max_line() {'),
    ('cut_mark', 's = string_push_str(move s, "…");', 's = string_push_str(move s, "...");'),
    ('body_empty', '    if hi > start {\n      out = string_push_str(move out, at);',
     '    if hi >= start {\n      out = string_push_str(move out, at);'),
    ('body_sep', 'out = string_push_str(move out, "] ");', 'out = string_push_str(move out, "]  ");'),
    ('notice_text', '"줄을 쓰지 못했어.\\n"', '"줄을 쓰지 못했어\\n"'),
    ('stream_cr_first', 'let e: usize = line_end(chunk, first, backend);', 'let e: usize = first;'),
    ('stream_cr_rest', 'let e: usize = line_end(rest, usize(len(rest)), backend);', 'let e: usize = usize(len(rest));'),
    ('stream_cr_mid', 'let e: usize = line_end(t, usize(len(t)), backend);', 'let e: usize = usize(len(t));'),
    ('stream_units', '|| units(t) <= max_line();', '|| units(t) < max_line();'),
    ('stream_bytes', 'return len(t) <= i64(max_line()) || units(t) <= max_line();', 'return len(t) <= i64(max_line());'),
    ('tail_cut', '    if !(cut && start == 0) {', '    if !cut {'),
    ('merge_from', '    from = total - need;', '    from = total - need + 1;'),
    ('backend_keeps_long', 'if !backend || fits(subview(text, i64(start), i64(k))) {', 'if true {'),
    ('oversized_stays', '    if backend && over {\n      over = false;\n    } else {\n      let head',
     '    if backend && over {\n    } else {\n      let head'),
    ('backend_strips_cr', 'if !backend && hi > 0 && t[i64(hi) - 1] == 13 {', 'if hi > 0 && t[i64(hi) - 1] == 13 {'),
    ('echo_no_final_newline',
     '    if hi > start {\n      out = push_cut(move out, text, start, hi);\n      out = string_push_str(move out, "\\n");\n',
     '    if hi > start {\n      if len(out) > 0 && len(out) < TEXT_LIMIT {\n        out = string_push_str(move out, "\\n");\n'
     '      }\n      if len(out) < TEXT_LIMIT {\n        out = push_cut(move out, text, start, hi);\n      }\n'),
    ('end_skips_filter', '    if backend && over {\n      over = false;\n    } else if !backend || fits(next) {',
     '    if false {\n      over = false;\n    } else {'),
]
# The dropped counter is the host's and lives in harness.rs: the old rule (the count restarts after a failed write)
# must show in the D cases.
HARNESS_MUTANTS = [
    ('notice_reset_after_fail', 'if fail { dropped += n; }', 'if fail { dropped = n; }'),
]


def run_mutants(cases, expect):
    mdir = WORK / 'mutants'
    mdir.mkdir(exist_ok=True)
    results = []
    src = ROOT.read_text()
    todo = [(m, False) for m in MUTANTS] + [(m, True) for m in HARNESS_MUTANTS]
    for (name, old, new), in_harness in todo:
        if in_harness:
            exe, err = build('rust', f'mut_{name}', harness_edit=(old, new))
        else:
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


# ---------------------------------------------------------------- perf (smoke)
def max_rss(exe, side, lane, calls, rounds=5):
    peaks = []
    for _ in range(rounds):
        child = subprocess.Popen([str(exe), 'rss', side, lane, calls])
        _, status, usage = os.wait4(child.pid, 0)
        child.returncode = os.waitstatus_to_exitcode(status)
        assert child.returncode == 0, (side, lane, calls)
        # ru_maxrss is bytes on macOS and KiB on Linux
        peaks.append(usage.ru_maxrss // (1024 if sys.platform == 'darwin' else 1))
    return sorted(peaks)[rounds // 2]


def run_perf():
    for _, backend in c.PAIRS:
        if args.backend and backend != args.backend:
            continue
        exe, err = build(backend, f'rs_{backend}')
        if err:
            print(f'rs/{backend}: compile/verify failed: {err}'); continue
        rows = {}
        for cell in args.cells.split(','):
            calls, rounds = cell.split(':')
            p = subprocess.run([str(exe), 'perf', rounds, calls], capture_output=True, text=True, timeout=3600)
            if p.returncode:
                print(f'rs/{backend}: perf failed {p.stderr[-500:]}'); break
            for line in p.stdout.splitlines():
                j = json.loads(line)
                rows[(j['lane'], j['n'])] = j
        print(f'\nrs/{backend} perf smoke (median ns per round; ratio = Pruv / hand; allocs per round)')
        for (lane, n), j in rows.items():
            if lane.endswith('_pruv'):
                h = rows[(lane[:-5] + '_hand', n)]
                print(f"  {lane[:-5]:<5} {n:<8} pruv {j['median_ns']:>13} hand {h['median_ns']:>13} "
                      f"ratio {j['median_ns'] / max(h['median_ns'], 1):6.3f} allocs {j['allocs_per_round']}/{h['allocs_per_round']} "
                      f"peak {j['peak_bytes']}/{h['peak_bytes']} B"
                      f"{'' if j['check'] == h['check'] else '  CHECK MISMATCH'}", flush=True)
                a, b = (max_rss(exe, side, lane[:-5], n) for side in ('pruv', 'hand'))
                print(f"  {lane[:-5]:<5} {n:<8} max RSS pruv {a} hand {b} KiB ratio {a / b:6.3f}", flush=True)


def check_structure():
    """the fn names of root.pruv and the hand, in file order (same pieces, same order)"""
    pat = re.compile(r'^(?:pub )?fn (\w+)', re.M)
    pv = pat.findall(ROOT.read_text())
    # the hand's find_nl stands for the Pruv builtin find_byte(t, 10, lo, len(t)) (no fn in root.pruv)
    hd = [f for f in pat.findall(HAND.read_text()) if f != 'find_nl']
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
