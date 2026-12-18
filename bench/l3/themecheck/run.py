"""LMAP-AEG differential cases and mutation checks."""
import argparse
import hashlib
import importlib.util
import json
import math
import os
from pathlib import Path
import random
import re
import shutil
import statistics
import struct
import subprocess
import sys
from tempfile import TemporaryDirectory
import unicodedata

sys.dont_write_bytecode = True
HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
COMMIT = 'fc7754176'
LAIR = Path(os.environ.get('LAIR_REPO', Path.home() / 'Projects/lair'))
VALUES = 'src/logic/theme-values.ts'
CATALOG = 'src/shared/theme-catalog.ts'
ICON_NAMES = 'src/shared/icon-names.ts'
# SHA-256 of the complete Git blobs, including the final newline.
FILES = [
    (VALUES, '3bf82025cf4653ad926630a5c546909a08da19737218ba34d2c6937f5fffb0b1'),
    (CATALOG, '60dc9b6b3fa87ece0e2ec1b1c0d0ed7e88b15deb81a42894e2649e35a7e5afcc'),
    ('src/logic/theme-scene.ts', '22736af886065120c9e221f297733349361f7456d51abe7e7e45ad4acd50df7c'),
    ('src/shared/conversation-color.ts', 'ae542a8aa8a2c6d506db5acc18bb1bfe92426cbb40b7d67b57002af3bd5048d4'),
    (ICON_NAMES, '34fd2830cc2630b582646cfd1976ed6e68aaeaae0eed99e7daa15418c422488d'),
    ('src/logic/icon-pack.ts', '59c1c4f53e22d39ac7422d2a501f9d684c9e3fea012db46c003f2712e1109d60'),
]
# Contrast uses the original power operation in the hand lane.
SKIPS = {'hand': set(), 'rs/rust': {'R'}, 'rs/llvm': {'R'}}
ULP = 8


def command(argv, **kwargs):
    result = subprocess.run([str(arg) for arg in argv], text=True, encoding='utf-8',
                            capture_output=True, timeout=1200, **kwargs)
    if result.returncode:
        raise RuntimeError(f'{argv[0]} exit {result.returncode}\n{result.stdout[-2000:]}{result.stderr[-2000:]}')
    return result


def source(copy, path):
    if copy:
        return (copy / path).read_bytes()
    if not LAIR.is_dir():
        raise RuntimeError(f'Lair checkout missing at {LAIR}. Pass --lair-copy DIR with {path} from {COMMIT}.')
    return subprocess.check_output(['git', '-C', LAIR, 'show', f'{COMMIT}:{path}'])


def oracle(work, copy):
    root = work / 'lair'
    for path, digest in FILES:
        blob = source(copy, path)
        if hashlib.sha256(blob).hexdigest() != digest:
            raise RuntimeError(f'{path} differs from Lair {COMMIT}')
        target = root / path
        target.parent.mkdir(parents=True, exist_ok=True)
        target.write_bytes(blob)
    return root


# ---------------------------------------------------------------- host side of the entries
JS_SPACE = set('\t\n\v\f\r              '
               '    　﻿')
KINDS = {'color': 0, 'length': 1, 'number': 2, 'enum': 3, 'font': 4, 'filemap': 5}
AREAS = ['window', 'sidebar', 'chat', 'panel', 'target']
FITS = ['cover', 'contain', 'tile', 'center']
POSITIONS = ['center', 'top', 'bottom', 'left', 'right']


def text(value):
    return value.encode('utf-8').hex() if value else '-'


def bits(x):
    return struct.pack('>d', float(x)).hex()


def opt_bits(x):
    return '~' if x is None else bits(x)


def js_order(record):
    """Object.entries order: array-index keys ascending, then the rest in insertion order."""
    def index(key):
        return (0 < len(key) <= 10 and key.isascii() and key.isdecimal()
                and str(int(key)) == key and int(key) < 2 ** 32 - 1)
    return sorted((k for k in record if index(k)), key=int) + [k for k in record if not index(k)]


def letters(name):
    return all(ord(c) < 128 or unicodedata.category(c)[0] in 'LN' or c in JS_SPACE for c in name)


def font_item(entry):
    if isinstance(entry, dict) and len(entry) == 1:
        (key, value), = entry.items()
        if key == 'local':
            name = unicodedata.normalize('NFC', value) if isinstance(value, str) else ''
            return [0, text(name), int(letters(name))]
        if key == 'file':
            return [1, text(value if isinstance(value, str) else ''), 1]
    return [2, '-', 1]


UNDEFINED = {'$undefined': 1}


def val(value):
    if value == UNDEFINED:
        return [0, '-', bits(0), 0, 0]
    if isinstance(value, str):
        return [1, text(value), bits(0), 0, 0]
    if isinstance(value, (int, float)) and not isinstance(value, bool):
        return [2, '-', bits(value), 0, 0]
    if isinstance(value, list):
        items = [font_item(e) for e in value]
        return [3, '-', bits(0), len(items), *[f for item in items for f in item], 0]
    if isinstance(value, dict):
        kinds = {str: 0, type(None): 1, bool: 2, int: 3, float: 3, list: 4, dict: 5}
        fields = []
        for key in js_order(value):
            item = value[key]
            fields += [text(key), kinds[type(item)], text(item) if isinstance(item, str) else '~']
        return [5, '-', bits(0), 0, len(value), *fields]
    return [4, '-', bits(0), 0, 0]


def row_fields(row):
    return [KINDS[row['kind']], opt_bits(row['min']), opt_bits(row['max']), opt_bits(row['step']), opt_bits(row['minAlpha']),
            len(row['options']), *[text(o) for o in row['options']]]


def strings(values):
    return [len(values), *[text(v) for v in values]]


