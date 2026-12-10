"""LMAP-AI / LMAP-XS / LMAP-ZZ runner: fixed and random cases judged by Node on the Lair source at dc75b4738, hand Rust and Pruv
compared on rs/rust and rs/llvm; the header-name tables of root.pruv and the hand checked against the TS literals;
mutants of root.pruv; a perf smoke (M/L) of time, allocations and peak heap against hand; a structure check of the fns
and types of root.pruv against the hand. The Lair repo is $LAIR_REPO (default ~/Projects/lair), or --lair-copy.
usage: run.py [--only cases|mutants|perf|structure] [--seed N] [--random N] [--rounds N] [--lair-copy DIR] [--pruvc PATH]"""
import sys
sys.dont_write_bytecode = True
import argparse, hashlib, importlib.util, json, os, random, re, shutil, struct, subprocess
from pathlib import Path
HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
WORK = HERE / 'work'
LAIR = Path(os.environ.get('LAIR_REPO', Path.home() / 'Projects/lair'))
LAIR_COMMIT = 'dc75b4738'
sys.path.insert(0, str(REPO / 'tests'))
import llvm_lto
spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
c = importlib.util.module_from_spec(spec); spec.loader.exec_module(c)

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['cases', 'mutants', 'perf', 'structure'])
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=4000)
ap.add_argument('--rounds', type=int, default=9)
ap.add_argument('--sizes', default='2000,20000', help='perf n for the M and L cells')
ap.add_argument('--lair-copy', help='a folder holding the six src/ files at LAIR_COMMIT (lanes without the Lair repo)')
ap.add_argument('--pruvc', type=Path, default=os.environ.get('PRUVC_RS', REPO / 'pruvc-rs/target/release/pruvc'))
args = ap.parse_args()

WORK.mkdir(exist_ok=True)
g, run = c.configure(WORK)
ROOT, MANIFEST, HAND = HERE / 'root.pruv', HERE / 'pruv.json', HERE / 'hand/importcsv.rs'

# The judged source lines as (file, first line, last line, sha256 of the lines joined by '\n') of the file at
# LAIR_COMMIT. No Lair text is kept here: each range is asserted by number + sha256.
CSV = 'src/desktop/browser/import/csv.ts'
PROTOCOL = 'src/desktop/browser/import/protocol.ts'
ZIP = 'src/documents/zip.ts'
DECODE = 'src/documents/decode.ts'
FORMAT = 'src/desktop/browser/format.ts'
COMPLETION = 'src/shared/code-completion.ts'
PIECES = [
    (PROTOCOL, 6, 6,       # ImportLogin
     '3d0ecf3742673c355e5821eeac92a273a0701083a37543a6a114ae42d5e6aad5'),
    (CSV, 2, 2,            # import type
     '7a195a39ab67f0a5b1f3ed1474b96cb6b8e0a7c7fb6d429ddc88ee410f5f81dd'),
    (CSV, 4, 31,           # parseCsv
     '0f653c4e9a87d8e9f2404daa413e9fead3eaff71527447e0c679a36bcac7ed1c'),
    (CSV, 33, 36,          # the four header-name arrays
     'bc7344a911a5fdd49cefa75255dc1c8e2d43cedfd9855a5c1e0170dfe2b25722'),
    (CSV, 38, 57,          # mapPasswordRows
     'eee6c31877ffe929a02fdc4911b2710a8142a4a93df547a26faa8727aaa24d9b'),
    (ZIP, 2, 21,           # zipUncompressedTotal
     '8f2d94fad5c85380741bb9033dc3944e3ef18f94a938ab797869e33034b18be7'),
    (DECODE, 14, 14,       # looksBinary
     '9bd90ef7894a5fafd2a2baa4ea6a5d73c9aed3e876df723d572a4f5de376d57a'),
    (FORMAT, 2, 7,         # stripDownloadName, safeDownloadName
     '5b3c4883090947fb041d6b56f99c8ad75e8b5700b005ca6c034081a4c25ba21a'),
    (COMPLETION, 13, 19,   # completionBlockedName
     '5e53abacdb0113bd6dbd0d35379b33f5cff4e777b03e5a1c17be953e128a12f6'),
]
ASCII_TRIM = r".replace(/^[\t\n\v\f\r ]+|[\t\n\v\f\r ]+$/g, '')"
ASCII_LOWER = '.replace(/[A-Z]+/g, u => u.toLowerCase())'
SPEC_EDITS = [
    ('h => h.trim().toLowerCase()', 'h => h' + ASCII_TRIM + ASCII_LOWER),
    ("url: (r[url] ?? '').trim()", "url: (r[url] ?? '')" + ASCII_TRIM),
    ("(r[otp] ?? '').trim()", "(r[otp] ?? '')" + ASCII_TRIM),
    ("(path.split(/[\\\\/]/).pop() ?? '').toLowerCase()", "(path.split(/[\\\\/]/).pop() ?? '')" + ASCII_LOWER),
    (".replace(/^[.\\s]+|[.\\s]+$/g, '')", ".replace(/^[.\\t\\n\\v\\f\\r ]+|[.\\t\\n\\v\\f\\r ]+$/g, '')"),
    (".slice(0, 200).replace(/[.\\s]+$/g, '')",
     ".slice(0, 200).replace(/[\\uD800-\\uDBFF]$/, '').replace(/[.\\t\\n\\v\\f\\r ]+$/g, '')"),
]


