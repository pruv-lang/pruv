"""LMAP-ACI runner: generated cases (boundaries + random) judged by Node on the Lair source at dc75b4738, hand Rust
and Pruv compared on rs/rust and rs/llvm; mutants of root.pruv; a structure check over fns and types; a perf smoke
(M 100 KB / L 5 MB / L1 diffs, WM / WL patch paths): time, allocations, peak heap and max RSS against hand.
usage: run.py [--only cases|mutants|structure|perf] [--seed N] [--random N] [--rounds N] [--lair-copy DIR]"""
import sys
sys.dont_write_bytecode = True
import argparse, hashlib, importlib.util, json, os, random, re, shutil, subprocess
from pathlib import Path
HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
LAIR = Path(os.environ.get('LAIR_REPO', str(Path.home() / 'Projects/lair')))
LAIR_COMMIT = 'dc75b4738'
SRC = 'src/backend/unified-diff.ts'
spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
c = importlib.util.module_from_spec(spec); spec.loader.exec_module(c)

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['cases', 'mutants', 'structure', 'perf'])
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=3000)
ap.add_argument('--rounds', type=int, default=9)
ap.add_argument('--sizes', default='100000,5000000', help='perf bytes for the M and L cells')
ap.add_argument('--mutants', help='only these mutants (comma list)')
ap.add_argument('--lair-copy', help=f'a folder holding {SRC} at LAIR_COMMIT (lanes without the Lair repo)')
args = ap.parse_args()

WORK.mkdir(exist_ok=True)
g, run = c.configure(WORK)
ROOT, MANIFEST, HAND = HERE / 'root.pruv', HERE / 'pruv.json', HERE / 'hand/unidiff.rs'
# The judged lines of SRC at LAIR_COMMIT: (first line, last line, sha256 of the lines joined by '\n'). The range is the
# whole file, asserted by number and hash, so a different file cannot pass.
RANGES = [(1, 93, 'bcb6f98f069ab39d138b30fc75d336d4790dff716ba583e51a643347cecd2616')]
# spec.ts: the port's rule. KD-1: trimming and the non-space class are ASCII 9..13 and 32. Generic token swaps, each
# with its count asserted; the prelude is host glue.
WS = '\\t\\n\\v\\f\\r '
SPEC_PRELUDE = f"const ASCII_ENDS = /^[{WS}]+|[{WS}]+$/g;\n"
SPEC_SWAPS = [('.trim()', ".replace(ASCII_ENDS, '')", 3), ('\\S', f'[^{WS}]', 2)]


def source_text():
    if args.lair_copy:
        return (Path(args.lair_copy) / SRC).read_text()
    return subprocess.run(['git', '-C', str(LAIR), 'show', f'{LAIR_COMMIT}:{SRC}'], capture_output=True, text=True,
                          check=True).stdout


def lair_copy():
    dst = WORK / 'lair'
    if dst.exists():
        shutil.rmtree(dst)
    dst.mkdir()
    lines = source_text().split('\n')
    for a, b, h in RANGES:
        assert len(lines) == b + 1 and lines[b] == '', 'line count'
        assert hashlib.sha256('\n'.join(lines[a - 1:b]).encode()).hexdigest() == h, (a, b)
        print(f'source: lines {a}-{b} of {SRC} match {LAIR_COMMIT} (number, hash)')
    s = '\n'.join(lines) + 'export { stripPrefix };\n'
    (dst / 'lair.ts').write_text(s)
    t = s
    for old, new, n in SPEC_SWAPS:
        assert t.count(old) == n, (old, t.count(old))
        t = t.replace(old, new)
    assert '.trim()' not in t and '\\S' not in t and '\\s' not in t, 'every KD-1 site is swapped'
    (dst / 'spec.ts').write_text(SPEC_PRELUDE + t)
    return dst


# ---------------------------------------------------------------- cases
def hx(s):
    return s.encode('utf-8').hex()


PATHS = ['src/a.ts', 'b.txt', 'a/b', 'dir with space/f.c', 'ä/한.rs', '😀.md', 'x\\y.ts', '/dev/null', 'dev/null',
         'a/', 'b/x', '\u00a0p', 'p\u3000', 'tab\tname', 'same', 'Same']
