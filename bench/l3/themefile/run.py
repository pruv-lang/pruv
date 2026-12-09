"""LMAP-VU differential cases, mutation checks, and performance smoke."""
import argparse
import hashlib
import importlib.util
import json
import os
from pathlib import Path
import random
import re
import shutil
import statistics
import subprocess
import sys
from tempfile import TemporaryDirectory

sys.dont_write_bytecode = True
HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
COMMIT = 'ef6c8adb0'
LAIR = Path(os.environ.get('LAIR_REPO', Path.home() / 'Projects/lair'))
VALUES = 'src/logic/theme-values.ts'
# The exact Lair files (whole, sha256 of the file text): parseThemeFile's module and everything it imports.
FILES = [
    (VALUES, '6c8f27f22718484123c9500cc21393f1e0125bbe09c37f99e08e7bb045eaef6d'),
    ('src/logic/icon-pack.ts', '59c1c4f53e22d39ac7422d2a501f9d684c9e3fea012db46c003f2712e1109d60'),
    ('src/shared/theme-catalog.ts', '34d8b8819ff3da825d90a59c211ec220076b52a4da201b6f2cee0ce47476d467'),
    ('src/shared/icon-names.ts', '34fd2830cc2630b582646cfd1976ed6e68aaeaae0eed99e7daa15418c422488d'),
    ('src/shared/conversation-color.ts', 'ae542a8aa8a2c6d506db5acc18bb1bfe92426cbb40b7d67b57002af3bd5048d4'),
]
# KD-4 (judge.mjs): the spec copy of theme-values.ts checks local font names with ASCII letters and no NFC.
KD4 = [
    ('const FONT_LOCAL = /^[\\p{L}\\p{N} _.-]+$/u;', 'const FONT_LOCAL = /^[A-Za-z0-9 _.-]+$/;'),
    ("name.trim().normalize('NFC')", 'name.trim()'),
]
# Every entry returns f64 fields (revision, weight, opacity, numeric values): rs/llvm is not built (LMAPPLAN103-G1).
SKIP_LLVM = 'rs/llvm: not built (every parse_theme_file record carries f64 fields at the entry, LMAPPLAN103-G1)'
# The hand reads JSON with serde_json (preserve_order: JSON.parse key order; arbitrary_precision: the number text is
# parsed with str::parse::<f64>, so 1e400 is +inf as in JS). Built offline from the local cargo registry.
SERDE_TOML = '''[package]
name = "serdedeps"
version = "0.1.0"
edition = "2021"
[dependencies]
serde_json = { version = "1", features = ["preserve_order", "arbitrary_precision", "unbounded_depth"] }
serde = "1"
'''


def command(argv, **kwargs):
    result = subprocess.run([str(arg) for arg in argv], text=True, encoding='utf-8',
                            capture_output=True, timeout=1200, **kwargs)
    if result.returncode:
        raise RuntimeError(f'{argv[0]} exit {result.returncode}\n{result.stdout[-2000:]}{result.stderr[-2000:]}')
    return result


def source(copy, path):
    if copy:
        return (copy / path).read_text(encoding='utf-8')
    if not LAIR.is_dir():
        raise RuntimeError(f'Lair checkout missing at {LAIR}. Pass --lair-copy DIR with {path} from {COMMIT}.')
    return command(['git', '-C', LAIR, 'show', f'{COMMIT}:{path}']).stdout


def source(copy, path):
    if copy:
        return (copy / path).read_text(encoding='utf-8')
    if not LAIR.is_dir():
        raise RuntimeError(f'Lair checkout missing at {LAIR}. Pass --lair-copy DIR with {path} from {COMMIT}.')
    return command(['git', '-C', LAIR, 'show', f'{COMMIT}:{path}']).stdout


