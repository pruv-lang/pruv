"""LMAP-AT / LMAP-ACK runner: generated cases (boundaries + random) judged by Node on the judged line ranges of the Lair
source at dc75b4738 (src/backend/git-history.ts), hand Rust and Pruv compared on rs/rust and rs/llvm; mutants of
root.pruv; a structure check; perf cells (parse_name_status M 2,000 / L 200,000 files, records M 100 KB / L 4 MB) with
time, allocations, peak heap and max RSS against hand. LAIR_REPO names the Lair checkout (default ~/Projects/lair).
usage: run.py [--only structure|cases|mutants|perf] [--seed N] [--random N] [--rounds N] [--lair-copy DIR]"""
import sys
sys.dont_write_bytecode = True
import argparse, hashlib, importlib.util, json, os, random, re, shutil, subprocess
from pathlib import Path
HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
LAIR = Path(os.environ.get('LAIR_REPO', str(Path.home() / 'Projects/lair')))
LAIR_COMMIT = 'dc75b4738'
SRC = 'src/backend/git-history.ts'
spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
c = importlib.util.module_from_spec(spec); spec.loader.exec_module(c)

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['structure', 'cases', 'mutants', 'perf'])
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=600, help='random cases per function')
ap.add_argument('--rounds', type=int, default=9)
ap.add_argument('--files', default='2000,200000', help='perf parseNameStatus files for the M and L cells')
ap.add_argument('--sizes', default='100000,4000000', help='perf records bytes for the M and L cells')
ap.add_argument('--mutants', help='only these mutants (comma list)')
ap.add_argument('--lair-copy', help=f'a folder holding {SRC} at LAIR_COMMIT (lanes without the Lair repo)')
args = ap.parse_args()

WORK.mkdir(exist_ok=True)
g, run = c.configure(WORK)
ROOT, MANIFEST, HAND = HERE / 'root.pruv', HERE / 'pruv.json', HERE / 'hand/githist.rs'

# The judged lines of SRC at LAIR_COMMIT: (first line, last line, sha256 of the lines joined by '\n'). Each range is
# asserted by number and hash, so a different file cannot pass; the rest of the file (Electron / node imports, the
# async fns, pickParent, cfg) is not loaded.
RANGES = [
    (10, 10, 'a9384611ce0db97a394204e394e0e29f1945eb92a024233bfe29cb699be01090'),     # FILES_MAX
    (15, 18, '0b6b763853d6e45bdb6b4f73b8df217edc29502ce6a376e97b41f05acc78e805'),     # OUTPUT_LIMIT, OID, FS, RS
    (38, 38, '25d912c2ffedc371fb26ed456fe36ef4a95aee136fe8e0aae8b3f0d87f533a87'),     # firstLine
    (41, 45, 'bf7f79cd9c597884e77d3216bbc4ad81ad943b94282b373885cdc05664e664c8'),     # checkedPath
    (47, 50, 'c10392e6b689d7c90b242c8ef1878425646b27a85643aa3eb3894fe16497c1dc'),     # checkedOid
    (73, 86, '1d29b79a0b076a54a4c06fa88cb1b8d2851a89beba4543a890e2915d90875199'),     # parseRefs
    (89, 93, 'd342e276f19eb082d5f9e633c9cd409bbe3571653249f69282ac6ac252885711'),     # records
    (173, 179, 'e1aef40a592a9be6dbb330e8ad37da5aec6faaf866335b5a60a130f606a783b8'),   # configKey
    (355, 357, '991e2982179150ef6384f8185cc8db3f09656596a47696ec0f7696a76023f5b3'),   # trackCounts
    (493, 512, '5983eeafa072cf0f4b5b2453128d48d4db3d0e1daec0169c83db627ad2b3fd29'),   # parseNameStatus
    (595, 609, 'ffb1c38ba8911ee651b46981fe7c3ba2771af8261202dcf04d9ccad02d436b55'),   # unquote
]
PRELUDE = """class WireError extends Error { constructor(_i18n: unknown, message: string) { super(message); } }
const wire = (key: string) => key;
"""
EXPORTS = ('export { FILES_MAX, OUTPUT_LIMIT, OID, FS, RS, firstLine, checkedPath, checkedOid, parseRefs, records, '
           'configKey, trackCounts, parseNameStatus, unquote };\n')
