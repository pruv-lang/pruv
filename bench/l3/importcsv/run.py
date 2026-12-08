"""LMAP-AI runner: generated cases (boundaries + random) judged by Node on the Lair source at 657ef63e, hand Rust and
Pruv compared on rs/rust and rs/llvm (parse_csv / map_password_rows take or return Vec<String>: R-6f-9 and LG-27 are
rs/rust only, so the two entries wait on rs/llvm, asserted as the exact codegen/unsupported_type error, and the core above
the ENTRIES line -- zipUncompressedTotal, looksBinary, safeDownloadName, completionBlockedName -- is compiled and run
there); the header-name tables of root.pruv and the hand checked against the TS literals; mutants of root.pruv; a small
perf cell (M/L) against hand.
usage: run.py [--only cases|mutants|perf] [--seed N] [--random N] [--rounds N] [--lair-copy DIR]"""
import sys
sys.dont_write_bytecode = True
import argparse, importlib.util, json, random, re, shutil, struct, subprocess
from pathlib import Path
HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
LAIR = Path('/Users/spica4345/Projects/lair')
LAIR_COMMIT = '657ef63e'
spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
c = importlib.util.module_from_spec(spec); spec.loader.exec_module(c)

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['cases', 'mutants', 'perf'])
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=4000)
ap.add_argument('--rounds', type=int, default=9)
ap.add_argument('--sizes', default='2000,20000', help='perf n for the M and L cells')
ap.add_argument('--lair-copy', help='a folder holding the six src/ files at LAIR_COMMIT (lanes without the Lair repo)')
args = ap.parse_args()

WORK.mkdir(exist_ok=True)
g, run = c.configure(WORK)
ROOT, MANIFEST, HAND = HERE / 'root.pruv', HERE / 'pruv.json', HERE / 'hand/importcsv.rs'
MARK = '// ---------------------------------------------------------------- ENTRIES'
# rs/llvm: an entry with Vec<String> in its signature has no C ABI (R-6f-9 / LG-27 are rs/rust only).
LLVM_WAIT = ('unsupported_type', 'host entry crate::parse_csv has owned collections in its signature, which have no C ABI')

