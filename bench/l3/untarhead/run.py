"""LMAP-BP runner: generated cases (boundaries + random) judged by Node on the Lair source at 62c32494
(src/desktop/update/untar.ts and unpack.ts pieces), hand Rust and Pruv compared on rs/rust and rs/llvm (every entry runs
on both); mutants of root.pruv; a structure check; a perf cell (M/L) against hand. Params are [u8] / str / Vec<String> /
bool / i64; results i64 / bool / String / Vec<String>.
usage: run.py [--only cases|mutants|perf] [--seed N] [--random N] [--rounds N] [--cells M,L] [--lair-copy DIR]
          [--no-verify] [--mutants a:b]"""
import os
import sys
sys.dont_write_bytecode = True
import argparse, hashlib, importlib.util, json, random, re, shutil, subprocess
from pathlib import Path
HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
LAIR = Path(os.environ.get('LAIR_REPO', str(Path.home() / 'Projects/lair')))
LAIR_COMMIT = '62c32494'
spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
c = importlib.util.module_from_spec(spec); spec.loader.exec_module(c)

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['cases', 'mutants', 'perf'])
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=6000)
ap.add_argument('--rounds', type=int, default=15)
ap.add_argument('--cells', default='M,L', help='perf cells: M (1 header block / 1 entry name) and L (10,000 each)')
ap.add_argument('--lair-copy', help='a folder holding src/desktop/update/{untar,unpack}.ts at LAIR_COMMIT')
ap.add_argument('--mutants', help='a slice a:b of MUTANTS')
ap.add_argument('--no-verify', action='store_true', help='pass --no-verify to pruvc')
args = ap.parse_args()

WORK.mkdir(exist_ok=True)
g, run = c.configure(WORK)
ROOT, MANIFEST, HAND = HERE / 'root.pruv', HERE / 'pruv.json', HERE / 'hand/untarhead.rs'

# ---------------------------------------------------------------- the lair copy
UNTAR = 'src/desktop/update/untar.ts'
UNPACK = 'src/desktop/update/unpack.ts'
# (file, line count, sha256 prefix of the whole file); ranges (first, last, sha256 prefix of the lines + '\n', first line)
FILES = {UNTAR: (224, '849b9f50f90b3456'), UNPACK: (231, '98d0577d82453ae1')}
UNTAR_RANGES = [
    (2, 3, '1e039842ec2d487c', "import type { FileHandle } from 'node:fs/promises';"),
    (11, 58, '2e0b1238c6de0ec5', 'const BLOCK = 512;'),
    (64, 168, '624f0b0e2e7ada98', '  const { archivePath, signal, badEntryName } = options;'),
]
UNPACK_RANGES = [
    (25, 27, '1197a987a5e4a105', 'function hasNonAscii(text: string): boolean {'),
    (29, 41, '6f46a4db48471f00', '/** 항목 이름이 안전한지(절대 경로·.. 거절). 어긋나면 이유 글. */'),
    (45, 47, '7911a11bb044a31f', 'function partsOf(name: string): string[] {'),
    (58, 64, '3ea1003ea9c75f94', '/** 맥 링크의 경계 루트: <무엇>.app/Contents/Frameworks 까지의 성분. 없으면 null. */'),
]
# stand-ins for lines 4-9 of untar.ts (stream / zlib / i18n / real-fs imports): `t` returns the key (with `:<problem>`),
# `mkdir` does nothing, `open` keeps the mode it was given (a size-0 file is closed inside `header`)
T_STUB = ("const t = (key: string, params?: { problem?: string }): string =>\n"
          "  key + (params && params.problem ? ':' + params.problem : '');")
