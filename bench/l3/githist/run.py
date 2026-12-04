"""LMAP-AT runner: generated cases (boundaries + random) judged by Node on the judged lines of the Lair source at
b90b6c53 (src/backend/git-history.ts), hand Rust and Pruv compared on rs/rust and rs/llvm; mutants of root.pruv; a
structure check; perf cells (parseNameStatus M 2,000 / L 200,000 files, records M 100 KB / L 4 MB) against hand.
usage: run.py [--only cases|mutants|perf] [--seed N] [--random N] [--rounds N] [--lair-copy DIR]"""
import sys
sys.dont_write_bytecode = True
import argparse, importlib.util, json, random, re, shutil, subprocess
from pathlib import Path
HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
LAIR = Path('/Users/spica4345/Projects/lair')
LAIR_COMMIT = 'b90b6c53'
SRC = 'src/backend/git-history.ts'
spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
c = importlib.util.module_from_spec(spec); spec.loader.exec_module(c)

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['cases', 'mutants', 'perf'])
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

# The judged lines (line number, text at b90b6c53), copied as written and asserted one by one; the rest of the file
# (Electron / node imports, the async fns, pickParent, cfg) is not loaded.
LINES = [
    (10, 'const FILES_MAX = 2000;'),
    (15, 'const OUTPUT_LIMIT = 4 * 1024 * 1024;'),
    (16, 'const OID = /^(?:[0-9a-f]{40}|[0-9a-f]{64})$/;'),
    (17, "const FS = '\\x1f';"),
    (18, "const RS = '\\x1e';"),
    (38, "const firstLine = (text: string) => (text.split('\\n').find(line => line.trim()) ?? '').trim().slice(0, 300);"),
    (41, 'function checkedPath(value: string): string {'),
    (42, "  if (!value || value.length > 4096 || value.includes('\\0') || value.includes('\\\\') || value.startsWith('/') || /^[A-Za-z]:/.test(value)) throw new WireError(wire('wireWork.git.history.relativePathInvalid'), '폴더 안 상대 경로가 아니야.');"),
    (43, "  if (value.split('/').some(part => part === '' || part === '.' || part === '..')) throw new WireError(wire('wireWork.git.history.relativePathInvalid'), '폴더 안 상대 경로가 아니야.');"),
    (44, '  return value;'),
    (45, '}'),
    (47, "function checkedOid(value: unknown, label = '커밋', i18n: WireText = wire('wireWork.git.history.commitIdInvalid')): string {"),
    (48, "  if (typeof value !== 'string' || !OID.test(value)) throw new WireError(i18n, `${label} 번호를 확인할 수 없어.`);"),
    (49, '  return value;'),
    (50, '}'),
    (73, 'function parseRefs(decoration: string): HistoryRef[] {'),
    (74, '  const refs: HistoryRef[] = [];'),
    (75, "  for (const raw of decoration.split(', ')) {"),
    (76, '    const token = raw.trim();'),
    (77, '    if (!token) continue;'),
    (78, '    const arrow = /^HEAD -> (refs\\/heads\\/.+)$/.exec(token);'),
    (79, "    if (arrow) { refs.push({ name: arrow[1].slice('refs/heads/'.length), kind: 'branch', head: true }); continue; }"),
    (80, "    if (token === 'HEAD') { refs.push({ name: 'HEAD', kind: 'head', head: true }); continue; }"),
    (81, "    if (token.startsWith('tag: refs/tags/')) refs.push({ name: token.slice('tag: refs/tags/'.length), kind: 'tag' });"),
    (82, "    else if (token.startsWith('refs/heads/')) refs.push({ name: token.slice('refs/heads/'.length), kind: 'branch' });"),
    (83, "    else if (token.startsWith('refs/remotes/') && !token.endsWith('/HEAD')) refs.push({ name: token.slice('refs/remotes/'.length), kind: 'remote' });"),
    (84, '  }'),
    (85, '  return refs;'),
    (86, '}'),
    (89, 'function records(out: string): string[] {'),
    (90, '  const pieces = out.split(RS);'),
    (91, '  pieces.pop();'),
    (92, "  return pieces.map(piece => piece.replace(/^\\n+/, ''));"),
    (93, '}'),
    (173, 'function configKey(key: string): string {'),
    (174, "  const first = key.indexOf('.');"),
    (175, "  const last = key.lastIndexOf('.');"),
    (176, '  if (first < 0) return key.toLowerCase();'),
    (177, '  if (first === last) return key.toLowerCase();'),
    (178, '  return `${key.slice(0, first).toLowerCase()}${key.slice(first, last)}.${key.slice(last + 1).toLowerCase()}`;'),
    (179, '}'),
    (355, 'function trackCounts(track: string): { ahead: number; behind: number } {'),
    (356, '  return { ahead: Number(/ahead (\\d+)/.exec(track)?.[1] ?? 0), behind: Number(/behind (\\d+)/.exec(track)?.[1] ?? 0) };'),
    (357, '}'),
    (493, 'function parseNameStatus(out: string, cut: boolean): CommitFile[] {'),
    (494, "  const tokens = out.split('\\0');"),
    (495, "  if (tokens[tokens.length - 1] === '') tokens.pop();"),
    (496, '  const files: CommitFile[] = [];'),
    (497, '  for (let i = 0; i < tokens.length;) {'),
    (498, '    const status = tokens[i++];'),
    (499, '    const code = status[0];'),
    (500, "    if (code === 'R' || code === 'C') {"),
    (501, '      const from = tokens[i++];'),
    (502, '      const to = tokens[i++];'),
    (503, '      if (from === undefined || to === undefined) break;'),
    (504, "      files.push(code === 'R' ? { path: to, oldPath: from, kind: 'renamed' } : { path: to, kind: 'added' });"),
    (505, '    } else {'),
    (506, '      const path = tokens[i++];'),
    (507, '      if (path === undefined) break;'),
    (508, "      files.push({ path, kind: code === 'A' ? 'added' : code === 'D' ? 'deleted' : 'modified' });"),
    (509, '    }'),
    (510, '  }'),
    (511, '  return cut ? files.slice(0, -1) : files;'),
    (512, '}'),
    (595, 'function unquote(value: string): string {'),
    (596, '  if (!value.startsWith(\'"\') || !value.endsWith(\'"\')) return value;'),
    (597, '  const bytes: number[] = [];'),
    (598, "  const body = Buffer.from(value.slice(1, -1), 'utf8');"),
    (599, '  const simple: Record<string, number> = { t: 9, n: 10, r: 13, a: 7, b: 8, f: 12, v: 11, \'"\': 34, \'\\\\\': 92 };'),
    (600, '  for (let i = 0; i < body.length; i++) {'),
    (601, '    if (body[i] !== 0x5c) { bytes.push(body[i]); continue; }'),
    (602, '    const next = String.fromCharCode(body[i + 1] ?? 0);'),
    (603, '    if (next in simple) { bytes.push(simple[next]); i += 1; continue; }'),
    (604, "    const octal = /^[0-3][0-7]{2}/.exec(body.subarray(i + 1, i + 4).toString('latin1'));"),
    (605, '    if (octal) { bytes.push(parseInt(octal[0], 8)); i += 3; continue; }'),
    (606, '    bytes.push(body[i]);'),
    (607, '  }'),
    (608, "  return Buffer.from(bytes).toString('utf8');"),
    (609, '}'),
]
FILE_LINES = 658
PRELUDE = """class WireError extends Error { constructor(_i18n: unknown, message: string) { super(message); } }
const wire = (key: string) => key;
"""
EXPORTS = ('export { FILES_MAX, OUTPUT_LIMIT, OID, FS, RS, firstLine, checkedPath, checkedOid, parseRefs, records, '
           'configKey, trackCounts, parseNameStatus, unquote };\n')