def source_text(path):
    if args.lair_copy:
        return (Path(args.lair_copy) / path).read_text()
    return subprocess.run(['git', '-C', str(LAIR), 'show', f'{LAIR_COMMIT}:{path}'], capture_output=True, text=True,
                          check=True).stdout


def piece_texts():
    files = {}
    out = []
    for path, first, last, digest in PIECES:
        if path not in files:
            files[path] = source_text(path).split('\n')
        text = '\n'.join(files[path][first - 1:last])
        assert hashlib.sha256(text.encode()).hexdigest() == digest, (path, first, last)
        out.append(text)
    return out


def lair_copy():
    """protocol.ts (the ImportLogin line), lair.ts (the other judged lines as of LAIR_COMMIT), spec.ts (lair.ts + SPEC_EDITS)"""
    dst = WORK / 'lair'
    if dst.exists():
        shutil.rmtree(dst)
    dst.mkdir()
    texts = piece_texts()
    print(f'source: {sum(t.count(chr(10)) + 1 for t in texts)} lines in {len(PIECES)} ranges of {LAIR_COMMIT}')
    (dst / 'protocol.ts').write_text(texts[0] + '\n')
    s = '\n\n'.join(texts[1:]) + '\n'
    (dst / 'lair.ts').write_text(s)
    for old, new in SPEC_EDITS:
        assert s.count(old) == 1, old
        s = s.replace(old, new)
    (dst / 'spec.ts').write_text(s)
    return dst


# ---------------------------------------------------------------- tables (LMAP-N form: the TS literals against the ports)
def check_tables():
    ts = dict(re.findall(r"const (\w+)_NAMES = \[([^\]]*)\];", '\n'.join(piece_texts())))
    assert len(ts) == 4, ts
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


# LMAPWXWY-T1: control characters and the characters JSON / JS treat specially, alone / leading / trailing / inside
# every text input; empty and None shapes. A lone surrogate cannot be written in UTF-8, so it stays host-side.
SPECIAL = [chr(k) for k in range(32)] + ['\x7f', '"', '\\', '/', '\u2028', '\u2029', '\ufeff', '\u00a0', '\u3000']


def places(ch, word):
    return [ch, ch + word, word + ch, word[:1] + ch + word[1:]]


