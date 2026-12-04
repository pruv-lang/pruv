"""LMAP-AL runner: generated cases (boundaries + random) judged by Node on the Lair source at 657ef63e, hand Rust and
Pruv compared on rs/rust and rs/llvm; mutants of root.pruv; a small perf cell (M/L pixel counts) against hand.
usage: run.py [--only cases|mutants|perf] [--seed N] [--random N] [--rounds N] [--sizes M,L] [--lair-copy DIR]"""
import sys
sys.dont_write_bytecode = True
import argparse, importlib.util, json, random, shutil, struct, subprocess
from pathlib import Path
HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
LAIR = Path('/Users/spica4345/Projects/lair')
LAIR_COMMIT = '657ef63e'
SRC = 'src/documents/image-shrink.ts'
spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
c = importlib.util.module_from_spec(spec); spec.loader.exec_module(c)

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['cases', 'mutants', 'perf'])
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=3000)
ap.add_argument('--rounds', type=int, default=9)
ap.add_argument('--sizes', default='300000,12000000', help='perf pixel counts for the M and L cells')
ap.add_argument('--lair-copy', help='a folder holding src/documents/image-shrink.ts at LAIR_COMMIT (lanes without the Lair repo)')
args = ap.parse_args()

WORK.mkdir(exist_ok=True)
g, run = c.configure(WORK)
FLAGS = ['--manifest', str(HERE / 'pruv.json')]

