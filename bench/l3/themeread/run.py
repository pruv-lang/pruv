"""LMAP-VT differential cases, mutation checks, and performance smoke."""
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
CATALOG = 'src/shared/theme-catalog.ts'
# Exact Lair lines (path, first, last, sha256 of the lines joined with '\n'), in module order.
RANGES = [
    (CATALOG, 128, 200, '9052a331e37d8a56769f3f889c88cb002b0f36acb34586883427474352a96cd7'),
    (VALUES, 18, 27, 'f0b5fe8bb176fa4afdf020a251a662f532d821f5ed89389840e842f7d3010450'),
    (VALUES, 85, 98, '0149ce3e9236d348b379adeeefa761f0940c43bf8ff2f7e4866385b0866e644e'),
    (VALUES, 218, 271, '140e7ca383628bd87e96d3e32fdcc4dc914102994c96eae02bfc880dbc913f3a'),
    (VALUES, 285, 303, 'd0c840147e9be8148e3ae5e39fc867cc861c8d548a49d216941b37f74fdd5f49'),
    (VALUES, 369, 395, '7b081cb7a4700e926eb7604edf29d68c3865ca666405395411c3d25d01e39faf'),
]
MARKER = '// Below the marker: the targets file (f64 fields at the entry: rs/rust only, LMAPPLAN103-G1).'
# rs/llvm builds the part above MARKER (parse_theme_state); targets cases print "skip" there (LMAPPLAN103-G1).
SKIPS = {'hand': set(), 'rs/rust': set(), 'rs/llvm': {'T'}}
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


def oracle(work, copy):
    files = {}

    def block(path, first, last, digest):
        if path not in files:
            files[path] = source(copy, path).split('\n')
        text = '\n'.join(files[path][first - 1:last])
        if hashlib.sha256(text.encode()).hexdigest() != digest:
            raise RuntimeError(f'{path}:{first}-{last} differs from Lair {COMMIT}')
        return text

    path = work / 'lair.ts'
    path.write_text('\n\n'.join(block(*r) for r in RANGES), encoding='utf-8')
    return path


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