# The exact source lines judged, per file, in order; each asserted once against the file at LAIR_COMMIT.
CSV = 'src/desktop/browser/import/csv.ts'
PROTOCOL = 'src/desktop/browser/import/protocol.ts'
ZIP = 'src/documents/zip.ts'
DECODE = 'src/documents/decode.ts'
FORMAT = 'src/desktop/browser/format.ts'
COMPLETION = 'src/shared/code-completion.ts'
PIECES = [
    (PROTOCOL, r'''export interface ImportLogin { url: string; username: string; password: string; otpauth?: string }'''),
    (CSV, r'''// 비밀번호 CSV 해석(RFC 4180 직접 구현, docs/notes/browser-import-2026-10-30.md 1.4). 값은 로그에 넣지 않는다.
import type { ImportLogin } from './protocol';

/** 따옴표 안 줄바꿈·"" 이스케이프를 지원하고 빈 줄은 건너뛴다 */
export function parseCsv(text: string): string[][] {
  if (text.charCodeAt(0) === 0xfeff) text = text.slice(1);
  const rows: string[][] = [];
  let row: string[] = [];
  let field = '';
  let quoted = false;
  const endRow = (): void => {
    row.push(field);
    field = '';
    if (!(row.length === 1 && row[0] === '')) rows.push(row);
    row = [];
  };
  for (let i = 0; i < text.length; i++) {
    const c = text[i];
    if (quoted) {
      if (c === '"') {
        if (text[i + 1] === '"') { field += '"'; i++; } else quoted = false;
      } else field += c;
    } else if (c === '"' && field === '') quoted = true;
    else if (c === ',') { row.push(field); field = ''; }
    else if (c === '\r') { if (text[i + 1] === '\n') i++; endRow(); }
    else if (c === '\n') endRow();
    else field += c;
  }
  if (field !== '' || row.length) endRow();
  return rows;
}

const URL_NAMES = ['url', 'website', 'login_uri', 'hostname', 'web site'];
const USER_NAMES = ['username', 'user name', 'login', 'login_username'];
const PASSWORD_NAMES = ['password', 'login_password'];
const OTP_NAMES = ['otpauth', 'otpauth url'];

/** 헤더로 열을 맞춘다. 주소·비밀번호 열이 없으면 null. 빈 비밀번호 행도 그대로 돌려준다 */
export function mapPasswordRows(rows: string[][]): { items: ImportLogin[] } | null {
  if (rows.length === 0) return null;
  const header = rows[0].map(h => h.trim().toLowerCase());
  const find = (names: string[]): number => header.findIndex(h => names.includes(h));
  const url = find(URL_NAMES);
  const password = find(PASSWORD_NAMES);
  if (url < 0 || password < 0) return null;
  const user = find(USER_NAMES);
  const otp = find(OTP_NAMES);
  const items: ImportLogin[] = [];
  for (let i = 1; i < rows.length; i++) {
    const r = rows[i];
    const item: ImportLogin = { url: (r[url] ?? '').trim(), username: user >= 0 ? r[user] ?? '' : '', password: r[password] ?? '' };
    const code = otp >= 0 ? (r[otp] ?? '').trim() : '';
    if (code) item.otpauth = code;
    items.push(item);
  }
  return { items };
}'''),
    (ZIP, r'''/** zip 중앙 디렉터리에 적힌 압축 풀린 크기의 합. zip 이 아니거나 중앙 디렉터리를 읽을 수 없으면 null(손상), 크기를 알 수 없는 zip64 모양이면 Infinity(한도 초과로 본다). 압축을 풀기 전에 부른다. */
export function zipUncompressedTotal(buf: Buffer): number | null {
  const min = Math.max(0, buf.length - 0xffff - 22);
  let eocd = -1;
  for (let i = buf.length - 22; i >= min; i -= 1) {
    if (buf.readUInt32LE(i) === 0x06054b50) { eocd = i; break; }
  }
  if (eocd < 0) return null;
  const count = buf.readUInt16LE(eocd + 10);
  let at = buf.readUInt32LE(eocd + 16);
  if (count === 0xffff || at === 0xffffffff) return Infinity;
  let total = 0;
  for (let i = 0; i < count; i += 1) {
    if (at + 46 > buf.length || buf.readUInt32LE(at) !== 0x02014b50) return null;
    const size = buf.readUInt32LE(at + 24);
    if (size === 0xffffffff) return Infinity;
    total += size;
    at += 46 + buf.readUInt16LE(at + 28) + buf.readUInt16LE(at + 30) + buf.readUInt16LE(at + 32);
  }
  return total;
}'''),
    (DECODE, r'''/** 글 파일이 아닐 만한 바이트(앞 8 KiB 에 NUL) */
export const looksBinary = (buf: Uint8Array): boolean => buf.subarray(0, 8192).includes(0);'''),
    (FORMAT, r'''/** 받은 이름을 한 파일 이름으로: 경로 구분자·제어 문자를 빼고 앞뒤 점·공백을 다듬는다. 비면 download. */
export const safeDownloadName = (name: string): string => {
  const cleaned = name.replace(/[\\/]/g, '').replace(/[\u0000-\u001f\u007f]/g, '').replace(/^[.\s]+|[.\s]+$/g, '').slice(0, 200).replace(/[.\s]+$/g, '');
  return cleaned || 'download';
};'''),
    (COMPLETION, r'''/**
 * 보내지 않는 파일(Zed 기본 disabled_globs: .env*, *.pem, *.key, *.cert, *.crt, .dev.vars, secrets.yml).
 * 경로의 마지막 이름으로만 본다. 대소문자는 가리지 않는다.
 */
export function completionBlockedName(path: string): boolean {
  const name = (path.split(/[\\/]/).pop() ?? '').toLowerCase();
  if (!name) return true;
  if (name.startsWith('.env')) return true;
  if (name === '.dev.vars' || name === 'secrets.yml') return true;
  return /\.(pem|key|cert|crt)$/.test(name);
}'''),
]
# spec.ts: the port's rules (README KD rows). KD-1: ASCII `\s` and trim; KD-2: ASCII lower-casing; KD-3: the 200-unit
# cut never leaves a lone high surrogate (the port counts UTF-16 units and stops before a char that does not fit).
ASCII_TRIM = r".replace(/^[\t\n\v\f\r ]+|[\t\n\v\f\r ]+$/g, '')"
ASCII_LOWER = '.replace(/[A-Z]+/g, u => u.toLowerCase())'
SPEC_EDITS = [
    ('h => h.trim().toLowerCase()', 'h => h' + ASCII_TRIM + ASCII_LOWER),
    ("url: (r[url] ?? '').trim()", "url: (r[url] ?? '')" + ASCII_TRIM),
    ("(r[otp] ?? '').trim()", "(r[otp] ?? '')" + ASCII_TRIM),
    ("(path.split(/[\\\\/]/).pop() ?? '').toLowerCase()", "(path.split(/[\\\\/]/).pop() ?? '')" + ASCII_LOWER),
    (".replace(/^[.\\s]+|[.\\s]+$/g, '').slice(0, 200).replace(/[.\\s]+$/g, '')",
     ".replace(/^[.\\t\\n\\v\\f\\r ]+|[.\\t\\n\\v\\f\\r ]+$/g, '').slice(0, 200).replace(/[\\uD800-\\uDBFF]$/, '')"
     ".replace(/[.\\t\\n\\v\\f\\r ]+$/g, '')"),
]