def oracle(work, copy):
    """work/lair/exact: the files as they are at COMMIT; work/lair/spec: the same with the KD-4 lines."""
    root = work / 'lair'
    for path, digest in FILES:
        text = source(copy, path)
        if hashlib.sha256(text.encode()).hexdigest() != digest:
            raise RuntimeError(f'{path} differs from Lair {COMMIT}')
        spec = text
        if path == VALUES:
            for before, after in KD4:
                if spec.count(before) != 1:
                    raise RuntimeError(f'KD-4 site missing in {path}: {before}')
                spec = spec.replace(before, after)
        for kind, body in (('exact', text), ('spec', spec)):
            dest = root / kind / path
            dest.parent.mkdir(parents=True, exist_ok=True)
            dest.write_text(body, encoding='utf-8')
    tokens = command(['node', '--no-warnings', HERE / 'judge.mjs', root, '-', '--tokens']).stdout
    (work / 'tokens.txt').write_text(tokens, encoding='utf-8')
    rows = [line.split(' ') for line in tokens.splitlines()]
    if len(rows) < 100 or any(len(row) != 3 for row in rows):
        raise RuntimeError('THEME_TOKENS dump looks wrong')
    return root, rows


# ---------------------------------------------------------------- cases
RAW = '__raw__'


def dump(value, rng):
    """JSON text of value; {RAW: token} is written as the bare token (1e400, -0, 1.0, ...)."""
    raws = []

    def walk(v):
        if isinstance(v, dict) and set(v) == {RAW}:
            raws.append(v[RAW])
            return f'@@{len(raws) - 1}@@'
        if isinstance(v, dict):
            return {k: walk(x) for k, x in v.items()}
        if isinstance(v, list):
            return [walk(x) for x in v]
        return v

    text = json.dumps(walk(value), ensure_ascii=rng.random() < 0.3,
                      separators=(',', ':') if rng.random() < 0.6 else (', ', ': '))
    for i, token in enumerate(raws):
        text = text.replace(f'"@@{i}@@"', token)
    return text


def raw(token):
    return {RAW: token}