UNTAR_HEAD = T_STUB + '''
let openedMode = -1;
const handle = { chmod: async () => undefined, close: async () => undefined, write: async () => ({ bytesWritten: 0 }) };
const realFs = { promises: { mkdir: async () => undefined,
  open: async (_path: string, _flags: string, mode: number) => { openedMode = mode; return handle; } } };
const { mkdir, open } = realFs.promises;'''
# lines 64-168 are the body of extractTarGz up to the stream loop; `make` runs them and sets the loop state
UNTAR_OPEN = '''export async function make(init: { badEntryName: (name: string) => string | null; topHas: boolean; top: string;
  entries: number; total: number; longName: string | null; zeros: number }) {
  const options = { archivePath: '', stagingDir: '/stage', signal: undefined as AbortSignal | undefined,
    badEntryName: init.badEntryName };'''
UNTAR_CLOSE = '''  if (init.topHas) top = init.top;
  entries = init.entries; total = init.total; longName = init.longName; zeros = init.zeros;
  return { header, finishBody, setLong: (raw: Buffer) => { body = { left: 0, pad: 0, long: [raw] }; },
    state: () => ({ top, entries, total, longName, zeros, ended, body, skip, files: [...files], dirs: [...explicitDirs] }) };
}
export const lastMode = (): number => openedMode;
export { BLOCK, MAX_BYTES, MAX_ENTRIES, MAX_LONG_NAME, text, octal, checksumOk };'''
UNPACK_TAIL = 'export { hasNonAscii, partsOf, frameworksRoot };'


def source_text(path):
    if args.lair_copy:
        return (Path(args.lair_copy) / path).read_text()
    return subprocess.run(['git', '-C', str(LAIR), 'show', f'{LAIR_COMMIT}:{path}'], capture_output=True, text=True,
                          check=True).stdout


def ranges_of(path, ranges):
    src = source_text(path)
    n, h = FILES[path]
    lines = src.split('\n')
    assert len(lines) == n + 1 and lines[-1] == '', (path, len(lines))
    assert hashlib.sha256(src.encode()).hexdigest()[:16] == h, (path, hashlib.sha256(src.encode()).hexdigest()[:16])
    out = []
    for a, b, rh, first in ranges:
        w = '\n'.join(lines[a - 1:b])
        assert lines[a - 1] == first, (path, a, lines[a - 1][:60])
        assert hashlib.sha256((w + '\n').encode()).hexdigest()[:16] == rh, (path, a, b)
        out.append(w)
    return out


def lair_copy():
    dst = WORK / 'lair'
    if dst.exists():
        shutil.rmtree(dst)
    dst.mkdir()
    imports, consts, body = ranges_of(UNTAR, UNTAR_RANGES)
    (dst / 'untar.ts').write_text('\n'.join([imports, UNTAR_HEAD, consts, UNTAR_OPEN, body, UNTAR_CLOSE]) + '\n')
    (dst / 'unpack.ts').write_text('\n'.join([T_STUB] + ranges_of(UNPACK, UNPACK_RANGES) + [UNPACK_TAIL]) + '\n')
    print(f'source: {LAIR_COMMIT} {UNTAR} {sum(b - a + 1 for a, b, _, _ in UNTAR_RANGES)} lines in {len(UNTAR_RANGES)} '
          f'ranges; {UNPACK} {sum(b - a + 1 for a, b, _, _ in UNPACK_RANGES)} lines in {len(UNPACK_RANGES)} ranges')
    return dst


# ---------------------------------------------------------------- cases
def hx(b):
    if isinstance(b, str):
        b = b.encode('utf-8')
    return b.hex() or '-'


def put(b, at, width, v):
    v = v[:width]
    b[at:at + len(v)] = v


def checksum_of(b):
    return sum(32 if 148 <= i < 156 else x for i, x in enumerate(b))


