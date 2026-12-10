"""LMAP-CO runner: generated cases (boundaries + random) judged by Node on the Lair source at f5eacd9d, hand Rust and
Pruv compared on rs/rust and rs/llvm (each lane's entries rebuild the whole PNG; Node deflates each lane's raw rows);
mutants of root.pruv; a smoke perf cell against hand.
usage: run.py [--only cases|mutants|perf] [--seed N] [--random N] [--rounds N] [--lair-copy DIR]"""
import os
import sys
sys.dont_write_bytecode = True
import argparse, hashlib, math, importlib.util, json, random, shutil, subprocess
from pathlib import Path
HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
LAIR = Path(os.environ.get('LAIR_REPO', str(Path.home() / 'Projects/lair')))
LAIR_COMMIT = 'f5eacd9d'
SRC = 'src/documents/png.ts'
SRC_SHA256 = '1fff092d24015cf0bff724687a4f7955a80a9f8d6b844dcc44fe5ebcee7e6f92'
SIG = '89504e470d0a1a0a'
spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
c = importlib.util.module_from_spec(spec); spec.loader.exec_module(c)

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['cases', 'mutants', 'perf'])
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=2000)
ap.add_argument('--rounds', type=int, default=9)
ap.add_argument('--cells', default='raw64,raw1024,chunk1048576', help='perf cells: raw<side> (M 64, L 1024), chunk<bytes>')
ap.add_argument('--lair-copy', help='a folder holding src/documents/png.ts at LAIR_COMMIT (lanes without the Lair repo)')
args = ap.parse_args()

WORK.mkdir(exist_ok=True)
g, run = c.configure(WORK)


# ---------------------------------------------------------------- cases
def lair_copy():
    """png.ts: src/documents/png.ts as of LAIR_COMMIT (git show, or --lair-copy; sha256 pinned) and one export line."""
    dst = WORK / 'lair'
    if dst.exists():
        shutil.rmtree(dst)
    dst.mkdir()
    if args.lair_copy:
        text = (Path(args.lair_copy) / SRC).read_text()
    else:
        text = subprocess.run(['git', '-C', str(LAIR), 'show', f'{LAIR_COMMIT}:{SRC}'], capture_output=True, text=True,
                              check=True).stdout
    assert hashlib.sha256(text.encode()).hexdigest() == SRC_SHA256, 'png.ts is not the f5eacd9d text'
    (dst / 'png.ts').write_text(text + 'export { chunk };\n')
    return dst


def data_len(w, h, kind):
    return h * ((w + 7) >> 3) if kind == 1 else w * h * (3 if kind == 2 else 4)