def generate(seed, count, tokens):
    rng = random.Random(seed)
    pick = rng.choice
    cases = []
    both = [key for key, _, scheme in tokens if scheme == 'both']
    per = [key for key, _, scheme in tokens if scheme == 'per']
    kind_of = {key: kind for key, kind, _ in tokens}

    def hexid(n=16):
        return ''.join(pick('0123456789abcdef') for _ in range(n))

    def theme_id():
        return 't-' + ''.join(pick('0123456789abcdefghijklmnopqrstuvwxyz') for _ in range(12))

    def bad_id():
        return pick(['t-ABCDEFGHIJKL', 't-0123456789a', 't-0123456789abc', 'x-0123456789ab', '', 't-0123456789aé', 5, None])

    def image():
        return hexid() + pick(['.jpg', '.png'])

    def bad_image():
        return pick(['0123456789abcdef.gif', '0123456789ABCDEF.jpg', '0123456789abcde.jpg', '0123456789abcdef.JPG', 'x.jpg', '',
                     '0123456789abcdef.ttf'])

    def version():
        r = rng.random()
        if r < 0.93:
            return pick([1, raw('1.0'), raw('1e0'), raw('10E-1')])
        return pick([2, raw('2.0'), 0, -1, raw('1.5'), '1', None, raw('1e400'), raw('-0'), True, [1]])

    def long_text(cap):
        """Text around a slice cap, ending in astral / BMP / ASCII tails (KD-3 sits at the astral cut)."""
        k = cap + rng.randrange(-3, 3)
        return 'x' * max(k, 0) + pick(['😀', 'é', '한', 'a']) * rng.randrange(1, 4)

    def font_name():
        return pick([' Noto Sans ', 'Noto Sans KR', 'Font-1.2_x', '　Noto　', ' Arial﻿', 'é', '한글', 'a b', '', ' ',
                     'x' * 64, ' ' + 'x' * 64 + ' ', 'x' * 65, 'Ａrial', 'a\tb', 'Sans ', 'a/b', 'café', 'café', '😀'])

    def font_items(ids):
        n = pick([0, 1, 1, 2, 2, 3, 4, 5, 6])
        out = []
        for _ in range(n):
            r = rng.random()
            if r < 0.45:
                out.append({'local': font_name()})
            elif r < 0.85:
                out.append({'file': pick(ids) if ids and rng.random() < 0.7 else pick([hexid(), 'ABCDEF0123456789', 'x', 5])})
            else:
                out.append(pick([{'other': 'x'}, {'local': 5}, {'local': 'a', 'file': 'b'}, {}, 'Arial', None, ['local']]))
        return out if rng.random() < 0.93 else pick(['Arial', {}, None, 5])

    def value(kind, ids):
        r = rng.random()
        if kind == 'color':
            return pick(['#abc', '#aabbcc', '#AABBCC', '#aabbcc80', '#00000066', '#00000065', '#000000b3', '#000000b2', 'rgb(1,2,3)',
                         'rgba(1, 2, 3, 0.5)', 'rgba(1,2,3,0.7)', 'red', 'transparent', '#ggg', '', ' #abc ', 'hsl(1,2%,3%)', 5, None, []])
        if kind == 'length':
            return pick(['4px', 4, ' 12 ', '13', 12.5, -1, '1e1', '8PX', '0', raw('-0'), 6, 7, '6px', None, True, 'x'])
        if kind == 'number':
            return pick([1, 0.85, '1.05', 1.251, 0.05, 2, 2.0000000001, '1e0', raw('1e400'), 'x', 1.123456, 0.75, 1.75, 1.76, ' 1.2 ', None])
        if kind == 'font':
            return font_items(ids)
        return pick(['regular', 'thin', 'light', 'bold', 'fill', 'duotone', 'Bold', ' bold', 'x', 5, None]) if r < 0.95 else []

    def values(keys, ids):
        if rng.random() < 0.06:
            return pick([None, 5, [], 'x'])
        out = {}
        for _ in range(rng.randrange(0, 12)):
            r = rng.random()
            if r < 0.15 and keys is both:
                key = pick(['font.ui', 'font.body', 'font.mono', 'font.terminal'])
            elif r < 0.7:
                key = pick(keys)
            elif r < 0.85:
                key = pick(both if keys is per else per)
            else:
                key = pick(['custom', '0', '17', '01', '4294967294', '4294967295', '__proto__', 'constructor', '', 'surface', 'é',
                            'link ', 'LINK', '9', '1e3'])
            out[key] = value(kind_of.get(key, 'color'), ids)
        return out

    def font_row(fid):
        if rng.random() < 0.01:
            return pick([None, 5, 'x', []])
        row = {}
        fields = {
            'file': lambda: hexid() + pick(['.ttf', '.otf', '.woff2']) if rng.random() < 0.99 else pick(['x.ttf', hexid() + '.woff', 5]),
            'family': lambda: pick(['Noto Sans', 'Font ' + fid[:4], long_text(120)]) if rng.random() < 0.993 else 5,
            'weight': lambda: pick([400, 700, 100.5, raw('-0'), raw('1e400'), 0]) if rng.random() < 0.993 else '400',
            'style': lambda: pick(['normal', 'italic', '', long_text(20)]) if rng.random() < 0.993 else None,
            'license': lambda: pick(['OFL-1.1', 'Apache-2.0', long_text(40)]) if rng.random() < 0.993 else 5,
            'source': lambda: pick(['https://example.com/f', '', long_text(512)]) if rng.random() < 0.993 else None,
            'notice': lambda: pick([None, hexid(), hexid()]) if rng.random() < 0.98 else pick(['x', 5, hexid() + '.txt']),
        }
        for key, make in fields.items():
            if rng.random() < (0.5 if key in ('family', 'notice') else 0.996):
                row[key] = make()
        keys = list(row)
        rng.shuffle(keys)
        return {k: row[k] for k in keys}

    def fonts():
        if rng.random() < 0.02:
            return pick([None, [], 5, 'x'])
        out = {}
        for _ in range(rng.randrange(0, 5)):
            fid = hexid() if rng.random() < 0.99 else pick(['ABCDEF0123456789', 'x', '0123456789abcde'])
            out[fid] = font_row(fid)
        return out

    def position():
        return pick(['center', 'top', 'bottom', 'left', 'right', 'bottom right', 'center top', 'Top', ' left ', 'top left', 'middle', ''])

    def background():
        if rng.random() < 0.05:
            return pick([None, 5, [], 'bg'])
        bg = {}
        r = rng.random()
        if r < 0.75:
            bg['image'] = image()
        elif r < 0.85:
            bg['image'] = pick([None, bad_image(), 5])
        for field in ('opacity', 'fit', 'position', 'blur'):
            r = rng.random()
            if r < 0.3:
                continue
            if field == 'opacity':
                bg[field] = pick([0.35, 0.05, 0.6, 0.12, 0.0499999999, 0.6000000005, 0.61, 1, 0.125, 0.285, raw('-0'), '0.3', 'x', None])
            elif field == 'fit':
                bg[field] = pick(['cover', 'contain', 'tile', 'center']) if r < 0.8 else pick(['Cover', ' tile', '', 'none', 5, None])
            elif field == 'position':
                bg[field] = position() if r < 0.93 else pick([5, None, []])
            else:
                bg[field] = pick([0, 8, 24, 3]) if r < 0.65 else pick([25, -1, 8.5, raw('-0'), raw('1e400'), '8px', None, True])
        if rng.random() < 0.5:
            bg['range'] = pick([[0, 255], [3, 250], [12, 12], [5, 3], [raw('1.0'), 2], [1, 2, 3], [256, 1], 'x', [0.5, 1], [], None])
        if rng.random() < 0.3:
            bg['source'] = pick([image(), bad_image(), None, 5])
        keys = list(bg)
        rng.shuffle(keys)
        return {k: bg[k] for k in keys}

    def backgrounds():
        if rng.random() < 0.05:
            return pick([None, 5, [], 'x'])
        out = {}
        for _ in range(rng.randrange(0, 6)):
            area = pick(['window', 'sidebar', 'chat', 'panel']) if rng.random() < 0.8 else pick(['target', 'Window', '0', '3', 'x', ''])
            out[area] = background()
        return out

    def icon_source():
        if rng.random() < 0.04:
            return pick([None, 5, 'MIT', []])
        out = {}
        if rng.random() < 0.97:
            out['license'] = pick(['MIT', 'ISC', 'Apache-2.0', 'OFL-1.1', 'CC0-1.0', 'user', 'own']) if rng.random() < 0.9 \
                else pick(['mit', 'GPL-3.0', '', 5, None])
        if rng.random() < 0.5:
            out['source'] = pick(['https://example.com/i', 'x' * 300, 'x' * 301, '😀' * 150, '😀' * 151, 'a' + '😀' * 150, 'é' * 300,
                                  '', 'a\x1fb', 'a\x7fb', 'a\x80b', 'a b', 5, None])
        if rng.random() < 0.4:
            out['notice'] = pick([hexid() + '.txt', hexid() + '.json', 'x.txt', '', 5, None])
        return out

    def icons():
        if rng.random() < 0.05:
            return pick([None, 5, [], 'x'])
        out = {}
        if rng.random() < 0.95:
            out['file'] = hexid() + '.json' if rng.random() < 0.9 else pick([hexid() + '.txt', 'ABCDEF0123456789.json', 'x.json', 5])
        if rng.random() < 0.95:
            out['count'] = pick([1, 40, 153]) if rng.random() < 0.85 else pick([0, 154, 1.5, '3', raw('-0'), raw('1e0'), None])
        if rng.random() < 0.95:
            r = rng.random()
            out['sources'] = [icon_source() for _ in range(rng.randrange(1, 4))] if r < 0.85 else \
                [] if r < 0.9 else [{'license': 'MIT'}] * pick([153, 154]) if r < 0.95 else pick(['x', {}, None])
        return out

    def theme_doc():
        doc = {}
        keys = ['format', 'formatVersion', 'id', 'name', 'revision', 'updatedAt', 'fonts', 'backgrounds', 'values', 'light', 'dark',
                'icons', 'extra']
        rng.shuffle(keys)
        ids = []
        made = {}
        made['fonts'] = fonts() if rng.random() < 0.6 else None
        if isinstance(made['fonts'], dict):
            ids = list(made['fonts'])
        for key in keys:
            r = rng.random()
            if key == 'format' and r < 0.97:
                doc[key] = 'lair-theme' if rng.random() < 0.95 else pick(['lair-theme-targets', 'Lair-theme', 5, None])
            elif key == 'formatVersion' and r < 0.97:
                doc[key] = version()
            elif key == 'id' and r < 0.98:
                doc[key] = theme_id() if rng.random() < 0.95 else bad_id()
            elif key == 'name' and r < 0.98:
                doc[key] = pick([' Theme ', 'My theme', 'x' * 40, '😀' * 20]) if rng.random() < 0.94 else \
                    pick(['', ' ', 'x' * 41, '😀' * 21, 'a\u0085b', 'a b', 'a\x1fb', '　', 5, None])
            elif key == 'revision' and r < 0.98:
                doc[key] = pick([0, 1, 12, raw('-0'), raw('12.0')]) if rng.random() < 0.95 else \
                    pick([-1, 1.5, raw('1e400'), '3', raw('9007199254740993'), None])
            elif key == 'updatedAt' and r < 0.8:
                doc[key] = '2026-12-09T10:00:00.000Z' if rng.random() < 0.9 else pick([5, None, '', '😀'])
            elif key == 'fonts' and made['fonts'] is not None:
                doc[key] = made['fonts']
            elif key == 'backgrounds' and r < 0.6:
                doc[key] = backgrounds()
            elif key == 'values' and r < 0.8:
                doc[key] = values(both, ids)
            elif key in ('light', 'dark') and r < 0.7:
                doc[key] = values(per, ids)
            elif key == 'icons' and r < 0.5:
                doc[key] = icons()
            elif key == 'extra' and r < 0.2:
                doc[key] = {'nested': [1, 2, {'a': None}]}
        return doc

    def add(text, expected=''):
        cases.append(dict(expected=expected, hex=text.encode('utf-8').hex() if isinstance(text, str) else text.hex()))

    # Fixed boundary cases: broken files, nesting depth, escapes, duplicate keys, index key order, expectedId.
    head = '{"format":"lair-theme","formatVersion":1,"id":"t-0123456789ab","name":"T","revision":1'
    for text in ['', ' ', '{', '{}', '[]', 'null', '1', '"x"', head + '} x', '﻿' + head + '}', head + ',}', head + ',"x":01}',
                 head.encode() + b',"name":"\xff"}', head.encode() + b',"x":"\xc3"}', head + '}', head + ',"format":"x"}',
                 head + ',"id":"t-0123456789ac"}', head + ',"revision":-1,"revision":2}', head + ',"formatVersion":2}',
                 '{"format":"lair-theme","formatVersion":2,"id":5}', '{"format":"lair-theme","formatVersion":0,"id":"t-0123456789ab","name":"T","revision":1}',
                 head + ',"name":"\\u0054\\ud83d\\ude00"}', head + ',"fonts":null}', head + ',"fonts":{}}', head + ',"fonts":[]}',
                 head + ',"values":{"17":"x","b":"y","3":"z","a":"w","01":"v","4294967294":"u","4294967295":"t"}}',
                 head + ',"values":{"icons.scale":1,"icons.scale":"x","icons.set":"bold"}}',
                 head + ',"values":{"icons.scale":"x","icons.scale":1}}',
                 head + ',"backgrounds":{"panel":{},"7":{},"window":{"image":null},"0":5,"chat":{"image":"0123456789abcdef.jpg","blur":3,"source":"0123456789abcdee.jpg"}}}',
                 head + ',"light":{"text.primary":"#000000b3","text.primary":"#000000b2","surface.paper":"#00000066"}}',
                 head + ',"fonts":{"00000000000000f0":{"file":"0000000000000000.ttf","weight":1,"style":"","license":"","source":""}},'
                        '"values":{"font.ui":[{"file":"00000000000000f0"},{"local":" A "}],"font.mono":[{"file":"00000000000000f1"}],'
                        '"font.body":[{"local":"a","local":"b"}]}}',
                 head + ',"icons":{"file":"0123456789abcdef.json","count":153,"sources":[{"license":"MIT","license":"own"}]}}',
                 head + ',"icons":null}', head + ',"icons":{"file":"0123456789abcdef.json","count":1,"sources":[{"license":"MIT"},null]}}']:
        add(text)
        add(text, 't-0123456789ab')
    for expected in ('t-0123456789ac', 'x'):
        add(head + '}', expected)
    for depth in (126, 127, 128, 129, 130):
        add(head + ',"x":' + '[' * (depth - 1) + ']' * (depth - 1) + '}')
    for cap, field in ((120, 'family'), (20, 'style'), (40, 'license'), (512, 'source')):
        for k in range(cap - 3, cap + 2):
            for tail in ('😀', 'é', '한'):
                row = dict(file='0000000000000000.woff2', weight=400, style='s', license='l', source='s')
                row[field] = 'x' * k + tail * 3
                add(dump(dict(format='lair-theme', formatVersion=1, id='t-0123456789ab', name='T', revision=1,
                              fonts={'00000000000000f0': row}), rng))
    fixed = len(cases)
    for _ in range(count):
        doc = theme_doc()
        r = rng.random()
        expected = '' if r < 0.8 else doc.get('id') if r < 0.92 and isinstance(doc.get('id'), str) and doc.get('id') else theme_id()
        add(dump(doc, rng), expected)
    return cases, fixed