def header(name=b'a/b', prefix=b'', magic=b'ustar\x0000', flag=b'0', size=0, mode=b'0000644\x00', size_field=None,
           chk='ok', chk_field=None):
    b = bytearray(512)
    put(b, 0, 100, name)
    put(b, 100, 8, mode)
    put(b, 108, 8, b'0001750\x00')
    put(b, 116, 8, b'0001750\x00')
    put(b, 124, 12, size_field if size_field is not None else (b'%011o' % size) + b'\x00')
    put(b, 136, 12, b'14712345670\x00')
    b[156] = flag[0] if flag else 0
    put(b, 257, 8, magic)
    put(b, 345, 155, prefix)
    s = checksum_of(b)
    if chk == 'ok':
        put(b, 148, 8, b'%06o\x00 ' % s)
    elif chk == 'ok7':
        put(b, 148, 8, b'%07o\x00' % s)
    elif chk == 'sp':
        put(b, 148, 8, b' %06o ' % s)
    elif chk == 'off':
        put(b, 148, 8, b'%06o\x00 ' % (s + 1))
    else:
        put(b, 148, 8, chk_field)
    return bytes(b)


def fix_checksum(b):
    b = bytearray(b)
    put(b, 148, 8, b'%06o\x00 ' % checksum_of(b))
    return bytes(b)


POSIX, GNU = b'ustar\x0000', b'ustar  \x00'
MAGICS = [POSIX, GNU, b'ustar\x00  ', b'ustar \x00\x00', b'USTAR\x0000', b'ustar\x0001', b'\x00' * 8, b'ustar  \x01']
FLAGS = [b'0', b'\x00', b'5', b'L', b'1', b'2', b'K', b'x', b'7', b'g', b'6']
NAMES = ['a/b', 'app/x', 'app/', 'app', 'app/sub/', 'app/sub/f.txt', 'app//x', 'app/./x', 'app/../x', '../x', '..', '.',
         '', '/', '/app/x', 'C:/x', 'c:x', 'C:', '1:/x', 'app\\x', 'app/\x7f', 'app/\x1f', 'app/é', 'app/ x', 'app/x/',
         'app/x//', 'other/x', 'ap/x', 'app2/x', 'App/x', 'app/..', 'app/...', 'app/.x', 'app/..x', 'x' * 99,
         'app/' + 'y' * 95, 'app/' + 'y' * 96]
OCTALS = [b'', b' ', b'   ', b'0', b'7', b'8', b'9', b'17', b' 17', b'17 ', b'17\x00', b'17\x00 ', b'17 \x00', b' 17 ',
          b'1 7', b'1\x007', b'\x0017', b'-1', b'+1', b'0x1', b'7' * 11, b'7' * 12, b'1' + b'0' * 11, b'0' * 12,
          b'\x80', b'\x80\x00\x00\x01', b'\xff' * 12, b' \x80', b'\x7f', b'00000000017\x00', b'  \x00', b'\x00 ',
          b'\x001', b'7777777\x00', b'0000755\x00', b'0000644\x00', b'0000001\x00', b'0000010\x00', b'0000100\x00',
          b'0001000\x00', b'0000666\x00', b'0004644\x00', b'0000700\x00']
LONGS = ['', 'app/long/' + 'z' * 120, 'app/é/x', '../x', 'app/x/', 'other/y', 'app', 'app/\x00x', 'app\\x', 'app/']
TOPS = [(0, ''), (1, 'app'), (1, 'other'), (1, ''), (1, 'ap'), (1, 'é')]


def h_case(block, zeros=0, long_has=0, long='', entries=0, top_has=0, top='', total=0):
    return {'p': 'H', 'block': hx(block), 'zeros': zeros, 'long_has': long_has, 'long': hx(long), 'entries': entries,
            'top_has': top_has, 'top': hx(top), 'total': total}


def split_name(name):
    """a ustar name over 100 bytes: prefix / short at a '/'"""
    nb = name.encode('latin1')
    if len(nb) <= 100:
        return nb, b''
    cut = nb.rfind(b'/', 0, 156)
    return nb[cut + 1:], nb[:cut]


def r_bytes(r, n):
    pool = [0, 0, 0, 32, 47, 46, 48, 55, 56, 97, 0x7f, 0x80, 0xe9, 0xff, 92, 58, 76, 53]
    return bytes(r.choice(pool) if r.random() < 0.6 else r.randrange(256) for _ in range(n))