def fixed_cases():
    cases = []
    for ch in SPECIAL:
        for v in places(ch, 'ab'):
            cases.append({'p': 'C', 't': hx(f'x,{v},y\n')})
            quoted = v.replace('"', '""')
            cases.append({'p': 'C', 't': hx(f'x,"{quoted}",y\n')})
            cases.append({'p': 'P', 'rows': [['url', 'password', 'otpauth', 'username'], [v, v, v, v]]})
            cases.append({'p': 'S', 't': hx(v)})
        for v in places(ch, 'url'):
            cases.append({'p': 'P', 'rows': [[v, 'password'], ['a', 'b']]})
        for v in places(ch, '.env') + places(ch, 'a.pem'):
            cases.append({'p': 'K', 't': hx(v)})
    cases += [{'p': 'C', 't': hx(t)} for t in ['', '\r\n', '\r\n\r\n', 'url,password\n', '\ufeffurl,password', 'a\ufeffb']]
    cases += [{'p': 'P', 'rows': rows} for rows in [
        [], [['url', 'password']], [['password']], [['url']], [['username', 'otpauth']],
        [['url', 'password', 'username', 'otpauth'], [], [], []],
        [['url', 'password', 'username', 'otpauth'], ['u'], ['u']],
        [['url', 'password', 'otpauth'], ['a', 'b', '   ']], [['url', 'password', 'otpauth'], ['', '', '']]]]
    edge = mkzip(sizes=(5,))
    cases += [{'p': 'Z', 't': b.hex()} for b in [
        b'', b'\x00' * 21, b'\x00' * 22, mkzip()[-22:], mkzip()[-21:], edge + b'\x00' * 65535, edge + b'\x00' * 65536,
        mkzip(sizes=(0xffffffff,)), mkzip(sizes=(5,), count=0xffff), mkzip(sizes=(5,), at=0xffffffff),
        mkzip(sizes=(0xfffffffe, 0xfffffffe))]]
    cases += [{'p': 'B', 't': ''}]
    cases += [{'p': 'S', 't': hx(t)} for t in ['', '.', '..', 'x' * 199 + '\U0001f600', '.' * 201]]
    cases += [{'p': 'K', 't': hx(t)} for t in ['', '.', '..']]
    for cs in cases:
        if cs['p'] == 'P':
            cs['rows'] = [[hx(x) for x in row] for row in cs['rows']]
    return cases


# LMAP-ZZ: row tables past 32 rows (the LG7-8 stack / heap row-header switch on rs/llvm), empty rows next to long ones
def table_cases():
    head = ['url', 'password', 'username', 'otpauth']
    cases = []
    for n in (32, 33, 40):
        text = 'url,password,username,otpauth\n' + ''.join(f'u{k},p{k},n{k},o{k}\n' for k in range(n - 1))
        cases.append({'p': 'C', 't': hx(text)})
        cases.append({'p': 'P', 'rows': [head] + [[f'u{k}', f'p{k}', f'n{k}', f'o{k}'] for k in range(n - 1)]})
        cases.append({'p': 'P', 'rows': [head] + [['x'] * (k % 7) if k % 3 else [] for k in range(n - 1)]})
        cases.append({'p': 'P', 'rows': [[]] * n})
    cases.append({'p': 'C', 't': hx('\n' * 40)})
    cases.append({'p': 'P', 'rows': [[]] * 3})
    cases.append({'p': 'P', 'rows': [head, [], ['a'] * 50, [], ['a', 'b']]})
    cases.append({'p': 'P', 'rows': [head + ['x'] * 60, [], ['v'] * 64]})
    for cs in cases:
        if cs['p'] == 'P':
            cs['rows'] = [[hx(x) for x in row] for row in cs['rows']]
    return cases


def gen_cases():
    r = random.Random(args.seed)
    cases = fixed_cases()
    print(f'fixed cases (LMAPWXWY-T1): {len(cases)}')
    tables = table_cases()
    print(f'fixed row-table cases (LMAP-ZZ): {len(tables)}')
    cases += tables
    cases += [{'p': 'C', 't': hx(t)} for t in CSV_PINS]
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