def step_of(w, h, mx):
    n = w * h
    if n <= mx:
        return 1
    t = -(-n // mx)
    s = math.isqrt(t)
    while s * s < t:
        s += 1
    return s


def fill(r, w, h, kind, pat):
    n = data_len(w, h, kind)
    if pat == 'zero':
        return bytes(n)
    if pat == 'ones':
        return bytes([255]) * n
    if pat == 'alpha0' and kind == 3:
        return bytes(r.randint(0, 255) if i % 4 != 3 else 0 for i in range(n))
    if pat == 'alpha255' and kind == 3:
        return bytes(r.randint(0, 255) if i % 4 != 3 else 255 for i in range(n))
    return bytes(r.randint(0, 255) for _ in range(n))


def half_bits(r, w, h, extra):
    """A 1-bit image whose sampled bits (step 1) are set in exactly half (+ extra) of the pixels."""
    bit_row = (w + 7) >> 3
    cells = [(y, x) for y in range(h) for x in range(w)]
    k = max(0, min(len(cells), len(cells) // 2 + extra))
    on = set(r.sample(cells, k))
    d = bytearray(h * bit_row)
    for y in range(h):
        for x in range(w):
            if (y, x) in on:
                d[y * bit_row + (x >> 3)] |= 1 << (7 - (x & 7))
    # pad bits past the row end: random, never sampled
    for y in range(h):
        for x in range(w, bit_row * 8):
            if r.random() < 0.5:
                d[y * bit_row + (x >> 3)] |= 1 << (7 - (x & 7))
    return bytes(d)


def P(w, h, kind, mx, data):
    return {'p': 'P', 'w': w, 'h': h, 'kind': kind, 'max': mx, 'data': data.hex() or '-'}


def gen_cases():
    r = random.Random(args.seed)
    cases = []
    sides = [1, 2, 3, 7, 8, 9, 15, 16, 17, 31, 33, 64]
    # boundaries: sizes around the 1-bit byte padding, every kind, the step edge (max = n, n - 1, ...), fill patterns
    for w in sides:
        for h in [1, 2, 8, 9, 17]:
            for kind in (1, 2, 3):
                n = w * h
                for mx in sorted({25_000_000, n, max(n - 1, 1), max(n // 4, 1), max(n // 4 - 1, 1), max(n // 9, 1), 1}):
                    pat = r.choice(['rand', 'rand', 'zero', 'ones', 'alpha0', 'alpha255'])
                    cases.append(P(w, h, kind, mx, fill(r, w, h, kind, pat)))
    # the inversion edge: sampled set bits exactly half, one less, one more (even and odd pixel counts)
    for (w, h) in [(2, 1), (4, 4), (3, 3), (9, 2), (16, 3), (5, 7), (64, 8)]:
        for extra in (-1, 0, 1):
            cases.append(P(w, h, 1, 25_000_000, half_bits(r, w, h, extra)))
    # null: bad sizes, bad kinds, thinning below one pixel
    for (w, h, kind, mx) in [(0, 5, 1, 100), (5, 0, 2, 100), (-1, 5, 3, 100), (5, -3, 1, 100), (0, 0, 2, 1),
                             (5, 5, 0, 100), (5, 5, 4, 100), (5, 5, -1, 100), (5, 5, 7, 100),
                             (1, 100, 1, 10), (100, 1, 2, 10), (1, 100, 3, 50), (2, 50, 1, 1), (3, 3, 2, 1),
                             (1, 4, 2, 1), (4, 1, 3, 2), (2, 2, 1, 1)]:
        d = fill(r, max(w, 0), max(h, 0), kind if 1 <= kind <= 3 else 2, 'rand')
        cases.append(P(w, h, kind, mx, d))
    # random
    for _ in range(args.random):
        w, h = r.randint(1, 40), r.randint(1, 40)
        kind = r.choice([1, 2, 3, 1, 2, 3, 0, 4]) if r.random() < 0.05 else r.choice([1, 2, 3])
        n = w * h
        mx = r.choice([25_000_000, r.randint(1, n), r.randint(1, max(n // 4, 1)), r.randint(n, 2 * n)])
        if 1 <= kind <= 3:
            pat = r.choice(['rand', 'rand', 'rand', 'zero', 'ones', 'alpha0', 'alpha255'])
            data = half_bits(r, w, h, r.randint(-2, 2)) if kind == 1 and r.random() < 0.3 else fill(r, w, h, kind, pat)
        else:
            data = fill(r, w, h, 2, 'rand')
        cases.append(P(w, h, kind, mx, data))
    # S: big sizes with no data (TS reads undefined); only the IHDR chunk, small outputs only
    big = [1, 2, 3, 1000, 4097, 65535, 65536, 100000, 4_000_000, 16_777_216]
    for w in big:
        for h in big:
            for mx in [1, 100, 10_000, 25_000_000, 2 ** 48]:
                if mx > 2 ** 48:
                    continue
                s = step_of(w, h, mx)
                ow, oh = w // s, h // s
                if ow * oh * 3 > 400_000 and not (ow < 1 or oh < 1):
                    continue
                cases.append({'p': 'S', 'w': w, 'h': h, 'kind': r.choice([1, 2, 3]), 'max': mx})
    # K: chunks
    for tag in ['IHDR', 'IDAT', 'IEND', 'tEXt', 'abcd']:
        for n in [0, 1, 2, 3, 4, 5, 13, 255, 256, 1000, 65536]:
            cases.append({'p': 'K', 'tag': tag, 'body': bytes(r.randint(0, 255) for _ in range(n)).hex() or '-'})
    for n in [1, 7, 100]:
        cases.append({'p': 'K', 'tag': 'IDAT', 'body': (bytes([255]) * n).hex()})
        cases.append({'p': 'K', 'tag': 'IDAT', 'body': bytes(n).hex()})
    for _ in range(300):
        tag = ''.join(r.choice('ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz') for _ in range(4))
        cases.append({'p': 'K', 'tag': tag, 'body': bytes(r.randint(0, 255) for _ in range(r.randint(0, 300))).hex() or '-'})
    # R: the step formula (TS f64 vs smallest integer) and the alpha mix (all 65536 pairs, one cell)
    cases.append({'p': 'R', 'k': 'mix'})
    for s in [1, 2, 3, 4, 5, 10, 100, 1000, 4096, 65535, 1 << 20, (1 << 24) - 1]:
        for mx in [1, 2, 3, 7, 100, 10_000, 25_000_000, 2 ** 31 - 1, 2 ** 40]:
            for target in [s * s * mx - 1, s * s * mx, s * s * mx + 1, (s - 1) * (s - 1) * mx + 1, (s - 1) * (s - 1) * mx]:
                if target < 1 or target > (1 << 48):
                    continue
                # split target (or a near number) into w * h with both <= 2^24
                for w in {1 << 24, 4096, 65535, 3, 1}:
                    if target % w == 0 and target // w <= (1 << 24):
                        cases.append({'p': 'R', 'k': 'step', 'w': w, 'h': target // w, 'max': mx})
                w = min(1 << 24, target)
                h = -(-target // w)
                if h <= (1 << 24):
                    cases.append({'p': 'R', 'k': 'step', 'w': w, 'h': h, 'max': mx})
    for _ in range(20000):
        w, h = r.randint(1, 1 << 24), r.randint(1, 1 << 24)
        mx = r.choice([r.randint(1, 1000), r.randint(1, 1 << 30), 25_000_000, r.randint(1, w * h)])
        cases.append({'p': 'R', 'k': 'step', 'w': w, 'h': h, 'max': mx})
    return cases


def harness_line(cs):
    p = cs['p']
    if p == 'P':
        return f"P {cs['w']} {cs['h']} {cs['kind']} {cs['max']} {cs['data']}"
    if p == 'S':
        return f"S {cs['w']} {cs['h']} {cs['kind']} {cs['max']}"
    if p == 'K':
        return f"K {cs['tag']} {cs['body']}"
    return None                                            # R: judged by Node only


def build(backend, src, tag, manifest=None):
    out = WORK / tag
    out.mkdir(exist_ok=True)
    built = g.compile_pruv('rs', str(src), str(out), backend, ['--manifest', str(manifest or HERE / 'pruv.json')])
    if built['rc']:
        return None, built['errors'] or built['stderr']
    extra = []
    if built['ll']:
        extra, err = g.build_llvm_objects(built['ll'], 'pngraw', str(out))
        if err:
            raise RuntimeError(err)
    harness = out / 'main.rs'
    harness.write_text((HERE / 'harness.rs').read_text().replace('@SOL@', built['rs'])
                       .replace('@HAND@', str(HERE / 'hand' / 'pngraw.rs')).replace('@OUTIMPL@', OUTIMPL.get(backend, '')))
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
    p = subprocess.run(['node', str(HERE / 'judge.mjs'), 'judge', str(lair), str(WORK / 'cases.json')],
                       capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-2000:])
    expect = p.stdout.splitlines()
    assert len(expect) == len(cases)
    rbad = [(cs, e) for cs, e in zip(cases, expect) if cs['p'] == 'R' and len(set(e.split('|'))) != 1]
    nr = sum(1 for cs in cases if cs['p'] == 'R')
    print(f'judge: integer forms vs TS float forms (step: {nr - 1} cells; mix: 65536 pairs in 1 cell): '
          f'{len(rbad)} differ {rbad[:5]}')
    keep = [(cs, e) for cs, e in zip(cases, expect) if cs['p'] != 'R']
    (WORK / 'cases.txt').write_text('\n'.join(harness_line(cs) for cs, _ in keep) + '\n')
    return [cs for cs, _ in keep], [e for _, e in keep], bool(rbad)


def lane_png(field):
    """step;ihdr;raw;iend -> (ihdr, raw, iend) or None for "0"."""
    if field == '0':
        return None
    _, ihdr, raw, iend = field.split(';')
    return ihdr, raw, iend


def compare(exe, cases, expect, lanes=('hand', 'pruv'), tag='x'):
    p = subprocess.run([str(exe), 'cases', str(WORK / 'cases.txt')], capture_output=True, text=True, timeout=1200)
    if p.returncode:
        return None, p.stderr[-500:]
    got = [dict(zip(('hand', 'pruv'), line.split('|'))) for line in p.stdout.splitlines()]
    if len(got) != len(cases):
        return None, f'runner printed {len(got)} lines for {len(cases)} cases'
    # second pass: Node deflates every lane's raw rows, the same lane's png_chunk makes the IDAT chunk
    pend = []
    for i, (cs, g1) in enumerate(zip(cases, got)):
        if cs['p'] == 'P':
            for lane in lanes:
                parts = lane_png(g1[lane])
                if parts:
                    pend.append((i, lane, parts))
    raw_file, k_file = WORK / f'raw_{tag}.txt', WORK / f'idat_{tag}.txt'
    raw_file.write_text(''.join(parts[1] + '\n' for _, _, parts in pend))
    q = subprocess.run(['node', str(HERE / 'judge.mjs'), 'deflate', str(raw_file)], capture_output=True, text=True)
    if q.returncode:
        return None, q.stderr[-500:]
    zs = q.stdout.splitlines()
    k_file.write_text(''.join(f'K IDAT {z}\n' for z in zs))
    q = subprocess.run([str(exe), 'cases', str(k_file)], capture_output=True, text=True, timeout=1200)
    if q.returncode:
        return None, q.stderr[-500:]
    idats = q.stdout.splitlines()
    full = {}
    for (i, lane, (ihdr, _, iend)), line in zip(pend, idats):
        idat = dict(zip(('hand', 'pruv'), line.split('|')))[lane]
        full[(i, lane)] = SIG + ihdr + idat + iend
    diffs = []
    for i, (cs, e, g1) in enumerate(zip(cases, expect, got)):
        ts, want = e.split('|')
        for lane in lanes:
            if cs['p'] == 'P':
                have = 'null' if g1[lane] == '0' else full[(i, lane)]
            elif cs['p'] == 'S':
                have = 'null' if g1[lane] == '0' else g1[lane]
            else:
                have = g1[lane]
            if have != want:
                diffs.append((lane, {k: (v if len(str(v)) < 80 else str(v)[:80] + '..') for k, v in cs.items()},
                              want[:120], have[:120]))
    return diffs, None


def run_cases(cases, expect):
    failed = False
    for _, backend in c.PAIRS:
        exe, err = build(backend, HERE / 'root.pruv', f'rs_{backend}')
        if err:
            print(f'rs/{backend}: compile/verify failed: {err}'); failed = True; continue
        diffs, err = compare(exe, cases, expect, tag=backend)
        if err:
            print(f'rs/{backend}: runner failed: {err}'); failed = True; continue
        by, count = {}, {}
        for cs in cases:
            count[cs['p']] = count.get(cs['p'], 0) + 1
        for _, cs, _, _ in diffs:
            by[cs['p']] = by.get(cs['p'], 0) + 1
        nulls = sum(1 for cs, e in zip(cases, expect) if e.split('|')[0] == 'null')
        print(f'rs/{backend}: {len(cases)} cases {count} ({nulls} null), {len(diffs)} unexplained differences {by}')
        for d in diffs[:10]:
            print('  DIFF', str(d)[:400])
        failed |= bool(diffs)
    return failed


# ---------------------------------------------------------------- mutants (q_mutants style: string edits of root.pruv)
MUTANTS = [
    ('step_gt', '      if mid * mid >= t {', '      if mid * mid > t {'),
    ('step_floor_t', 'let t: i64 = (n + max_pixels - 1) / max_pixels;', 'let t: i64 = n / max_pixels;'),
    ('step_ge_max', '  if n > max_pixels {', '  if n >= max_pixels {'),
    ('kind_upto_4', 'kind < 1 || kind > 3 {\n    return 0;', 'kind < 1 || kind > 4 {\n    return 0;'),
    ('invert_le', 'if white * 2 < out_w * out_h {', 'if white * 2 <= out_w * out_h {'),
    ('bit_lsb_first', '>> (7 - (sx & 7))) & 1;', '>> (sx & 7)) & 1;'),
    ('mix_floor', '+ 255) / 510;', ') / 510;'),
    ('rgb_swap', '        raw[at] = data[from];\n        raw[at + 1] = data[from + 1];',
     '        raw[at] = data[from + 1];\n        raw[at + 1] = data[from];'),
    ('rgba_alpha_ch2', 'let a: i64 = data[from + 3];', 'let a: i64 = data[from + 2];'),
    ('ihdr_gray_kind2', '  if kind != 1 {\n    header[9] = 2;', '  if kind == 3 {\n    header[9] = 2;'),
    ('crc_init0', 'let mut c: i64 = 4294967295;', 'let mut c: i64 = 0;'),
    ('crc_from_len', '  let mut i: i64 = 4;\n  while i < n + 8', '  let mut i: i64 = 0;\n  while i < n + 8'),
    ('crc_no_final_xor', '  c = c ^ 4294967295;\n', '  c = c ^ 0;\n'),
    ('crc_skip_last', '  while i < n + 8\n', '  while i < n + 7\n'),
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
            diffs, rerr = compare(exe, cases, expect, lanes=('pruv',), tag='mut')
            status = 'detected (runner failed)' if rerr else f'detected ({len(diffs)} cases)' if diffs else 'SURVIVED'
        results.append({'mutant': name, 'status': status})
        print(f'mutant {name}: {status}', flush=True)
    (WORK / 'mutants.json').write_text(json.dumps(results, indent=1))
    return any(r['status'] == 'SURVIVED' for r in results)


# ---------------------------------------------------------------- perf (smoke)
def run_perf():
    for _, backend in c.PAIRS:
        exe, err = build(backend, HERE / 'root.pruv', f'rs_{backend}')
        if err:
            print(f'rs/{backend}: compile/verify failed: {err}'); continue
        rows = {}
        for cell in args.cells.split(','):
            p = subprocess.run([str(exe), 'perf', str(args.rounds), cell], capture_output=True, text=True, timeout=3600)
            if p.returncode:
                print(f'rs/{backend}: perf failed {p.stderr[-500:]}'); break
            for line in p.stdout.splitlines():
                j = json.loads(line)
                rows[(j['lane'], j['n'])] = j
        print(f'\nrs/{backend} perf, smoke (median ns over {args.rounds} rounds; ratio = Pruv / hand; allocs per round)')
        for (lane, n), j in sorted(rows.items(), key=lambda kv: (kv[0][1], kv[0][0])):
            if lane.endswith('_pruv'):
                h = rows[(lane[:-5] + '_hand', n)]
                print(f"  {lane[:-5]:<10} n={n:<8} pruv {j['median_ns']:>11} hand {h['median_ns']:>11} "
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