def harness_line(case, rows):
    op = case['op']
    if op == 'I':
        fields = [case['kind'], text(case['value'])]
    elif op in ('N', 'G', 'C', 'P', 'F'):
        fields = [text(case['value'])]
    elif op == 'M':
        fields = [text(case['base']), *strings(case['names'])]
    elif op == 'H':
        fields = [case['bytes'] or '-']
    elif op == 'R':
        fields = [text(case['fg']), text(case['bg'])]
    elif op == 'X':
        fields = [int(case['px']), text(case['value'])]
    elif op == 'O':
        fields = [AREAS.index(case['area']), bits(case['value'])]
    elif op == 'V':
        row = rows[case['key']] if case.get('key') else case['row']
        fields = [*row_fields(row), *val(case['value']), *strings(case['ids'])]
    elif op == 'T':
        fields = [len(case['patch'])]
        for key, value in case['patch']:
            fields += [text(key), *val(value)]
        fields += strings(case['ids'])
    else:
        base = case['base']
        fields = [AREAS.index(case['area']), '~' if base['image'] is None else text(base['image']), bits(base['opacity']),
                  FITS.index(base['fit']), POSITIONS.index(base['position']), bits(base['blur']),
                  text(base['source']) if 'source' in base else '~']
        video = base.get('video')
        fields += [text(video['file']), text(video['name']), video['bytes']] if video else ['~']
        for field in ('opacity', 'fit', 'position', 'blur'):
            fields += val(case['patch'].get(field, UNDEFINED))
    return ' '.join(map(str, [op, *fields])) + '\n'


# ---------------------------------------------------------------- cases
SPACES = [' ', '\t', '\n', '\v', '\f', '\r', ' ', '　', '﻿', ' ', '​', '\u0085', ' ']
WORDS = ['center', 'top', 'bottom', 'left', 'right', 'Top', 'CENTER', 'middle', 'centre', '', 'topp', 'righT']