def source_text(path):
    if args.lair_copy:
        return (Path(args.lair_copy) / path).read_text()
    return subprocess.run(['git', '-C', str(LAIR), 'show', f'{LAIR_COMMIT}:{path}'], capture_output=True, text=True,
                          check=True).stdout


def lair_copy():
    """protocol.ts (the ImportLogin line), lair.ts (the other judged lines as of LAIR_COMMIT), spec.ts (lair.ts + SPEC_EDITS)"""
    dst = WORK / 'lair'
    if dst.exists():
        shutil.rmtree(dst)
    dst.mkdir()
    texts = {}
    for path, w in PIECES:
        if path not in texts:
            texts[path] = source_text(path).split('\n')
        lines = texts[path]
        n = w.count('\n') + 1
        hits = sum(1 for i in range(len(lines)) if '\n'.join(lines[i:i + n]) == w)
        assert hits == 1, (path, w[:60], hits)
    print(f'source: {sum(w.count(chr(10)) + 1 for _, w in PIECES)} lines in {len(PIECES)} pieces match {LAIR_COMMIT} once each')
    (dst / 'protocol.ts').write_text(PIECES[0][1] + '\n')
    s = '\n\n'.join(w for _, w in PIECES[1:]) + '\n'
    (dst / 'lair.ts').write_text(s)
    for old, new in SPEC_EDITS:
        assert s.count(old) == 1, old
        s = s.replace(old, new)
    (dst / 'spec.ts').write_text(s)
    return dst


# ---------------------------------------------------------------- tables (LMAP-N form: the TS literals against the ports)
def check_tables():
    ts = dict(re.findall(r"const (\w+)_NAMES = \[([^\]]*)\];", PIECES[1][1]))
    want = {k.lower(): re.findall(r"'([^']*)'", v) for k, v in ts.items()}
    ok = True
    for name, src in (('root.pruv', ROOT.read_text()), ('hand', HAND.read_text())):
        got = {k: re.findall(r'"([^"]*)"', v) for k, v in re.findall(r'let (\w+)_names: \[&?str; \d+\] = \[([^\]]*)\];', src)}
        if got != want:
            print(f'TABLE MISMATCH {name}: {got} != {want}'); ok = False
    print(f"tables: {', '.join(f'{k} {len(v)}' for k, v in want.items())} header names; root.pruv and hand "
          f"{'match' if ok else 'DIFFER'} the TS literals")
    return not ok


# ---------------------------------------------------------------- cases
def hx(s):
    return s.encode('utf-8').hex()


UWS = ['\u00a0', '\u3000', '\ufeff', '\u2028', '\u1680']     # JS \s / trim, not ASCII (KD-1)
ULOW = ['\u212a', '\u0130', 'É', 'Ω']                         # toLowerCase outside ASCII (KD-2)


