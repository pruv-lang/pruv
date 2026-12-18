"""LMAP-YE differential cases, mutation checks, and performance smoke (Lair src/backend/office-thumbnail.ts)."""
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
import zlib

sys.dont_write_bytecode = True
HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
COMMIT = 'dc75b4738'
LAIR = Path(os.environ.get('LAIR_REPO', Path.home() / 'Projects/lair'))
BACKEND = 'src/backend/office-thumbnail.ts'
# (first line, last line, sha256) of the judged module: the whole file.
RANGE = (1, 99, '12682e8a9967c9935a1072258d938e21495da39d69faefdf519ed449903dae4f')
PIECES = {
    'root': dict(root='root.pruv', manifest='pruv.json', harness='harness.rs', hand='hand/officethumb.rs'),
}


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
    first, last, digest = RANGE
    text = '\n'.join(source(copy, BACKEND).split('\n')[first - 1:last])
    if hashlib.sha256(text.encode()).hexdigest() != digest:
        raise RuntimeError(f'{BACKEND}:{first}-{last} differs from Lair {COMMIT}')
    path = work / 'lair.ts'
    path.write_text(text, encoding='utf-8')
    return path


# ---- case generation
JPEG = b'\xff\xd8\xff\xe0' + b'jpeg body ' * 4
PNG = b'\x89PNG\r\n\x1a\n' + b'png body ' * 4
J = b'docProps/thumbnail.jpeg'
P = b'docProps/thumbnail.png'
LIMIT = 2 * 1024 * 1024


def u16(value):
    return (value & 0xffff).to_bytes(2, 'little')


def u32(value):
    return (value & 0xffffffff).to_bytes(4, 'little')


def deflate(data, level=6):
    packer = zlib.compressobj(level, zlib.DEFLATED, -15)
    return packer.compress(data) + packer.flush()


def entry(name, data=JPEG, method=0, **over):
    return dict(name=name, data=data, method=method, **over)


def archive(entries, comment=b'', parts=None, **end):
    """A zip from raw fields; every field can be overridden. `parts` receives the region boundaries."""
    body = bytearray()
    central = bytearray()
    for e in entries:
        packed = e.get('packed')
        if packed is None:
            packed = deflate(e['data']) if e['method'] == 8 else e['data']
        csize = e.get('csize', len(packed))
        plain = e.get('plain', len(e['data']))
        offset = e.get('offset', len(body))
        lextra = e.get('lextra', b'')
        cextra = e.get('cextra', b'')
        note = e.get('note', b'')
        body += (e.get('lsig', b'PK\x03\x04') + u16(20) + u16(e.get('flags', 0)) + u16(e['method']) + u32(0) + u32(0)
                 + u32(csize) + u32(plain) + u16(e.get('lname', len(e['name']))) + u16(e.get('lextra_len', len(lextra)))
                 + e['name'] + lextra + packed)
        central += (e.get('csig', b'PK\x01\x02') + u16(20) + u16(20) + u16(e.get('flags', 0)) + u16(e['method']) + u32(0)
                    + u32(0) + u32(csize) + u32(plain) + u16(e.get('cname', len(e['name']))) + u16(len(cextra))
                    + u16(len(note)) + u16(0) + u16(0) + u32(0) + u32(offset) + e['name'] + cextra + note)
    central += end.get('pad', b'')
    record = (end.get('sig', b'PK\x05\x06') + u16(0) + u16(0) + u16(len(entries)) + u16(end.get('count', len(entries)))
              + u32(end.get('dsize', len(central))) + u32(end.get('doff', len(body)))
              + u16(end.get('comment_length', len(comment))) + comment)
    if parts is not None:
        parts.extend([len(body), len(body) + len(central), len(body) + len(central) + len(record)])
    return bytes(body) + bytes(central) + record