# spec.ts: the port's rules, as method swaps on the assembled text. KD-1 `trim()` by ASCII 9..13 and 32; KD-2
# `toLowerCase()` by ASCII; KD-3 the 300-unit cut drops a high surrogate it would leave last; KD-4 counts saturate at
# 2^53; LMAPAT-G1 bytes that are not UTF-8 give WAIT (the port's `wait`) where Lair decodes them lossily.
SPEC_PRELUDE = r"""const P = String.prototype as any;
P.trimA = function () { return this.replace(/^[\t\n\v\f\r ]+|[\t\n\v\f\r ]+$/g, ''); };
P.lowerA = function () { return this.replace(/[A-Z]/g, (ch: string) => String.fromCharCode(ch.charCodeAt(0) + 32)); };
P.cutA = function (n: number) { const t = this.slice(0, n); const u = t.charCodeAt(t.length - 1); return u >= 0xd800 && u <= 0xdbff ? t.slice(0, -1) : t; };
const S = (x: unknown) => Math.min(Number(x), 2 ** 53);
const WAIT = Symbol('wait');
(Buffer.prototype as any).utf8A = function () { try { return new TextDecoder('utf-8', { fatal: true, ignoreBOM: true }).decode(this); } catch { return WAIT; } };
"""
# (token in the judged lines, replacement, how often it occurs)
SWAPS = [
    ('.trim()', '.trimA()', 3),
    ('.toLowerCase()', '.lowerA()', 4),
    ('.slice(0, 300)', '.cutA(300)', 1),
    ('Number(', 'S(', 2),
    (".toString('utf8')", '.utf8A()', 1),
]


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
    src = source_text().split('\n')
    body, count = [], 0
    for a, b, h in RANGES:
        w = '\n'.join(src[a - 1:b])
        assert hashlib.sha256(w.encode()).hexdigest() == h, (a, b)
        body.append(w)
        count += b - a + 1
    print(f'source: {count} lines in {len(RANGES)} ranges of {SRC} match {LAIR_COMMIT} (number, hash)')
    s = PRELUDE + '\n'.join(body) + '\n' + EXPORTS
    (dst / 'lair.ts').write_text(s)
    t = s
    for old, new, n in SWAPS:
        assert t.count(old) == n, (old, t.count(old))
        t = t.replace(old, new)
    assert '.trim()' not in t and '.toLowerCase()' not in t and "toString('utf8')" not in t, 'every KD site is swapped'
    (dst / 'spec.ts').write_text(SPEC_PRELUDE + t.replace('unquote };', 'unquote, WAIT };'))
    return dst


# ---------------------------------------------------------------- cases
def hx(s):
    return s.encode('utf-8').hex()


def pick(r, pool, lo, hi, sep=''):
    return sep.join(r.choice(pool) for _ in range(r.randint(lo, hi)))