def mkzip(sizes=(), names=None, pre=8, count=None, at=None, tail=0, extra=0, comment=0, sig=0x02014b50):
    """local junk, a central directory (one 46-byte record + name/extra/comment per size), the end record, a tail"""
    out = bytearray(b'\x01' * pre)
    cd = len(out)
    for k, size in enumerate(sizes):
        name = (names[k] if names else f'f{k}').encode()
        out += struct.pack('<IHHHHHHIIIHHHHHII', sig, 20, 20, 0, 0, 0, 0, 0, 0, size, len(name), extra, comment, 0, 0, 0, 0)
        out += name + b'e' * extra + b'c' * comment
    out += struct.pack('<IHHHHIIH', 0x06054b50, 0, 0, len(sizes) if count is None else count,
                       len(sizes) if count is None else count, 0, cd if at is None else at, min(tail, 0xffff))
    out += b'\x02' * tail
    return bytes(out)


def zip_pins():
    big = 0xfffffffe
    z = [b'', b'\x00' * 21, b'\x00' * 22, struct.pack('<I', 0x06054b50) + b'\x00' * 18,
         struct.pack('<I', 0x06054b50) + b'\x00' * 17, mkzip(), mkzip([5]), mkzip([0]), mkzip([5, 7, 9]),
         mkzip([big, big, big]), mkzip([0xffffffff]), mkzip([3, 0xffffffff]), mkzip([3], count=0xffff),
         mkzip([3], count=0xfffe), mkzip([3], at=0xffffffff), mkzip([3], at=0xfffffffe), mkzip([3], at=10 ** 6),
         mkzip([3], count=2), mkzip([3], sig=0x02014b51), mkzip([3, 4], extra=3, comment=5),
         mkzip([3, 4], names=['a' * 300, 'b']), mkzip([3], tail=200), mkzip([3], tail=65535), mkzip([3], tail=65536),
         mkzip([3], pre=0), mkzip([3], pre=0, at=1)]
    whole = mkzip([3, 4])
    z.append(whole[:-23] + whole[-22:])                      # one byte cut out of the last record
    z.append(whole + struct.pack('<I', 0x06054b50) + b'\x00' * 18)   # a second, later end record (all zero)
    z.append(mkzip([1] * 300))
    # a 46-byte record whose last 22 bytes are the end record itself: at + 46 == length exactly (size = the end
    # signature, name length 0, extra 0, comment = count 1), then the same with one byte less of record room
    head = struct.pack('<I', 0x02014b50) + b'\x00' * 20
    z.append(head + struct.pack('<IHHHHIIH', 0x06054b50, 0, 0, 1, 1, 0, 0, 0))
    z.append(head[1:] + struct.pack('<IHHHHIIH', 0x06054b50, 0, 0, 1, 1, 0, 0, 0))
    return z


def rand_zip(r):
    k = r.random()
    if k < 0.6:
        b = bytearray(mkzip([r.choice([0, 1, 9, 1000, 0xfffffffe, 0xffffffff]) for _ in range(r.randint(0, 5))],
                            pre=r.randint(0, 20), extra=r.randint(0, 3), comment=r.randint(0, 3), tail=r.randint(0, 30)))
        for _ in range(r.choice([0, 0, 1, 2, 4])):
            if b:
                b[r.randrange(len(b))] = r.randrange(256)
        if r.random() < 0.2 and b:
            cut = r.randrange(len(b))
            b = b[:cut] + b[cut + 1:]
        return bytes(b)
    if k < 0.8:
        b = bytearray(r.randrange(256) for _ in range(r.randint(0, 60)))
        if len(b) >= 22:
            p = r.randint(0, len(b) - 22)
            b[p:p + 4] = struct.pack('<I', 0x06054b50)
        return bytes(b)
    return bytes(r.choice([0, 1, 0x50, 0x4b, 5, 6, 0xff]) for _ in range(r.randint(0, 40)))


CSV_PINS = ['', 'a', '\ufeff', '\ufeffa,b', '\ufeff\ufeff', 'x\ufeff', 'a,b\r\nc,d', 'a\rb', 'a\r\r\nb', 'a\n\nb', '""',
            '"""', '""""', '"a"b', 'a"b', '"abc', '"a""b"', ',', ',,', '\n', '\n\n', '\r\n', '\r', 'a,\n', '"",""',
            'a,"b\nc",d', '한,😀\n"설,정"\r\n', '"a"\r\n"b"', ' "a"', '"a" ', 'a,b,c\n1,2\n3,4,5,6', '\n,\n', '"\n"']