def generate(seed, count):
    rng = random.Random(seed)
    cases = []

    def add(file, size=None):
        cases.append({'file': file.hex(), 'size': len(file) if size is None else size})

    def zipped(entries, **options):
        add(archive(entries, **options))

    other = entry(b'word/document.xml', b'<w:document/>' * 3, 8)
    good_png = entry(P, PNG, 0)
    for method in (0, 8):
        zipped([other, entry(J, JPEG, method)])
        zipped([other, entry(P, PNG, method)])
        zipped([entry(P, PNG, method), other, entry(J, JPEG, method)])
        zipped([entry(J, JPEG, method), entry(P, PNG, method)])
    zipped([other])
    zipped([])
    zipped([entry(J, PNG)])
    zipped([entry(P, JPEG)])
    # a broken jpeg entry, with and without a usable png behind it
    broken = [
        entry(J, PNG), entry(J, JPEG, plain=len(JPEG) + 1), entry(J, JPEG, 8, plain=len(JPEG) - 1), entry(J, JPEG, 9),
        entry(J, JPEG, 12), entry(J, JPEG, 1), entry(J, JPEG, 0xffff), entry(J, JPEG, 0x0800), entry(J, JPEG, flags=1),
        entry(J, JPEG, 8, packed=b'\xff\xff\xff\xff'), entry(J, JPEG, 8, packed=deflate(JPEG)[:5]),
        entry(J, JPEG, csize=len(JPEG) - 1), entry(J, JPEG, plain=len(JPEG) - 1), entry(J, JPEG, lsig=b'PK\x03\x05'),
        entry(J, JPEG, lsig=b'QK\x03\x04'), entry(J, JPEG, offset=10**6), entry(J, JPEG, offset=0xffffffff),
        entry(J, JPEG, lname=0xffff), entry(J, JPEG, lextra_len=0xffff), entry(J, JPEG, csize=0), entry(J, JPEG, plain=0),
        entry(J, JPEG, 8, csize=0xffffffff), entry(J, JPEG, 8, plain=0xffffffff), entry(J, JPEG, 8, csize=LIMIT + 1),
        entry(J, JPEG, 8, plain=LIMIT + 1), entry(J, b'\xff\xd8'), entry(J, b'\xff\xd8\xfe'), entry(J, b'\xff\xd9\xff'),
        entry(J, b'\xfe\xd8\xff'), entry(J, b'\xff\xd8\xff'),
    ]
    for bad in broken:
        zipped([bad])
        zipped([bad, good_png])
    for i in range(8):
        changed = bytearray(PNG)
        changed[i] ^= 1
        zipped([entry(P, bytes(changed))])
        zipped([entry(P, PNG[:i])])
    zipped([entry(P, PNG[:8])])
    for flags in (0, 1, 2, 3, 4, 0x800, 0x801, 0xfffe, 0xffff, 0x100):
        zipped([entry(J, JPEG, flags=flags), good_png])
    for extra in (1, 7, 300):
        zipped([entry(J, JPEG, lextra=b'e' * extra, cextra=b'c' * (extra // 2), note=b'n' * (extra % 11))])
    # the 30-byte local header and the data end against the file size
    base = archive([entry(J, JPEG)])
    for back in (0, 1, 29, 30, 31, 32):
        zipped([entry(J, JPEG, offset=len(base) - back)])
    start = 30 + len(J)
    for delta in (-1, 0, 1):
        want = len(base) - start + delta
        zipped([entry(J, JPEG, 8, csize=want)])
        zipped([entry(J, JPEG, csize=want, plain=want)])
    # sizes
    for n in (1, 2, 3, 4):
        zipped([entry(J, JPEG[:n])])
    full = b'\xff\xd8\xff' + b'\x00' * (LIMIT - 3)
    zipped([entry(J, full, 8)])
    zipped([entry(J, full + b'\x00', 8), good_png])
    zipped([entry(J, full + b'\x00', 8, plain=LIMIT), good_png])
    zipped([entry(J, full)])
    zipped([entry(J, full + b'\x00'), good_png])
    # the end record: comments, two signatures, a fake one inside the comment
    for comment in (b'', b'c', b'c' * 100, b'c' * 65535):
        zipped([entry(J, JPEG)], comment=comment)
    for off in (-1, 1):
        zipped([entry(J, JPEG)], comment=b'hello', comment_length=5 + off)
    zipped([entry(J, JPEG)], sig=b'PK\x05\x07')
    plain = archive([entry(J, JPEG)])
    record = plain[-22:]
    add(plain + b'x')
    add(plain + record)
    add(plain[:-22] + b'PK\x05\x06' + b'\x00' * 18 + record)
    for inner in (b'PK\x05\x06' + b'\x00' * 18, b'PK\x05\x06' + b'\x00' * 18 + b'tail', b'xxPK\x05\x06' + b'\xff' * 16 + b'\x00\x00',
                  record, record + b'z'):
        zipped([entry(J, JPEG)], comment=inner)
    # file sizes around the 22-byte floor and the 65557-byte window
    empty = b'PK\x05\x06' + b'\x00' * 18
    add(b'')
    add(empty[:21])
    add(empty)
    add(b'\x00' + empty)
    add(b'\x00' * 22)
    for size in (65556, 65557, 65558, 70000):
        add(b'\x00' * (size - 22) + empty)
        head = archive([entry(J, JPEG)])[:-22]
        tail_record = record[:20] + u16(65535) + b'c' * 65535
        pad = max(0, size - len(head) - len(tail_record))
        add(head + b'\x00' * pad + tail_record)
    add(b'\x00' + record[:20] + u16(65535) + b'c' * 65535)
    add(record[:20] + u16(65535) + b'c' * 65535)
    # the record exactly one byte before the window
    add(archive([entry(J, JPEG)], comment=b'c' * 65535) + b'c')
    for size in (0, 21, len(plain) - 1, len(plain) + 1, len(plain) + 70000, 2**32, 2**53 - 1, 2**53, 2**53 + 2):
        add(plain, size)
    # zip64 marks and directory bounds
    for mark in (dict(count=0xffff), dict(count=0xfffe), dict(dsize=0xffffffff), dict(doff=0xffffffff)):
        zipped([entry(J, JPEG)], **mark)
    for dsize in (0, 1, 45, 46, 47, 67, 68, 69, 70):
        zipped([entry(J, JPEG)], dsize=dsize)
        zipped([], pad=b'\x00' * dsize)
    one = len(plain) - 22 - (30 + len(J) + len(JPEG))
    for size in (1048575, 1048576, 1048577):
        zipped([entry(J, JPEG)], pad=b'\x00' * (size - one))
    body = 30 + len(J) + len(JPEG)
    for delta in (-1, 0, 1, 2):
        zipped([entry(J, JPEG)], dsize=len(plain) - body + delta)
        zipped([entry(J, JPEG)], doff=len(plain) - one + delta)
        zipped([entry(J, JPEG)], doff=body + delta)
    # the walk stops at a bad signature or a record past the end
    for first in (entry(b'a', b'a', csig=b'PK\x01\x03'), entry(b'a', b'a', cname=0xffff), entry(b'a', b'a', cname=200)):
        zipped([first, entry(J, JPEG)])
        zipped([entry(P, PNG), first, entry(J, JPEG)])
        zipped([entry(J, JPEG), first])
    for cut in (0, 1, 45, 46, 67, 68):
        zipped([entry(J, JPEG)], dsize=one - cut if cut <= one else 0)
        zipped([entry(J, JPEG)], pad=b'PK\x01\x02' + b'\x00' * cut)
    zipped([entry(J, JPEG, cname=len(J) + 1)])
    zipped([entry(J, JPEG, cname=len(J) - 1)])
    # names; the same name twice (the first unencrypted one decides)
    names = [J + b'x', P + b'x', J[:-1], P[:-1], J.upper(), P.upper(), b'docProps/Thumbnail.jpeg', b'docprops/thumbnail.png',
             J + b'\x00', b'\x00' + J, b'docProps/thumbnail.jp\xff\xfe', b'docProps/thumbnail.pn\xc0', J + '�'.encode(),
             b'docProps/thumbnail.jpg', b'docProps\\thumbnail.png', b'/' + J, b'', b'x' * 22, b'x' * 23]
    for name in names:
        zipped([entry(name, JPEG)])
        zipped([entry(name, JPEG), good_png])
    zipped([entry(J, PNG), entry(J, JPEG)])
    zipped([entry(J, PNG), entry(J, JPEG), good_png])
    zipped([entry(J, JPEG, flags=1), entry(J, JPEG + b'2'), good_png])
    zipped([entry(J, JPEG, flags=1), entry(P, PNG, flags=1), entry(b'a', b'a', flags=1)])
    fixed = len(cases)
    # LMAPWXWY-T1: every control character (and the JSON-awkward ones) before / after / inside each thumbnail name.
    odd = [chr(c) for c in range(32)] + ['"', '\\', ' ', ' ', '﻿']
    for c in odd:
        raw = c.encode()
        for name, data in ((J, JPEG), (P, PNG)):
            for changed in (raw + name, name + raw, name[:9] + raw + name[9:], name[:9] + raw + name[9 + len(raw):]):
                zipped([entry(changed, data)])
    control = len(cases) - fixed

    def random_entry():
        name = rng.choice([J, J, J, P, P, b'word/document.xml', b'[Content_Types].xml', J + b'x', b''])
        data = rng.choice([JPEG, JPEG, PNG, PNG, b'', b'\xff\xd8\xff', b'text' * 9]) + bytes(
            rng.randrange(256) for _ in range(rng.choice([0, 0, 3, 40])))
        method = rng.choice([0, 0, 8, 8, 8, 9])
        over = {}
        if rng.random() < 0.1:
            over['flags'] = rng.choice([1, 2, 8, 0x800])
        if rng.random() < 0.15:
            over[rng.choice(['csize', 'plain'])] = rng.choice([0, 1, len(data) + 1, max(0, len(data) - 1), LIMIT, LIMIT + 1])
        if rng.random() < 0.15:
            over['lextra'] = b'e' * rng.randrange(20)
        if rng.random() < 0.1:
            over['cextra'] = b'c' * rng.randrange(20)
        if rng.random() < 0.05:
            over['offset'] = rng.randrange(600)
        return entry(name, data, method, **over)

    for _ in range(count):
        parts = []
        comment = b'' if rng.random() < 0.8 else bytes(rng.choice(b'PK\x05\x06\x00c') for _ in range(rng.randrange(60)))
        file = bytearray(archive([random_entry() for _ in range(rng.randrange(5))], comment=comment, parts=parts))
        if rng.random() < 0.6:
            for _ in range(rng.randrange(1, 5)):
                region = rng.randrange(3)
                if region == 0:
                    at = rng.randrange(parts[0], parts[1] + 1)
                elif region == 1:
                    at = rng.randrange(parts[1], parts[2])
                else:
                    heads = [m.start() for m in re.finditer(rb'PK\x03\x04', bytes(file))] or [0]
                    at = rng.choice(heads) + rng.randrange(30)
                if at < len(file):
                    file[at] = rng.choice([0, 1, 255, file[at] ^ (1 << rng.randrange(8)), rng.randrange(256)])
        size = len(file)
        if rng.random() < 0.04:
            size = max(0, size + rng.choice([-30, -1, 1, 30, 70000]))
        add(bytes(file), size)
    return cases, fixed, control


def judge(work, args):
    pinned = oracle(work, args.lair_copy)
    cases, fixed, control = generate(args.seed, args.random)
    data = work / 'cases.json'
    data.write_text(json.dumps(cases), encoding='utf-8')
    rows = [line.split('\t') for line in command(['node', HERE / 'judge.mjs', pinned, data]).stdout.splitlines()]
    if len(rows) != len(cases):
        raise RuntimeError(f'Node produced {len(rows)} answers for {len(cases)} cases')
    expected = [f'{row[0]}\t{row[1]}' for row in rows]
    wire = [f"{case['size']} {case['file'] or '-'} {row[2]}\n" for case, row in zip(cases, rows)]
    found = sum(row[0] != '-' for row in rows)
    print(f'Lair oracle: {fixed} fixed + {control} control-character + {args.random} random cases, seed={args.seed}; '
          f'{found} with a thumbnail, {sum(row[2] != "-" for row in rows)} with an inflate call', flush=True)
    return cases, expected, wire


def load_module(name, path):
    spec = importlib.util.spec_from_file_location(name, path)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def build(work, name, g2, piece, backend=None, root_path=None):
    spec = PIECES[piece]
    dest = work / f'{name}_{piece}'
    dest.mkdir()
    root_path = root_path or HERE / spec['root']
    extra = ['--cfg', 'lane_hand']
    solution = HERE / spec['hand']
    if backend:
        result = g2.compile_pruv('rs', str(root_path), str(dest), backend, [
            '--manifest', str(root_path.with_name('pruv.json')),
            '--proof-cache', str(work / 'proof'), '--module-cache', str(work / 'modules'),
        ])
        if result['rc']:
            return None, result['errors'] or result['stderr']
        solution = Path(result['rs'])
        extra = []
        if backend == 'llvm':
            sys.path.insert(0, str(REPO / 'tests'))
            import llvm_lto
            extra = llvm_lto.bench_link_args(g2.CLANG, result['ll'], REPO / 'pruvc/runtime.c', 'gen', rustc=g2.RUSTC)
            extra += ['--cfg', 'lane_llvm']
    rustc = os.environ.get('RUSTC') or g2.RUSTC
    template = (HERE / spec['harness']).read_text(encoding='utf-8')
    harness = dest / 'main.rs'
    harness.write_text(template.replace('"@SOL@"', json.dumps(str(solution), ensure_ascii=False)), encoding='utf-8')
    runner = dest / 'runner'
    command([rustc, '-O', '--edition', '2021', '--check-cfg', 'cfg(lane_hand,lane_llvm)', harness, '-o', runner, *extra])
    return runner, None


def compare(exes, name, judged):
    cases, expected, wire = judged
    answers = [None] * len(cases)
    for piece, exe in exes.items():
        out = command([exe, 'cases'], input=''.join(wire)).stdout.splitlines()
        if len(out) != len(cases):
            raise RuntimeError(f'{name}/{piece}: {len(out)} output lines for {len(cases)} cases')
        answers = out
    errors = [(i, case, want, got) for i, (case, want, got) in enumerate(zip(cases, expected, answers)) if got != want]
    for i, case, want, got in errors[:3]:
        at = next((k for k, (x, y) in enumerate(zip(want, got)) if x != y), min(len(want), len(got)))
        print(f'{name} case {i} {repr(case)[:400]}: from {at}: expected ...{want[max(0, at - 20):at + 120]!r}, '
              f'got ...{got[max(0, at - 20):at + 120]!r}')
    print(f'{name}: {len(cases)} cases, {len(errors)} differences', flush=True)
    return bool(errors)



MUTANTS = [
    ('eocd_comment', 'root', ' && 22 + le16(tail, i + 20) == i64(n - i)', ''),
    ('scan_early', 'root', 'let mut i: usize = n - 22;', 'let mut i: usize = 0;\n  if n > 22 { i = n - 23; }'),
    ('scan_short', 'root', 'if i == 0 { return None; }', 'if i <= 1 { return None; }'),
    ('tail_window', 'root', 'if length > 65557 { length = 65557; }', 'if length > 65556 { length = 65556; }'),
    ('zip64_count', 'root', 'le16(tail, eocd + 10) == 65535 || ', ''),
    ('dir_floor', 'root', 'length < 46 ||', 'length < 47 ||'),
    ('dir_cap', 'root', 'length > 1048576 ||', 'length > 1048575 ||'),
    ('dir_inside', 'root', ' || u64(offset + length) > size', ''),
    ('walk_bad_signature', 'root', 'if le32(directory, at) != 33639248 { return None; }', ''),
    ('encrypted', 'root', ' && le16(directory, at + 8) % 2 == 0', ''),
    ('png_first', 'root', 'Thumb::Jpeg => { return n == 23 && eq_range(d, i64(at), str_bytes("docProps/thumbnail.jpeg"), 0, 23); }\n    Thumb::Png => { return n == 22',
     'Thumb::Png => { return n == 23 && eq_range(d, i64(at), str_bytes("docProps/thumbnail.jpeg"), 0, 23); }\n    Thumb::Jpeg => { return n == 22'),
    ('method_deflate', 'root', 'if m == 8 { return Method::Deflate; }', 'if m == 9 { return Method::Deflate; }'),
    ('thumb_cap', 'root', 'return 2097152; }', 'return 2097151; }'),
    ('stored_size', 'root', 'if e.method == Method::Stored && e.compressed != e.plain { return false; }', ''),
    ('local_bound', 'root', 'size - e.offset >= 30', 'size - e.offset >= 31'),
    ('local_signature', 'root', 'if le32(local, 0) != 67324752 { return None; }', ''),
    ('data_bound', 'root', 'if start + e.compressed > size { return None; }', ''),
    ('local_extra', 'root', ' + u64(le16(local, 28));', ';'),
    ('plain_length', 'root', 'u64(len(plain)) == e.plain && ', ''),
    ('png_byte7', 'root', '&& b[7] == 10;', '&& b[7] == 11;'),
    ('jpeg_byte2', 'root', ' && b[2] == 255; }', '; }'),
]

def mutants(work, g2, judged, selected):
    failed = False
    for name, piece, before, after in MUTANTS:
        if selected and name not in selected:
            continue
        original = (HERE / PIECES[piece]['root']).read_text(encoding='utf-8')
        if original.count(before) != 1:
            raise RuntimeError(f'{name}: expected a unique mutation site')
        dest = work / ('source_' + name)
        dest.mkdir()
        root = dest / 'root.pruv'
        root.write_text(original.replace(before, after), encoding='utf-8')
        shutil.copyfile(HERE / PIECES[piece]['manifest'], dest / 'pruv.json')
        exe, error = build(work, 'mutant_' + name, g2, piece, 'rust', root)
        if error:
            killed = isinstance(error, list) and all(
                e.get('stage') in ('proof', 'verify') and e.get('code') not in ('timeout', 'verify_unknown', 'verify_resource_limit', 'verify_timeout') for e in error)
            print(f'{name}: {"killed by verifier" if killed else "build failed"} {error}', flush=True)
        else:
            killed = compare({piece: exe}, name, judged)
            print(f'{name}: {"killed by cases" if killed else "SURVIVED"}', flush=True)
        failed |= not killed
    return failed


def smoke(executables, args):
    rows = {lane: {} for lane in executables}
    rss = {lane: [] for lane in executables}
    linux = sys.platform.startswith('linux')
    mac = sys.platform == 'darwin'
    # On macOS, use a fresh parent per measurement so RUSAGE_CHILDREN is local
    # to this lane. /usr/bin/time -l needs sysctl access on this platform.
    rss_child = ('import resource,subprocess,sys; '
                 'child=subprocess.run(sys.argv[1:]); '
                 'print(resource.getrusage(resource.RUSAGE_CHILDREN).ru_maxrss, file=sys.stderr); '
                 'sys.exit(child.returncode)')
    clock = ['/usr/bin/time', '-v'] if linux else [sys.executable, '-c', rss_child] if mac else []
    lanes = list(executables)
    for repetition in range(args.k):
        for lane in (lanes if repetition % 2 == 0 else lanes[::-1]):
            peak = 0
            for exe in executables[lane].values():
                result = command([*clock, exe, 'smoke', args.rounds])
                for line in result.stdout.splitlines():
                    row = json.loads(line)
                    rows[lane].setdefault(row['cell'], []).append(row)
                if clock:
                    pattern = r'Maximum resident set size \(kbytes\):\s+(\d+)' if linux else r'(?m)^(\d+)$'
                    match = re.search(pattern, result.stderr)
                    if not match:
                        raise RuntimeError(f'{lane}: max RSS was unavailable')
                    peak = max(peak, int(match[1]) * (1024 if linux else 1))
            rss[lane].append(peak)

    def metrics(lane, cell):
        reps = rows[lane][cell]
        if len(reps) != args.k or len({rep['check'] for rep in reps}) != 1:
            raise RuntimeError(f'{lane}: incomplete or inconsistent {cell} results')
        return (statistics.median(rep['ns'] for rep in reps), statistics.median(rep['allocs'] for rep in reps),
                statistics.median(rep['heap'] for rep in reps), reps[0]['check'])

    if any(set(cells) != set(rows['hand']) for cells in rows.values()) or not rows['hand']:
        raise RuntimeError('missing or inconsistent smoke cells')
    print(f'Smoke K={args.k}, {args.rounds} rounds per process. Time ns / allocs / peak live heap B per round.')
    failed = False
    for cell in rows['hand']:
        hand = metrics('hand', cell)
        columns = [f'{cell:<20} hand={hand[0]:.0f}/{hand[1]:.0f}/{hand[2]:.0f}']
        for lane in lanes[1:]:
            ns, allocations, heap, check = metrics(lane, cell)
            columns.append(f'{lane}={ns:.0f}/{allocations:.0f}/{heap:.0f} ({ns/max(hand[0], 1):.3f}x)'
                           + (' GAP' if ns / max(hand[0], 1) > 1.0 else ''))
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
    parser.add_argument('--random', type=int, default=4000)
    parser.add_argument('--k', type=int, default=3)
    parser.add_argument('--rounds', type=int, default=3)
    parser.add_argument('--mutant', action='append', choices=[row[0] for row in MUTANTS])
    args = parser.parse_args()
    if args.random < 0 or args.k < 1 or args.rounds < 1:
        parser.error('--random must be nonnegative and --k/--rounds positive')
    run_cases = args.only in (None, 'cases') and not args.smoke
    run_mutants = args.only in (None, 'mutants') and not args.smoke
    run_perf = args.smoke or args.only in (None, 'perf')
    with TemporaryDirectory(dir=HERE, prefix='.officethumb-') as directory:
        work = Path(directory)
        os.environ['TMPDIR'] = directory
        judged = judge(work, args) if run_cases or run_mutants else None
        executables = {}
        failed = False
        if run_cases or run_perf:
            g2 = load_module('g2', REPO / 'bench/g2/run.py')
            executables['hand'] = {piece: build(work, 'hand', g2, piece)[0] for piece in PIECES}
            if run_cases:
                failed |= compare(executables['hand'], 'hand', judged)
        common = load_module('common', HERE.parent / 'supervisor/common.py')
        g2, _ = common.configure(work)
        g2.RUSTC = os.environ.get('RUSTC') or g2.RUSTC
        for _, backend in common.PAIRS:
            if backend == 'llvm' and not (run_cases or run_perf):
                continue
            lane = 'rs/' + backend
            try:
                built = {}
                for piece in PIECES:
                    exe, error = build(work, backend, g2, piece, backend)
                    if error:
                        print(f'{lane}/{piece}: compile/verify failed {error}', flush=True)
                        failed = True
                        break
                    built[piece] = exe
                else:
                    executables[lane] = built
                    if run_cases or (run_mutants and backend == 'rust'):
                        failed |= compare(built, lane, judged)
            except (RuntimeError, OSError, subprocess.TimeoutExpired) as error:
                print(f'{lane}: {error}', file=sys.stderr, flush=True)
                failed = True
        if run_mutants and 'rs/rust' in executables and not failed:
            failed |= mutants(work, g2, judged, args.mutant)
        if run_perf and executables:
            failed |= smoke(executables, args)
        return int(failed)


if __name__ == '__main__':
    try:
        sys.exit(main())
    except (RuntimeError, OSError, subprocess.TimeoutExpired) as error:
        sys.exit(str(error))