def judge(work, args):
    root, tokens = oracle(work, args.lair_copy)
    cases, fixed = generate(args.seed, args.random, tokens)
    data = work / 'cases.json'
    data.write_text(json.dumps(cases), encoding='utf-8')
    result = command(['node', '--no-warnings', HERE / 'judge.mjs', root, data, '--count'])
    expected = result.stdout.splitlines()
    if len(expected) != len(cases):
        raise RuntimeError(f'Node produced {len(expected)} answers for {len(cases)} cases')
    print(f'Lair oracle: {fixed} fixed + {args.random} random cases, seed={args.seed}; {result.stderr.strip()} '
          f'(cases where JS and the KD spec disagree)', flush=True)
    return cases, expected, [f"{case['expected'] or '-'} {case['hex']}\n" for case in cases]


def load_module(name, path):
    spec = importlib.util.spec_from_file_location(name, path)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def crates(work, rustc):
    """pruv_str (pkgs/jstr's trusted UTF-8 adapter, bench/l3/mcp/str_adapter.rs) and serde_json for the hand."""
    out = work / 'crates'
    out.mkdir()
    adapter = out / 'libpruv_str.rlib'
    command([rustc, '-O', '--edition', '2021', '--crate-name', 'pruv_str', '--crate-type', 'rlib',
             REPO / 'bench/l3/mcp/str_adapter.rs', '-o', adapter])
    serde = out / 'serde'
    (serde / 'src').mkdir(parents=True)
    (serde / 'Cargo.toml').write_text(SERDE_TOML, encoding='utf-8')
    (serde / 'src/lib.rs').write_text('', encoding='utf-8')
    cargo = os.environ.get('CARGO') or shutil.which('cargo') or str(Path.home() / '.cargo/bin/cargo')
    command([cargo, 'build', '--offline', '--release', '--quiet', '--manifest-path', serde / 'Cargo.toml'],
            env={**os.environ, 'RUSTC': str(rustc)})
    deps = serde / 'target/release/deps'
    found = sorted(deps.glob('libserde_json-*.rlib'))
    base = sorted(deps.glob('libserde-*.rlib'))
    if len(found) != 1 or len(base) != 1:
        raise RuntimeError(f'serde / serde_json rlib not found in {deps}')
    lock = (serde / 'Cargo.lock').read_text(encoding='utf-8')
    version = re.search(r'name = "serde_json"\nversion = "([^"]+)"', lock)
    print(f'hand: serde_json {version[1] if version else "?"} (preserve_order, arbitrary_precision, unbounded_depth)', flush=True)
    return dict(adapter=adapter, serde=found[0], serde_base=base[0], deps=deps)