def generate(seed, count):
    rng = random.Random(seed)
    pick = rng.choice
    cases = []

    def theme_id():
        return 't-' + ''.join(pick('0123456789abcdefghijklmnopqrstuvwxyz') for _ in range(12))

    def bad_id():
        return pick(['t-ABCDEFGHIJKL', 't-0123456789a', 't-0123456789abc', 'x-0123456789ab', 't_0123456789ab', '', 't-0123456789a-',
                     't-0123456789aé'])

    def image():
        return ''.join(pick('0123456789abcdef') for _ in range(16)) + pick(['.jpg', '.png'])

    def bad_image():
        return pick(['0123456789abcdef.gif', '0123456789ABCDEF.jpg', '0123456789abcde.jpg', '0123456789abcdef.JPG', '0123456789abcdef.jpeg',
                     'x.jpg', '', '0123456789abcdef.png.jpg', '0123456789abcdef.ttf'])

    def version():
        r = rng.random()
        if r < 0.75:
            return pick([1, raw('1.0'), raw('1e0'), raw('10E-1')])
        return pick([2, raw('2.0'), 0, -1, raw('1.5'), '1', None, raw('1e400'), raw('-0'), True, [1], raw('100000000000000000000')])

    def order():
        ids = [theme_id() for _ in range(rng.randrange(1, 30))]
        out = []
        for _ in range(rng.randrange(0, 50)):
            r = rng.random()
            out.append(pick(ids) if r < 0.6 else bad_id() if r < 0.75 else pick([5, None, True, {}, [], ['t-0123456789ab'], 't-0123456789ab']))
        return out

    def state_doc():
        doc = {}
        keys = ['formatVersion', 'active', 'order', 'extra']
        rng.shuffle(keys)
        for key in keys:
            r = rng.random()
            if key == 'formatVersion' and r < 0.93:
                doc[key] = version()
            elif key == 'active' and r < 0.8:
                doc[key] = pick([theme_id(), bad_id(), None, 5, ['t-0123456789ab']])
            elif key == 'order' and r < 0.9:
                doc[key] = order() if rng.random() < 0.9 else pick(['t-0123456789ab', {}, None, 5])
            elif key == 'extra' and r < 0.3:
                doc[key] = {'nested': [1, 2, {'a': None}]}
        return doc

    def position():
        return pick(['center', 'top', 'bottom', 'left', 'right', 'bottom right', 'center top', 'Top', ' left ', 'top left', 'middle',
                     'left right', 'center center', 'top　left', '', 'right  bottom'])

    def number_text(px):
        return pick(['8px', ' 12 ', '0.5', '-0', '-0px', '16PX ', 'abc', '1e3', '0.35', '0.05', '0.6', '0.61', '24', '25', '24.0', '1.',
                     ' 3 px', '1' * 25, ' 0.3'] + (['8 PX', '12px'] if px else []))

    def background():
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
                bg[field] = pick([0.35, 0.05, 0.6, 0.12, 0.0499999999, 0.6000000005, 0.61, 1, 0.125, 0.285, raw('-0'), 0.555]) if r < 0.75 \
                    else number_text(False) if r < 0.93 else pick([None, True, [], {}])
            elif field == 'fit':
                bg[field] = pick(['cover', 'contain', 'tile', 'center']) if r < 0.8 else pick(['Cover', ' tile', '', 'none', 5, None])
            elif field == 'position':
                bg[field] = position() if r < 0.93 else pick([5, None, []])
            else:
                bg[field] = pick([0, 8, 24, 3, 12]) if r < 0.65 else pick([25, -1, 8.5, raw('-0'), raw('1e400'), 23.9999, raw('8.0')]) if r < 0.8 \
                    else number_text(True) if r < 0.95 else pick([None, True, []])
        r = rng.random()
        if r < 0.5:
            bg['range'] = pick([[0, 255], [3, 250], [12, 12], [5, 3], [raw('1.0'), 2], [raw('-0'), 3], [1, 2, 3], [256, 1], [0, 256], 'x',
                                [0.5, 1], [-1, 5], [], [7], None, [None, 3], ['1', 2]])
        r = rng.random()
        if r < 0.5:
            bg['source'] = pick([image(), image(), bad_image(), None, 5, 'same'])
            if bg['source'] == 'same':
                bg['source'] = bg.get('image')
        keys = list(bg)
        rng.shuffle(keys)
        return {k: bg[k] for k in keys}

    def seen():
        r = rng.random()
        if r < 0.5:
            return '2026-12-09T10:%02d:00.000Z' % rng.randrange(60)
        if r < 0.85:
            unit = pick(['a', 'é', '한', '😀', 'ab😀', ' '])
            return ''.join(unit for _ in range(rng.randrange(0, 45)))
        return pick([5, None, True, [], 'x' * 40, 'x' * 39 + '😀', 'x' * 41])

    def item():
        if rng.random() < 0.05:
            return pick([None, 5, 'local', [], {}])
        it = {}
        r = rng.random()
        if r < 0.97:
            it['host'] = pick(['local', 'h-pc1', 'h-' + 'a' * 64, 'h-_-9Z']) if rng.random() < 0.85 else \
                pick(['h-', 'h-' + 'a' * 65, 'Local', 'h-a.b', 'remote', 5, None])
        if rng.random() < 0.97:
            it['kind'] = pick(['set', 'session']) if rng.random() < 0.9 else pick(['Set', 'sessions', '', 5, None])
        if rng.random() < 0.97:
            it['id'] = pick(['s-1', 'abc:def.ghi_-1', 'x' * 128, 'set:main']) if rng.random() < 0.9 else pick(['', 'x' * 129, 'a b', 'é', 7])
        r = rng.random()
        if r < 0.9:
            it['bg'] = background()
        elif r < 0.95:
            it['bg'] = pick([None, 5, [], 'bg'])
        if rng.random() < 0.8:
            it['seenAt'] = seen()
        keys = list(it)
        rng.shuffle(keys)
        return {k: it[k] for k in keys}

    def targets_doc(n=None):
        doc = {}
        keys = ['formatVersion', 'format', 'revision', 'items']
        rng.shuffle(keys)
        for key in keys:
            r = rng.random()
            if key == 'formatVersion' and r < 0.95:
                doc[key] = version()
            elif key == 'format' and r < 0.95:
                doc[key] = 'lair-theme-targets' if rng.random() < 0.9 else pick(['lair-theme', 'Lair-theme-targets', 5, None])
            elif key == 'revision' and r < 0.95:
                doc[key] = pick([0, 1, 7, 42.9, raw('-0'), -3.5, 0.5, raw('1e400'), raw('-1e400'), raw('9007199254740993'), raw('1e21')]) \
                    if rng.random() < 0.92 else pick(['3', None, True])
            elif key == 'items' and r < 0.95:
                doc[key] = [item() for _ in range(n if n is not None else rng.randrange(0, 8))] if rng.random() < 0.93 else pick([{}, 'x', None])
        return doc

    def state(text):
        cases.append(dict(op='S', hex=text.encode('utf-8').hex() if isinstance(text, str) else text.hex()))

    def targets(text):
        cases.append(dict(op='T', hex=text.encode('utf-8').hex() if isinstance(text, str) else text.hex()))

    # Fixed boundary cases: broken files, nesting depth, escapes, duplicate keys, the 20 / 200 cuts.
    for text in ['', ' ', '{', '{}', '[]', 'null', '1', '"x"', '{"formatVersion":1,"order":[]} x', '﻿{"formatVersion":1,"order":[]}',
                 '{"formatVersion":1,"order":[],}', '{"formatVersion":1,"order":[01]}', b'{"formatVersion":1,"order":["\xff"]}',
                 b'{"formatVersion":1,"order":[],"x":"\xc3"}', '{"formatVersion":1,"order":["t-0123456789ab"],"order":5}',
                 '{"formatVersion":1,"order":5,"order":["t-0123456789ab"]}', '{"formatVersion":2,"formatVersion":1,"order":[]}',
                 '{"formatVersion":1,"order":["\\u0074-0123456789ab","t\\u002d0123456789ab"],"active":"\\u0074-0123456789ab"}',
                 '{"formatVersion":1,"order":[],"x":"\\ud83d\\ude00"}', '{"formatVersion":1e400,"order":[]}',
                 '{"formatVersion":1,"order":[' + ','.join('"t-%012d"' % k for k in range(30)) + ']}',
                 '{"formatVersion":1,"order":[' + ','.join('"t-%012d"' % (k % 25) for k in range(80)) + ']}']:
        state(text)
        targets(text)
    for depth in (126, 127, 128, 129, 130):
        state('{"formatVersion":1,"order":[],"x":' + '[' * (depth - 1) + ']' * (depth - 1) + '}')
        targets('{"formatVersion":1,"format":"lair-theme-targets","revision":1,"items":[],"x":' + '[' * (depth - 1) + ']' * (depth - 1) + '}')
    good = '{"host":"local","kind":"set","id":"a","bg":{"image":"0123456789abcdef.jpg"}}'
    for n in (199, 200, 201, 230):
        targets('{"formatVersion":1,"format":"lair-theme-targets","revision":1,"items":[' + ','.join([good] * n) + ',5]}')
    targets('{"formatVersion":1,"format":"lair-theme-targets","revision":1,"items":[{"host":"lo\\u0063al","kind":"s\\u0065t","id":"\\u0061",'
            '"bg":{"image":"0123456789abcdef.jpg","fit":"\\u0074ile","blur":3,"source":"0123456789abcdee.jpg"},"seenAt":"\\ud83d\\ude00x"}]}')
    for k in range(37, 44):
        for tail in ('😀', 'é', '한'):
            seen_at = 'x' * k + tail * 4
            targets(dump(dict(formatVersion=1, format='lair-theme-targets', revision=1,
                              items=[dict(host='local', kind='set', id='a', bg=dict(image='0123456789abcdef.jpg'), seenAt=seen_at)]), rng))
    fixed = len(cases)
    for i in range(count):
        if i % 3 == 0:
            state(dump(state_doc(), rng))
        else:
            targets(dump(targets_doc(), rng))
    return cases, fixed