TAILS = ['', '\t2026-12-04 10:00:00.000 +0900', '\r', ' ', '\t', '\u00a0', '\u2028', '\t\u2028x\tz', '\u3000',
         '\x0b', '\x0c', '\u0085']


def file_block(r):
    """one git-ish file section, with random deviations"""
    p = r.choice(PATHS)
    q = p if r.random() < 0.8 else r.choice(PATHS)
    out = []
    kind = r.random()
    if r.random() < 0.85:
        out.append(f'diff --git {r.choice(["a/", "", "b/"])}{p} {r.choice(["b/", "", "a/"])}{q}{r.choice(TAILS)}')
    if kind < 0.15:
        out.append('new file mode 100644')
    elif kind < 0.25:
        out.append('deleted file mode 100644')
    elif kind < 0.35:
        out.append('similarity index 90%')
        out.append('rename from ' + r.choice(['', ' ', '\t']) + p + r.choice(TAILS))
        out.append('rename to ' + r.choice(['', ' ']) + q + r.choice(TAILS))
    if r.random() < 0.5:
        out.append('index 1234567..89abcde 100644')
    if r.random() < 0.85:
        frm = '/dev/null' if kind < 0.15 and r.random() < 0.9 else r.choice(['a/', '', 'b/']) + p
        to = '/dev/null' if 0.15 <= kind < 0.25 and r.random() < 0.9 else r.choice(['b/', '', 'a/']) + q
        out.append(f'--- {frm}{r.choice(TAILS)}')
        out.append(f'+++ {to}{r.choice(TAILS)}')
    for _ in range(r.randint(0, 3)):
        out += hunk(r)
    return out


def hunk(r):
    old, new = r.randint(0, 5), r.randint(0, 5)
    body = []
    o, n = old, new
    while o > 0 or n > 0:
        x = r.random()
        if x < 0.3 and n > 0:
            body.append('+' + r.choice(['x', '++ b/evil', '+', '', 'diff --git a/q b/q']))
            n -= 1
        elif x < 0.6 and o > 0:
            body.append('-' + r.choice(['y', '-- a/evil', '-', '']))
            o -= 1
        elif x < 0.7:
            body.append(r.choice(['\\ No newline at end of file', '\\']))
        elif o > 0 and n > 0:
            body.append(r.choice([' ctx', '', 'ctx', '@@ -1 +1 @@']))
            o -= 1
            n -= 1
        else:
            break
    if r.random() < 0.2:       # counts that do not match the body (short / long)
        old += r.choice([-2, -1, 1, 3])
        new += r.choice([-1, 2])
    oc = '' if r.random() < 0.2 else f',{max(old, 0)}'
    nc = '' if r.random() < 0.2 else f',{max(new, 0)}'
    return [f'@@ -{r.randint(0, 99)}{oc} +{r.randint(0, 99)}{nc} @@{r.choice(["", " fn x()", "x"])}'] + body


PIECES = ['diff --git a/x b/x', 'diff --git a/x  b/x', 'diff --git ', 'diff --git a b c', 'diff --git a\u00a0b c',
          '--- a/x', '+++ b/x', '--- /dev/null', '+++ /dev/null', '---', '+++', '--- ', '+++ ', '@@ -1 +1 @@',
          '@@ -1,2 +1,0 @@', '@@ -0,0 +1,3 @@', '@@ -a +1 @@', '@@ -1, +1 @@', '@@ -1,1 +1,1 @@@', '@@ -1 +1@@',
          '@@ -１ +1 @@', '@@ -1,99999999999999999999 +1 @@', '@@ -1,9007199254740993 +1,9007199254740991 @@',
          '+a', '-b', ' c', '\\ x', '', '\r', 'new file mode', 'deleted file mode', 'rename from a', 'rename to b',
          'rename from \u00a0z\u00a0', 'rename to \u3000y', 'new file mode 1', 'index 1..2']


def rand_diff(r):
    if r.random() < 0.6:
        lines = []
        for _ in range(r.randint(1, 4)):
            lines += file_block(r)
    else:
        lines = [r.choice(PIECES) for _ in range(r.randint(1, 16))]
    s = '\n'.join(lines)
    if r.random() < 0.6:
        s += '\n'
    if r.random() < 0.1:
        s = s.replace('\n', '\r\n')
    return s


LIMITS = [100, 0, 1, 2, -1, -2, -100, 1000, 3]