def relink(manifest_dir, dest):
    """The package manifest with its dependency paths relative to dest (absolute paths are refused)."""
    manifest = json.loads((manifest_dir / 'pruv.json').read_text(encoding='utf-8'))
    for dep in manifest['dependencies'].values():
        dep['path'] = os.path.relpath((manifest_dir / dep['path']).resolve(), dest.resolve())
    (dest / 'pruv.json').write_text(json.dumps(manifest), encoding='utf-8')


def build(work, name, g2, lib, backend=None, root_path=None):
    dest = work / name
    dest.mkdir()
    root_path = root_path or HERE / 'root.pruv'
    solution = HERE / 'hand/themefile.rs'
    if not backend:
        extra = ['--cfg', 'lane_hand', '--extern', f"serde_json={lib['serde']}", '--extern', f"serde={lib['serde_base']}",
                 '-L', f"dependency={lib['deps']}"]
    else:
        result = g2.compile_pruv('rs', str(root_path), str(dest), backend, [
            '--manifest', str(root_path.with_name('pruv.json')), '--rust-extern', f"pruv_str={lib['adapter']}",
            '--proof-cache', str(work / 'proof'), '--module-cache', str(work / 'modules'),
        ])
        if result['rc']:
            return None, result['errors'] or result['stderr']
        solution = Path(result['rs'])
        extra = ['--extern', f"pruv_str={lib['adapter']}"]
    rustc = os.environ.get('RUSTC') or g2.RUSTC
    template = (HERE / 'harness.rs').read_text(encoding='utf-8')
    harness = dest / 'main.rs'
    template = template.replace('"@SOL@"', json.dumps(str(solution), ensure_ascii=False))
    harness.write_text(template.replace('"@TOKENS@"', json.dumps(str(work / 'tokens.txt'), ensure_ascii=False)), encoding='utf-8')
    runner = dest / 'runner'
    command([rustc, '-O', '--edition', '2021', harness, '-o', runner, *extra])
    return runner, None