def generate(seed, count, rows):
    rng = random.Random(seed)
    cases = []
    pick = lambda values: values[rng.randrange(len(values))]
    hexs = '0123456789abcdef'
    keys = list(rows)

    def theme_id():
        body = ''.join(pick('0123456789abcdefghijklmnopqrstuvwxyz') for _ in range(12))
        v = 't-' + body
        r = rng.random()
        if r < 0.15:
            v = v[:-1]
        elif r < 0.3:
            v = v + 'a'
        elif r < 0.45:
            v = v[:5] + pick('A_-.{`/:') + v[6:]
        elif r < 0.5:
            v = 'T-' + body
        return v

    def hash_name():
        stem = ''.join(pick(hexs) for _ in range(16))
        r = rng.random()
        if r < 0.15:
            stem = stem[:7] + pick('ABgG/:`') + stem[8:]
        elif r < 0.2:
            stem = stem[:-1]
        sep = '.' if rng.random() < 0.9 else pick(['', '_', '..'])
        return stem + sep + pick(['jpg', 'png', 'ttf', 'otf', 'woff2', 'woff', 'jpeg', 'PNG', 'gif', '', 'jpgx', 'pn'])

    def font_id():
        v = ''.join(pick(hexs) for _ in range(16))
        r = rng.random()
        if r < 0.2:
            v = v[:3] + pick('AFg/:`') + v[4:]
        elif r < 0.3:
            v = v + pick(hexs)
        elif r < 0.35:
            v = v[:-1]
        return v

    def blob(alphabet, n):
        return ''.join(pick(alphabet) for _ in range(n))

    def name_text():
        r = rng.random()
        if r < 0.4:
            return pick(SPACES) * rng.randrange(2) + blob(['a', 'B', ' ', '테', '😀', 'é', 'x', '\x00', '\x1f', '\x7f', '\x85', '\x9f',
                                                           '\xa0', ' ', ' ', '　', '-'], rng.randrange(1, 8)) + pick(SPACES) * rng.randrange(2)
        return pick(['', '   ', 'Theme', '  Theme  ', 'x' * 40, 'x' * 41, 'x' * 38 + '😀', 'x' * 39 + '😀', '😀' * 20, '😀' * 21,
                     ' ' + 'y' * 40 + ' ', '　t　', '﻿a', 'a b', 'a\x85b', 'a\xa0b', 'é' * 40, 'é' * 41, 'a\tb'])

    def import_case():
        base = pick(['Theme', 'theme', 'Ocean', 'Été', 'ÉTÉ', 'A' * 40, 'A' * 37 + ' ' * 3 + 'B' * 5, 'x' * 36 + '😀😀😀',
                     'x' * 35 + '😀' + 'y' * 10, 'long name with spaces at the cut     zzz', '테마 이름', 'Straße', ''])
        names = []
        for _ in range(rng.randrange(0, 8)):
            r = rng.random()
            if r < 0.4:
                names.append(pick([base, base.upper(), base.lower(), base.swapcase()]))
            else:
                k = rng.randrange(2, 7)
                cut = base[:40 - len(f' ({k})')].rstrip()
                names.append(pick([cut, cut.upper(), cut.lower()]) + f' ({k})')
        if rng.random() < 0.1:
            names += [f'{base} ({k})' for k in range(2, 14)] + [base]
        rng.shuffle(names)
        return dict(op='M', base=base, names=names)

    def number_word():
        if rng.random() < 0.75:
            return pick(['0', '1', '12', '255', '127.5', '12.25', '.5', '0.5', '50', '100', '0.1', '0.3', '0.7', '0.25', '99.9', '200'])
        return pick(['0', '1', '12', '255', '256', '127.5', '12.25', '.5', '0.5', '1.', '-1', '00012', '1234', '0.1234567', '50', '100',
                     '33.333333', '', 'x', '1e2', '٣', '+1', '0.1', '0.3', '0.7', '0.25', '99.9'])

    def color():
        r = rng.random()
        if r < 0.3:
            n = pick([3, 4, 6, 8, 5, 7, 2])
            return '#' + blob('0123456789abcdefABCDEFg', n)
        if r < 0.75:
            sp = lambda: pick(SPACES) if rng.random() < 0.04 else pick(['', '', ' ', '  ', '\t'])
            fn = pick(['rgb', 'rgba', 'RGB', 'Rgba', 'rgbx', 'hsl'])
            if rng.random() < 0.5:
                parts = [number_word() for _ in range(pick([3, 3, 4, 4, 2, 5]))]
                if len(parts) == 4 and rng.random() < 0.4:
                    parts[3] += '%'
                inner = ','.join(sp() + p + sp() for p in parts)
            else:
                head = (sp() or ' ').join(number_word() for _ in range(pick([3, 3, 2, 4])))
                inner = sp() + head + sp()
                if rng.random() < 0.5:
                    inner += '/' + sp() + number_word() + pick(['', '%']) + sp()
                if rng.random() < 0.05:
                    inner += '/1'
            if rng.random() < 0.03:
                inner = inner + ' ' * 60
            return sp() + fn + '(' + inner + ')' + sp()
        return pick(['', 'red', 'transparent', 'rgb()', 'rgb((1,2,3))', 'rgb(1,2,3', 'rgb(1, 2, 3)x', '#', '#fff ', ' #fff',
                     'rgb(1,2,3/4)', 'rgb(1 2 3, 4)', 'rgb(1,,2,3)', 'rgba(0,0,0,0.5)', 'rgb(0 0 0 / 50%)', 'rgb(255 255 255 / .7)',
                     'rgba(10, 20, 30, 0.4)', 'rgba(1,2,3,0.3)', 'rgba(1,2,3,0.1)', 'rgb(1 2 3)', 'rgb(　1,2,3)'])

    def position():
        if rng.random() < 0.3:
            return pick(['', ' ', 'top', 'center', 'bottom right', 'center top', 'Left  TOP', 'center center', 'top bottom',
                         'right left', 'middle top', ' center\tleft ', 'top left', 'top　left', 'center center center',
                         'BOTTOM', 'top​left', 'left center'])
        return (pick(SPACES) if rng.random() < 0.2 else '').join(pick(WORDS) for _ in range(rng.randrange(1, 4))) \
            if rng.random() < 0.3 else pick([' ', '  ', '\t', ' 　']).join(pick(WORDS) for _ in range(rng.randrange(1, 4)))

    def be(n, width):
        return n.to_bytes(width, 'big')

    def image():
        r = rng.random()
        if r < 0.2:
            out = bytearray(b'\x89PNG\r\n\x1a\n' + be(13, 4) + b'IHDR' + be(rng.randrange(1 << 32), 4) + be(rng.randrange(1 << 32), 4))
            if rng.random() < 0.3:
                out = out[:rng.randrange(len(out))]
            if rng.random() < 0.1 and len(out) > 13:
                out[13] = ord('X')
            return bytes(out)
        if r < 0.55:
            out = bytearray(b'\xff\xd8')
            for _ in range(rng.randrange(6)):
                kind = rng.random()
                if kind < 0.15:
                    out += b'\xff' * rng.randrange(1, 4)
                elif kind < 0.3:
                    out += bytes([0xff, pick([0xd0, 0xd7, 0xd8, 0x01, 0xd9])])
                elif kind < 0.4:
                    out += bytes(rng.randrange(256) for _ in range(rng.randrange(4)))
                else:
                    size = rng.randrange(2, 30)
                    out += bytes([0xff, pick([0xe0, 0xe1, 0xdb, 0xc4, 0xc8, 0xcc, 0xfe, 0xdd])]) + be(size, 2) + bytes(rng.randrange(256) for _ in range(max(0, size - 2)))
            out += bytes([0xff, pick([0xc0, 0xc2, 0xc1, 0xcf, 0xc3, 0xc4, 0xcc, 0xd0])]) + be(17, 2) + bytes([8]) + be(rng.randrange(65536), 2) \
                + be(rng.randrange(65536), 2) + bytes(rng.randrange(256) for _ in range(8))
            if rng.random() < 0.3:
                out = out[:rng.randrange(2, len(out) + 1)]
            return bytes(out)
        if r < 0.85:
            chunk = pick([b'VP8X', b'VP8 ', b'VP8L', b'VP8l', b'ALPH'])
            out = bytearray(b'RIFF' + bytes(4) + b'WEBP' + chunk + bytes(rng.randrange(256) for _ in range(rng.randrange(14, 24))))
            if chunk == b'VP8L' and rng.random() < 0.7 and len(out) > 20:
                out[20] = 0x2f
            if rng.random() < 0.1:
                out[9] = ord('X')
            return bytes(out)
        return bytes(rng.randrange(256) for _ in range(rng.randrange(40)))

    def number_text(px):
        if rng.random() < 0.3:
            return pick(SPACES) * rng.randrange(2) + number_word() + pick(['', 'px', 'PX', 'Px', ' px', 'pt', 'p', 'x']) + pick(SPACES) * rng.randrange(2)
        return pick(['8px', ' 12 ', '0.5', '-3.25', '-0', '-0px', '16PX ', 'abc', '1e3', '  0.125  ', '1.', '.5', '-', '-.5', '0x10',
                     '1' * 24, '1' * 25, ' ' * 20 + '1px', '😀' * 6, '😀' * 6 + '1', '٣', '1 2', '24', '25', '24.0', '0.6', '0.05',
                     '0.0499999999', '1.0000000005', 'px', '  px', '7 PX', '0.285', '0.125', '1.005', '0.615'])

    def font_list():
        def local():
            return pick(['Noto Sans KR', '  Fira Code  ', 'Inter', '맑은 고딕', 'école', 'Font_1.2-x', 'a' * 64, 'a' * 65, ' ' + 'b' * 64 + ' ',
                         '😀', 'Font!', 'a b', 'a　b', '　Inter　', 'x²', '١٢٣', 'ǅ', 'x y', 'A\tB', '', '   ',
                         'Ⅻ', 'á', '中文字体', 'Ünïcödé'])
        def entry():
            r = rng.random()
            if r < 0.5:
                return {'local': local() if rng.random() < 0.5 else pick(['Inter', 'Noto Sans KR', ' Fira Code ', '맑은 고딕', 'e\u0301cole'])}
            if r < 0.8:
                return {'file': pick([font_id(), *ids, *ids, *ids])}
            return pick([{}, {'local': 5}, {'file': 7}, {'local': 'a', 'file': ids[0]}, 'Inter', None, [], {'name': 'x'}, {'File': ids[0]}])
        ids = [''.join(pick(hexs) for _ in range(16)) for _ in range(2)]
        n = pick([0, 1, 1, 2, 2, 3, 4, 5])
        if rng.random() < 0.4:
            return [{'local': pick(['Inter', ' Noto Sans KR ', '맑은 고딕'])} if rng.random() < 0.6 else {'file': ids[0]} for _ in range(max(n, 1))], ids
        return [entry() for _ in range(n)], ids

    def value_for(kind):
        r = rng.random()
        if kind == 'color' and r < 0.7:
            return color()
        if kind in ('length', 'number') and r < 0.7:
            return pick([lambda: number_text(kind == 'length'), lambda: pick([0, 1, 8, 12, 16, 20, 21, -1, -0.0, 0.5, 1.07, 0.85, 1.25, 1.2500000005,
                                                                                0.8499999995, 1.26, 0.75, 1.75, 1.7749, 2, 2.0000000004, -1e-10, 1e308,
                                                                                0.123456789, 0.975, 0.98, 0.875, 0.1, 0.3])])()
        if kind == 'enum' and r < 0.7:
            return pick(['regular', 'thin', 'light', 'bold', 'fill', 'duotone', 'Bold', ' bold', '', 'x'])
        if kind == 'font' and r < 0.8:
            value, ids = font_list()
            return value
        if kind == 'filemap' and r < 0.8:
            return pick(['.Z=star,a=star', {' .Z ': 'star', 'a': 'star'}, 'bad=zzUnknown,!!=star', 'hwp=file-doc',
                         'Z=star,Z=file-doc', 'str=star,', '!!=star', 'a=star=star'])
        return pick([None, True, 5, 'x', [], {'a': 1}, ['#fff'], '#fff', 3.5, ''])

    def synthetic_row():
        kind = pick(['color', 'length', 'number', 'enum', 'font'])
        maybe = lambda v: v if rng.random() < 0.7 else None
        return {'key': '', 'kind': kind, 'min': maybe(pick([0, 0.03, 0.5, -2, 1])), 'max': maybe(pick([0.98, 1, 2, 12, 0.6])),
                'step': maybe(pick([0.05, 0.1, 0.25, 1, 0.3])), 'minAlpha': maybe(pick([0.4, 0.7, 1, 0, 0.5])),
                'options': [pick(['a', 'b', 'bold', '']) for _ in range(rng.randrange(3))]}

    def value_case():
        ids = [''.join(pick(hexs) for _ in range(16)) for _ in range(rng.randrange(3))]
        if rng.random() < 0.75:
            key = pick(keys)
            kind = rows[key]['kind']
            case = dict(op='V', key=key)
        else:
            row = synthetic_row()
            kind = row['kind']
            case = dict(op='V', row=row)
        value = value_for(kind)
        if kind == 'font' and isinstance(value, list) and rng.random() < 0.7:
            ids += [e['file'] for e in value if isinstance(e, dict) and isinstance(e.get('file'), str) and rng.random() < 0.7]
        case.update(value=value, ids=ids)
        return case

    def patch_case():
        patch = {}
        for _ in range(rng.randrange(0, 6)):
            key = pick(keys) if rng.random() < 0.75 else pick(['unknown.key', '7', '0', 'text.Scale', '', '10'])
            patch[key] = value_for(rows[key]['kind'] if key in rows else 'color')
        ids = [''.join(pick(hexs) for _ in range(16)) for _ in range(rng.randrange(2))]
        for value in patch.values():
            if isinstance(value, list):
                ids += [e['file'] for e in value if isinstance(e, dict) and isinstance(e.get('file'), str)]
        return dict(op='T', patch=[[k, patch[k]] for k in js_order(patch)], ids=ids)

    def bg_case():
        base = {'image': pick([None, '0123456789abcdef.jpg', '']), 'opacity': pick([0.12, 0.5, 1]), 'fit': pick(FITS),
                'position': pick(POSITIONS), 'blur': pick([0, 8, 24])}
        if rng.random() < 0.5:
            base['source'] = pick(['fedcba9876543210.jpg', ''])
        patch = {}
        for field in ('opacity', 'fit', 'position', 'blur'):
            r = rng.random()
            if r < 0.35:
                continue
            if r < 0.7:
                patch[field] = pick({'opacity': [0.3, '0.45', 0.05, 0.6, 1, ' 0.2 '], 'fit': FITS, 'position': POSITIONS + ['bottom right', 'center top'],
                                     'blur': [0, 8, '12px', 24, '3']}[field])
                continue
            if field == 'opacity':
                value = pick([lambda: number_text(False), lambda: pick([0.05, 0.0499999999, 0.04, 0.6, 0.6000000005, 0.61, 1, 1.0000000005, 1.01,
                                                                        0.125, 0.285, 0.615, 0.005, 0.555, 0.3, -0.0, 0.123456])])()
            elif field == 'fit':
                value = pick(FITS + ['Cover', ' tile', '', 'none'])
            elif field == 'position':
                value = position()
            else:
                value = pick([lambda: number_text(True), lambda: pick([0, 24, 25, -1, 8.5, -0.0, 12, 23.9999])])()
            if rng.random() < 0.1:
                value = pick([None, True, [], {'x': 1}, 5])
            patch[field] = value
        return dict(op='B', area=pick(AREAS), base=base, patch=patch)

    # Fixed boundary cases.
    for kind, maker in ((0, theme_id), (1, hash_name), (2, hash_name), (3, font_id)):
        for _ in range(40):
            cases.append(dict(op='I', kind=kind, value=maker()))
    for value in ['t-0123456789ab', 't-abcdefghijkl', '0123456789abcdef.jpg', '0123456789abcdef.woff2', '0123456789abcdef']:
        for kind in range(4):
            cases.append(dict(op='I', kind=kind, value=value))
    for value in ['rgb(1 2 3)', 'rgb(1 2 3)', 'rgb( 1,2,3)', '　rgb(1,2,3)', 'rgba(255, 128, 0, 0.3)', 'rgba(1,2,3,10%)',
                  'rgb(12.5, 0, 0)', 'rgba(0 0 0 / 0.1)', 'rgb(1,2,3)﻿']:
        cases.append(dict(op='G', value=value))
        cases.append(dict(op='C', value=value))
    for area in AREAS:
        for value in [0.005, 0.015, 0.125, 0.285, 0.555, 0.615, 1.005, 0.0, -0.0, -0.005, 2.675]:
            cases.append(dict(op='O', area=area, value=value))
    for key in keys:
        cases.append(dict(op='V', key=key, value=value_for(rows[key]['kind']), ids=[]))
    # Zero-sign clamp edges: snapped -0 against min 0 / max 0 (Math.max / Math.min keep +0 over -0).
    for lo, hi in [(0, 1), (-0.0, 1), (-1, 0), (-1, -0.0), (0, 0)]:
        for value in [-0.0, 0.0, -1e-10, 1e-10, '-0', '0']:
            row = dict(key='', kind='number', min=lo, max=hi, step=0.01, minAlpha=None, options=[])
            cases.append(dict(op='V', row=row, value=value, ids=[]))
    good_values = {
        'color': lambda row: '#fff',
        'length': lambda row: row['min'],
        'number': lambda row: row['min'],
        'enum': lambda row: row['options'][-1],
        'font': lambda row: [{'local': 'Inter'}],
        'filemap': lambda row: '.Z=star,a=star',
    }
    for key, row in rows.items():
        value = good_values[row['kind']](row)
        cases.append(dict(op='T', patch=[[key, value]], ids=[]))
        if row['minAlpha'] is not None:
            cases.append(dict(op='V', key=key, value='#fff0', ids=[]))
        for option in row['options']:
            cases.append(dict(op='V', key=key, value=option, ids=[]))

    def patch_fixture(label, key, value):
        cases.append(dict(op='T', label=label, patch=[[key, value]], ids=[]))

    patch_fixture('file_label_off', 'icons.fileLabel', 'off')
    patch_fixture('file_label_on', 'icons.fileLabel', 'on')
    patch_fixture('file_label_bad_enum', 'icons.fileLabel', 'sometimes')
    patch_fixture('file_label_unknown_neighbor', 'icons.fileLabels', 'off')
    for label, value in [
        ('file_map_sort', '.Z=star,a=star'),
        ('file_map_object', {'.Z': 'star', 'a': 'star'}),
        ('file_map_duplicate', 'Z=star,z=file-doc,z=,z=bogus'),
        ('file_map_last_valid', 'Z=star,z=file-doc'),
        ('file_map_unknown_first', '!!=star,a=bogus'),
        ('file_map_object_unknown_first', {'!!': 'star', 'a': 'bogus'}),
        ('file_map_object_prevalidation', {'z': 'bogus', 'a': 4}),
        ('file_map_object_delimiter_key', {'a=b': 'star'}),
        ('file_map_object_delimiter_value', {'a': 'star,star'}),
        ('file_map_object_empty', {}),
        ('file_map_empty', ' , , '),
        ('file_map_ext_12', 'a' * 12 + '=star'),
        ('file_map_ext_13', 'a' * 13 + '=star'),
        ('file_map_single_dot', '..a=star'),
        ('file_map_kelvin', '.K=star'),
        ('file_map_pairs_60', ','.join(f'x{i}=star' for i in range(60))),
        ('file_map_pairs_61', ','.join(f'x{i}=star' for i in range(61))),
        ('file_map_distinct_cap', ','.join('x=star' for _ in range(61))),
        *[(f'file_map_raw_{kind}', {'x': value}) for kind, value in
          [('null', None), ('bool', True), ('array', ['star']), ('object', {'name': 'star'})]],
    ]:
        patch_fixture(label, 'icons.files', value)
        cases.append(dict(op='V', label=label + '_row', key='icons.files', value=value, ids=[]))
        if isinstance(value, str):
            cases.append(dict(op='F', label=label + '_parse', value=value))

    for area in AREAS:
        base = {'image': '0123456789abcdef.jpg', 'opacity': 0.25, 'fit': 'cover', 'position': 'center', 'blur': 0,
                'source': 'fedcba9876543210.jpg',
                'video': {'file': 'videos/0123456789abcdef.mp4', 'name': 'Theme video.mp4', 'bytes': 123}}
        cases.append(dict(op='B', label='video_' + area, area=area, base=base, patch={}))
    fixed = len(cases)
    makers = [lambda: dict(op='I', kind=rng.randrange(4), value=pick([theme_id, hash_name, font_id, name_text])()),
              lambda: dict(op='N', value=name_text()), import_case, lambda: dict(op='G', value=color()),
              lambda: dict(op='C', value=color()), lambda: dict(op='P', value=position()), lambda: dict(op='H', bytes=image().hex()),
              lambda: dict(op='R', fg=color(), bg=color()), lambda: dict(op='X', px=rng.random() < 0.5, value=number_text(True)),
              lambda: dict(op='O', area=pick(AREAS), value=rng.randrange(0, 200) / 200 + pick([0, 0, 1e-12, -1e-12])),
              value_case, value_case, patch_case, bg_case, bg_case]
    for i in range(count):
        cases.append(makers[i % len(makers)]())
    return cases, fixed