PINNED = [
    '', '\n', 'x', 'diff --git a/x b/x', 'diff --git a/x b/x\n', 'diff --git a/x b/x\r\n--- a/x\r\n+++ b/x\r\n@@ -1 +1 @@\r\n-a\r\n+b\r\n',
    # header pairing: same path, rename, unrelated ---/+++ pair after a header
    'diff --git a/x b/x\n--- a/x\n+++ b/x\n@@ -1,2 +1,2 @@\n-a\n+b\n c\n',
    'diff --git a/x b/x\n--- a/y\n+++ b/y\n@@ -1 +1 @@\n-a\n+b\n',
    'diff --git a/o b/n\nsimilarity index 100%\nrename from o\nrename to n\n',
    'diff --git a/o b/n\nrename from o\nrename to n\n--- a/o\n+++ b/n\n@@ -1 +1 @@\n-a\n+b\n',
    'diff --git a/o b/n\nrename from o\nrename to n\ndiff --git a/z b/z\n--- a/z\n+++ b/z\n@@ -1 +0,0 @@\n-a\n',
    # /dev/null both ways, and both sides
    'diff --git a/n b/n\nnew file mode 100644\n--- /dev/null\n+++ b/n\n@@ -0,0 +1,2 @@\n+a\n+b\n',
    'diff --git a/d b/d\ndeleted file mode 100644\n--- a/d\n+++ /dev/null\n@@ -1 +0,0 @@\n-a\n',
    '--- /dev/null\n+++ /dev/null\n@@ -1 +1 @@\n-a\n+b\n',
    'diff --git /dev/null /dev/null\n--- /dev/null\n+++ /dev/null\n',
    # headerless diffs, hunks with no file, ---/+++ inside a hunk
    '--- a/x\n+++ b/x\n@@ -1,3 +1,3 @@\n--- a/q\n+++ b/q\n c\n',
    '@@ -1 +1 @@\n-a\n+b\n', '@@ -1,2 +1 @@\n-a\n-b\n+c\n@@ -5 +5 @@\n+d\n',
    '--- a/x\n+++ b/x\n--- a/x\n+++ b/x\n@@ -1 +1 @@\n+a\n',
    # counts: missing, zero, short, long, huge (> 2^53 digits, saturating), leading zeros
    '--- a/x\n+++ b/x\n@@ -1,0 +1,0 @@\n+a\n-b\n',
    '--- a/x\n+++ b/x\n@@ -1,1 +1,1 @@\n+a\n+b\n-c\n-d\n',
    '--- a/x\n+++ b/x\n@@ -1,99999999999999999999999 +1,1 @@\n+a\n-b\n c\n--- a/y\n+++ b/y\n',
    '--- a/x\n+++ b/x\n@@ -1,9007199254740993 +1,9007199254740992 @@\n-b\n',
    '--- a/x\n+++ b/x\n@@ -1,007 +1,0002 @@\n-a\n+b\n',
    '--- a/x\n+++ b/x\n@@ -1 +1 @@\n\\ No newline at end of file\n-a\n\\ No newline at end of file\n+b\n',
    # duplicates merge (kind override only by a non-modified kind), dedupe across headers
    'diff --git a/x b/x\nnew file mode 1\n--- /dev/null\n+++ b/x\n@@ -0,0 +1 @@\n+a\ndiff --git a/x b/x\n--- a/x\n+++ b/x\n@@ -1 +1,2 @@\n a\n+b\n',
    'diff --git a/x b/x\n--- a/x\n+++ b/x\n@@ -1 +1 @@\n-a\n+b\ndiff --git a/x b/x\ndeleted file mode 1\n--- a/x\n+++ /dev/null\n@@ -1 +0,0 @@\n-b\n',
    # whitespace: trim and \S by ASCII (KD-1), tabs + timestamps, NBSP / U+2028 / U+3000 / VT / FF
    '--- a/x\t2026-01-01\n+++ b/x\t2026-01-01\n@@ -1 +1 @@\n-a\n+b\n',
    '--- a/x\u2028y\tz\n+++ b/x\u2028y\tz\n', '--- \u00a0a/x\u00a0\n+++ \u00a0b/x\u00a0\n',
    'diff --git a/x\u00a0b b/x\u00a0b\n', 'diff --git a/x b/x\u3000\n', 'diff --git a/x b/x\x0b\n',
    'diff --git a/x\x0cy b/z\n', 'diff --git a/x b/y z\n', 'diff --git  a/x b/x\n', 'diff --git a/x b/\n',
    'diff --git a/x b/y\nrename from \u00a0o\u00a0\nrename to \u3000n\u3000\n', 'diff --git a/x b/y\nrename from\nrename to\n',
    'rename from x\nnew file mode\n@@ -1 +1 @@\nrename to y\n',
    '--- a/x\n+++ b/x\n@@ -1 +1 @x\n-a\n+b\n@@ -1 +1 @\n-c\n@@ -1 +1 @@x\n-d\n',
    '--- a\u0085\n+++ b\u0085\n', '--- \t\n+++ \t\n', '--- a/\n+++ b/\n@@ -1 +1 @@\n+x\n',
]