def rand_csv(r):
    if r.random() < 0.5:
        return ''.join(r.choice(['a', 'b', '설', '😀', ',', '"', '""', '\r', '\n', '\r\n', ' ', '\ufeff'])
                       for _ in range(r.randint(0, 14)))
    rows = [[rand_cell(r) for _ in range(r.randint(1, 5))] for _ in range(r.randint(0, 4))]
    return ('\ufeff' if r.random() < 0.3 else '') + ''.join(','.join(quote(r, x) for x in row) + r.choice(['\n', '\r\n', '\r'])
                                                             for row in rows)


def quote(r, f):
    if any(ch in f for ch in ',"\r\n') or r.random() < 0.2:
        return '"' + f.replace('"', '""') + '"'
    return f


def rand_cell(r):
    return ''.join(r.choice(['a', 'x', ' ', '\t', ',', '"', '\n', '설', '😀', 'otpauth://', ''] + UWS[:2])
                   for _ in range(r.randint(0, 5)))


HEADERS = ['url', 'website', 'login_uri', 'hostname', 'web site', 'username', 'user name', 'login', 'login_username',
           'password', 'login_password', 'otpauth', 'otpauth url', 'name', 'note', '', 'URL', ' Password ', 'Web Site',
           'LOGIN_URI', '\turl\n', 'pass', 'urls', 'web  site']
P_PINS = [
    [], [[]], [['url', 'password']], [['URL', ' Password ']], [['url', 'pass'], ['a', 'b']],
    [['Web Site', 'username', 'LOGIN_PASSWORD', 'otpauth url'], ['h', 'u', 'p', '  otp ']],
    [['login_uri', 'login', 'login_password'], ['x']], [['login_uri', 'login', 'login_password'], []],
    [['hostname', 'user name', 'password', 'otpauth'], ['a', 'b', 'c', ' '], ['a', 'b', 'c', 'x'], ['a', 'b', 'c', '']],
    [['url', 'url', 'password', 'password'], ['1', '2', '3', '4']],
    [['url', 'username', 'password'], [' a ', ' b ', ' c ']], [['url', 'username', 'password']],
    [['website', 'password'], ['\u00a0x\u00a0', 'p']], [['\u00a0url', 'password'], ['a', 'b']],
    [['url', 'password', 'otpauth'], ['a', 'b', '\u3000']], [['url', 'password', 'otpauth'], ['a', 'b', '\ufeffo\ufeff']],
    [['password', 'url'], ['p', 'u']], [['', 'url', '', 'password'], ['0', '1', '2', '3', '4']],
    [['url', 'password', 'username'], ['a', 'b']],
]


def rand_rows(r):
    hdr = [r.choice(HEADERS + ULOW) for _ in range(r.randint(0, 6))]
    if r.random() < 0.6:
        for name in ('url', 'password'):
            if name not in hdr:
                hdr.insert(r.randint(0, len(hdr)), name)
    return [hdr] + [[rand_cell(r) for _ in range(r.randint(0, len(hdr) + 1))] for _ in range(r.randint(0, 4))]


S_PINS = ['', '.', '..', ' ', '. .', 'a', 'a/b\\c', '/', '\\', 'a\x00b\x1fc\x7fd', '\x01.\x02', ' .a. ', '.a.b.',
          'x' * 200, 'x' * 201, 'x' * 199 + '.', 'x' * 199 + ' y', 'x' * 199 + '😀', 'x' * 198 + '😀', '😀' * 100,
          '😀' * 101, '설' * 201, '\u00a0a\u00a0', '\u3000a', 'a\ufeff', '\u2028', '/' * 300 + 'a', '.' * 250 + 'b',
          'a' + '/' * 300 + '.', 'a\tb', 'a' * 150 + ' ' * 60 + 'b', 'é.']


def rand_name(r):
    pool = ['a', 'x', '.', ' ', '/', '\\', '\x00', '\x1f', '\x7f', '\t', '\n', '설', '😀', 'download', 'x' * 50, '.' * 20,
            ' ' * 30] + UWS
    return ''.join(r.choice(pool) for _ in range(r.randint(0, 14)))