def judge(work, args):
    pinned = oracle(work, args.lair_copy)
    empty = work / 'empty.json'
    empty.write_text('[]', encoding='utf-8')
    tables = json.loads(command(['node', '--no-warnings', HERE / 'judge.mjs', pinned, empty, '--rows']).stdout)
    rows = {row['key']: row for row in tables['rows']}
    if len(rows) != len(tables['rows']) or len(rows) != 152:
        raise RuntimeError(f'Expected 152 distinct catalog rows, got {len(rows)}')
    header = [len(rows)]
    for key, row in rows.items():
        header += [text(key), *row_fields(row)]
    header += strings(tables['icons'])
    cases, fixed = generate(args.seed, args.random, rows)
    data = work / 'cases.json'
    data.write_text(json.dumps(cases), encoding='utf-8')
    result = command(['node', '--no-warnings', HERE / 'judge.mjs', pinned, data, '--count'])
    expected = result.stdout.splitlines()
    if len(expected) != len(cases):
        raise RuntimeError(f'Node produced {len(expected)} answers for {len(cases)} cases')
    print(f'Lair oracle: {fixed} fixed + {args.random} random cases, seed={args.seed}; {result.stderr.strip()} '
          f'(cases where JS and the KD spec disagree)', flush=True)
    return cases, expected, ' '.join(map(str, header)) + '\n', [harness_line(case, rows) for case in cases], fixed