# Fixed boundary cases (LMAPWXWY-T1), counted apart from the pinned and random ones: (diff, limits).
THREE = ''.join(f'--- a/f{k}\n+++ b/f{k}\n@@ -1 +1 @@\n-a\n+b\n' for k in range(3))
FIXED_S = [
    ('', [100]), ('\n', [100]),
    # one count runs out while the other is left, and then a line of the finished side still comes
    ('--- a/x\n+++ b/x\n@@ -1,1 +1,3 @@\n-a\n-b\n+c\n+d\n+e\n+f\n--- a/y\n+++ b/y\n', [100]),
    ('--- a/x\n+++ b/x\n@@ -1,3 +1,1 @@\n+a\n+b\n-c\n-d\n-e\n-f\n--- a/y\n+++ b/y\n', [100]),
    ('--- a/x\n+++ b/x\n@@ -1,0 +1,0 @@\n--- a/y\n+++ b/y\n', [100]),
    (THREE, [3, 2, -3]),
    # the same path three times: modified, added (overrides), modified (keeps)
    ('diff --git a/x b/x\n@@ -1 +1 @@\n-a\n+b\ndiff --git a/x b/x\nnew file mode 1\n@@ -0,0 +1 @@\n+c\n'
     'diff --git a/x b/x\n@@ -1 +1 @@\n-d\n+e\n', [100]),
]
FIXED_W = [
    ([], ['/r/a.ts'], ['/r']), (['a.ts'], [], ['/r']), (['a.ts'], ['/r/a.ts'], []),
    (['a.ts'], ['/q/a.ts', '/r/a.ts'], ['/r']),
]