def compare(exe, lane, name, judged):
    cases, expected, wire = judged
    answers = command([exe, 'cases'], input=''.join(wire)).stdout.splitlines()
    if len(answers) != len(cases):
        raise RuntimeError(f'{name}: {len(answers)} output lines for {len(cases)} cases')
    errors = []
    for i, (case, want, got) in enumerate(zip(cases, expected, answers)):
        if got == want:
            continue
        errors.append((i, case, want, got))
    for i, case, want, got in errors[:3]:
        text = bytes.fromhex(case['hex']).decode('utf-8', 'replace')
        print(f'{name} case {i} {case["expected"]!r} {text[:300]!r}: expected {want[:300]!r}, got {got[:300]!r}')
    print(f'{name}: {len(cases)} cases, {len(errors)} differences', flush=True)
    return bool(errors)


MUTANTS = [
    ('index_max', 'if v > 4294967294 { return -1; }', 'if v > 4294967295 { return -1; }'),
    ('index_zero', '(b[0] == 48 && n > 1)', '(b[0] == 48 && n > 2)'),
    ('index_sort', 'idx[order[p - 1]] > idx[q]', 'idx[order[p - 1]] < idx[q]'),
    ('dup_last', '            if found < used { vals[found] = key + 1; }\n', ''),
    ('warn_dot', '    w = push_text(move w, ".");\n    w = push_text(move w, key);', '    w = push_text(move w, key);'),
    ('scheme', 'if t <= 141 && token_per(t) == per {', 'if t <= 141 {'),
    ('font_list_5', 'while j < stop && len(out) < 5', 'while j < stop && len(out) < 4'),
    ('local_ascii', '        if b[i] >= 192 && space_width(t, i, false) == 0 { return false; }\n', ''),
    ('family_cut', 'family: cut(move family, 120)', 'family: cut(move family, 121)'),
    ('source_cut', 'source: cut(move source, 512)', 'source: cut(move source, 511)'),
    ('notice_null', 'if crate::access::kind(d, at) == 0 {\n            notice = Notice::Null;', 'if crate::access::kind(d, at) == 1 {\n            notice = Notice::Null;'),
    ('family_default', 'family = string_from(id);', 'family = string_new();'),
    ('fonts_absent', 'if raw < 0 { return true; }', 'if raw < 0 { return false; }'),
    ('icon_source_cap', 'units_over(t, 0, usize(len(t)), 300)', 'units_over(t, 0, usize(len(t)), 299)'),
    ('icon_control', 'if b[i] < 32 || b[i] == 127 { return true; }', 'if b[i] < 32 { return true; }'),
    ('icon_count_max', 'if !integer(x) || x < 1.0 || x > 153.0 { return -1; }', 'if !integer(x) || x < 1.0 || x > 154.0 { return -1; }'),
    ('icon_sources_max', 'if n > 153 {', 'if n > 154 {'),
    ('icon_sources_empty', '            if n == 0 { ok = false; }\n', ''),
    ('notice_ext', '    return ext_is(b, "txt");\n}', '    return ext_is(b, "json");\n}'),
    ('area_panel', '    if string_eq(key, "panel") { return Some(Area::Panel); }\n', ''),
    ('revision_min', 'if !integer(r) || r < 0.0 {', 'if !integer(r) || r < -1.0 {'),
    ('expected_id', 'if len(expected_id) > 0 && !string_eq(id, expected_id)', 'if len(expected_id) > 1 && !string_eq(id, expected_id)'),
    ('format_newer', 'if version > 1.0 { return theme_file(Status::FormatNewer); }', 'if version > 2.0 { return theme_file(Status::FormatNewer); }'),
    ('format_text', '"lair-theme") != 1', '"lair-them") != 1'),
    ('bg_unknown', '"unknown-key:", "backgrounds",', '"unknown-key:", "background",'),
    ('updated_at', 'match text_of(d, crate::access::field(d, 0, "updatedAt")) { Some(t) => { updated_at = move t; }, None => {}, }', ''),
]