def r_name(r):
    parts = ['app', 'x', '.', '..', '', 'é', 'a\\b', 'C:', 'c:', '\x00', 'x.app', 'Contents', 'Frameworks', 'sub', ' ',
             '~', '\x7f', 'Lair.app', '.app', 'a.app']
    s = '/'.join(r.choice(parts) for _ in range(r.randint(1, 7)))
    if r.random() < 0.2:
        s = '/' + s
    if r.random() < 0.3:
        s += '/'
    return s


def gen_cases():
    r = random.Random(args.seed)
    cases = [{'p': 'K'}]
    good = header()
    # text: NUL cut, latin1, the field edges
    for blk in [header(name=b'abc'), header(name=b'\xe9\xff\x80a'), header(name=b'x' * 100), bytes(512),
                bytes(range(256)) * 2, header(name=b'a\x00b')]:
        for start, length in [(0, 100), (0, 0), (0, 1), (345, 155), (100, 8), (511, 1), (0, 512), (3, 4)]:
            cases.append({'p': 'T', 'block': hx(blk), 'start': start, 'length': length})
    # octal over the size (124, 12), mode (100, 8) and checksum (148, 8) fields
    for v in OCTALS:
        for at, width in [(124, 12), (100, 8), (148, 8), (0, 1), (0, 12)]:
            b = bytearray(512)
            put(b, at, width, v)
            cases.append({'p': 'O', 'block': hx(bytes(b)), 'start': at, 'length': width})
    # checksumOk
    for chk in ['ok', 'ok7', 'sp', 'off']:
        for name in [b'a/b', b'\xff' * 100, b'']:
            cases.append({'p': 'C', 'block': hx(header(name=name, chk=chk))})
    for raw in OCTALS:
        cases.append({'p': 'C', 'block': hx(header(chk='raw', chk_field=raw))})
    cases.append({'p': 'C', 'block': hx(bytes(512))})
    # header: zero blocks and the end state
    for zeros in (0, 1):
        for lh in (0, 1):
            cases.append(h_case(bytes(512), zeros, lh, 'app/x'))
            cases.append(h_case(good, zeros, lh, 'app/x'))
    # checksum / magic / flag / size combinations
    for magic in MAGICS:
        for flag in FLAGS:
            for size in (0, 1, 511, 512, 513, 4096, 4097):
                for chk in ('ok', 'off'):
                    blk = header(name=b'app/x', magic=magic, flag=flag, size=size, chk=chk)
                    cases.append(h_case(blk))
                    cases.append(h_case(blk, long_has=1, long='app/long'))
    for raw in OCTALS:
        cases.append(h_case(header(chk='raw', chk_field=raw)))
        for flag in (b'0', b'5', b'L'):
            cases.append(h_case(header(flag=flag, size_field=raw)))
            cases.append(h_case(header(flag=flag, mode=raw)))
    # names, prefixes, long names, tops, entries, totals
    for name in NAMES:
        nb = name.encode('latin1')
        for flag in (b'0', b'5', b'\x00'):
            for magic in (POSIX, GNU):
                blk = header(name=nb, magic=magic, flag=flag, size=0 if flag == b'5' else 100)
                for th, top in TOPS:
                    cases.append(h_case(blk, top_has=th, top=top))
            for prefix in (b'app', b'app/sub', b'', b'\x00app', b'other', b'/app', b'..', b'app/', b'\xe9'):
                cases.append(h_case(header(name=nb, prefix=prefix, flag=flag, size=0 if flag == b'5' else 7),
                                    top_has=1, top='app'))
                cases.append(h_case(header(name=nb, prefix=prefix, magic=GNU, flag=flag), top_has=0))
    for long in LONGS:
        for flag in (b'0', b'5', b'\x00', b'1'):
            for name in (b'ignored', b'', b'app/x/'):
                cases.append(h_case(header(name=name, flag=flag), long_has=1, long=long))
                cases.append(h_case(header(name=name, flag=flag), long_has=1, long=long, top_has=1, top='app'))
    for entries in (0, 1, 199998, 199999, 200000):
        for flag in (b'0', b'5', b'L', b'1'):
            cases.append(h_case(header(name=b'app/x', flag=flag, size=0 if flag == b'5' else 9), entries=entries))
    for total in (0, 8589934592 - 10, 8589934592 - 9, 8589934592, 1):
        for size in (0, 9, 10, 68719476735):
            cases.append(h_case(header(name=b'app/x', size=size), total=total))
    for mode in OCTALS:
        cases.append(h_case(header(name=b'app/x', mode=mode, size=3)))
        cases.append(h_case(header(name=b'app/x', mode=mode, size=0), total=8589934592))
    for long_size in (0, 1, 100, 4095, 4096, 4097, 68719476735):
        cases.append(h_case(header(name=b'././@LongLink', flag=b'L', size=long_size)))
        cases.append(h_case(header(name=b'././@LongLink', flag=b'L', size=long_size), long_has=1, long='app/x'))
    # long name bodies
    for body in [b'', b'\x00', b'\x00' * 10, b'app/x', b'app/x\x00', b'app/x\x00\x00\x00', b'a\x00b\x00', b'\xe9\xff\x00',
                 b'z' * 4096, b'z' * 4095 + b'\x00', b'\x80' * 10, b' app ']:
        cases.append({'p': 'B', 'body': hx(body)})
    # entry names
    fw = ['Lair.app/Contents/Frameworks/x', 'Lair.app/Contents/Frameworks', 'Lair.app/Contents/Frameworks/',
          'a/Lair.app/Contents/Frameworks/b/c', '.app/Contents/Frameworks/x', 'a.app/Contents/Frameworks/x',
          'x.app/Contents/Framework/x', 'x.APP/Contents/Frameworks/x', 'x.app/contents/Frameworks/x',
          'x.app/Contents/Frameworks/y.app/Contents/Frameworks/z', 'é.app/Contents/Frameworks/x', 'x.app.app/Contents/Frameworks/q',
          'x.app/Contents/x.app/Contents/Frameworks/q', '/x.app/Contents/Frameworks/q', 'x.app//Contents/Frameworks/q']
    for name in NAMES + LONGS + fw + ['a/b/', 'a//', '//', 'a/./', './a', 'a/', ' /a', 'Z:\\x', 'z:', '[:x', '@:x',
                                      '\t', 'a\nb', '😀', '~/x', 'a/.../b']:
        cases.append({'p': 'N', 'name': hx(name)})
    for parts in [[], ['x.app', 'Contents', 'Frameworks'], ['x.app', 'Contents', 'Frameworks', ''],
                  ['a/x.app', 'Contents', 'Frameworks', 'b'], ['', 'x.app', 'Contents', 'Frameworks', 'q'],
                  ['é.app', 'Contents', 'Frameworks', 'q'], ['.app', 'Contents', 'Frameworks', 'q']]:
        cases.append({'p': 'P', 'parts': [hx(p) for p in parts]})
    # random: valid headers with random field bytes, random names, random octal fields and bodies
    for _ in range(args.random):
        k = r.random()
        if k < 0.45:
            name = r_name(r)
            short, prefix = split_name(name) if all(ord(ch) < 256 for ch in name) else (name.encode()[:100], b'')
            flag = r.choice(FLAGS[:4] * 3 + FLAGS)
            blk = bytearray(header(name=short, prefix=prefix, magic=r.choice([POSIX] * 4 + [GNU] * 2 + MAGICS),
                                   flag=flag, size=r.choice([0, 0, 1, 100, 512, 4096, 4097, r.randrange(1 << 33)]),
                                   mode=r.choice(OCTALS[-10:])))
            for _ in range(r.choice([0, 0, 1, 2, 4])):
                at = r.choice([r.randrange(512), r.randrange(100, 108), r.randrange(124, 136), 156, r.randrange(257, 265),
                               r.randrange(345, 360)])
                blk[at] = r.choice([0, 32, 48, 55, 56, 47, 0x80, 0xff, r.randrange(256)])
            blk = bytes(blk) if r.random() < 0.2 else fix_checksum(blk)
            th, top = r.choice(TOPS + [(1, 'app')] * 3)
            lh = int(r.random() < 0.15)
            cases.append(h_case(blk, int(r.random() < 0.05), lh, r_name(r) if lh else '', r.choice([0, 5, 199999, 200000]),
                                th, top, r.choice([0, 100, 8589934592 - 50, 8589934592])))
        elif k < 0.55:
            b = bytearray(512)
            at, width = r.choice([(124, 12), (100, 8), (148, 8)])
            put(b, at, width, r_bytes(r, r.randint(0, width)) if r.random() < 0.5 else
                (b' ' * r.randint(0, 2) + bytes(r.choice(b'01234567') for _ in range(r.randint(0, width)))
                 + r.choice([b'', b'\x00', b' ', b'\x00 ', b' \x00', b'8']))[:width])
            cases.append({'p': 'O', 'block': hx(bytes(b)), 'start': at, 'length': width})
        elif k < 0.6:
            cases.append({'p': 'B', 'body': hx(r_bytes(r, r.randint(0, 300)))})
        elif k < 0.65:
            blk = r_bytes(r, 512)
            cases.append({'p': 'T', 'block': hx(blk), 'start': r.choice([0, 345, 100]), 'length': r.choice([100, 155, 8])})
        else:
            cases.append({'p': 'N', 'name': hx(r_name(r))})
    return cases