def gen_cases():
    r = random.Random(args.seed)
    cases = []
    for d, limits in FIXED_S:
        for lim in limits:
            cases.append({'p': 'S', 'd': hx(d), 'limit': lim})
    for paths, patched, roots in FIXED_W:
        cases.append({'p': 'W', 'paths': [hx(x) for x in paths], 'patched': [hx(x) for x in patched],
                      'roots': [hx(x) for x in roots]})
    print(f'fixed cases: {len(cases)}')
    for i, d in enumerate(PINNED):
        for lim in LIMITS:
            cases.append({'p': 'S', 'd': hx(d), 'limit': lim})
    # many files: limits and dropped on long lists
    many = ''.join(f'--- a/f{k}\n+++ b/f{k}\n@@ -1 +1 @@\n-a\n+b\n' for k in range(150))
    for lim in LIMITS + [149, 150, 151, -149, -150, -151]:
        cases.append({'p': 'S', 'd': hx(many), 'limit': lim})
    for _ in range(args.random):
        cases.append({'p': 'S', 'd': hx(rand_diff(r)), 'limit': r.choice(LIMITS)})
    # stripPrefix
    xs = ['', ' ', 'a/', 'b/', 'c/x', 'a/x', 'b/a/x', ' a/x ', '\ta/x\t', 'a/x\tstamp', 'x\ty\tz', '/dev/null',
          ' /dev/null ', '/dev/null\t2026', '/dev/nul', '/dev/null/', 'a//dev/null', '\u00a0a/x', 'a/x\u00a0',
          '\u3000a/x', 'a/x\u2028y\tz', 'a/x\u2029\tz', 'a/x\ry\tz', 'a/x\ny\tz', '\x0ba/x\x0c', 'A/x', 'a\\x',
          '😀\t', '\t', 'a/\t', '\u0085a/x', 'b/한\t글', 'a/x\ty\u2029z\tw', 'a/x\ty\u2028z\tw', 'a/x\ty\rz\tw']
    for _ in range(300):
        xs.append(''.join(r.choice(['a/', 'b/', '/dev/null', ' ', '\t', '\u00a0', '\u2028', '\r', '\n', 'x', '한', '😀',
                                    '\x0b', '\u3000', '/']) for _ in range(r.randint(0, 6))))
    for t in xs:
        cases.append({'p': 'X', 't': hx(t)})
    # withPatchPaths
    W = [
        (['a.ts'], [], []), ([], ['/r/a.ts'], []), (['a.ts', 'b.ts'], ['/r/b.ts', '/r/a.ts'], []),
        (['a.ts'], ['/r/a.ts', '/r/a.ts'], []), (['a.ts'], ['a.ts'], []), (['a.ts'], ['/a.ts'], ['']),
        (['a.ts'], ['/x/a.ts', '/r/a.ts'], ['/r']), (['a.ts'], ['/x/a.ts', '/r/a.ts'], ['/q']),
        (['a.ts', 'a.ts'], ['/x/a.ts', '/r/a.ts'], ['/r']), (['s\\a.ts'], ['C:\\r\\s\\a.ts'], []),
        (['s\\a.ts'], ['C:\\x\\s\\a.ts', 'C:\\r\\s\\a.ts'], ['C:\\r']), (['s/a.ts'], ['C:\\r\\s\\a.ts'], []),
        # UTF-16 length order: '😀' is 2 units / 4 bytes, 'é' 1 unit / 2 bytes, 'abc' 3 / 3
        (['😀', 'éé', 'abc', 'abcd'], ['/r/éé', '/r/😀', '/r/abc', '/r/abcd'], []),
        (['b/😀', 'xéé', 'a/😀'], ['/r/b/😀', '/r/xéé', '/r/a/😀', '/q/xéé'], ['/q']),
        (['x', 'a/x'], ['/r/a/x', '/r/b/x'], []), (['a/x', 'x'], ['/r/a/x', '/r/x'], ['/r']),
        (['x'], ['/r/x', '/s/x', '/t/x'], ['/s', '/t']), (['x'], ['//x'], ['/']), (['x'], ['/x'], ['']),
        ([''], ['/r/', '/r'], []), ([''], ['/'], ['']), (['x'], ['x', '/x'], []), (['/x'], ['//x'], ['']),
        (['x'], ['\\x'], ['']), (['x'], ['\\x', '/x'], ['']), (['x'], ['/r\\x', '/s/x'], ['/r']),
    ]
    pool = ['a', 'b', 'x/y', 'x\\y', '😀', 'é', '', 'a/b', 'b/a']
    for _ in range(400):
        paths = [r.choice(pool) + r.choice(['', '.ts', '/c']) for _ in range(r.randint(0, 5))]
        patched = [r.choice(['/r/', '/s/', 'C:\\r\\', '/r/a/', '', '/']) + r.choice(paths + pool) for _ in range(r.randint(0, 6))]
        roots = r.sample(['/r', '/s', 'C:\\r', '/r/a', '', '/'], r.randint(0, 3))
        W.append((paths, patched, roots))
    for paths, patched, roots in W:
        cases.append({'p': 'W', 'paths': [hx(x) for x in paths], 'patched': [hx(x) for x in patched],
                      'roots': [hx(x) for x in roots]})
    return cases


def lst(items):
    return ','.join('k' + h for h in items) or '-'


def harness_line(cs):
    if cs['p'] == 'S':
        return f"S {cs['limit']} {cs['d'] or '-'}"
    if cs['p'] == 'X':
        return f"X - {cs['t'] or '-'}"
    return f"W {lst(cs['paths'])} {lst(cs['patched'])} {lst(cs['roots'])}"


