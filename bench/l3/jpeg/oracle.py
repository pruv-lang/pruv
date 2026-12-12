"""Pillow fixtures, checkout TS oracle and fresh-process macOS benchmark."""
import argparse
import hashlib
import json
import os
import statistics
import subprocess
from pathlib import Path

from PIL import Image, ImageChops, ImageDraw, ImageFont, ImageOps, ImageStat

LANES = ['js', 'pruv', 'hand']
SIZES = {'S': (1200, 900), 'M': (4000, 3000), 'L': (8000, 6000)}
JS = Path(__file__).with_suffix('.cjs')
LOCK = Path('/tmp/pruv-perf.lock')


def fixtures(root):
    # P0 inputs.py, including the original font, layout and JPEG quality.
    for name, (w, h) in SIZES.items():
        with Image.new('RGB', (w, h), 'white') as im:
            draw = ImageDraw.Draw(im)
            font = ImageFont.truetype('/System/Library/Fonts/Supplemental/Arial.ttf', int(w * .024))
            for j in range(12):
                draw.text((w // 16, (j + 1) * h // 15),
                          f'Invoice {1024+j}   Annual plan    USD 120.00', font=font, fill='#173756')
            im.save(root / f'{name}.jpg', quality=90)
        yield name, 'unchanged' if name == 'S' else 'encoded'

    patterns = [(f'exif-{o}', (1503, 2503), o) for o in range(1, 9)] + [
        ('small', (321, 517), 6), ('boundary', (2000, 1173), 1),
        ('above', (1173, 2001), 1), ('progressive', (4000, 2001), 1),
        ('gray', (1303, 2101), 1), ('cmyk', (1303, 2101), 1),
        ('thin', (1, 4001), 1),
    ]
    for name, (w, h), orientation in patterns:
        exif = Image.Exif()
        exif[274] = orientation
        exif[270] = 'JPEG oracle fixture'
        with Image.new('RGB', (w, h), '#eee3c9') as im:
            d = ImageDraw.Draw(im)
            d.rectangle((0, 0, w-1, h//7), fill='#183951')
            d.rectangle((w//15, h//5, w//3, 4*h//5), fill='#d64c36')
            d.ellipse((w//2, h//7, 9*w//10, h//2), fill='#478c72')
            d.polygon(((w//3, 4*h//5), (9*w//10, 3*h//5), (w-1, h-1)), fill='#465ab0')
            d.rectangle((0, 9*h//10, w//7, h-1), fill='#edb728')
            mode = {'gray': 'L', 'cmyk': 'CMYK'}.get(name, 'RGB')
            im.convert(mode).save(root / f'{name}.jpg', quality=90, exif=exif,
                                  progressive=name == 'progressive')
        yield name, 'unchanged' if name == 'boundary' else 'encoded'

    # The last box covers source columns 1999 and 2000. Mirroring before
    # shrinking would instead leave the impulse at full intensity.
    with Image.new('L', (2001, 1), 0) as im:
        im.putpixel((2000, 0), 255)
        exif = Image.Exif()
        exif[274] = 2
        im.save(root / 'mirrored-edge.jpg', quality=100, exif=exif)
    yield 'mirrored-edge', 'encoded'

    (root / 'header.jpg').write_bytes(bytes.fromhex('ffd8ffe000104a46494600'))
    yield 'header', 'decode'
    (root / 'cut.jpg').write_bytes((root / 'exif-6.jpg').read_bytes()[:-2])
    yield 'cut', 'decode'
    (root / 'comment.jpg').write_bytes(
        (root / 'cut.jpg').read_bytes() + bytes.fromhex('fffe0004ffd9'))
    yield 'comment', 'decode'
    # Embed a JPEG thumbnail in a little-endian Exif IFD1, then omit
    # the main EOI. The thumbnail end marker must not satisfy has_end.
    thumb = (root / 'small.jpg').read_bytes()
    tiff = (bytes.fromhex('49492a0008000000 0000 0e000000 0200'
                          '0102040001000000 2c000000 0202040001000000')
            + len(thumb).to_bytes(4, 'little') + bytes(4) + thumb)
    app = b'Exif' + bytes(2) + tiff
    main = (root / 'M.jpg').read_bytes()
    (root / 'thumbnail.jpg').write_bytes(bytes.fromhex('ffd8ffe1') +
                                         (len(app)+2).to_bytes(2, 'big') + app + main[2:-2])
    yield 'thumbnail', 'decode'
    (root / 'trailing.jpg').write_bytes(main + b'trailing bytes')
    yield 'trailing', 'encoded'
    (root / 'text.jpg').write_bytes(b'plain text')
    yield 'text', 'not_jpeg'


def run(args, name, lane, expected):
    src = args.root / f'{name}.jpg'
    out = args.root / f'{lane}.out.jpg'
    out.unlink(missing_ok=True)
    cmd = ['node', JS, args.checkout] if lane == 'js' else [args.binary, lane]
    row = json.loads(subprocess.check_output([*cmd, src, out], timeout=120))
    if name == 'L' and lane == 'js':
        expected = 'decode'
        if 'maxMemoryUsageInMB' not in row.get('error', ''):
            raise ValueError(row)
    if row['status'] != expected or out.exists() != (expected == 'encoded'):
        raise ValueError((name, lane, expected, row))
    if not (row['ms'] > 0 and row['rss'] > 0):
        raise ValueError(row)
    return row


def compare(args, name, expected):
    rows = {lane: run(args, name, lane, expected) for lane in LANES}
    result = {lane: row['status'] for lane, row in rows.items()}
    if expected == 'encoded':
        if (args.root / 'pruv.out.jpg').read_bytes() != (args.root / 'hand.out.jpg').read_bytes():
            raise ValueError(f'{name}: native results differ')
        with Image.open(args.root / f'{name}.jpg') as src:
            # The Pillow reference independently checks upright content.
            long = max(src.size)
            size = tuple(max(1, int(side * 2000 / long + .5)) for side in src.size) if long > 2000 else src.size
            upright = ImageOps.exif_transpose(src)
            if src.getexif().get(274, 1) >= 5:
                size = size[::-1]
            reference = upright.convert('RGB').resize(size, Image.Resampling.BOX)
        result['size'] = size
        with Image.open(args.root / 'pruv.out.jpg') as native:
            if native.size != size or native.getexif():
                raise ValueError((name, native.size, size, native.getexif()))
            for lane in (['reference'] if name == 'L' else ['reference', 'js']):
                with reference if lane == 'reference' else Image.open(args.root / 'js.out.jpg') as other:
                    if other.size != size or (lane == 'js' and other.getexif()):
                        raise ValueError((name, lane, other.size, size, other.getexif()))
                    if name == 'mirrored-edge' and lane == 'js':
                        for im in (native, other):
                            if (any(abs(v - 128) > 8 for v in im.getpixel((0, 0))) or
                                    max(im.getpixel((1999, 0))) > 8):
                                raise ValueError('Expected the final two pixels averaged before reflection')
                    diff = ImageChops.difference(native, other)
                    mae = statistics.mean(ImageStat.Stat(diff).mean)
                    if mae > 5:
                        raise ValueError((name, lane, mae))
                    result[lane + '_mae'] = round(mae, 4)
    print(json.dumps(dict(case=name, **result)), flush=True)


def measure(args):
    progress = args.root / 'perf.json'
    paths = [args.binary, JS, Path(__file__), args.checkout / 'src/documents/image-shrink.ts',
             *(args.root / f'{name}.jpg' for name in SIZES)]
    identity = [hashlib.sha256(p.read_bytes()).hexdigest() for p in paths]
    data = json.loads(progress.read_text()) if progress.exists() else dict(identity=identity, rows=[])
    if data['identity'] != identity:
        raise ValueError('Use a new scratch directory after source or fixture changes')
    rows = data['rows']
    for rep in range(5):
        for i, name in enumerate(SIZES):
            for j in range(3):
                lane = LANES[(rep + i + j) % 3]
                if any((r['rep'], r['name'], r['lane']) == (rep, name, lane) for r in rows):
                    continue
                before = os.getloadavg()[0]
                if before > 3:
                    print('busy', before, len(rows))
                    return 75
                row = run(args, name, lane, 'unchanged' if name == 'S' else 'encoded')
                after = os.getloadavg()[0]
                if after > 3:
                    print('busy', after, len(rows))
                    return 75
                rows.append(dict(rep=rep, name=name, lane=lane, load=[before, after], **row))
                tmp = progress.with_suffix('.tmp')
                tmp.write_text(json.dumps(data, indent=2) + '\n')
                tmp.replace(progress)
    for name in SIZES:
        for lane in LANES:
            samples = [r for r in rows if r['name'] == name and r['lane'] == lane]
            print(name, lane, statistics.median(r['ms'] for r in samples),
                  statistics.median(r['rss'] for r in samples), max(r['rss'] for r in samples))
    return 0


def main():
    parser = argparse.ArgumentParser()
    for key in ('checkout', 'binary', 'root'):
        parser.add_argument(key, type=lambda p: Path(p).resolve())
    parser.add_argument('--perf', action='store_true')
    args = parser.parse_args()
    args.root.mkdir(parents=True, exist_ok=True)
    if args.perf:
        try:
            LOCK.mkdir()
        except FileExistsError:
            print('locked')
            return 75
        try:
            return measure(args)
        finally:
            LOCK.rmdir()
    for name, expected in fixtures(args.root):
        compare(args, name, expected)
    return 0


if __name__ == '__main__':
    raise SystemExit(main())