def load_module(name, path):
    spec = importlib.util.spec_from_file_location(name, path)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def build(work, name, g2, backend=None, root_path=None):
    dest = work / name
    dest.mkdir()
    root_path = root_path or HERE / 'root.pruv'
    extra = []
    solution = HERE / 'hand/themecheck.rs'
    if not backend:
        extra = ['--cfg', 'lane_hand']
    else:
        result = g2.compile_pruv('rs', str(root_path), str(dest), backend, [
            '--manifest', str(root_path.with_name('pruv.json')),
            '--proof-cache', str(work / 'proof'), '--module-cache', str(work / 'modules'),
        ])
        if result['rc']:
            return None, result['errors'] or result['stderr']
        solution = Path(result['rs'])
        if backend == 'llvm':
            sys.path.insert(0, str(REPO / 'tests'))
            import llvm_lto
            extra = llvm_lto.bench_link_args(g2.CLANG, result['ll'], REPO / 'pruvc/runtime.c', 'gen', rustc=g2.RUSTC)
    rustc = os.environ.get('RUSTC') or g2.RUSTC
    template = (HERE / 'harness.rs').read_text(encoding='utf-8')
    harness = dest / 'main.rs'
    harness.write_text(template.replace('"@SOL@"', json.dumps(str(solution), ensure_ascii=False)), encoding='utf-8')
    runner = dest / 'runner'
    command([rustc, '-O', '--edition', '2021', harness, '-o', runner, *extra])
    return runner, None