def manifest(root):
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
        extra, err = g.build_llvm_objects(sol['ll'], 'unidiff', str(out))
        if err:
            raise RuntimeError(err)
    harness = out / 'main.rs'
    harness.write_text((HERE / 'harness.rs').read_text().replace('@SOL@', sol['rs']).replace('@HAND@', str(HAND)))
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
    p = subprocess.run([str(exe), 'cases', str(WORK / 'cases.txt')], capture_output=True, text=True, timeout=900)
    if p.returncode:
        return None, p.stderr[-500:]
    got = p.stdout.split('\n')[:-1]
    assert len(got) == len(cases)
    diffs, kd = [], []
    for cs, e, line in zip(cases, expect, got):
        h, s = line.split('\t')
        ts, want = e.split('\t')
        if ts != want:                    # only KD-1 makes the spec column differ (judge.mjs)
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
        by, kinds, total = {}, {}, {}
        for cs in cases:
            total[cs['p']] = total.get(cs['p'], 0) + 1
        for _, cs, _, _ in diffs:
            by[cs['p']] = by.get(cs['p'], 0) + 1
        for k in kd:
            kinds[k] = kinds.get(k, 0) + 1
        print(f'rs/{backend}: {len(cases)} cases {total}, {len(diffs)} unexplained differences {by}; KD-1 judged by '
              f'spec: {len(kd)} {kinds}')
        for d in diffs[:12]:
            print('  DIFF', str(d)[:500])
        failed |= bool(diffs)
    return failed


# ---------------------------------------------------------------- mutants (string edits of root.pruv)
MUTANTS = [
    ('ws_no_vt', 'return c == 32 || (c >= 9 && c <= 13);', 'return c == 32 || (c >= 10 && c <= 13);'),
    ('tab_cut_cr', 'if s[k] == 10 || s[k] == 13 {', 'if s[k] == 10 {'),
    ('tab_cut_2029', '(s[k + 2] == 168 || s[k + 2] == 169)', '(s[k + 2] == 168)'),
    ('dev_null_eq', 'return string_eq(p, "/dev/null");', 'return string_eq(p, "/dev/nulx");'),
    # equivalent (EQUIVALENT below): kept to show the two dead / unobservable pieces
    ('dev_null_kept', 'if hi - lo == 9 && has_at(s, lo, hi, "/dev/null") {', 'if hi - lo == 8 && has_at(s, lo, hi, "/dev/null") {'),
    ('prefix_b', '|| has_at(s, lo, hi, "b/")', '|| has_at(s, lo, hi, "c/")'),
    ('utf16_astral', '    if c >= 240 {\n      units = units + 2;', '    if c >= 240 {\n      units = units + 1;'),
    ('sort_unstable', '!(vec_get::<usize>(lens, vec_get::<usize>(src, i)) < vec_get', '!(vec_get::<usize>(lens, vec_get::<usize>(src, i)) <= vec_get'),
    ('root_first', '            found = u;\n            break;', '            found = u;'),
    ('root_cut', 'if u[cut] != 47 && u[cut] != 92 {', 'if u[cut] != 47 {'),
    ('no_dedupe', 'if set_insert::<ref str>(inout seen, t) {', 'if set_insert::<ref str>(inout seen, t) || true {'),
    ('git_one_space', 'if p == from || b - p <= 1 || s[p] != 32 {', 'if p == from || b - p <= 1 {'),
    ('hunk_backslash', '} else if a < b && diff[a] == 92 {\n      } else {', '} else {'),
    ('count_default', '  let mut old: usize = 1;', '  let mut old: usize = 0;'),
    ('hunk_trailer', 'if !has_at(s, e, b, " @@") {', 'if !has_at(s, e, b, " @") {'),
    ('pair_same', ' || names(from, vec_get::<Entry>(entries, w)) {', ' {'),
    ('merge_kind', 'if e.kind != Kind::Modified {', 'if e.kind != Kind::Added {'),
    ('slice_neg', '      keep = total - back;', '      keep = total;'),
    ('rename_trim', 'let lo: usize = trim_lo(diff, a + 12, b);', 'let lo: usize = a + 12;'),
    ('merge_first_slot', 'match vec_at_mut::<FileChange>(inout merged, i64(j)) {', 'match vec_at_mut::<FileChange>(inout merged, 0) {'),
    ('limit_neg_dropped', 'dropped = total + usize(-limit);', 'dropped = total;'),
]

# Mutants that cannot change a result (README "equivalent mutants"): stripPrefix's `/dev/null` early return is dead
# (`/dev/null` starts with neither `a/` nor `b/`); and the sort key's unit is unobservable: two paths compete for a
# patch path only when one slashed path is a `/`-suffix of the other (or they are equal), so any length that grows
# with a proper suffix (UTF-16 units, code points, bytes) gives the same order between competitors.
EQUIVALENT = {'dev_null_kept', 'utf16_astral'}