def harness_line(cs):
    p = cs['p']
    if p in ('T', 'O'):
        return f"{p} {cs['block']} {cs['start']} {cs['length']}"
    if p == 'C':
        return f"C {cs['block']}"
    if p == 'H':
        return (f"H {cs['block']} {cs['zeros']} {cs['long_has']} {cs['long']} {cs['entries']} {cs['top_has']} "
                f"{cs['top']} {cs['total']}")
    if p == 'B':
        return f"B {cs['body']}"
    if p == 'N':
        return f"N {cs['name']}"
    if p == 'P':
        return 'P ' + (','.join('k' + (h if h != '-' else '') for h in cs['parts']) or '-')
    return p


def manifest(root):
    root = Path(root)
    if root == ROOT:
        return MANIFEST
    m = root.parent / 'pruv.json'
    m.write_text(json.dumps({**json.loads(MANIFEST.read_text()), 'root': root.name}))
    return m


OUTIMPL = 'impl Text for sol::pruv_owned::PruvText { fn text(&self) -> &[u8] { self.as_slice() } }'


def build(backend, tag, root=None):
    root = root or ROOT
    out = WORK / tag
    out.mkdir(exist_ok=True)
    flags = ['--manifest', str(manifest(root))] + (['--no-verify'] if args.no_verify else [])
    sol = g.compile_pruv('rs', str(root), str(out), backend, flags)
    if sol['rc']:
        return None, sol['errors'] or sol['stderr']
    extra = []
    if sol['ll']:
        extra, err = g.build_llvm_objects(sol['ll'], 'untarhead', str(out))
        if err:
            raise RuntimeError(err)
    harness = out / 'main.rs'
    harness.write_text((HERE / 'harness.rs').read_text().replace('@SOL@', sol['rs']).replace('@HAND@', str(HAND))
                       .replace('@OUTIMPL@', OUTIMPL if extra else ''))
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
    rows = p.stdout.split('\n')[:-1]
    assert len(rows) == len(cases), (len(rows), len(cases))
    (WORK / 'cases.txt').write_text('\n'.join(harness_line(cs) for cs in cases) + '\n')
    by_p, by_out = {}, {}
    for cs, row in zip(cases, rows):
        by_p[cs['p']] = by_p.get(cs['p'], 0) + 1
        if cs['p'] == 'H':
            k = row.split('|')[1].rsplit('.', 1)[-1] if row.startswith('E|') else row[0]
            by_out[k] = by_out.get(k, 0) + 1
    print(f'judge: {len(cases)} cases {by_p}; header outcomes {dict(sorted(by_out.items()))}')
    return cases, rows