# The exact source lines judged (each block asserted once, in order); the rest of the file (the jpeg-js import,
# QUALITY and shrinkJpeg) is not copied, so Node never loads jpeg-js.
JUDGED = [
    'export const IMAGE_LONG_SIDE = 2000;',
    'function isJpeg(bytes: Uint8Array): boolean {\n'
    '  return bytes.length >= 4 && bytes[0] === 0xff && bytes[1] === 0xd8 && bytes[2] === 0xff;\n'
    '}',
    'function orientationFromTiff(bytes: Uint8Array, tiff: number, end: number): number {\n'
    '  if (tiff + 8 > end) return 1;\n'
    '  let little: boolean;\n'
    '  if (bytes[tiff] === 0x49 && bytes[tiff + 1] === 0x49) little = true;\n'
    '  else if (bytes[tiff] === 0x4d && bytes[tiff + 1] === 0x4d) little = false;\n'
    '  else return 1;\n'
    '  const u16 = (at: number): number => (little ? bytes[at] | (bytes[at + 1] << 8) : (bytes[at] << 8) | bytes[at + 1]);\n'
    '  const u32 = (at: number): number => (little\n'
    '    ? (bytes[at] | (bytes[at + 1] << 8) | (bytes[at + 2] << 16) | (bytes[at + 3] << 24)) >>> 0\n'
    '    : ((bytes[at] << 24) | (bytes[at + 1] << 16) | (bytes[at + 2] << 8) | bytes[at + 3]) >>> 0);\n'
    '  if (u16(tiff + 2) !== 42) return 1;\n'
    '  const ifd = tiff + u32(tiff + 4);\n'
    '  if (ifd + 2 > end) return 1;\n'
    '  const count = u16(ifd);\n'
    '  for (let i = 0; i < count; i += 1) {\n'
    '    const entry = ifd + 2 + i * 12;\n'
    '    if (entry + 12 > end) return 1;\n'
    '    if (u16(entry) !== 0x0112) continue;\n'
    '    const value = u16(entry + 8);\n'
    '    return value >= 1 && value <= 8 ? value : 1;\n'
    '  }\n'
    '  return 1;\n'
    '}',
    'function readOrientation(bytes: Uint8Array): number {\n'
    '  let pos = 2;\n'
    '  while (pos + 4 <= bytes.length) {\n'
    '    if (bytes[pos] !== 0xff) return 1;\n'
    '    const marker = bytes[pos + 1];\n'
    '    if (marker === 0xff) { pos += 1; continue; }\n'
    '    if (marker === 0xd8 || marker === 0x01 || (marker >= 0xd0 && marker <= 0xd7)) { pos += 2; continue; }\n'
    '    if (marker === 0xda || marker === 0xd9) return 1;\n'
    '    const length = (bytes[pos + 2] << 8) | bytes[pos + 3];\n'
    '    if (length < 2) return 1;\n'
    '    const end = Math.min(pos + 2 + length, bytes.length);\n'
    '    if (marker === 0xe1 && pos + 10 <= end\n'
    '      && bytes[pos + 4] === 0x45 && bytes[pos + 5] === 0x78 && bytes[pos + 6] === 0x69 && bytes[pos + 7] === 0x66\n'
    '      && bytes[pos + 8] === 0 && bytes[pos + 9] === 0) {\n'
    '      return orientationFromTiff(bytes, pos + 10, end);\n'
    '    }\n'
    '    pos += 2 + length;\n'
    '  }\n'
    '  return 1;\n'
    '}',
    'function boxShrink(src: Uint8Array, width: number, height: number, outWidth: number, outHeight: number): Uint8ClampedArray {\n'
    '  const out = new Uint8ClampedArray(outWidth * outHeight * 4);\n'
    '  const xEdges = new Int32Array(outWidth + 1);\n'
    '  for (let ox = 0; ox <= outWidth; ox += 1) xEdges[ox] = Math.floor(ox * width / outWidth);\n'
    '  let write = 0;\n'
    '  for (let oy = 0; oy < outHeight; oy += 1) {\n'
    '    const y0 = Math.floor(oy * height / outHeight);\n'
    '    const y1 = Math.max(y0 + 1, Math.floor((oy + 1) * height / outHeight));\n'
    '    for (let ox = 0; ox < outWidth; ox += 1) {\n'
    '      const x0 = xEdges[ox];\n'
    '      const x1 = Math.max(x0 + 1, xEdges[ox + 1]);\n'
    '      let r = 0;\n'
    '      let g = 0;\n'
    '      let b = 0;\n'
    '      for (let y = y0; y < y1; y += 1) {\n'
    '        let read = (y * width + x0) * 4;\n'
    '        for (let x = x0; x < x1; x += 1) {\n'
    '          r += src[read];\n'
    '          g += src[read + 1];\n'
    '          b += src[read + 2];\n'
    '          read += 4;\n'
    '        }\n'
    '      }\n'
    '      const n = (y1 - y0) * (x1 - x0);\n'
    '      out[write] = Math.round(r / n);\n'
    '      out[write + 1] = Math.round(g / n);\n'
    '      out[write + 2] = Math.round(b / n);\n'
    '      out[write + 3] = 255;\n'
    '      write += 4;\n'
    '    }\n'
    '  }\n'
    '  return out;\n'
    '}',
    'function applyOrientation(pixels: Uint8ClampedArray, width: number, height: number, orientation: number): { data: Uint8ClampedArray; width: number; height: number } {\n'
    '  if (orientation === 1) return { data: pixels, width, height };\n'
    '  const swap = orientation >= 5;\n'
    '  const outWidth = swap ? height : width;\n'
    '  const outHeight = swap ? width : height;\n'
    '  const out = new Uint8ClampedArray(outWidth * outHeight * 4);\n'
    '  const from = new Uint32Array(pixels.buffer, pixels.byteOffset, width * height);\n'
    '  const to = new Uint32Array(out.buffer, out.byteOffset, outWidth * outHeight);\n'
    '  for (let y = 0; y < height; y += 1) {\n'
    '    for (let x = 0; x < width; x += 1) {\n'
    '      let dx = x;\n'
    '      let dy = y;\n'
    '      if (orientation === 2) { dx = width - 1 - x; }\n'
    '      else if (orientation === 3) { dx = width - 1 - x; dy = height - 1 - y; }\n'
    '      else if (orientation === 4) { dy = height - 1 - y; }\n'
    '      else if (orientation === 5) { dx = y; dy = x; }\n'
    '      else if (orientation === 6) { dx = height - 1 - y; dy = x; }\n'
    '      else if (orientation === 7) { dx = height - 1 - y; dy = width - 1 - x; }\n'
    '      else { dx = y; dy = width - 1 - x; }\n'
    '      to[dy * outWidth + dx] = from[y * width + x];\n'
    '    }\n'
    '  }\n'
    '  return { data: out, width: outWidth, height: outHeight };\n'
    '}',
]
EXPORT = 'export { isJpeg, orientationFromTiff, readOrientation, boxShrink, applyOrientation };'