def ulps(a, b):
    x, y = (struct.unpack('>q', bytes.fromhex(v))[0] for v in (a, b))
    return abs(x - y)


def compare(exe, lane, name, judged, fixed_witness=None, mode='cases'):
    cases, expected, header, wire, fixed = judged
    answers = command([exe, mode], input=header + ''.join(wire)).stdout.splitlines()
    if len(answers) != len(cases):
        raise RuntimeError(f'{name}: {len(answers)} output lines for {len(cases)} cases')
    errors, skipped, allowed = [], {}, 0
    for i, (case, want, got) in enumerate(zip(cases, expected, answers)):
        if got == want:
            continue
        if got == 'skip' and case['op'] in SKIPS[lane]:
            op = case['op']
            tally = skipped.setdefault(op, [0, 0])
            tally[int(i >= fixed)] += 1
            continue
        if case['op'] == 'R' and '~' not in (want, got) and ulps(want, got) <= ULP:
            allowed += 1
            continue
        errors.append((i, case, want, got))
    for i, case, want, got in errors[:3]:
        print(f'{name} case {i} {repr(case)[:300]}: expected {repr(want)[:200]}, got {repr(got)[:200]}')
    skip_fixed = sum(counts[0] for counts in skipped.values())
    skip_random = sum(counts[1] for counts in skipped.values())
    print(f'{name}: {fixed - skip_fixed} fixed + {len(cases) - fixed - skip_random} seeded compared '
          f'({skipped} skipped [fixed, seeded], {allowed} contrast '
          f'answers within {ULP} ULP), {len(errors)} differences', flush=True)
    if fixed_witness:
        hit = next((error for error in errors if error[1].get('label') == fixed_witness), None)
        if hit:
            print(f'{name}: fixed witness {fixed_witness}: expected {hit[2]}, got {hit[3]}', flush=True)
        return hit is not None
    return bool(errors)