def build(backend, tag, root=None):
    """root: optional mutant root.pruv. Returns (exe, err)."""
    root = root or ROOT
    out = WORK / tag
    out.mkdir(exist_ok=True)
    binding = out / 'binding.rs'
    output, opts = binding, []
    if backend == 'llvm':
        output = out / 'importcsv.ll'
        opts = ['--rust-bindings', binding]
    p = subprocess.run([str(x) for x in (args.pruvc.resolve(), root, '--manifest', manifest(root), '--backend', backend,
                                         '-o', output, *opts)], capture_output=True, text=True)
    if p.returncode:
        return None, (p.stdout + p.stderr)[:2000]
    rustc = shutil.which('rustc') or str(Path.home() / '.cargo/bin/rustc')
    link = []
    if backend == 'llvm':
        clang = os.environ.get('PRUV_CLANG') or shutil.which('clang') or 'clang'
        link = llvm_lto.bench_link_args(clang, output, REPO / 'pruvc/runtime.c', rustc=rustc)
    harness = out / 'main.rs'
    harness.write_text((HERE / 'harness.rs').read_text().replace('@SOL@', str(binding)).replace('@HAND@', str(HAND))
                       .replace('@OUTIMPL@', OUTIMPL if backend == 'llvm' else ''))
    exe = out / 'runner'
    p = subprocess.run([str(x) for x in (rustc, '-O', '--edition', '2021', harness, '-o', exe, *link)],
                       capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-3000:])
    return exe, None


def judged_cases():
    cases = gen_cases()
    (WORK / 'cases.json').write_text(json.dumps(cases))
    print('cases by family:', {p: sum(cs['p'] == p for cs in cases) for p in 'CPZBSK'})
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
        if ts != want:                    # only KD-1 / KD-2 / KD-3 make the spec column differ (judge.mjs)
            kd.append(cs['p'])
        res = {'hand': h, 'pruv': s}
        for lane in lanes:
            if res[lane] != want:
                diffs.append((lane, cs, want, res[lane]))
    return (diffs, kd), None


def run_cases(cases, expect):
    failed = False
    for backend in ('rust', 'llvm'):
        exe, err = build(backend, f'rs_{backend}')
        if err:
            print(f'rs/{backend}: compile/verify failed: {err}'); failed = True; continue
        res, err = compare(exe, cases, expect)
        if err:
            print(f'rs/{backend}: runner failed: {err}'); failed = True; continue
        diffs, kd = res
        by, kinds = {}, {}
        for lane, cs, _, _ in diffs:
            by[f"{lane}:{cs['p']}"] = by.get(f"{lane}:{cs['p']}", 0) + 1
        for k in kd:
            kinds[k] = kinds.get(k, 0) + 1
        print(f'rs/{backend}: {len(cases)} cases, {len(diffs)} unexplained differences {by}; KD judged by spec: '
              f'{len(kd)} {kinds}')
        for d in diffs[:10]:
            print('  DIFF', str(d)[:400])
        failed |= bool(diffs)
    return failed