# ---------------------------------------------------------------- cases
def lair_copy():
    """image.ts: the judged blocks of image-shrink.ts as of LAIR_COMMIT (git show, or --lair-copy) and one export."""
    dst = WORK / 'lair'
    if dst.exists():
        shutil.rmtree(dst)
    dst.mkdir()
    if args.lair_copy:
        text = (Path(args.lair_copy) / SRC).read_text()
    else:
        text = subprocess.run(['git', '-C', str(LAIR), 'show', f'{LAIR_COMMIT}:{SRC}'], capture_output=True, text=True,
                              check=True).stdout
    lines = text.split('\n')
    for w in JUDGED:
        n = w.count('\n') + 1
        hits = sum(1 for i in range(len(lines)) if '\n'.join(lines[i:i + n]) == w)
        assert hits == 1, (w[:40], hits)
    (dst / 'image.ts').write_text('\n'.join(JUDGED + [EXPORT]) + '\n')
    return dst


def u16(order, v):
    return struct.pack('<H' if order == 'II' else '>H', v & 0xffff)


def u32(order, v):
    return struct.pack('<I' if order == 'II' else '>I', v & 0xffffffff)


def tiff(r, order='II', orient=6, ntags=3, at=1, magic=42, ifd=8, count=None, gap=0):
    """A TIFF header and IFD0 with `ntags` entries; the orientation tag (0x0112) is entry `at` (or none if at < 0)."""
    t = order.encode() if order in ('II', 'MM') else order
    o = order if order in ('II', 'MM') else 'II'
    t += u16(o, magic) + u32(o, ifd) + bytes(gap)
    t += u16(o, ntags if count is None else count)
    for k in range(ntags):
        tag = 0x0112 if k == at else r.choice([0x010f, 0x0110, 0x011a, 0x0132, 0x8769, 0x0111, 0x0113, 0x1201])
        val = orient if k == at else r.randint(0, 70000)
        t += u16(o, tag) + u16(o, 3) + u32(o, 1) + u16(o, val) + u16(o, r.randint(0, 65535))
    return t


def seg(marker, payload, length=None):
    n = len(payload) + 2 if length is None else length
    return bytes([0xff, marker]) + struct.pack('>H', n & 0xffff) + payload


def exif(t):
    return b'Exif\0\0' + t


def rand_tiff(r):
    k = r.random()
    order = r.choice(['II', 'MM', 'II', 'MM', b'IM', b'MI', b'ii'])
    orient = r.choice([0, 1, 2, 3, 4, 5, 6, 7, 8, 8, 9, 255, 256, 0x0601, 65535]) if k < 0.7 else r.randint(0, 65535)
    ntags = r.choice([0, 1, 2, 3, 8, 20])
    at = r.randint(-1, max(ntags - 1, 0))
    magic = 42 if r.random() < 0.85 else r.choice([0, 43, 0x2a00, 41])
    gap = r.choice([0, 0, 0, 1, 4, 30])
    ifd = 8 + gap if r.random() < 0.8 else r.choice([0, 1, 7, 9, 200, 0xffffffff, 0x80000000, 0x7fffffff, 65536])
    count = None if r.random() < 0.8 else r.choice([0, 1, ntags + 1, 65535, 0x8000])
    return tiff(r, order, orient, ntags, at, magic, ifd, count, gap)