def mutant_filter():
    return set(args.mutants.split(',')) if args.mutants else None


def run_mutants(cases, expect):
    mdir = WORK / 'mutants'
    mdir.mkdir(exist_ok=True)
    results = []
    src = ROOT.read_text()
    only = mutant_filter()
    for name, old, new in MUTANTS:
        assert src.count(old) == 1, name
        if only and name not in only:
            continue
        d = mdir / name
        d.mkdir(exist_ok=True)
        (d / 'root.pruv').write_text(src.replace(old, new))
        exe, err = build('rust', f'mut_{name}', d / 'root.pruv')
        if err:
            code = err[0].get('code') if isinstance(err, list) and err else str(err)[:60]
            status = f'rejected ({code})'
        else:
            res, rerr = compare(exe, cases, expect, lanes=('pruv',))
            status = 'detected (runner failed)' if rerr else f'detected ({len(res[0])} cases)' if res[0] else \
                'equivalent (survived as expected)' if name in EQUIVALENT else 'SURVIVED'
        results.append({'mutant': name, 'status': status})
        print(f'mutant {name}: {status}', flush=True)
    (WORK / 'mutants.json').write_text(json.dumps(results, indent=1))
    return any(r['status'] == 'SURVIVED' for r in results)


# ---------------------------------------------------------------- perf
def max_rss(cmd):
    """max resident set of one child process, in bytes"""
    p = subprocess.Popen(cmd, stdout=subprocess.DEVNULL)
    _, status, usage = os.wait4(p.pid, 0)
    p.returncode = status
    if status:
        raise RuntimeError(f'rss run failed: {cmd}')
    return usage.ru_maxrss * (1 if sys.platform == 'darwin' else 1024)


def run_perf():
    m, l = args.sizes.split(',')
    for _, backend in c.PAIRS:
        exe, err = build(backend, f'rs_{backend}')
        if err:
            print(f'rs/{backend}: compile/verify failed: {err}'); continue
        p = subprocess.run([str(exe), 'perf', str(args.rounds), m, l], capture_output=True, text=True, timeout=3600)
        if p.returncode:
            print(f'rs/{backend}: perf failed {p.stderr[-500:]}'); continue
        rows = {}
        for line in p.stdout.splitlines():
            j = json.loads(line)
            rows[(j['cell'], j['lane'])] = j
        print(f'\nrs/{backend} perf (median ns over {args.rounds} alternating rounds; every pair is Pruv / hand)')
        for cell in ('M', 'L', 'L1', 'WM', 'WL'):
            s, h = rows[(cell, 'pruv')], rows[(cell, 'hand')]
            rss = {lane: max_rss([str(exe), 'rss', cell, lane, str(args.rounds), m, l]) for lane in ('pruv', 'hand')}
            print(f"  {cell:<3} ns {s['median_ns']:>12} / {h['median_ns']:>12} = {s['median_ns'] / max(h['median_ns'], 1):6.3f}"
                  f"  allocs {s['allocs']}/{h['allocs']}  peak {s['peak']}/{h['peak']} = {s['peak'] / max(h['peak'], 1):.3f}"
                  f"  rss {rss['pruv']}/{rss['hand']} = {rss['pruv'] / rss['hand']:.3f}"
                  f"{'' if s['check'] == h['check'] else '  CHECK MISMATCH'}")


# ---------------------------------------------------------------- structure
def check_structure():
    """root.pruv against the hand: the same fns and the same types (structs / enums with their member names) in file
    order, and per fn the same count of loops, vector reservations and pushes."""
    hand = re.sub(r'//[^\n]*', '', HAND.read_text())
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
        m = re.search(rf'^([ \t]*)(?:pub )?fn {name}\b', src, re.M)
        return src[m.start():src.index(f'\n{m.group(1)}}}\n', m.start())]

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
        h = tuple(len(re.findall(p, body(hand, name))) for p in (r'\bwhile |\bloop \{', r'Vec::with_capacity\(', r'\.push\('))
        r = tuple(len(re.findall(p, body(root, name))) for p in (r'\bwhile ', r'vec_reserve::', r'vec_push::'))
        if h != r:
            diffs += 1
            print(f'  {name}: hand loops/reservations/pushes {h}, root {r}')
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