# spec.ts: the port's rules. KD-1 `trim()` by ASCII 9..13 and 32; KD-2 `toLowerCase()` by ASCII; KD-3 the 300-unit cut
# drops a high surrogate it would leave last; KD-4 counts saturate at 2^53; LMAPAT-G1 bytes that are not UTF-8 give
# WAIT (the port's `wait`) where Lair decodes them lossily.
SPEC_PRELUDE = """const T = (s: string) => s.replace(/^[\\t\\n\\v\\f\\r ]+|[\\t\\n\\v\\f\\r ]+$/g, '');
const L = (s: string) => s.replace(/[A-Z]/g, ch => String.fromCharCode(ch.charCodeAt(0) + 32));
const CUT = (s: string, n: number) => { const t = s.slice(0, n); const u = t.charCodeAt(t.length - 1); return u >= 0xd800 && u <= 0xdbff ? t.slice(0, -1) : t; };
const S = (x: number) => Math.min(x, 2 ** 53);
const WAIT = Symbol('wait');
const D = (bytes: number[]) => { try { return new TextDecoder('utf-8', { fatal: true, ignoreBOM: true }).decode(Buffer.from(bytes)); } catch { return WAIT; } };
"""
SPEC_EDITS = [
    ("(text.split('\\n').find(line => line.trim()) ?? '').trim().slice(0, 300)",
     "CUT(T(text.split('\\n').find(line => T(line)) ?? ''), 300)"),
    ('const token = raw.trim();', 'const token = T(raw);'),
    ('if (first < 0) return key.toLowerCase();', 'if (first < 0) return L(key);'),
    ('if (first === last) return key.toLowerCase();', 'if (first === last) return L(key);'),
    ('${key.slice(0, first).toLowerCase()}', '${L(key.slice(0, first))}'),
    ('${key.slice(last + 1).toLowerCase()}', '${L(key.slice(last + 1))}'),
    ('ahead: Number(/ahead (\\d+)/.exec(track)?.[1] ?? 0)', 'ahead: S(Number(/ahead (\\d+)/.exec(track)?.[1] ?? 0))'),
    ('behind: Number(/behind (\\d+)/.exec(track)?.[1] ?? 0)', 'behind: S(Number(/behind (\\d+)/.exec(track)?.[1] ?? 0))'),
    ("return Buffer.from(bytes).toString('utf8');", 'return D(bytes);'),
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
    assert len(src) == FILE_LINES + 1 and src[-1] == '', 'not the b90b6c53 file'
    body = []
    for no, text in LINES:
        assert src[no - 1] == text, f'line {no} differs'
        body.append(text)
    s = PRELUDE + '\n'.join(body) + '\n' + EXPORTS
    (dst / 'lair.ts').write_text(s)
    t = s
    for old, new in SPEC_EDITS:
        assert t.count(old) == 1, old
        t = t.replace(old, new)
    assert '.trim()' not in t and '.toLowerCase()' not in t and "toString('utf8')" not in t, 'every KD site is edited'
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
    ('copy_renamed', 'old_path: Some(copy_span(out, from, fe)), kind: kind_renamed() });',
     'old_path: Some(copy_span(out, from, fe)), kind: kind_modified() });'),
    ('status_code', '    if e > a {\n      code = out[a];', '    if e > a + 1 {\n      code = out[a];'),
    ('pair_units', '  if c >= 240 {\n    return 2;', '  if c >= 240 {\n    return 1;'),
    ('path_bytes', 'utf16_len(value) > PATH_UNITS', 'len(value) > PATH_UNITS'),
    ('octal_top', 'is_octal(value[i + 1], 51)', 'is_octal(value[i + 1], 55)'),
    ('count_cap', '        if v < COUNT_CAP {\n          v = v * 10', '        if v < COUNT_CAP / 100 {\n          v = v * 10'),
    ('records_nl', 'while lo < e && out[lo] == 10', 'while lo < e && out[lo] == 13'),
    # `first == last` alone is equivalent (lower(a) + '.' + lower(b) is lower(a.b)); the middle must keep its case
    ('mid_lower', 'string_push_str(move out2, subview(key, first, last));', 'push_lower(move out2, key, first, last);'),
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


# ---------------------------------------------------------------- perf
def run_perf():
    nm, nl = args.files.split(',')
    bm, bl = args.sizes.split(',')
    for _, backend in c.PAIRS:
        exe, err = build(backend, f'rs_{backend}')
        if err:
            print(f'rs/{backend}: compile/verify failed: {err}'); continue
        p = subprocess.run([str(exe), 'perf', str(args.rounds), nm, nl, bm, bl], capture_output=True, text=True, timeout=3600)
        if p.returncode:
            print(f'rs/{backend}: perf failed {p.stderr[-500:]}'); continue
        rows = {}
        for line in p.stdout.splitlines():
            j = json.loads(line)
            rows[(j['cell'], j['lane'])] = j
        print(f'\nrs/{backend} perf (median ns over {args.rounds} rounds; ratio = Pruv / hand; allocs per round)')
        for (cell, lane), j in rows.items():
            if lane.endswith('_pruv'):
                h = rows[(cell, lane[:-5] + '_hand')]
                print(f"  {cell:<3} {lane[:-5]:<8} bytes {j['bytes']:>8} files {j['files']:>6} pruv {j['median_ns']:>11} "
                      f"hand {h['median_ns']:>11} ratio {j['median_ns'] / max(h['median_ns'], 1):6.3f} "
                      f"allocs {j['allocs_per_round']}/{h['allocs_per_round']}"
                      f"{'' if j['check'] == h['check'] else '  CHECK MISMATCH'}")


def check_structure():
    """the fn names of root.pruv and the hand, in file order (same pieces, same order)"""
    pat = re.compile(r'^(?:pub )?fn (\w+)', re.M)
    pv, hd = pat.findall(ROOT.read_text()), pat.findall(HAND.read_text())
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