def rand_jpeg(r):
    """SOI, a few segments (fill bytes, RST / TEM markers, APPn, lying lengths), maybe an APP1 Exif, then SOS or EOI,
    then optional truncation or a flipped byte."""
    b = bytearray(b'\xff\xd8')
    for _ in range(r.randint(0, 5)):
        k = r.random()
        if k < 0.15:
            b += b'\xff' * r.randint(1, 3)
            b += seg(r.choice([0xe0, 0xe2, 0xdb, 0xc0, 0xc4]), bytes(r.randint(0, 20)))
        elif k < 0.3:
            b += bytes([0xff, r.choice([0xd0, 0xd3, 0xd7, 0x01, 0xd8, 0xcf, 0xdb])])
        elif k < 0.45:
            b += seg(0xe1, b'XMP\0' + bytes(r.randint(0, 12)))
        elif k < 0.7:
            b += seg(0xe1, exif(rand_tiff(r)))
        elif k < 0.8:
            payload = exif(rand_tiff(r))
            b += seg(0xe1, payload, r.choice([0, 1, 2, 3, 8, 9, len(payload) + 2 - r.randint(1, 10), len(payload) + 50, 65535]))
        elif k < 0.9:
            b += seg(r.choice([0xe0, 0xed, 0xfe]), bytes(r.randint(0, 30)), r.choice([None, None, 2, 0, 1, 70]))
        else:
            b += seg(0xe1, r.choice([b'Exif\0', b'Exif\0\1', b'exif\0\0', b'Exif']) + rand_tiff(r))
    end = r.random()
    if end < 0.4:
        b += b'\xff\xda\x00\x08' + bytes(6)
    elif end < 0.5:
        b += b'\xff\xd9'
    if r.random() < 0.25 and len(b) > 2:
        b = b[:r.randint(0, len(b))]
    if r.random() < 0.1 and len(b) > 2:
        b[r.randrange(len(b))] = r.randrange(256)
    if r.random() < 0.05:
        b[0:2] = bytes([r.randrange(256), r.randrange(256)])
    return bytes(b)


BOX_SIZES = [(1, 1, 1, 1), (2, 1, 1, 1), (1, 2, 1, 1), (2, 2, 1, 1), (3, 3, 2, 2), (5, 3, 2, 1), (7, 5, 3, 2),
             (4, 4, 4, 4), (2, 2, 5, 3), (1, 7, 1, 3), (3, 1, 7, 2), (9, 9, 4, 4), (16, 9, 3, 7), (31, 17, 30, 16),
             (40, 30, 20, 15), (13, 1, 2, 1), (1, 13, 1, 2)]


def scaled(w, h):
    long = max(w, h)
    if long <= 2000:
        return w, h
    return max(1, int(w * 2000 / long + 0.5)), max(1, int(h * 2000 / long + 0.5))


BIG = [(4032, 3024), (3000, 2001), (2001, 1), (1, 2001), (65535, 3), (2001, 2001)]