def compare(exe, cases, rows, lanes=('hand', 'pruv')):
    p = subprocess.run([str(exe), 'cases', str(WORK / 'cases.txt')], capture_output=True, text=True, timeout=1200)
    if p.returncode:
        return None, p.stderr[-800:]
    got = p.stdout.split('\n')[:-1]
    assert len(got) == len(cases)
    diffs = []
    for cs, row, line in zip(cases, rows, got):
        h, s = line.split('\t')
        res = {'hand': h, 'pruv': s}
        for lane in lanes:
            if res[lane] != row:
                diffs.append((lane, cs, row, res[lane]))
    return diffs, None


def show(cs):
    return {k: (v[:80] + '…' if isinstance(v, str) and len(v) > 80 else v) for k, v in cs.items()}


def run_cases(cases, rows):
    failed = False
    for _, backend in c.PAIRS:
        exe, err = build(backend, f'rs_{backend}')
        if err:
            print(f'rs/{backend}: compile/verify failed: {err}'); failed = True; continue
        diffs, err = compare(exe, cases, rows)
        if err:
            print(f'rs/{backend}: runner failed: {err}'); failed = True; continue
        by = {}
        for lane, _, _, _ in diffs:
            by[lane] = by.get(lane, 0) + 1
        print(f'rs/{backend}: {len(cases)} cases, {len(diffs)} unexplained differences {by}')
        for lane, cs, row, got in diffs[:10]:
            print('  DIFF', lane, show(cs), '\n    want', row[:200], '\n    got ', got[:200])
        failed |= bool(diffs)
    return failed