def judge(work, args):
    pinned = oracle(work, args.lair_copy)
    cases, fixed = generate(args.seed, args.random)
    data = work / 'cases.json'
    data.write_text(json.dumps(cases), encoding='utf-8')
    result = command(['node', '--no-warnings', HERE / 'judge.mjs', pinned, data, '--count'])
    expected = result.stdout.splitlines()
    if len(expected) != len(cases):
        raise RuntimeError(f'Node produced {len(expected)} answers for {len(cases)} cases')
    print(f'Lair oracle: {fixed} fixed + {args.random} random cases, seed={args.seed}; {result.stderr.strip()} '
          f'(cases where JS and the KD spec disagree)', flush=True)
    return cases, expected, [f"{case['op']} {case['hex']}\n" for case in cases]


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
    solution = HERE / 'hand/themeread.rs'
    if not backend:
        extra = ['--cfg', 'lane_hand', '--extern', f"serde_json={lib['serde']}", '--extern', f"serde={lib['serde_base']}",
                 '-L', f"dependency={lib['deps']}"]
    else:
        if backend == 'llvm':
            # The llvm lane builds parse_theme_state only (the targets file has f64 entry fields, LMAPPLAN103-G1).
            full = root_path.read_text(encoding='utf-8')
            if full.count(MARKER) != 1:
                raise RuntimeError('f64 marker missing in root.pruv')
            part = dest / 'text'
            part.mkdir()
            (part / 'root.pruv').write_text(full.split(MARKER)[0], encoding='utf-8')
            relink(root_path.parent, part)
            root_path = part / 'root.pruv'
        result = g2.compile_pruv('rs', str(root_path), str(dest), backend, [
            '--manifest', str(root_path.with_name('pruv.json')), '--rust-extern', f"pruv_str={lib['adapter']}",
            '--proof-cache', str(work / 'proof'), '--module-cache', str(work / 'modules'),
        ])
        if result['rc']:
            return None, result['errors'] or result['stderr']
        solution = Path(result['rs'])
        extra = ['--extern', f"pruv_str={lib['adapter']}"]
        if backend == 'llvm':
            sys.path.insert(0, str(REPO / 'tests'))
            import llvm_lto
            extra += llvm_lto.bench_link_args(g2.CLANG, result['ll'], REPO / 'pruvc/runtime.c', 'gen', rustc=g2.RUSTC)
            extra += ['--cfg', 'lane_llvm']
    rustc = os.environ.get('RUSTC') or g2.RUSTC
    template = (HERE / 'harness.rs').read_text(encoding='utf-8')
    harness = dest / 'main.rs'
    harness.write_text(template.replace('"@SOL@"', json.dumps(str(solution), ensure_ascii=False)), encoding='utf-8')
    runner = dest / 'runner'
    command([rustc, '-O', '--edition', '2021', harness, '-o', runner, *extra])
    return runner, None