def gen_cases():
    r = random.Random(args.seed)
    cases = [{'p': 'C'}]
    # isJpeg
    for h in ['', 'ff', 'ffd8', 'ffd8ff', 'ffd8ff00', 'ffd8ffe0', 'ffd8fe00', 'fed8ff00', 'ffd9ff00', 'ffd8ffd8ff', '00ffd8ff']:
        cases.append({'p': 'J', 'b': h})
    for _ in range(args.random // 10):
        cases.append({'p': 'J', 'b': bytes(r.choice([0xff, 0xd8, 0, 0xfe]) for _ in range(r.randint(0, 6))).hex()})
    # readOrientation: hand-made boundaries, then random streams
    good = lambda o, order='II': b'\xff\xd8' + seg(0xe1, exif(tiff(r, order, o))) + b'\xff\xda\x00\x02'
    fixed = [b'', b'\xff\xd8', b'\xff\xd8\xff', b'\xff\xd8\xff\xe1', b'\xff\xd8\xff\xe1\x00',
             b'\xff\xd8\x00\xe1\x00\x10', b'\xff\xd8\xff\xff\xff\xd9\x00\x00', b'\xff\xd8\xff\xda\x00\x02']
    for o in range(0, 10):
        for order in ('II', 'MM'):
            fixed.append(good(o, order))
    full = good(6)
    for cut in range(len(full) + 1):          # every truncation of one good file
        fixed.append(full[:cut])
    for lie in [0, 1, 2, 3, 9, 10, 11, 16, 17, 18, 19, 20, 21, 40, 41, 42, 43, 44, 45, 46, 47, 48, 60, 65535]:
        payload = exif(tiff(r, 'MM', 3))
        fixed.append(b'\xff\xd8' + seg(0xe1, payload, lie) + seg(0xe1, exif(tiff(r, 'II', 8))))
    for f in fixed:
        cases.append({'p': 'O', 'b': f.hex()})
    for _ in range(args.random):
        cases.append({'p': 'O', 'b': rand_jpeg(r).hex()})
    # orientationFromTiff directly: every tiff / end around the header and the entries of one table
    t = b'..' + tiff(r, 'II', 5, 3, 2)
    for tf in range(0, 4):
        for end in range(0, len(t) + 1):
            cases.append({'p': 'T', 'b': t.hex(), 'tiff': tf, 'end': end})
    for _ in range(args.random // 2):
        b = bytes(r.randint(0, 3)) + rand_tiff(r) + bytes(r.randint(0, 3))
        tf = r.randint(0, min(4, len(b)))
        end = r.choice([len(b), len(b), r.randint(0, len(b)), r.randint(-3, len(b))])
        cases.append({'p': 'T', 'b': b.hex(), 'tiff': tf, 'end': end})
    # boxShrink
    for (w, h, ow, oh) in BOX_SIZES:
        for pat in range(6):
            cases.append({'p': 'B', 'w': w, 'h': h, 'ow': ow, 'oh': oh, 'pat': pat, 'seed': 7})
    for (w, h) in BIG:
        ow, oh = scaled(w, h)
        cases.append({'p': 'B', 'w': w, 'h': h, 'ow': ow, 'oh': oh, 'pat': r.choice([0, 3, 4]), 'seed': 11})
    for _ in range(args.random // 4):
        w, h = r.randint(1, 40), r.randint(1, 40)
        ow = r.randint(1, w + 3) if r.random() < 0.2 else r.randint(1, w)
        oh = r.randint(1, h + 3) if r.random() < 0.2 else r.randint(1, h)
        cases.append({'p': 'B', 'w': w, 'h': h, 'ow': ow, 'oh': oh, 'pat': r.randint(0, 5), 'seed': r.randint(1, 2 ** 32 - 1)})
    # applyOrientation: all 8 orientations on edge sizes, then random
    for (w, h) in [(0, 0), (0, 3), (3, 0), (1, 1), (1, 5), (5, 1), (2, 3), (3, 2), (4, 4), (7, 3)]:
        for o in range(1, 9):
            cases.append({'p': 'A', 'w': w, 'h': h, 'o': o, 'pat': 0, 'seed': 3})
    for o in range(1, 9):
        cases.append({'p': 'A', 'w': 2000, 'h': 1500, 'o': o, 'pat': 0, 'seed': 5})
    for _ in range(args.random // 4):
        cases.append({'p': 'A', 'w': r.randint(1, 30), 'h': r.randint(1, 30), 'o': r.randint(1, 8), 'pat': r.choice([0, 5]),
                      'seed': r.randint(1, 2 ** 32 - 1)})
    # R: the integer forms against the TS float forms (judge only), on boundary and random operands below 2^32
    rs = []
    for n in [1, 2, 3, 4, 7, 255, 256, 65535, 65536, 2 ** 24 - 1, 2 ** 31, 2 ** 32 - 2, 2 ** 32 - 1]:
        for k in [0, 1, 2, 127, 254, 255]:
            for d in [0, n // 2 - 1, n // 2, n // 2 + 1, n - 1]:
                v = k * n + d
                if 0 <= d < n and v < 2 ** 32:
                    rs.append((v, n))
    for _ in range(args.random):
        n = r.choice([r.randint(1, 100), r.randint(1, 2 ** 32 - 1), 2 * r.randint(1, 2 ** 31 - 1)])
        k = r.randint(0, 255)
        d = r.choice([n // 2, n // 2 + r.choice([-1, 1]), r.randint(0, n - 1)])
        v = k * n + d
        if 0 <= d < n and v < 2 ** 32:
            rs.append((v, n))
    for v, n in rs:
        cases.append({'p': 'R', 'k': 'round', 'a': v, 'b': n})
    for _ in range(args.random):
        cc = r.randint(1, 65535)
        a = r.randint(0, cc)
        b = r.choice([r.randint(1, 65535), cc, cc * r.randint(1, 3) % 65536 or 1])
        cases.append({'p': 'R', 'k': 'floor', 'a': a, 'b': b, 'c': cc})
    for cc in [1, 2, 3, 1500, 2000, 65535]:
        for a in [0, 1, cc - 1, cc]:
            for b in [1, 2000, 2001, 4032, 65535]:
                cases.append({'p': 'R', 'k': 'floor', 'a': a, 'b': b, 'c': cc})
    return cases


def harness_line(cs):
    p = cs['p']
    if p == 'C':
        return 'C'
    if p in 'JO':
        return f"{p} {cs['b'] or '-'}"
    if p == 'T':
        return f"T {cs['b'] or '-'} {cs['tiff']} {cs['end']}"
    if p == 'B':
        return f"B {cs['w']} {cs['h']} {cs['ow']} {cs['oh']} {cs['pat']} {cs['seed']}"
    if p == 'A':
        return f"A {cs['w']} {cs['h']} {cs['o']} {cs['pat']} {cs['seed']}"
    return None                                            # R: judged by Node only


# rs/llvm: the exact codegen error that makes a cell wait on a gap (checked, not assumed), as LMAP-O did for LG-25.
# apply_orientation takes the pixel array (`take pixels: [u8]`, so orientation 1 hands the same buffer back as TS
# does); rs/llvm has no owned-array entry parameter yet. The rest of the module (box_shrink's [u8] result included)
# runs on rs/llvm from the same source with apply_orientation cut off its end, and the A cells wait.
LLVM_WAIT = {'code': 'unsupported_type',
             'message': 'crate::apply_orientation has a take array parameter, which needs the Rust backend'}
APPLY_CUT = '\npub fn apply_orientation('
APPLY_STUB = ('\npub fn apply_orientation(_p: Vec<u8>, _w: i64, _h: i64, _o: i64) -> Vec<u8> '
              '{ unreachable!("rs/llvm: A cells wait on LLVM_WAIT") }\n')


def build(backend, src, tag, manifest=None, stub=''):
    out = WORK / tag
    out.mkdir(exist_ok=True)
    built = g.compile_pruv('rs', str(src), str(out), backend, ['--manifest', str(manifest or HERE / 'pruv.json')])
    if built['rc']:
        return None, built['errors'] or built['stderr']
    if stub:
        Path(built['rs']).write_text(Path(built['rs']).read_text() + stub)
    extra = []
    if built['ll']:
        extra, err = g.build_llvm_objects(built['ll'], 'jpegorient', str(out))
        if err:
            raise RuntimeError(err)
    harness = out / 'main.rs'
    harness.write_text((HERE / 'harness.rs').read_text().replace('@SOL@', built['rs'])
                       .replace('@HAND@', str(HERE / 'hand' / 'jpegorient.rs')).replace('@OUTIMPL@', OUTIMPL.get(backend, '')))
    exe = out / 'runner'
    p = subprocess.run([g.RUSTC, '-O', '--edition', '2021', str(harness), '-o', str(exe), *extra], capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-3000:])
    return exe, None


OUTIMPL = {}


def judged_cases():
    cases = gen_cases()
    (WORK / 'cases.json').write_text(json.dumps(cases))
    lair = lair_copy()
    p = subprocess.run(['node', str(HERE / 'judge.mjs'), str(lair), str(WORK / 'cases.json')], capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-2000:])
    expect = p.stdout.splitlines()
    assert len(expect) == len(cases)
    rbad = [(cs, e) for cs, e in zip(cases, expect) if cs['p'] == 'R' and len(set(e.split('|'))) != 1]
    nr = sum(1 for cs in cases if cs['p'] == 'R')
    print(f'judge: integer forms vs TS float forms (LG-20 check): {nr} cells, {len(rbad)} differ {rbad[:5]}')
    keep = [(cs, e) for cs, e in zip(cases, expect) if cs['p'] != 'R']
    (WORK / 'cases.txt').write_text('\n'.join(harness_line(cs) for cs, _ in keep) + '\n')
    return [cs for cs, _ in keep], [e for _, e in keep], bool(rbad)


def compare(exe, cases, expect, lanes=('hand', 'pruv'), case_file=None):
    p = subprocess.run([str(exe), 'cases', str(case_file or WORK / 'cases.txt')], capture_output=True, text=True, timeout=1200)
    if p.returncode:
        return None, p.stderr[-500:]
    got = p.stdout.splitlines()
    diffs = []
    for cs, e, line in zip(cases, expect, got):
        h, s = line.split('|')
        ts, want = e.split('|')
        res = {'hand': h, 'pruv': s}
        for lane in lanes:
            if res[lane] != want:
                diffs.append((lane, cs, want, res[lane]))
    return diffs, None


def llvm_cut():
    """If rs/llvm rejects root.pruv with exactly LLVM_WAIT, build root.pruv minus apply_orientation (cut off the end of
    the file) with a stub for the harness; else None."""
    exe, err = build('llvm', HERE / 'root.pruv', 'rs_llvm')
    if not err:
        return exe, None
    if not (isinstance(err, list) and len(err) == 1 and all(err[0].get(k) == v for k, v in LLVM_WAIT.items())):
        return None, err
    print(f"rs/llvm: wait: {err[0]['stage']}/{err[0]['code']} at root.pruv:{err[0]['line']}: {err[0]['message']}")
    src = (HERE / 'root.pruv').read_text()
    assert src.count(APPLY_CUT) == 1
    cut = WORK / 'llvm_cut'
    cut.mkdir(exist_ok=True)
    (cut / 'root.pruv').write_text(src[:src.index(APPLY_CUT)] + '\n')
    (cut / 'pruv.json').write_text((HERE / 'pruv.json').read_text())
    exe, err = build('llvm', cut / 'root.pruv', 'rs_llvm_cut', cut / 'pruv.json', APPLY_STUB)
    return exe, err


def run_cases(cases, expect):
    failed = False
    for _, backend in c.PAIRS:
        if backend == 'llvm':
            exe, err = llvm_cut()
        else:
            exe, err = build(backend, HERE / 'root.pruv', f'rs_{backend}')
        if err:
            print(f'rs/{backend}: compile/verify failed: {err}'); failed = True; continue
        if backend == 'llvm' and 'cut' in str(exe):
            keep = [i for i, cs in enumerate(cases) if cs['p'] != 'A']
            print(f'rs/llvm: {len(cases) - len(keep)} A cells wait (apply_orientation cut)')
            cases_b, expect_b = [cases[i] for i in keep], [expect[i] for i in keep]
            (WORK / 'cases_llvm.txt').write_text('\n'.join(harness_line(cs) for cs in cases_b) + '\n')
            diffs, err = compare(exe, cases_b, expect_b, case_file=WORK / 'cases_llvm.txt')
            cases_show = cases_b
        else:
            diffs, err = compare(exe, cases, expect)
            cases_show = cases
        if err:
            print(f'rs/{backend}: runner failed: {err}'); failed = True; continue
        by, count = {}, {}
        for cs in cases_show:
            count[cs['p']] = count.get(cs['p'], 0) + 1
        for _, cs, _, _ in diffs:
            by[cs['p']] = by.get(cs['p'], 0) + 1
        print(f'rs/{backend}: {len(cases_show)} cases {count}, {len(diffs)} unexplained differences {by}')
        for d in diffs[:10]:
            print('  DIFF', str(d)[:300])
        failed |= bool(diffs)
    return failed


# ---------------------------------------------------------------- mutants (q_mutants style: string edits of root.pruv)
MUTANTS = [
    ('tiff_order_swap', '    little = true;', '    little = false;'),
    ('tiff_magic_43', 'if u16_at(bytes, tiff + 2, little) != 42 {', 'if u16_at(bytes, tiff + 2, little) != 43 {'),
    ('tiff_value_lt_8', 'if value >= 1 && value <= 8 {', 'if value >= 1 && value < 8 {'),
    ('tiff_entry_end_ge', 'if entry + 12 > end {', 'if entry + 12 >= end {'),
    ('tiff_tag_0113', '!= 274 {', '!= 275 {'),
    ('orient_rst_d6', '(marker >= 208 && marker <= 215)', '(marker >= 208 && marker <= 214)'),
    ('orient_app0', 'if marker == 225 && pos + 10 <= end', 'if marker == 224 && pos + 10 <= end'),
    ('orient_no_clamp', '      end = n;\n', '      end = end;\n'),
    ('orient_skip_len', '    pos = pos + 2 + length;\n  }', '    pos = pos + length;\n  }'),
    ('shrink_floor', 'out[write] = (2 * r + n) / (2 * n);', 'out[write] = r / n;'),
    ('shrink_edge_min0', '    if y1 < y0 + 1 {', '    if y1 < y0 {'),
    ('shrink_alpha', 'out[write + 3] = 255;', 'out[write + 3] = 254;'),
    ('apply_swap_ge6', 'let swap: bool = orientation >= 5;', 'let swap: bool = orientation >= 6;'),
    ('apply_6_as_5', '} else if orientation == 6 {\n        dx = height - 1 - y;', '} else if orientation == 6 {\n        dx = y;'),
]


def run_mutants(cases, expect):
    src = (HERE / 'root.pruv').read_text()
    mdir = WORK / 'mutants'
    mdir.mkdir(exist_ok=True)
    (mdir / 'pruv.json').write_text((HERE / 'pruv.json').read_text())
    results = []
    for name, old, new in MUTANTS:
        assert src.count(old) == 1, name
        (mdir / 'root.pruv').write_text(src.replace(old, new))
        exe, err = build('rust', mdir / 'root.pruv', f'mut_{name}', mdir / 'pruv.json')
        if err:
            code = err[0].get('code') if isinstance(err, list) and err else str(err)[:60]
            status = f'rejected ({code})'
        else:
            diffs, rerr = compare(exe, cases, expect, lanes=('pruv',))
            status = 'detected (runner failed)' if rerr else f'detected ({len(diffs)} cases)' if diffs else 'SURVIVED'
        results.append({'mutant': name, 'status': status})
        print(f'mutant {name}: {status}', flush=True)
    (WORK / 'mutants.json').write_text(json.dumps(results, indent=1))
    return any(r['status'] == 'SURVIVED' for r in results)


# ---------------------------------------------------------------- perf
def run_perf():
    for _, backend in c.PAIRS:
        exe, err = llvm_cut() if backend == 'llvm' else build(backend, HERE / 'root.pruv', f'rs_{backend}')
        cut = 'cut' in str(exe)
        if err:
            print(f'rs/{backend}: compile/verify failed: {err}'); continue
        rows = {}
        for n in args.sizes.split(','):
            p = subprocess.run([str(exe), 'perf', str(args.rounds), n] + (['shrink'] if cut else []), capture_output=True, text=True, timeout=3600)
            if p.returncode:
                print(f'rs/{backend}: perf failed {p.stderr[-500:]}'); break
            for line in p.stdout.splitlines():
                j = json.loads(line)
                rows[(j['lane'], j['n'])] = j
        print(f'\nrs/{backend} perf (median ns over {args.rounds} rounds; ratio = Pruv / hand; allocs per round)')
        for (lane, n), j in sorted(rows.items(), key=lambda kv: (kv[0][1], kv[0][0])):
            if lane.endswith('_pruv'):
                h = rows[(lane[:-5] + '_hand', n)]
                print(f"  {lane[:-5]:<8} n={n:<9} pruv {j['median_ns']:>12} hand {h['median_ns']:>12} "
                      f"ratio {j['median_ns'] / max(h['median_ns'], 1):6.3f} allocs {j['allocs_per_round']}/{h['allocs_per_round']}"
                      f"{'' if j['check'] == h['check'] else '  CHECK MISMATCH'}")


failed = False
if args.only in (None, 'cases', 'mutants'):
    cases, expect, rbad = judged_cases()
    failed |= rbad
    if args.only in (None, 'cases'):
        failed |= run_cases(cases, expect)
    if args.only in (None, 'mutants'):
        failed |= run_mutants(cases, expect)
if args.only in (None, 'perf'):
    run_perf()
sys.exit(1 if failed else 0)