# ---------------------------------------------------------------- mutants (q_mutants style: string edits of root.pruv)
MUTANTS = [
    ('text_no_nul_cut', 'while end < length && block[start + end] != 0', 'while end < length && block[start + end] != 1'),
    ('octal_trail_nul_only', 'while hi > lo && (block[hi - 1] == 0 || block[hi - 1] == 32)', 'while hi > lo && block[hi - 1] == 0'),
    ('octal_digit_eight', 'if d < 48 || d > 55 {', 'if d < 48 || d > 56 {'),
    ('checksum_raw_field', 'if i >= 148 && i < 156 {', 'if i >= 148 && i < 155 {'),
    ('magic_gnu', 'eq_range(block, 257, "ustar  \\0", 0, 8)', 'eq_range(block, 257, "ustar \\0\\0", 0, 8)'),
    ('magic_posix_version', 'eq_range(block, 257, "ustar\\000", 0, 8)', 'eq_range(block, 257, "ustar\\000", 0, 6)'),
    ('prefix_on_gnu', 'if posix && block[345] != 0 {', 'if block[345] != 0 {'),
    ('long_cap_equal', 'if size == 0 || size > max_long_name() {', 'if size == 0 || size >= max_long_name() {'),
    ('long_twice', 'if flag == 76 {\n    if long_has {\n      return -2;', 'if flag == 76 {\n    if false {\n      return -2;'),
    ('flag_no_nul', 'if flag != 48 && flag != 0 && flag != 53 {', 'if flag != 48 && flag != 53 {'),
    ('entries_cap', 'if entries + 1 > max_entries() {', 'if entries > max_entries() {'),
    ('dir_size', 'if is_dir && size != 0 {', 'if is_dir && size > 1 {'),
    ('file_slash', 'if !is_dir && slash_end {\n    return -4;', 'if false && slash_end {\n    return -4;'),
    ('top_file_ok', '|| (!is_dir && first == clean)', '|| (false && first == clean)'),
    ('mode_group_bit', 'mode % 2 == 1 || (mode / 8) % 2 == 1 ||', 'mode % 2 == 1 ||'),
    ('total_equal', 'if total + size > max_bytes() {', 'if total + size >= max_bytes() {'),
    ('drive_lower_z', '(name[0] >= 97 && name[0] <= 122)', '(name[0] >= 97 && name[0] <= 121)'),
    ('parent_as_odd', 'if parent {\n    return 3;', 'if parent {\n    return 4;'),
    ('dot_part_ok', 'if b == a || (b - a == 1 && name[a] == 46) {', 'if b == a {'),
    ('frameworks_word', 'string_eq(vec_get::<String>(parts, i + 2), "Frameworks")', 'string_eq(vec_get::<String>(parts, i + 2), "Framework")'),
]