MUTANTS = [
    ('theme_id_z', '(48 <= c && c <= 57) || (97 <= c && c <= 122)) { return false; }', '(48 <= c && c <= 57) || (97 <= c && c <= 121)) { return false; }'),
    ('font_ext', 'ext_is(b, "woff2")', 'ext_is(b, "woff")'),
    ('image_ext', 'return ext_is(b, "jpg") || ext_is(b, "png");', 'return ext_is(b, "jpg");'),
    ('name_40', 'units_over(v, start, end, 40)', 'units_over(v, start, end, 41)'),
    ('control_2029', '(b[i + 2] == 168 || b[i + 2] == 169)', 'b[i + 2] == 168'),
    ('import_paren', 'string_push_char(move suffix, 41)', 'string_push_char(move suffix, 93)'),
    ('import_trim', 'let end: usize = trim_end(base, 0, cut, false);', 'let end: usize = cut;'),
    ('import_fold', 'if fold(u8(x[i])) != fold(u8(y[i]))', 'if x[i] != y[i]'),
    ('rgb_hash', 'if usize(len(b)) == 0 || b[0] == 35 { return None; }', 'if usize(len(b)) == 0 { return None; }'),
    ('position_default', '    return Some(Pos::Center);\n}\n\n// ---- imageHeader', '    return Some(Pos::Left);\n}\n\n// ---- imageHeader'),
    ('position_one_word', 'if words < 2 { return None; }', 'if words < 1 { return None; }'),
    ('position_vertical', 'if p == Pos::Top || p == Pos::Bottom {', 'if p == Pos::Top {'),
    ('jpeg_c4', ' && marker != 196 &&', ' &&'),
    ('jpeg_size', 'at = at + 2 + size;', 'at = at + size;'),
    ('vp8_mask', 'width: le16(bytes, 26) % 16384', 'width: le16(bytes, 26)'),
    ('vp8l_shift', 'bits / 16384 % 16384', 'bits / 32768 % 16384'),
    ('vp8x_plus1', 'width: 1 + le24(bytes, 24)', 'width: le24(bytes, 24)'),
    ('png_order', 'be16(bytes, 16) * 65536 + be16(bytes, 18)', 'be16(bytes, 18) * 65536 + be16(bytes, 16)'),
    ('coerce_px', 'fold(u8(b[end - 1])) == 120', 'fold(u8(b[end - 1])) == 121'),
    ('coerce_24', 'units_over(v, 0, n, 24)', 'units_over(v, 0, n, 25)'),
    ('opacity_max', '    return 0.6;', '    return 0.5;'),
    ('opacity_round', 'f64_round(value * 100.0) / 100.0', 'f64_round(value * 10.0) / 10.0'),
    ('min_alpha_eps', 'f64(c.a) / 255.0 < min_alpha - 0.000000001', 'f64(c.a) / 255.0 < min_alpha + 0.000000001'),
    ('length_integer', '        if !integer(v) { return rejected(Reject::BadFormat); }\n', ''),
    ('step_default', 'number_default(row.step, 0.01)', 'number_default(row.step, 0.1)'),
    ('number_clamp', 'return number(js_min(number_default(row.max, snapped), js_max(number_default(row.min, snapped), snapped)));',
     'return number(snapped);'),
    ('max_zero_sign', '(a == b && !(1.0 / a < 0.0))', '(a == b && 1.0 / a < 0.0)'),
    ('choice_listed', 'if listed(row.options, text) { return checked_text(string_from(text)); }',
     'if true { return checked_text(string_from(text)); }'),
    ('font_max4', 'if n == 0 || n > 4 {', 'if n == 0 || n > 5 {'),
    ('font_64', 'units_over(vec_get::<FontItem>(items, i).name, start, end, 64)', 'units_over(vec_get::<FontItem>(items, i).name, start, end, 63)'),
    ('font_missing', 'return rejected(Reject::FontMissing);', 'return rejected(Reject::BadFormat);'),
    ('local_underscore', ' || c == 95 ||', ' ||'),
    ('blur_max', 'x > 24.0', 'x > 23.0'),
    ('position_fallback', 'let Some(p) = pos_of(text)', 'let Some(p) = pos_of("x")'),
    ('opacity_px', 'numeric_value(patch.opacity, false)', 'numeric_value(patch.opacity, true)'),
    ('file_map_unsorted', '    vec_sort_by::<FileIconPair>(inout pairs, extension_order);\n', ''),
    ('file_map_bad_first', '    if parsed.unknown { return rejected(Reject::UnknownIcon); }',
     '    if parsed.bad { return rejected(Reject::BadFormat); }\n    if parsed.unknown { return rejected(Reject::UnknownIcon); }'),
]
WITNESSES = {'file_map_unsorted': 'file_map_sort', 'file_map_bad_first': 'file_map_unknown_first'}
DROP_FILE_LABEL = 'file_label_row_missing'


def mutants(work, g2, judged, selected, rust):
    failed = False
    original = (HERE / 'root.pruv').read_text(encoding='utf-8')
    for name, before, after in MUTANTS:
        if selected and name not in selected:
            continue
        if original.count(before) != 1:
            raise RuntimeError(f'{name}: expected a unique mutation site')
        dest = work / ('source_' + name)
        dest.mkdir()
        root = dest / 'root.pruv'
        root.write_text(original.replace(before, after), encoding='utf-8')
        shutil.copyfile(HERE / 'pruv.json', dest / 'pruv.json')
        exe, error = build(work, 'mutant_' + name, g2, 'rust', root)
        if error:
            killed = name not in WITNESSES and isinstance(error, list) and all(
                e.get('stage') in ('proof', 'verify') and e.get('code') not in ('timeout', 'verify_unknown', 'verify_resource_limit', 'verify_timeout') for e in error)
            print(f'{name}: {"killed by verifier" if killed else "build failed"} {error}', flush=True)
        else:
            killed = compare(exe, 'rs/rust', name, judged, WITNESSES.get(name))
            print(f'{name}: {"killed by cases" if killed else "SURVIVED"}', flush=True)
        failed |= not killed
    if not selected or DROP_FILE_LABEL in selected:
        killed = compare(rust, 'rs/rust', DROP_FILE_LABEL, judged, 'file_label_off', 'cases-drop-file-label')
        print(f'{DROP_FILE_LABEL}: {"killed by cases" if killed else "SURVIVED"}', flush=True)
        failed |= not killed
    return failed