K_PINS = ['', '/', '\\', 'a/', '.env', '.ENV.local', 'x\\.envrc', '.en', 'a.env', '.dev.vars', '.DEV.VARS', '.dev.vars2',
          'secrets.yml', 'Secrets.YML', 'secrets.yaml', 'secrets.yml2', 'secrets.yml.bak', 'xsecrets.yml', 'a.pem', 'A.PEM', 'b.key', 'c.cert', 'd.crt', 'a.crtx', 'pem',
          '.pem', 'dir.pem/x', 'x/dir.key/', 'x.\u212aey', 'x.\u212aEY', '.\u0130env', 'C:\\a\\b.Key', 'a.c', 'a.cer',
          'x/.env/', '/.env', 'é.pem']


def rand_path(r):
    segs = [''.join(r.choice(['a', 'b', '.', 'env', 'pem', 'key', 'crt', 'cert', 'dev', 'vars', 'secrets', 'yml', 'E',
                              'K', '설', '\u212a', '_'])
                    for _ in range(r.randint(0, 4))) for _ in range(r.randint(1, 4))]
    return ''.join(s + r.choice(['/', '\\']) for s in segs[:-1]) + segs[-1]


def gen_cases():
    r = random.Random(args.seed)
    cases = [{'p': 'C', 't': hx(t)} for t in CSV_PINS]
    cases += [{'p': 'P', 'rows': [[hx(x) for x in row] for row in rows]} for rows in P_PINS]
    cases += [{'p': 'Z', 't': b.hex()} for b in zip_pins()]
    for b in [b'', b'\x00', b'\x01', b'\x01' * 8191 + b'\x00', b'\x01' * 8192 + b'\x00', b'\x00' * 9000,
              b'\x01' * 9000, b'\x01\x00\x01']:
        cases.append({'p': 'B', 't': b.hex()})
    cases += [{'p': 'S', 't': hx(t)} for t in S_PINS]
    cases += [{'p': 'K', 't': hx(t)} for t in K_PINS]
    for _ in range(args.random):
        k = r.random()
        if k < 0.25:
            cases.append({'p': 'C', 't': hx(rand_csv(r))})
        elif k < 0.45:
            cases.append({'p': 'P', 'rows': [[hx(x) for x in row] for row in rand_rows(r)]})
        elif k < 0.6:
            cases.append({'p': 'Z', 't': rand_zip(r).hex()})
        elif k < 0.65:
            cases.append({'p': 'B', 't': bytes(r.choice([0, 1, 255]) if r.random() < 0.1 else 1
                                               for _ in range(r.randint(0, 40))).hex()})
        elif k < 0.85:
            cases.append({'p': 'S', 't': hx(rand_name(r))})
        else:
            cases.append({'p': 'K', 't': hx(rand_path(r))})
    return cases


def harness_line(cs):
    if cs['p'] == 'P':
        return ' '.join(['P', str(len(cs['rows']))] + [''.join('.' + x for x in row) if row else '-' for row in cs['rows']])
    return f"{cs['p']} {cs['t'] or '-'}"


def manifest(root):
    """pruvc wants the manifest's root to be the input file, so a copied root.pruv gets its own pruv.json."""
    root = Path(root)
    if root == ROOT:
        return MANIFEST
    m = root.parent / 'pruv.json'
    m.write_text(json.dumps({**json.loads(MANIFEST.read_text()), 'root': root.name}))
    return m


OUTIMPL = ('impl Out for sol::pruv_owned::PruvText { fn bytes(self) -> Vec<u8> { self.as_slice().to_vec() } '
           'fn n(&self) -> usize { self.as_slice().len() } }')
TXT_STUB = '''pub struct Csv { pub cells: Vec<String>, pub ends: Vec<i64> }
pub struct Logins { pub found: bool, pub url: Vec<String>, pub username: Vec<String>, pub password: Vec<String>,
    pub otpauth: Vec<String>, pub has_otp: Vec<bool> }
pub fn parse_csv(_t: &str) -> Csv { Csv { cells: vec![], ends: vec![] } }
pub fn map_password_rows(_c: &Vec<String>, _e: &[i64]) -> Logins {
    Logins { found: false, url: vec![], username: vec![], password: vec![], otpauth: vec![], has_otp: vec![] }
}
'''