# ---------------------------------------------------------------- mutants (q_mutants style: string edits of root.pruv)
MUTANTS = [
    ('eocd_sig', 'if u32le(buf, i) == 101010256 {', 'if u32le(buf, i) == 101010257 {'),
    ('eocd_start', 'let mut i: usize = n - 21;', 'let mut i: usize = n - 22;'),
    ('eocd_window', 'min = n - 65557;', 'min = n - 65556;'),
    ('count_ffff', 'if count == 65535 || at == 4294967295 {', 'if count == 65534 || at == 4294967295 {'),
    ('at_ffffffff', 'if count == 65535 || at == 4294967295 {', 'if count == 65535 || at == 4294967294 {'),
    ('cd_46', 'if at + 46 > n || u32le(buf, at) != 33639248 {', 'if at + 47 > n || u32le(buf, at) != 33639248 {'),
    ('cd_sig', 'if at + 46 > n || u32le(buf, at) != 33639248 {', 'if at + 46 > n || u32le(buf, at) != 33639249 {'),
    ('size_inf', 'if size == 4294967295 {', 'if size == 4294967294 {'),
    ('zip_swap', '    if size == 4294967295 {\n      return ZipTotal::Unknown;', '    if size == 4294967295 {\n      return ZipTotal::Damaged;'),
    ('step_comment', '+ usize(u16le(buf, at + 30)) + usize(u16le(buf, at + 32));', '+ usize(u16le(buf, at + 30)) + usize(u16le(buf, at + 30));'),
    ('binary_8192', 'if end > 8192 {\n    end = 8192;', 'if end > 8191 {\n    end = 8191;'),
    ('space_cr', 'return b == 32 || (b >= 9 && b <= 13);', 'return b == 32 || (b >= 9 && b <= 12);'),
    ('lower_z', 'if b >= 65 && b <= 90 {\n    return b + 32;', 'if b >= 65 && b < 90 {\n    return b + 32;'),
    ('dropped_ctl', 'return b == 92 || b == 47 || b < 32 || b == 127;', 'return b == 92 || b == 47 || b < 31 || b == 127;'),
    ('dropped_del', 'return b == 92 || b == 47 || b < 32 || b == 127;', 'return b == 92 || b == 47 || b < 32 || b == 126;'),
    ('dropped_slash', 'return b == 92 || b == 47 || b < 32 || b == 127;', 'return b == 92 || b == 46 || b < 32 || b == 127;'),
    ('dot_space', 'return b == 46 || is_space(b);', 'return b == 44 || is_space(b);'),
    ('astral_w2', 'if c >= 240 {\n      w = 2;', 'if c >= 240 {\n      w = 1;'),
    ('cut_199', 'if units + w > 200 {', 'if units + w > 199 {'),
    ('cut_201', 'if units + w > 200 {', 'if units + w > 201 {'),
    ('download', 'out = string_push_str(move out, "download");', 'out = string_push_str(move out, "downlad");'),
    ('last_sep', 'while from > 0 && path[from - 1] != 47 && path[from - 1] != 92', 'while from > 0 && path[from - 1] != 47 && path[from - 1] != 91'),
    ('env_prefix', 'if len(name) >= 4 && same_at(name, 0, ".env") {', 'if len(name) >= 5 && same_at(name, 0, ".env") {'),
    ('dev_vars', '(len(name) == 9 && same_at(name, 0, ".dev.vars"))', '(len(name) >= 9 && same_at(name, 0, ".dev.vars"))'),
    ('secrets', '(len(name) == 11 && same_at(name, 0, "secrets.yml"))', '(len(name) >= 11 && same_at(name, 0, "secrets.yml"))'),
    ('ext_crt', '|| ends_with(name, ".crt")', '|| ends_with(name, ".cr")'),
    ('ext_cert', '|| ends_with(name, ".cert")', '|| ends_with(name, "cert")'),
    ('empty_row', 'if len(st.row) == 0 && len(st.field) == 0 {', 'if len(st.row) == 1 && len(st.field) == 0 {'),
    ('empty_row_kept', '  if len(st.row) == 0 && len(st.field) == 0 {\n    return;\n  }\n', ''),
    ('quote_esc', 'if i + 1 < n && text[i + 1] == 34 {', 'if i + 1 < n && text[i + 1] == 39 {'),
    # `lo == i && len(st.field) == 0` -> `lo == i` is equivalent (a closing quote is never followed by `"`, so lo == i
    # with a field already holds only right after `,` / CR / LF, which empty it); the run part is mutated instead.
    ('quote_open', '} else if c == 34 && lo == i && len(st.field) == 0 {', '} else if c == 34 && len(st.field) == 0 {'),
    ('comma', '} else if c == 44 {', '} else if c == 59 {'),
    # skipping the LF of CR LF is itself output-neutral in the TS (the LF would end a row of one empty field, which
    # endRow drops), so `== 10` -> `== 13` is equivalent; skipping some other byte is mutated instead.
    ('crlf', 'if i + 1 < n && text[i + 1] == 10 {', 'if i + 1 < n && text[i + 1] == 98 {'),
    ('cr', '} else if c == 13 {', '} else if c == 12 {'),
    ('tail_row', 'if len(st.field) != 0 || len(st.row) != 0 {', 'if len(st.field) != 0 {'),
    ('url_name', '"login_uri", "hostname"', '"login_url", "hostname"'),
    ('header_trim', '  while lo < hi && is_space(h[lo])\n', '  while lo < hi && h[lo] == 0\n'),
    ('pw_null', '  let Some(password) = find(header, password_names) else {\n    return None;\n  };', '  let Some(password) = find(header, password_names) else {\n    return Some(vec_new::<Login>());\n  };'),
    ('url_trim', 'url: cell(line, url, true),', 'url: cell(line, url, false),'),
    ('user_trim', 'name = cell(line, col, false);', 'name = cell(line, col, true);'),
    ('pw_trim', 'password: cell(line, password, false),', 'password: cell(line, password, true),'),
    ('otp_trim', 'let code: String = cell(line, col, true);', 'let code: String = cell(line, col, false);'),
    ('otp_empty_kept', 'if len(code) != 0 {', 'if len(code) >= 0 {'),
    ('otp_short', 'if len(code) != 0 {', 'if len(code) > 1 {'),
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
        exe, err = build('rust', f'mut_{name}', d / 'root.pruv')
        if err:
            found = re.search(r'"code": "(\w+)"', err)
            code = found.group(1) if found else err[:60]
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
    for backend in ('rust', 'llvm'):
        exe, err = build(backend, f'rs_{backend}')
        if err:
            print(f'rs/{backend}: compile/verify failed: {err}'); return True
        rows = {}
        for n in args.sizes.split(','):
            p = subprocess.run([str(exe), 'perf', str(args.rounds), n], capture_output=True, text=True, timeout=1800)
            if p.returncode:
                print(f'rs/{backend}: perf failed {p.stderr[-500:]}'); return True
            for line in p.stdout.splitlines():
                j = json.loads(line)
                rows[(j['lane'], j['n'])] = j
        print(f'\nrs/{backend} perf (median ns over {args.rounds} rounds; ratio = Pruv / hand; allocations and peak heap of one pass)')
        for (lane, n), j in sorted(rows.items(), key=lambda kv: (kv[0][1], kv[0][0])):
            if lane.endswith('_pruv'):
                h = rows[(lane[:-5] + '_hand', n)]
                print(f"  {lane[:-5]:<8} n={n:<8} pruv {j['median_ns']:>12} hand {h['median_ns']:>12} "
                      f"ratio {j['median_ns'] / max(h['median_ns'], 1):6.3f} allocs {j['allocs']}/{h['allocs']} "
                      f"peak {j['peak']}/{h['peak']}{'' if j['check'] == h['check'] else '  CHECK MISMATCH'}")
    return False


def check_structure():
    """the same types and fns in the same order, and per fn the same count of loops and pushes (Vec and String)"""
    hand, root = HAND.read_text(), ROOT.read_text()
    diffs = 0
    for what, pat in (('types', r'^(?:pub )?(?:struct|enum) (\w+)'), ('fns', r'^(?:pub )?fn (\w+)')):
        hd, pv = re.findall(pat, hand, re.M), re.findall(pat, root, re.M)
        print(f'structure: {what} root.pruv {len(pv)}, hand {len(hd)}, '
              + ('same names in the same order' if pv == hd else f'DIFFER {pv} != {hd}'))
        diffs += pv != hd

    def bodies(src):
        out = {}
        for m in re.finditer(r'^(?:pub )?fn (\w+).*?^}', src, re.M | re.S):
            out[m.group(1)] = re.sub(r'//.*', '', m.group(0))
        return out
    hb, rb = bodies(hand), bodies(root)
    for name in hb:
        if name not in rb:
            continue
        h = (len(re.findall(r'\b(?:while|for) ', hb[name])), len(re.findall(r'\.push(?:_str)?\(', hb[name])))
        r = (len(re.findall(r'\b(?:while|for) ', rb[name])), len(re.findall(r'\b(?:vec_push|string_push\w*)\b', rb[name])))
        if h != r:
            print(f'  {name}: hand loops/pushes {h}, root {r}')
            diffs += 1
    print(f'structure diff vs hand: {diffs} (over {len(hb)} fns)')
    return bool(diffs)


failed = check_structure()
if args.only == 'structure':
    sys.exit(1 if failed else 0)
if args.only in (None, 'cases', 'mutants'):
    failed |= check_tables()
    cases, expect = judged_cases()
    if args.only in (None, 'cases'):
        failed |= run_cases(cases, expect)
    if args.only in (None, 'mutants'):
        failed |= run_mutants(cases, expect)
if args.only in (None, 'perf'):
    failed |= run_perf()
sys.exit(1 if failed else 0)