def mutants(work, g2, lib, judged, selected):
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
        relink(HERE, dest)
        exe, error = build(work, 'mutant_' + name, g2, lib, 'rust', root)
        if error:
            killed = isinstance(error, list) and all(
                e.get('stage') in ('proof', 'verify') and e.get('code') not in ('timeout', 'verify_unknown') for e in error)
            print(f'{name}: {"killed by verifier" if killed else "build failed"} {error}', flush=True)
        else:
            killed = compare(exe, 'rs/rust', name, judged)
            print(f'{name}: {"killed by cases" if killed else "SURVIVED"}', flush=True)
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
    parser.add_argument('--mutant', action='append', choices=[row[0] for row in MUTANTS])
    args = parser.parse_args()
    if args.random < 0 or args.k < 1 or args.rounds < 1:
        parser.error('--random must be nonnegative and --k/--rounds positive')
    run_cases = args.only in (None, 'cases') and not args.smoke
    run_mutants = args.only in (None, 'mutants') and not args.smoke
    run_perf = args.smoke or args.only in (None, 'perf')
    with TemporaryDirectory(dir=HERE, prefix='.themefile-') as directory:
        work = Path(directory)
        os.environ['TMPDIR'] = directory
        if run_cases or run_mutants:
            judged = judge(work, args)
        else:
            judged = None
            oracle(work, args.lair_copy)
        executables = {}
        failed = False
        common = load_module('common', HERE.parent / 'supervisor/common.py')
        g2, _ = common.configure(work)
        g2.RUSTC = os.environ.get('RUSTC') or g2.RUSTC
        lib = crates(work, g2.RUSTC)
        if run_cases or run_perf:
            executables['hand'] = build(work, 'hand', g2, lib)[0]
            if run_cases:
                failed |= compare(executables['hand'], 'hand', 'hand', judged)
        for _, backend in common.PAIRS:
            if backend == 'llvm':
                print(SKIP_LLVM, flush=True)
                continue
            lane = 'rs/' + backend
            try:
                exe, error = build(work, backend, g2, lib, backend)
                if error:
                    print(f'{lane}: compile/verify failed {error}', flush=True)
                    failed = True
                    continue
                executables[lane] = exe
                if run_cases or run_mutants:
                    failed |= compare(exe, lane, lane, judged)
            except (RuntimeError, OSError, subprocess.TimeoutExpired) as error:
                print(f'{lane}: {error}', file=sys.stderr, flush=True)
                failed = True
        if run_mutants and 'rs/rust' in executables and not failed:
            failed |= mutants(work, g2, lib, judged, args.mutant)
        if run_perf and executables:
            failed |= smoke(executables, args)
        return int(failed)


if __name__ == '__main__':
    try:
        sys.exit(main())
    except (RuntimeError, OSError, subprocess.TimeoutExpired) as error:
        sys.exit(str(error))