def gen_cases():
    r = random.Random(args.seed)
    cases = [{'p': 'K', 't': ''}]
    add = lambda p, t, **kw: cases.append({'p': p, 't': hx(t), **kw})

    # parseNameStatus: empty status token, a record cut mid-way, FILES_MAX reached (1999/2000/2001 files)
    ns = ['', '\0', '\0\0', '\0\0\0\0', 'M', 'M\0', 'M\0a', 'M\0a\0', 'M\0a\0\0', 'M\0\0', '\0a\0', '\0a\0\0b\0',
          'R100\0o\0n\0', 'R100\0o\0n', 'R100\0o\0', 'R100\0o', 'R100\0', 'R\0\0\0', 'R\0\0', 'C\0x\0y\0', 'C75\0x\0y',
          'C50\0x\0', 'A\0x\0D\0y\0', 'A\0x\0D\0y\0M', 'A\0x\0D\0y\0M\0', 'X\0p\0', 'a\0p\0', 'r\0o\0n\0', 'T\0p\0',
          'U\0p\0', 'Mx\0p\0', 'AD\0p\0', 'R0\0한\0😀\0', 'M\0ä/é\0D\0\u2028\0', 'R1\0o\0n\0M\0', 'M\0a\0R1\0o\0',
          'D\0a\0\0b\0', '\0\0M\0a\0', 'R\0a\0b\0C\0c\0d\0A\0e\0D\0f\0M\0g\0']
    for t in ns:
        for cut in (False, True):
            add('N', t, cut=cut)
    for n in (1999, 2000, 2001):
        big = ''.join(f'{"MADRC"[k % 5]}\0f{k}\0' + ('g\0' if k % 5 >= 3 else '') for k in range(n))
        for cut in (False, True):
            add('N', big, cut=cut)
            add('N', big[:-1], cut=cut)        # the last NUL cut off
            add('N', big[:-3], cut=cut)        # the last record cut mid-way
    toks = ['M', 'A', 'D', 'R100', 'C100', 'R', 'C', '', 'x', 'a/b', '한', '😀', ' ', 'T', 'U']
    for _ in range(args.random):
        t = pick(r, toks, 0, 12, '\0')
        if r.random() < 0.6:
            t += '\0'
        add('N', t, cut=r.random() < 0.5)

    # parseRefs: `.` rejects \n \r U+2028 U+2029 (judged), trim by ASCII (KD-1)
    rf = ['', 'HEAD', 'HEAD -> refs/heads/main', 'HEAD -> refs/heads/main, origin/main, tag: refs/tags/v1',
          'HEAD -> refs/heads/main, refs/remotes/origin/main, refs/remotes/origin/HEAD, tag: refs/tags/v1.0',
          'HEAD -> refs/heads/', 'HEAD -> refs/heads/a\nb', 'HEAD -> refs/heads/a\rb', 'HEAD -> refs/heads/a\u2028b',
          'HEAD -> refs/heads/a\u2029b', 'HEAD -> refs/heads/a\u0085b', 'HEAD -> refs/heads/\n', 'HEAD -> refs/heads/x\n',
          'HEAD -> refs/heads/x\u2028', ' HEAD -> refs/heads/x ', '\u00a0HEAD', 'HEAD\u00a0', 'HEAD\u3000', '\x0bHEAD\x0c',
          'HEAD ', ' HEAD', 'HEAD,HEAD', 'HEAD, HEAD', ', , ,', ',', ', ', 'HEAD,  refs/heads/x', 'refs/heads/',
          'refs/remotes/', 'refs/remotes/HEAD', 'refs/remotes//HEAD', 'refs/remotes/o/HEAD', 'refs/remotes/o/HEADx',
          'refs/remotes/o/head', 'tag: refs/tags/', 'tag: refs/tags/v1, tag: refs/tags/v2', 'tag:refs/tags/v1',
          'refs/tags/v1', 'refs/heads/한글, refs/heads/😀', 'HEAD -> refs/heads/a, b', 'HEAD ->refs/heads/a',
          'head -> refs/heads/a', 'grafted, HEAD', 'refs/stash', 'HEAD -> refs/heads/a, HEAD -> refs/heads/b']
    for t in rf:
        add('R', t)
    rtoks = ['HEAD', 'HEAD -> refs/heads/', 'refs/heads/', 'refs/remotes/', 'tag: refs/tags/', '/HEAD', 'main', 'o/x',
             ', ', ',', ' ', '\t', '\n', '\r', '\u2028', '\u2029', '\u00a0', '한', '😀', '\x0b', 'HEAD -> ']
    for _ in range(args.random):
        add('R', pick(r, rtoks, 0, 8))

    # records
    rc = ['', '\x1e', '\x1e\x1e', 'a', 'a\x1e', 'a\x1eb', '\na\x1e', '\n\n\na\x1e\nb\x1e', '\r\na\x1e', ' \na\x1e',
          '\n\x1e', 'a\nb\x1e', 'x\x1fy\x1fz\x1e\nq\x1f\x1e', '한\x1e😀\x1e', '\x1e\n', '\n\na\n\x1e\n']
    for t in rc:
        add('C', t)
    for _ in range(args.random):
        add('C', pick(r, ['\x1e', '\n', '\n', 'a', '\x1f', '한', '😀', '\r', ' '], 0, 14))

    # configKey: ASCII lower (KD-2); byte slices at the ASCII dots
    gk = ['', '.', '..', '...', 'a', 'A', 'Core.Editor', 'Remote.Origin.URL', 'Branch.Main.Remote',
          'Branch.Feature/X.Merge', 'branch.한글A.Remote', 'Remote.ÄÖ.URL', 'İ.X.Y', 'ΣΑΣ', 'K.ẞ', 'A.B.C.D',
          '.A.B', 'A.B.', 'A..B', 'USER.NAME', 'x.😀Y.Z', 'ǅ.Ab.Cd', 'K\u212a.X.Y']
    for t in gk:
        add('G', t)
    for _ in range(args.random):
        add('G', pick(r, ['.', 'A', 'z', 'Q', 'é', 'É', '한', '😀', 'İ', 'ẞ', '-', '_'], 0, 10))

    # trackCounts: first match, huge numbers (KD-4)
    tk = ['', 'ahead 1', 'behind 2', 'ahead 3, behind 4', '[ahead 12, behind 0]', 'ahead x, ahead 5', 'ahead ',
          'ahead  5', 'ahead\t5', 'aheadahead 7', 'ahead 007', 'ahead 9007199254740991', 'ahead 9007199254740992',
          'ahead 9007199254740993', 'behind 99999999999999999999', 'ahead 123456789012345678901234567890',
          'ahead ١٢', 'ahead ５', 'gone', 'behind 1 ahead 2', 'xahead 3', 'ahead 0000000000000000000000001']
    for t in tk:
        add('T', t)
    for _ in range(args.random):
        add('T', pick(r, ['ahead ', 'behind ', '1', '9', '0', ' ', ',', 'x', '99999999'], 0, 8))

    # unquote: valid-UTF-8 outputs judged; the rest `wait` (LMAPAT-G1)
    uq = ['', '"', '""', '"""', 'a', '"a', 'a"', '"abc"', '"\\t\\n\\r\\a\\b\\f\\v\\"\\\\"', '"\\"', '"\\x"',
          '"\\303\\244"', '"\\352\\270\\200"', '"\\360\\237\\230\\200"', '"\\377"', '"\\303"', '"\\200"', '"\\400"',
          '"\\377\\377"', '"\\0"', '"\\00"', '"\\000"', '"\\0000"', '"\\12"', '"\\123"', '"\\1234"', '"\\8"',
          '"\\378"', '"\\303\\244\\303"', '"한\\t😀"', '"\\\\303"', '"\\\\"', '"\\q"', '"\\"', '"a\\"', '"\\303\\"',
          '"\\357\\273\\277x"', '"\\355\\240\\200"', '"\\300\\200"', '"\\364\\220\\200\\200"']
    for t in uq:
        add('U', t)
    for _ in range(args.random):
        add('U', '"' + pick(r, ['\\', 'a', '3', '0', '7', '4', 't', '"', 'n', '\\303', '\\244', '\\377', '\\200', '한'],
                            0, 10) + r.choice(['"', '"', '']))

    # firstLine: trim by ASCII (KD-1), the 300-unit cut (KD-3)
    fl = ['', '\n', '\n\n', ' \n\t\n', 'a', ' a ', '\n\n  a b  \nc', '\u00a0\nx', '\u3000\nx', '\x0b\x0cx\r\n',
          '\r\n\r\nx\r\n', 'x' * 300, 'x' * 301, 'x' * 299 + '😀', 'x' * 298 + '😀', 'x' * 300 + '😀', 'x' * 299 + '😀y',
          '😀' * 150, '😀' * 151, 'é' * 301, '한' * 400, ' ' * 5 + 'x' * 305, 'x' * 299 + ' ' * 3, '\u2028\nx',
          '\u0085x\u0085', 'x' * 299 + '\u00a0z']
    for t in fl:
        add('F', t)
    for _ in range(args.random):
        add('F', pick(r, ['\n', ' ', '\t', 'x' * 50, 'y' * 97, '😀', 'é', '\u00a0', '\r', '한' * 20], 0, 14))

    # checkedPath: UTF-16 length, the drive check, parts
    long = 'a' * 4096
    cp = ['', 'a', '/a', 'a/', 'a//b', './a', 'a/.', 'a/..', 'a/../b', '..a', 'a..', '.a/b.', 'a\\b', 'a\0b', 'C:',
          'C:x', 'c:/x', '1:x', 'é:x', 'a:b', ':a', 'ab:c', 'a/b/c.txt', '한글/파일', '😀', long, long + 'b',
          'a' * 4095 + 'é', 'a' * 4095 + '😀', 'a' * 4094 + '😀', '😀' * 2048, '😀' * 2049, 'é' * 4096, 'é' * 4097,
          ' ', ' /a', '.', '..', '...', 'a/.../b', 'a\u2028b']
    for t in cp:
        add('P', t)
    for _ in range(args.random):
        add('P', pick(r, ['a', '/', '.', '..', '\\', ':', 'C', '😀', 'é', ' '], 0, 8))

    # checkedOid / OID
    hexs = '0123456789abcdef'
    oo = ['', 'a' * 40, 'f' * 64, '0' * 39, '0' * 41, '0' * 63, '0' * 65, 'A' * 40, 'g' * 40, 'a' * 39 + '\n',
          'a' * 40 + '\n', '\n' + 'a' * 40, 'a' * 52, 'é' * 20, ('a' * 39) + 'é']
    for t in oo:
        add('O', t)
    for _ in range(args.random // 4):
        n = r.choice([40, 64, 39, 41, 63, 65, 0, 1])
        t = ''.join(r.choice(hexs) for _ in range(n))
        if t and r.random() < 0.3:
            k = r.randrange(n)
            t = t[:k] + r.choice('ABCDEFg\n ') + t[k + 1:]
        add('O', t)

    # fixed boundaries the lists above do not pin (LMAPWXWY-T1)
    add('R', 'refs/remotes/origin/HEAD, refs/remotes/origin/main')
    for cut in (False, True):
        add('N', 'R\0a\0', cut=cut)
    for t in ('a.', '.b', 'A.B.C'):
        add('G', t)
    return cases


def harness_line(cs):
    if cs['p'] == 'N':
        return f"N {1 if cs['cut'] else 0} {cs['t'] or '-'}"
    return f"{cs['p']} - {cs['t'] or '-'}"


def build(backend, tag, root=None):
    root = root or ROOT
    out = WORK / tag
    out.mkdir(exist_ok=True)
    man = MANIFEST
    if Path(root) != ROOT:
        man = Path(root).parent / 'pruv.json'
        man.write_text(json.dumps({**json.loads(MANIFEST.read_text()), 'root': Path(root).name}))
    sol = g.compile_pruv('rs', str(root), str(out), backend, ['--manifest', str(man)])
    if sol['rc']:
        return None, sol['errors'] or sol['stderr']
    extra = []
    if sol['ll']:
        extra, err = g.build_llvm_objects(sol['ll'], 'githist', str(out))
        if err:
            raise RuntimeError(err)
    harness = out / 'main.rs'
    harness.write_text((HERE / 'harness.rs').read_text().replace('@SOL@', sol['rs']).replace('@HAND@', str(HAND))
                       .replace('@SB@', '.as_slice()' if backend == 'llvm' else '.as_bytes()'))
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
    """the spec column is the rule; where it says `wait` (LMAPAT-G1) the hand must equal Lair's lossy text and the
    port must print `wait`"""
    p = subprocess.run([str(exe), 'cases', str(WORK / 'cases.txt')], capture_output=True, text=True, timeout=900)
    if p.returncode:
        return None, p.stderr[-500:]
    got = p.stdout.split('\n')[:-1]
    assert len(got) == len(cases)
    diffs, kd, waits = [], [], 0
    for cs, e, line in zip(cases, expect, got):
        h, s = line.split('\t')
        ts, want = e.split('\t')
        res = {'hand': h, 'pruv': s}
        if want == 'wait':
            waits += 1
            need = {'hand': ts, 'pruv': 'wait'}
        else:
            if ts != want:
                kd.append(cs['p'])
            need = {'hand': want, 'pruv': want}
        for lane in lanes:
            if res[lane] != need[lane]:
                diffs.append((lane, cs['p'], cs.get('cut'), bytes.fromhex(cs['t']).decode()[:120], need[lane][:200], res[lane][:200]))
    return (diffs, kd, waits), None


def run_cases(cases, expect):
    failed = False
    for _, backend in c.PAIRS:
        exe, err = build(backend, f'rs_{backend}')
        if err:
            print(f'rs/{backend}: compile/verify failed: {err}'); failed = True; continue
        res, err = compare(exe, cases, expect)
        if err:
            print(f'rs/{backend}: runner failed: {err}'); failed = True; continue
        diffs, kd, waits = res
        by, kinds, total = {}, {}, {}
        for cs in cases:
            total[cs['p']] = total.get(cs['p'], 0) + 1
        for d in diffs:
            by[d[1]] = by.get(d[1], 0) + 1
        for k in kd:
            kinds[k] = kinds.get(k, 0) + 1
        print(f'rs/{backend}: {len(cases)} cases {total}, {len(diffs)} unexplained differences {by}; '
              f'KD rows judged by spec: {len(kd)} {kinds}; LMAPAT-G1 wait (hand = Lair lossy): {waits}')
        for d in diffs[:12]:
            print('  DIFF', repr(d)[:600])
        failed |= bool(diffs)
    return failed


# ---------------------------------------------------------------- mutants (string edits of root.pruv)
MUTANTS = [
    ('ws_no_vt', 'return c == 32 || (c >= 9 && c <= 13);', 'return c == 32 || (c >= 10 && c <= 13);'),
    ('arrow_cr', 'return s[k] == 10 || s[k] == 13 || (s[k] == 226', 'return s[k] == 10 || (s[k] == 226'),
    ('arrow_2029', '(s[k + 2] == 168 || s[k + 2] == 169)', '(s[k + 2] == 168)'),
    ('remote_head', '&& !(hi - lo >= 5 && has_at(s, hi - 5, hi, "/HEAD"))', ''),
    ('cut_off', 'if cut && len(files) > 0 {', 'if false && len(files) > 0 {'),
    ('copy_renamed', 'old_path: Some(copy_span(out, from, fe)), kind: Kind::Renamed });',
     'old_path: Some(copy_span(out, from, fe)), kind: Kind::Modified });'),
    ('status_code', '    if e > a {\n      code = Some(out[a]);', '    if e > a + 1 {\n      code = Some(out[a]);'),
    ('pair_units', '  if c >= 240 {\n    return 2;', '  if c >= 240 {\n    return 1;'),
    ('path_bytes', 'utf16_len(value) > PATH_UNITS', 'len(value) > PATH_UNITS'),
    ('octal_top', 'is_octal(value[i + 1], 51)', 'is_octal(value[i + 1], 55)'),
    ('count_cap', '        if v < COUNT_CAP {\n          v = v * 10', '        if v < COUNT_CAP / 100 {\n          v = v * 10'),
    ('records_nl', 'while lo < e && out[lo] == 10', 'while lo < e && out[lo] == 13'),
    # `first == last` alone is equivalent (lower(a) + '.' + lower(b) is lower(a.b)); the middle must keep its case
    ('mid_lower', 'string_push_str(move out2, subview(key, i64(first), i64(last)));', 'push_lower(move out2, key, first, last);'),
    ('arrow_not_head', 'new_ref(s, lo + 19, hi, RefKind::Branch, true)', 'new_ref(s, lo + 19, hi, RefKind::Branch, false)'),
    ('track_swap', 'Track { ahead: track_count(track, "ahead "), behind: track_count(track, "behind ") }',
     'Track { ahead: track_count(track, "behind "), behind: track_count(track, "ahead ") }'),
]
EQUIVALENT = set()


def run_mutants(cases, expect):
    mdir = WORK / 'mutants'
    mdir.mkdir(exist_ok=True)
    results = []
    src = ROOT.read_text()
    only = set(args.mutants.split(',')) if args.mutants else None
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


# ---------------------------------------------------------------- perf (smoke)
def memory(exe, cell, size, lane):
    """allocations and peak heap of one call, and the max RSS (KB) of that process"""
    p = subprocess.Popen([str(exe), 'mem', cell, size, lane], stdout=subprocess.PIPE, text=True)
    out = p.stdout.read()
    _, status, usage = os.wait4(p.pid, 0)
    p.returncode = os.waitstatus_to_exitcode(status)
    assert p.returncode == 0, (cell, lane, p.returncode)
    rss = usage.ru_maxrss // 1024 if sys.platform == 'darwin' else usage.ru_maxrss
    return {**json.loads(out), 'rss_kb': rss}


def run_perf():
    nm, nl = args.files.split(',')
    bm, bl = args.sizes.split(',')
    for _, backend in c.PAIRS:
        exe, err = build(backend, f'rs_{backend}')
        if err:
            print(f'rs/{backend}: compile/verify failed: {err}'); continue
        print(f'\nrs/{backend} perf, smoke (median ns over {args.rounds} alternating rounds; ratio = Pruv / hand; Pruv/hand '
              f'allocs, peak heap bytes, max RSS KB)')
        for cell, size in (('NM', nm), ('NL', nl), ('CM', bm), ('CL', bl)):
            p = subprocess.run([str(exe), 'perf', str(args.rounds), cell, size], capture_output=True, text=True, timeout=1800)
            if p.returncode:
                print(f'  {cell}: perf failed {p.stderr[-500:]}'); continue
            j = json.loads(p.stdout)
            mp, mh = memory(exe, cell, size, 'pruv'), memory(exe, cell, size, 'hand')
            print(f"  {cell} bytes {j['bytes']:>8} pruv {j['pruv_ns']:>11} hand {j['hand_ns']:>11} "
                  f"ratio {j['pruv_ns'] / max(j['hand_ns'], 1):6.3f} allocs {mp['allocs']}/{mh['allocs']} "
                  f"heap {mp['peak_heap']}/{mh['peak_heap']} rss {mp['rss_kb']}/{mh['rss_kb']}"
                  f"{'' if j['check'] else '  CHECK MISMATCH'}")


# ---------------------------------------------------------------- structure
def check_structure():
    """root.pruv against the hand: the same fns and the same types (structs / enums with their member names) in file
    order, and per fn the same count of loops and pushes."""
    hand = re.sub(r'//[^\n]*', '', HAND.read_text())
    root = re.sub(r'(?m)^\s*//[^\n]*', '', ROOT.read_text())

    def fns(src):
        return re.findall(r'^(?:pub )?fn (\w+)', src, re.M)

    def types(src):
        out = []
        for kind, name, body in re.findall(r'^(?:pub )?(struct|enum) (\w+) \{(.*?)\}', src, re.M | re.S):
            out.append((kind, name, tuple(re.sub(r'^pub ', '', m.strip()).split(':')[0] for m in body.split(',') if m.strip())))
        return out

    def body(src, name):
        # up to the next top-level item (a one-line fn has no closing line of its own)
        m = re.search(rf'^(?:pub )?fn {name}\b', src, re.M)
        n = re.compile(r'^(?:pub )?(?:fn|struct|enum|const) ', re.M).search(src, m.end())
        return src[m.start():n.start() if n else len(src)]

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
        h = tuple(len(re.findall(p, body(hand, name))) for p in (r'\b(?:while|loop)\b', r'\.push(?:_str)?\('))
        r = tuple(len(re.findall(p, body(root, name))) for p in (r'\bwhile\b', r'vec_push::|string_push_(?:str|char)\('))
        if h != r:
            diffs += 1
            print(f'  {name}: hand loops/pushes {h}, root {r}')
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