def build(backend, tag, root=None):
    """root: optional mutant root.pruv. Returns (exe, err, txt_waits)."""
    root = root or ROOT
    out = WORK / tag
    out.mkdir(exist_ok=True)
    full = g.compile_pruv('rs', str(root), str(out), backend, ['--manifest', str(manifest(root))])
    waits = False
    if backend == 'llvm' and full['rc']:
        errs = full['errors']
        e0 = json.dumps(errs[0], ensure_ascii=False) if errs else ''
        if not errs or errs[0].get('code') != LLVM_WAIT[0] or errs[0].get('message') != LLVM_WAIT[1]:
            return None, f'rs/llvm: expected the {LLVM_WAIT} refusal, got rc={full["rc"]} {errs or full["stderr"]}', False
        print(f'rs/llvm: entries wait as expected: {e0}')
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
        extra, err = g.build_llvm_objects(sol['ll'], 'importcsv', str(out))
        if err:
            raise RuntimeError(err)
    txt = out / "txt.rs"
    if waits:
        txt.write_text(TXT_STUB)
    else:
        txt.write_text('pub use super::sol::*;\n')
    harness = out / 'main.rs'
    harness.write_text((HERE / 'harness.rs').read_text().replace('@SOL@', sol['rs']).replace('@TXT@', str(txt))
                       .replace('@HAND@', str(HAND)).replace('@TXTWAIT@', 'true' if waits else 'false')
                       .replace('@OUTIMPL@', OUTIMPL if sol['ll'] else ''))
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
        by, kinds = {}, {}
        for lane, cs, _, _ in diffs:
            by[f"{lane}:{cs['p']}"] = by.get(f"{lane}:{cs['p']}", 0) + 1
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
    ('eocd_sig', 'if u32le(buf, i) == 101010256 {', 'if u32le(buf, i) == 101010257 {'),
    ('eocd_start', 'let mut i: i64 = n - 22;', 'let mut i: i64 = n - 23;'),
    ('eocd_window', 'let mut min: i64 = n - 65535 - 22;', 'let mut min: i64 = n - 65534 - 22;'),
    ('count_ffff', 'if count == 65535 || at == 4294967295 {', 'if count == 65534 || at == 4294967295 {'),
    ('at_ffffffff', 'if count == 65535 || at == 4294967295 {', 'if count == 65535 || at == 4294967294 {'),
    ('cd_46', 'if at + 46 > n || u32le(buf, at) != 33639248 {', 'if at + 47 > n || u32le(buf, at) != 33639248 {'),
    ('cd_sig', 'if at + 46 > n || u32le(buf, at) != 33639248 {', 'if at + 46 > n || u32le(buf, at) != 33639249 {'),
    ('size_inf', 'if size == 4294967295 {', 'if size == 4294967294 {'),
    ('step_comment', '+ u16le(buf, at + 30) + u16le(buf, at + 32);', '+ u16le(buf, at + 30) + u16le(buf, at + 30);'),
    ('binary_8192', 'if end > 8192 {\n    end = 8192;', 'if end > 8191 {\n    end = 8191;'),
    ('space_cr', 'return b == 32 || (b >= 9 && b <= 13);', 'return b == 32 || (b >= 9 && b <= 12);'),
    ('lower_z', 'if b >= 65 && b <= 90 {\n    return b + 32;', 'if b >= 65 && b < 90 {\n    return b + 32;'),
    ('dropped_ctl', 'return b == 92 || b == 47 || b < 32 || b == 127;', 'return b == 92 || b == 47 || b < 31 || b == 127;'),
    ('dropped_del', 'return b == 92 || b == 47 || b < 32 || b == 127;', 'return b == 92 || b == 47 || b < 32 || b == 126;'),
    ('dropped_slash', 'return b == 92 || b == 47 || b < 32 || b == 127;', 'return b == 92 || b == 46 || b < 32 || b == 127;'),
    ('dot_space', 'return b == 46 || is_space(b);', 'return b == 44 || is_space(b);'),
    ('astral_w2', 'if c >= 240 {\n      w = 2;', 'if c >= 240 {\n      w = 1;'),
    ('cut_200', 'if units + w > 200 {', 'if units + w > 199 {'),
    ('download', 'out = string_push_str(move out, "download");', 'out = string_push_str(move out, "downlad");'),
    ('last_sep', 'path[from - 1] != 47 && path[from - 1] != 92', 'path[from - 1] != 47 && path[from - 1] != 91'),
    ('env_prefix', 'if len(name) >= 4 && same_at(name, 0, ".env") {', 'if len(name) >= 5 && same_at(name, 0, ".env") {'),
    ('dev_vars', '(len(name) == 9 && same_at(name, 0, ".dev.vars"))', '(len(name) >= 9 && same_at(name, 0, ".dev.vars"))'),
    ('secrets', '(len(name) == 11 && same_at(name, 0, "secrets.yml"))', '(len(name) >= 11 && same_at(name, 0, "secrets.yml"))'),
    ('ext_crt', '|| ends_with(name, ".crt")', '|| ends_with(name, ".cr")'),
    ('ext_cert', '|| ends_with(name, ".cert")', '|| ends_with(name, "cert")'),
    ('empty_row', 'if len(st.cells) == st.start && len(st.field) == 0 {', 'if len(st.cells) == st.start {'),
    ('quote_esc', 'if i + 1 < n && text[i + 1] == 34 {', 'if i + 1 < n && text[i + 1] == 39 {'),
    # `lo == i && len(st.field) == 0` -> `lo == i` is equivalent (a closing quote is never followed by `"`, so lo == i
    # with a field already holds only right after `,` / CR / LF, which empty it); the run part is mutated instead.
    ('quote_open', '} else if c == 34 && lo == i && len(st.field) == 0 {', '} else if c == 34 && len(st.field) == 0 {'),
    ('comma', '} else if c == 44 {', '} else if c == 59 {'),
    # skipping the LF of CR LF is itself output-neutral in the TS (the LF would end a row of one empty field, which
    # endRow drops), so `== 10` -> `== 13` is equivalent; skipping some other byte is mutated instead.
    ('crlf', 'if i + 1 < n && text[i + 1] == 10 {', 'if i + 1 < n && text[i + 1] == 98 {'),
    ('cr', '} else if c == 13 {', '} else if c == 12 {'),
    ('tail_row', 'if len(st.field) != 0 || len(st.cells) > st.start {', 'if len(st.field) != 0 {'),
    ('url_name', '"login_uri", "hostname"', '"login_url", "hostname"'),
    ('pw_null', 'if url < 0 || password < 0 {', 'if url < 0 && password < 0 {'),
    ('url_trim', 'cell(cells, start, end, url, true)', 'cell(cells, start, end, url, false)'),
    ('user_trim', 'cell(cells, start, end, user, false)', 'cell(cells, start, end, user, true)'),
    ('pw_trim', 'cell(cells, start, end, password, false)', 'cell(cells, start, end, password, true)'),
    ('otp_trim', 'code = cell(cells, start, end, otp, true);', 'code = cell(cells, start, end, otp, false);'),
    ('otp_empty', 'len(code) != 0', 'len(code) > 1'),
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
              + ('; csv / logins Pruv lanes wait (Vec<String> entries, no C ABI)' if waits else ''))
        for (lane, n), j in sorted(rows.items(), key=lambda kv: (kv[0][1], kv[0][0])):
            if lane.endswith('_pruv'):
                h = rows[(lane[:-5] + '_hand', n)]
                print(f"  {lane[:-5]:<8} n={n:<8} pruv {j['median_ns']:>12} hand {h['median_ns']:>12} "
                      f"ratio {j['median_ns'] / max(h['median_ns'], 1):6.3f} allocs {j['allocs_per_round']}/{h['allocs_per_round']}"
                      f"{'' if j['check'] == h['check'] else '  CHECK MISMATCH'}")
            elif (lane[:-5] + '_pruv', n) not in rows:
                print(f"  {lane[:-5]:<8} n={n:<8} hand {j['median_ns']:>12}  (pruv waits)")


def check_structure():
    """the fn names of root.pruv and the hand, in file order (same pieces, same order)"""
    pat = re.compile(r'^(?:pub )?fn (\w+)', re.M)
    pv, hd = pat.findall(ROOT.read_text()), pat.findall(HAND.read_text())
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