def smoke(executables, args):
    rows = {lane: {} for lane in executables}
    rss = {lane: [] for lane in executables}
    linux = sys.platform.startswith('linux')
    mac = sys.platform == 'darwin'
    rss_child = ('import resource,subprocess,sys; '
                 'child=subprocess.run(sys.argv[1:]); '
                 'print(resource.getrusage(resource.RUSAGE_CHILDREN).ru_maxrss, file=sys.stderr); '
                 'sys.exit(child.returncode)')
    clock = ['/usr/bin/time', '-v'] if linux else [sys.executable, '-c', rss_child] if mac else []
    lanes = list(executables)
    for repetition in range(args.k):
        for lane in (lanes if repetition % 2 == 0 else lanes[::-1]):
            result = command([*clock, executables[lane], 'smoke', args.rounds])
            for line in result.stdout.splitlines():
                row = json.loads(line)
                rows[lane].setdefault(row['cell'], []).append(row)
            if clock:
                pattern = r'Maximum resident set size \(kbytes\):\s+(\d+)' if linux else r'(?m)^(\d+)$'
                match = re.search(pattern, result.stderr)
                if not match:
                    raise RuntimeError(f'{lane}: max RSS was unavailable')
                rss[lane].append(int(match[1]) * (1024 if linux else 1))

    def metrics(lane, cell):
        reps = rows[lane][cell]
        if len(reps) != args.k or len({rep['check'] for rep in reps}) != 1:
            raise RuntimeError(f'{lane}: incomplete or inconsistent {cell} results')
        return (statistics.median(rep['ns'] for rep in reps), statistics.median(rep['allocs'] for rep in reps),
                statistics.median(rep['heap'] for rep in reps), reps[0]['check'])

    if not rows['hand'] or any(not set(cells) <= set(rows['hand']) for cells in rows.values()):
        raise RuntimeError('missing or inconsistent smoke cells')
    print(f'Smoke K={args.k}, {args.rounds} rounds per process. Time ns / allocs / peak live heap B per round.')
    failed = False
    for cell in rows['hand']:
        hand = metrics('hand', cell)
        columns = [f'{cell:<18} hand={hand[0]:.0f}/{hand[1]:.0f}/{hand[2]:.0f}']
        for lane in lanes[1:]:
            if cell not in rows[lane]:
                columns.append(f'{lane}=skip')
                continue
            ns, allocations, heap, check = metrics(lane, cell)
            ratio = ns / max(hand[0], 1)
            columns.append(f'{lane}={ns:.0f}/{allocations:.0f}/{heap:.0f} ({ratio:.3f}x)'
                           + (' GAP' if ratio > 1.0 or allocations > hand[1] or heap > hand[2] else ''))
            if check != hand[3]:
                columns.append('CHECK MISMATCH')
                failed = True
        print('  '.join(columns))
    if clock:
        base = max(rss['hand'])
        print(f'Max RSS B  hand={base}  ' + '  '.join(
            f'{lane}={max(rss[lane])} ({max(rss[lane])/max(base, 1):.3f}x)' for lane in lanes[1:]))
    else:
        print('Max RSS unavailable on this platform')
    return failed


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument('--only', choices=('cases', 'mutants', 'perf'))
    mode.add_argument('--smoke', action='store_true', help='run only performance cells')
    parser.add_argument('--lair-copy', type=Path, help=f'Lair source folder at {COMMIT}')
    parser.add_argument('--seed', type=int, default=1)
    parser.add_argument('--random', type=int, default=20000)
    parser.add_argument('--k', type=int, default=3)
    parser.add_argument('--rounds', type=int, default=3)
    parser.add_argument('--mutant', action='append', choices=[row[0] for row in MUTANTS] + [DROP_FILE_LABEL])
    args = parser.parse_args()
    if args.random < 0 or args.k < 1 or args.rounds < 1:
        parser.error('--random must be nonnegative and --k/--rounds positive')
    run_cases = args.only in (None, 'cases') and not args.smoke
    run_mutants = args.only in (None, 'mutants') and not args.smoke
    run_perf = args.smoke or args.only == 'perf'
    with TemporaryDirectory(dir='/tmp', prefix='aegh_themecheck_') as directory:
        work = Path(directory)
        os.environ['TMPDIR'] = directory
        judged = judge(work, args) if run_cases or run_mutants else None
        executables = {}
        failed = False
        if run_cases or run_perf:
            g2 = load_module('g2', REPO / 'bench/g2/run.py')
            executables['hand'] = build(work, 'hand', g2)[0]
            if run_cases:
                failed |= compare(executables['hand'], 'hand', 'hand', judged)
        common = load_module('common', HERE.parent / 'supervisor/common.py')
        g2, _ = common.configure(work)
        g2.RUSTC = os.environ.get('RUSTC') or g2.RUSTC
        for _, backend in common.PAIRS:
            if backend == 'llvm' and not (run_cases or run_perf):
                continue
            lane = 'rs/' + backend
            try:
                exe, error = build(work, backend, g2, backend)
                if error:
                    print(f'{lane}: compile/verify failed {error}', flush=True)
                    failed = True
                    continue
                executables[lane] = exe
                if run_cases or (run_mutants and backend == 'rust'):
                    failed |= compare(exe, lane, lane, judged)
            except (RuntimeError, OSError, subprocess.TimeoutExpired) as error:
                print(f'{lane}: {error}', file=sys.stderr, flush=True)
                failed = True
        if run_mutants and 'rs/rust' in executables and not failed:
            failed |= mutants(work, g2, judged, args.mutant, executables['rs/rust'])
        if run_perf and executables:
            failed |= smoke(executables, args)
        return int(failed)


if __name__ == '__main__':
    try:
        sys.exit(main())
    except (RuntimeError, OSError, subprocess.TimeoutExpired) as error:
        sys.exit(str(error))