def compare(exe, lane, name, judged):
    cases, expected, wire = judged
    answers = command([exe, 'cases'], input=''.join(wire)).stdout.splitlines()
    if len(answers) != len(cases):
        raise RuntimeError(f'{name}: {len(answers)} output lines for {len(cases)} cases')
    errors, skipped = [], 0
    for i, (case, want, got) in enumerate(zip(cases, expected, answers)):
        if got == want:
            continue
        if got == 'skip' and case['op'] in SKIPS[lane]:
            skipped += 1
            continue
        errors.append((i, case, want, got))
    for i, case, want, got in errors[:3]:
        text = bytes.fromhex(case['hex']).decode('utf-8', 'replace')
        print(f'{name} case {i} {case["op"]} {text[:300]!r}: expected {want[:300]!r}, got {got[:300]!r}')
    print(f'{name}: {len(cases)} cases ({len(cases) - skipped} compared, {skipped} skipped by lane), {len(errors)} differences', flush=True)
    return bool(errors)


MUTANTS = [
    ('max_themes', 'fn max_themes() -> usize ensures result == 20 { return 20; }', 'fn max_themes() -> usize ensures result == 19 { return 19; }'),
    ('target_items', 'fn target_items() -> usize ensures result == 200 { return 200; }', 'fn target_items() -> usize ensures result == 199 { return 199; }'),
    ('seen_40', 'units_prefix(t, 40)', 'units_prefix(t, 41)'),
    # x >= 0.0 here is an equivalent mutant: upgrade() refuses every version below 1 (the empty MIGRATIONS table).
    ('version_min', 'if integer(x) && x >= 1.0 { return Some(x); }', 'if integer(x) && x > 1.0 { return Some(x); }'),
    ('version_integer', 'if integer(x) && x >= 1.0', 'if x >= 1.0'),
    ('state_newer', 'if version > 1.0 { return state(Status::FormatNewer); }', 'if version > 2.0 { return state(Status::FormatNewer); }'),
    ('targets_newer', 'if version > 1.0 { return targets(Status::FormatNewer); }', 'if version > 2.0 { return targets(Status::FormatNewer); }'),
    ('order_unique', 'if is_theme_id(t) && !listed(order, t) {', 'if is_theme_id(t) {'),
    ('active_check', 'Some(t) => { if is_theme_id(t) { active = Some(move t); } },', 'Some(t) => { active = Some(move t); },'),
    ('format_text', '"lair-theme-targets") != 1', '"lair-theme-target") != 1'),
    ('revision_floor', 'if revision >= 1.0 { kept = f64_floor(revision); }', 'if revision >= 0.0 { kept = revision; }'),
    ('range_order', 'if lo <= hi { return Some(Range', 'if lo < hi { return Some(Range'),
    ('channel_255', 'if !integer(x) || x < 0.0 || x > 255.0 { return None; }', 'if !integer(x) || x < 0.0 || x > 256.0 { return None; }'),
    ('range_pair', 'if b >= stop || d.tape[6 * b + 3] != stop { return None; }', 'if b >= stop { return None; }'),
    ('source_same', 'Some(t) => { if string_eq(t, image) { return None; } return Some(move t); },', 'Some(t) => { return Some(move t); },'),
    ('source_blur', '    if !(blur > 0.0) { return None; }\n', ''),
    ('image_null', 'if at >= 0 && crate::access::kind(d, at) != 0 {', 'if at >= 0 {'),
    ('bg_warning', '    warn(inout warnings, place, "");\n}', '}'),
    ('items_cut', 'if usize(len(items)) < target_items() {', 'if usize(len(items)) <= target_items() {'),
    ('kind_session', '"session") == 1', '"sessions") == 1'),
    ('source_no_image', 'if area == Area::Target && crate::access::field(d, raw, "source") >= 0 { warn(inout warnings, where_, "source"); }', ''),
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
                e.get('stage') in ('proof', 'verify') and e.get('code') not in ('timeout', 'verify_unknown', 'verify_resource_limit', 'verify_timeout') for e in error)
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
    with TemporaryDirectory(dir=HERE, prefix='.themeread-') as directory:
        work = Path(directory)
        os.environ['TMPDIR'] = directory
        judged = judge(work, args) if run_cases or run_mutants else None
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
            if backend == 'llvm' and not (run_cases or run_perf):
                continue
            lane = 'rs/' + backend
            try:
                exe, error = build(work, backend, g2, lib, backend)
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
            failed |= mutants(work, g2, lib, judged, args.mutant)
        if run_perf and executables:
            failed |= smoke(executables, args)
        return int(failed)


if __name__ == '__main__':
    try:
        sys.exit(main())
    except (RuntimeError, OSError, subprocess.TimeoutExpired) as error:
        sys.exit(str(error))