def run_mutants(cases, rows):
    mdir = WORK / 'mutants'
    mdir.mkdir(exist_ok=True)
    results = []
    src = ROOT.read_text()
    sel = MUTANTS
    if args.mutants:
        a, b = args.mutants.split(':')
        sel = MUTANTS[int(a or 0):int(b) if b else None]
    for name, old, new in sel:
        assert src.count(old) == 1, name
        d = mdir / name
        d.mkdir(exist_ok=True)
        (d / 'root.pruv').write_text(src.replace(old, new))
        exe, err = build('rust', f'mut_{name}', d / 'root.pruv')
        if err:
            code = err[0].get('code') if isinstance(err, list) and err and isinstance(err[0], dict) else str(err)[:60]
            status = f'rejected ({code})'
        else:
            res, rerr = compare(exe, cases, rows, lanes=('pruv',))
            status = 'detected (runner failed)' if rerr else f'detected ({len(res)} cases)' if res else 'SURVIVED'
        results.append({'mutant': name, 'status': status})
        print(f'mutant {name}: {status}', flush=True)
    (WORK / 'mutants.json').write_text(json.dumps(results, indent=1))
    return any(r['status'] == 'SURVIVED' for r in results)


# ---------------------------------------------------------------- perf
def run_perf():
    for _, backend in c.PAIRS:
        exe, err = build(backend, f'rs_{backend}')
        if err:
            print(f'rs/{backend}: compile/verify failed: {err}'); continue
        rows = {}
        for cell in args.cells.split(','):
            p = subprocess.run([str(exe), 'perf', str(args.rounds), cell], capture_output=True, text=True, timeout=1800)
            if p.returncode:
                print(f'rs/{backend}: perf failed {p.stderr[-500:]}'); break
            for line in p.stdout.splitlines():
                j = json.loads(line)
                rows[(j['lane'], j['n'])] = j
        print(f'\nrs/{backend} perf (median ns per round over {args.rounds} rounds; ratio = Pruv / hand; allocs per round)')
        for (lane, n), j in rows.items():
            if lane.endswith('_pruv'):
                h = rows[(lane[:-5] + '_hand', n)]
                print(f"  {lane[:-5]:<8} {n:<2} pruv {j['median_ns']:>12} hand {h['median_ns']:>12} "
                      f"ratio {j['median_ns'] / max(h['median_ns'], 1):6.3f} allocs {j['allocs_per_round']}/{h['allocs_per_round']}"
                      f"{'' if j['check'] == h['check'] else '  CHECK MISMATCH'}")


def check_structure():
    """the fn names of root.pruv and the hand, in file order (same pieces, same order)"""
    pat = re.compile(r'^(?:pub )?fn (\w+)', re.M)
    pv, hd = pat.findall(ROOT.read_text()), pat.findall(HAND.read_text())
    print(f'structure: {len(pv)} fns in root.pruv, {len(hd)} in hand, '
          + ('same names in the same order' if pv == hd else f'DIFFER {[(a, b) for a, b in zip(pv, hd) if a != b][:5]}'))
    return pv != hd


failed = check_structure()
if args.only in (None, 'cases', 'mutants'):
    cases, rows = judged_cases()
    if args.only in (None, 'cases'):
        failed |= run_cases(cases, rows)
    if args.only in (None, 'mutants'):
        failed |= run_mutants(cases, rows)
if args.only in (None, 'perf'):
    run_perf()
sys.exit(1 if failed else 0)
