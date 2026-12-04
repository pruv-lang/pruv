"""LMAP-AH runner: generated cases (boundaries + random) judged by Node on Lair src/logic/font-file.ts at 657ef63e, hand
Rust and Pruv compared on rs/rust (rs/llvm waits on LGRECOUT-L1); mutants of root.pruv; a small perf cell (M/L) against hand.
usage: run.py [--only cases|mutants|perf] [--seed N] [--random N] [--rounds N] [--lair-copy DIR] [--pruvc PATH]"""
import sys
sys.dont_write_bytecode = True
import argparse, importlib.util, json, os, random, subprocess
from pathlib import Path
HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
LAIR = Path('/Users/spica4345/Projects/lair')
LAIR_COMMIT = '657ef63e'
LAIR_FILES = ['src/logic/font-file.ts']
spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
c = importlib.util.module_from_spec(spec); spec.loader.exec_module(c)

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['cases', 'mutants', 'perf'])
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=3000)
ap.add_argument('--rounds', type=int, default=9)
ap.add_argument('--sizes', default='10000,1000000', help='perf n for the M and L cells')
ap.add_argument('--lair-copy', help='a dir that already holds LAIR_FILES at LAIR_COMMIT (lanes without the Lair repo)')
ap.add_argument('--pruvc', help='pruvc-rs binary (default: this tree, or PRUVC_RS)')
args = ap.parse_args()

WORK.mkdir(exist_ok=True)
g, run = c.configure(WORK)
pruvc = args.pruvc or os.environ.get('PRUVC_RS')
if pruvc:
    g.COMPILERS['rs'] = [pruvc]
FLAGS = ['--manifest', str(HERE / 'pruv.json')]
# R-6f-16: the read_font_info entry returns a record with an owned String, admitted on rs/rust only. rs/llvm refuses
# it (codegen/unsupported_type) until lane L follow-up LGRECOUT-L1, so this cell runs rs/rust only for now.
PAIRS = [(cc, b) for cc, b in c.PAIRS if b == 'rust']


# ---------------------------------------------------------------- byte builders
def u16(x):
    return (x & 0xffff).to_bytes(2, 'big')


def u32(x):
    return (x & 0xffffffff).to_bytes(4, 'big')


def utf16(s):
    return s.encode('utf-16-be', 'surrogatepass')


def name_table(recs, strings_at=None, count=None, cut=None):
    """recs: (platform, encoding, nameId, raw) stored in order, or (platform, encoding, nameId, length, offset) raw."""
    store, rows = b'', []
    for r in recs:
        if len(r) == 4:
            p, e, i, raw = r
            rows.append((p, e, i, len(raw), len(store)))
            store += raw
        else:
            rows.append(r)
    sa = 6 + 12 * len(rows) if strings_at is None else strings_at
    t = u16(0) + u16(len(rows) if count is None else count) + u16(sa)
    for p, e, i, n, o in rows:
        t += u16(p) + u16(e) + u16(0x409) + u16(i) + u16(n) + u16(o)
    t += store
    return t if cut is None else t[:cut]


def os2_table(n, klass, fs):
    t = bytearray(max(n, 0))
    if n >= 6:
        t[4:6] = u16(klass)
    if n >= 64:
        t[62:64] = u16(fs)
    return bytes(t)


def sfnt(entries, count=None, pad=0, head=b'\0\x01\0\0'):
    t = head + u16(len(entries) if count is None else count) + b'\0' * 6
    for tag, off, ln in entries:
        t += tag + u32(0) + u32(off) + u32(ln)
    return t + b'\0' * pad


def b128(v, overlong=0):
    out = [v & 0x7f]
    v >>= 7
    while v:
        out.append(0x80 | (v & 0x7f))
        v >>= 7
    out += [0x80] * overlong
    return bytes(reversed(out))


def woff2(num, entries, compressed=1000):
    return b'wOF2' + u32(0x10000) + u32(0) + u16(num) + u16(0) + u32(0) + u32(compressed) + b'\0' * 24 + b''.join(entries)


def w_entry(known, version, orig, trans=None, tag=None):
    e = bytes([(version << 6) | known])
    if known == 63:
        e += tag
    e += b128(orig)
    if trans is not None:
        e += b128(trans)
    return e


# ---------------------------------------------------------------- cases
def lair_copy():
    if args.lair_copy:
        return Path(args.lair_copy).resolve()
    dst = WORK / 'lair'
    for f in LAIR_FILES:
        p = subprocess.run(['git', '-C', str(LAIR), 'show', f'{LAIR_COMMIT}:{f}'], capture_output=True, text=True)
        if p.returncode:
            raise RuntimeError(p.stderr)
        (dst / f).parent.mkdir(parents=True, exist_ok=True)
        (dst / f).write_text(p.stdout)
    return dst


CHARS = list('aZ09 -') + ['\t', '\n', '\x0b', '\x0c', '\r', '\x00', '\x1c', '\x85', '\xa0', '﻿', '　', ' ',
                          ' ', ' ', ' ', '​', 'é', '한', '\U0001F600', '\ud800', '\udbff', '\udc00', '\udfff']
MAC = [0x20, 0x09, 0x0a, 0x0d, 0x00, 0xca, 0x41, 0x7a, 0x30, 0x80, 0xa5, 0xf0, 0xff, 0xdb, 0x1c]


def rand_text(r):
    return ''.join(r.choice(CHARS) for _ in range(r.choice([0, 1, 2, 3, 5, 8, r.randint(0, 40)])))


def rand_record(r):
    p = r.choice([0, 0, 1, 1, 3, 3, 3, 2, 4])
    e = r.choice([0, 1, 10, 0, 1, 3, 2])
    i = r.choice([1, 16, 1, 16, 2, 4, 0, 17])
    raw = bytes(r.choice(MAC) if r.random() < 0.6 else r.randint(0, 255) for _ in range(r.randint(0, 30))) if p == 1 \
        else utf16(rand_text(r))
    k = r.random()
    if k < 0.05 and raw:
        raw = raw[:-1]
    elif k < 0.08:
        raw = raw * (600 // max(len(raw), 1) + 1)
    return (p, e, i, raw)


def rand_name(r):
    recs = [rand_record(r) for _ in range(r.choice([0, 1, 2, 2, 3, 4, 6, 9]))]
    t = name_table(recs)
    k = r.random()
    if k < 0.06:
        t = name_table(recs, strings_at=r.choice([0, 6, len(t), 65535]))
    elif k < 0.12:
        t = name_table(recs, count=r.choice([len(recs) + 1, 65535, max(len(recs) - 1, 0)]))
    elif k < 0.18:
        t = t[:r.randint(0, len(t))]
    elif k < 0.22 and len(recs) >= 2:  # a record pointing past the end
        rows = [(p, e, i, len(raw), 0) for p, e, i, raw in recs]
        rows[-1] = (rows[-1][0], rows[-1][1], rows[-1][2], 60000, 60000)
        t = name_table(rows) + b''.join(raw for *_, raw in recs)
    return t


def info(name, os2, hn=True, ho=True):
    return {'p': 'I', 'hn': hn, 'name': name.hex(), 'ho': ho, 'os2': os2.hex()}


def rand_sfnt(r):
    tags = [b'name', b'OS/2', b'cmap', b'NAME', b'OS/3', b'glyf', b'nam ', b'OS/2']
    n = r.choice([0, 1, 2, 3, 5, 8])
    body = r.randint(0, 200)
    total = 12 + 16 * n + body
    ents = []
    for _ in range(n):
        off = r.choice([0, 12, total - 4, total, total + 1, r.randint(0, total), 0xFFFFFFFF, 0x80000000])
        ln = r.choice([0, 4, 64, total, r.randint(0, total), 0xFFFFFFFF])
        ents.append((r.choice(tags), off, ln))
    t = sfnt(ents, pad=body, head=r.choice([b'\0\x01\0\0', b'OTTO', b'true', b'wOF2']))
    if r.random() < 0.15:
        t = sfnt(ents, count=r.choice([n + 1, n + 5, 65535, 0]), pad=body)
    if r.random() < 0.1:
        t = t[:r.randint(0, len(t))]
    return t


def rand_woff2(r):
    ents = []
    for _ in range(r.choice([0, 1, 2, 3, 5, 8])):
        known = r.choice([0, 5, 6, 10, 11, 63, 63, r.randint(0, 63)])
        version = r.randint(0, 3)
        tag = r.choice([b'name', b'OS/2', b'glyf', b'loca', b'Zzzz', b'NAME'])
        transformed = (version == 0) if (known in (10, 11) or (known == 63 and tag in (b'glyf', b'loca'))) else version != 0
        orig = r.choice([0, 1, 127, 128, 16383, 16384, 2 ** 35 - 1, r.randint(0, 10 ** 6)])
        trans = r.choice([0, 5, r.randint(0, 10 ** 5)]) if transformed != (r.random() < 0.08) else None
        e = w_entry(known, version, orig, trans, tag)
        if r.random() < 0.05:
            e = bytes([e[0]]) + (tag if known == 63 else b'') + b'\x80' * r.randint(1, 6)
        ents.append(e)
    num = len(ents) if r.random() < 0.8 else r.choice([0, len(ents) + 1, 65535, max(len(ents) - 1, 0)])
    t = woff2(num, ents, r.choice([0, 1000, 0xFFFFFFFF]))
    if r.random() < 0.1:
        t = t[:r.randint(0, len(t))]
    return t


def gen_cases():
    r = random.Random(args.seed)
    cases = []
    # sniffFont
    for head in [b'wOF2', b'OTTO', b'true', b'\0\x01\0\0', b'wOFF', b'ttcf', b'\0\x01\0\x01', b'\x01\x01\0\0', b'WOF2', b'otto',
                 b'tru', b'']:
        for n in [0, 3, 4, 11, 12, 13, 48]:
            cases.append({'p': 'K', 'b': (head + b'\0' * 64)[:n].hex()})
    # readFontInfo: OS/2
    good = name_table([(3, 1, 1, utf16('Fam'))])
    for n in [0, 5, 6, 63, 64, 65, 100]:
        for klass in [0, 1, 400, 999, 1000, 1001, 65535]:
            for fs in [0, 1, 2, 0x8001, 0xfffe]:
                cases.append(info(good, os2_table(n, klass, fs)))
    cases.append(info(good, os2_table(96, 700, 1), ho=False))
    cases.append(info(good, os2_table(96, 700, 1), hn=False))
    cases.append(info(b'', b'', hn=False, ho=False))
    # readName boundaries
    for n in range(0, 7):
        cases.append(info(good[:n], b''))
    cases.append(info(name_table([]), b''))
    for ln in [510, 511, 512, 513, 514]:
        for p, e in [(1, 0), (3, 1), (0, 3)]:
            raw = (b'Ab' * 400)[:ln]
            cases.append(info(name_table([(p, e, 1, raw)]), b''))
            cases.append(info(name_table([(p, e, 16, raw), (3, 1, 1, utf16('Low'))]), b''))
    blk = utf16('X' * 256)  # 512 bytes
    one = (3, 1, 1, 512, 0)
    for k, last in [(128, (3, 1, 16, 2, 0)), (127, (3, 1, 16, 512, 512)), (128, (3, 1, 16, 0, 0)), (129, (3, 1, 16, 2, 0)),
                    (127, (3, 1, 16, 513, 512))]:
        cases.append(info(name_table([one] * k + [last]) + blk + utf16('Y' * 256), b''))
    cases.append(info(name_table([(1, 0, 1, 512, 0)] * 200 + [(3, 1, 16, 4, 0)]) + blk, b''))
    for p in [0, 1, 2, 3, 4, 7]:
        for e in [0, 1, 2, 3, 10, 11]:
            raw = b'\0M\0e' if p != 1 else b'Me'
            cases.append(info(name_table([(p, e, 1, raw)]), b''))
    for i in [0, 1, 2, 15, 16, 17, 256]:
        cases.append(info(name_table([(3, 1, i, utf16('Id'))]), b''))
    for order in [[(1, 0, 1, b'Mac'), (3, 1, 1, utf16('Uni'))], [(3, 1, 1, utf16('Uni')), (1, 0, 1, b'Mac')],
                  [(1, 0, 1, b'Mac1'), (1, 0, 1, b'Mac2')], [(3, 1, 1, utf16('U1')), (0, 3, 1, utf16('U2'))],
                  [(1, 0, 16, b'Typo'), (3, 1, 1, utf16('Fam'))], [(3, 1, 16, b''), (3, 1, 1, utf16('Fam'))],
                  [(3, 1, 16, utf16('  \t ')), (3, 1, 1, utf16('Fam'))], [(3, 1, 16, b'\0'), (3, 1, 1, utf16('Fam'))],
                  [(1, 0, 16, b' '), (1, 0, 1, b'Fam')], [(3, 1, 16, utf16('A')[:1]), (3, 1, 1, utf16('Fam'))]]:
        cases.append(info(name_table(order), b''))
    for s in ['😀', '\ud800', '\udc00', 'a\ud800b', '\ud800\ud800', '􏿿', '🿿', '𐀀',
              'x\ud800', '\udfff\ud800', '�']:
        cases.append(info(name_table([(3, 10, 1, utf16(s))]), b''))
        cases.append(info(name_table([(0, 4, 16, utf16(s))]), b''))
    cases.append(info(name_table([(3, 1, 1, utf16('𐀀')[:3])]), b''))
    for raw in [bytes(range(128, 256)), b'\xcaFont\xca', b' Font ', b'\tFont\r\n', b'\x00Font\x00', b'\xca', b'\x1cF\x1c']:
        cases.append(info(name_table([(1, 0, 1, raw)]), b''))
    for s in [' Font ', '\xa0Font\xa0', '﻿Font', 'Font　', ' F ', '\x85F\x85', '\x1cF\x1f', '​F',
              ' F ', '\t\n\x0b\x0c\r F', '   ']:
        cases.append(info(name_table([(3, 1, 16, utf16(s))]), b''))
    cases.append(info(name_table([(3, 1, 1, 4, 0)], strings_at=65535) + utf16('ab'), b''))
    cases.append(info(name_table([(3, 1, 1, 4, 65533)], strings_at=3) + utf16('ab'), b''))
    # sfntTables
    for n in [0, 11, 12, 27, 28, 29]:
        cases.append({'p': 'S', 'b': sfnt([(b'name', 0, 4)], pad=40)[:n].hex()})
    base = 12 + 16 * 2
    for off, ln in [(base, 8), (base, 9), (0, base + 8), (base + 8, 0), (base + 9, 0), (0xFFFFFFFF, 1), (1, 0xFFFFFFFF)]:
        cases.append({'p': 'S', 'b': sfnt([(b'cmap', 0, 0), (b'name', off, ln)], pad=8).hex()})
        cases.append({'p': 'S', 'b': sfnt([(b'OS/2', off, ln), (b'name', base, 4)], pad=8).hex()})
    for ents in [[(b'name', 12, 4), (b'name', 16, 8)], [(b'name', 12, 4), (b'name', 9999, 8)], [(b'OS/2', 0, 1), (b'OS/2', 2, 3)],
                 [(b'NAME', 0, 1), (b'name ', 0, 1), (b'OS/3', 0, 1)]]:
        cases.append({'p': 'S', 'b': sfnt(ents, pad=8).hex()})
    for cnt in [0, 1, 3, 65535]:
        cases.append({'p': 'S', 'b': sfnt([(b'name', 0, 4), (b'OS/2', 0, 8)], count=cnt, pad=4).hex()})
    # woff2Layout
    for n in [0, 47, 48, 49]:
        cases.append({'p': 'W', 'b': woff2(0, [])[:n].hex() if n <= 48 else woff2(0, [b'\x05']).hex()})
    for known in [0, 5, 6, 10, 11, 62, 63]:
        for version in range(4):
            for tag in ([b'name', b'OS/2', b'glyf', b'loca', b'Zzzz'] if known == 63 else [None]):
                tr = (version == 0) if (known in (10, 11) or tag in (b'glyf', b'loca')) else version != 0
                e = w_entry(known, version, 100, 7 if tr else None, tag)
                cases.append({'p': 'W', 'b': woff2(2, [w_entry(1, 0, 3), e]).hex()})
                cases.append({'p': 'W', 'b': woff2(1, [e])[:-1].hex()})
    for v, over in [(0, 0), (2 ** 35 - 1, 0), (2 ** 28, 0), (2 ** 28 - 1, 0), (0, 4), (0, 5), (1, 4), (5, 3)]:
        cases.append({'p': 'W', 'b': woff2(2, [bytes([5]) + b128(v, over), w_entry(6, 0, 9)]).hex()})
    cases.append({'p': 'W', 'b': woff2(1, [bytes([5]) + b'\x80\x80\x80\x80\x80\x01']).hex()})
    cases.append({'p': 'W', 'b': woff2(1, [bytes([63]) + b'nam']).hex()})
    cases.append({'p': 'W', 'b': woff2(1, [bytes([63]) + b'name']).hex()})
    cases.append({'p': 'W', 'b': woff2(65535, [w_entry(5, 0, 1)] * 3).hex()})
    cases.append({'p': 'W', 'b': woff2(1, [w_entry(5, 0, 1)] * 3, 0xFFFFFFFF).hex()})
    cases.append({'p': 'W', 'b': woff2(4, [w_entry(5, 0, 10), w_entry(10, 0, 50, 20), w_entry(6, 1, 30, 4), w_entry(6, 0, 30)]).hex()})
    # random
    for _ in range(args.random):
        k = r.random()
        if k < 0.45:
            cases.append(info(rand_name(r), os2_table(r.choice([0, 63, 64, 80]), r.choice([0, 1, 500, 1000, 1001, 65535]),
                                                      r.randint(0, 65535)), hn=r.random() < 0.95, ho=r.random() < 0.9))
        elif k < 0.7:
            cases.append({'p': 'S', 'b': rand_sfnt(r).hex()})
        elif k < 0.95:
            cases.append({'p': 'W', 'b': rand_woff2(r).hex()})
        else:
            cases.append({'p': 'K', 'b': bytes(r.choice([0x77, 0x4f, 0x46, 0x32, 0x54, 0, 1, 0x74, 0x72, 0x75, 0x65])
                                               for _ in range(r.choice([4, 11, 12, 20]))).hex()})
    return cases


def hexs(h):
    return h or '-'


def harness_line(cs):
    p = cs['p']
    if p == 'I':
        return f"I {int(cs['hn'])} {hexs(cs['name'])} {int(cs['ho'])} {hexs(cs['os2'])}"
    return f"{p} {hexs(cs['b'])}"


OUTIMPL = 'impl Out for sol::pruv_owned::PruvOwned<u8> { fn bytes(self) -> Vec<u8> { self.as_slice().to_vec() } fn n(&self) -> usize { self.as_slice().len() } }'


def build(backend, src, tag):
    out = WORK / tag
    out.mkdir(exist_ok=True)
    built = g.compile_pruv('rs', str(src), str(out), backend, FLAGS)
    if built['rc']:
        return None, built['errors'] or built['stderr']
    extra = []
    if built['ll']:
        extra, err = g.build_llvm_objects(built['ll'], 'fontfile', str(out))
        if err:
            raise RuntimeError(err)
    harness = out / 'main.rs'
    harness.write_text((HERE / 'harness.rs').read_text().replace('@SOL@', built['rs'])
                       .replace('@HAND@', str(HERE / 'hand' / 'fontfile.rs'))
                       .replace('@OUTIMPL@', OUTIMPL if backend == 'llvm' else ''))
    exe = out / 'runner'
    p = subprocess.run([g.RUSTC, '-O', '--edition', '2021', str(harness), '-o', str(exe), *extra], capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-2000:])
    return exe, None


def judged_cases():
    """Each expected line is the spec answer. It differs from the TS answer only where readName's trim() strips
    non-ASCII white space (KD-1); those cases are counted."""
    cases = gen_cases()
    (WORK / 'cases.json').write_text(json.dumps(cases))
    lair = lair_copy()
    p = subprocess.run(['node', str(HERE / 'judge.mjs'), str(lair), str(WORK / 'cases.json'), str(WORK / 'spec')],
                       capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-2000:])
    pairs = [json.loads(x) for x in p.stdout.splitlines()]
    assert len(pairs) == len(cases)
    kd = [i for i, (t, s) in enumerate(pairs) if t != s]
    assert all(cases[i]['p'] == 'I' for i in kd)
    (WORK / 'cases.txt').write_text('\n'.join(harness_line(cs) for cs in cases) + '\n')
    return cases, [s for _, s in pairs], len(kd)


def compare(exe, cases, expect, lanes=('hand', 'pruv')):
    p = subprocess.run([str(exe), 'cases', str(WORK / 'cases.txt')], capture_output=True, text=True, timeout=600)
    if p.returncode:
        return None, p.stderr[-500:]
    got = p.stdout.splitlines()
    diffs = []
    for cs, want, line in zip(cases, expect, got):
        h, s = line.split('|')
        res = {'hand': h, 'pruv': s}
        for lane in lanes:
            if res[lane] != want:
                diffs.append((lane, cs['p'], harness_line(cs)[:160], want, res[lane]))
    return diffs, None


def run_cases(cases, expect, kd):
    failed = False
    for _, backend in PAIRS:
        exe, err = build(backend, HERE / 'root.pruv', f'rs_{backend}')
        if err:
            print(f'rs/{backend}: compile/verify failed: {err}'); failed = True; continue
        diffs, err = compare(exe, cases, expect)
        if err:
            print(f'rs/{backend}: runner failed: {err}'); failed = True; continue
        by = {}
        for d in diffs:
            by[d[1]] = by.get(d[1], 0) + 1
        kinds = {}
        for cs in cases:
            kinds[cs['p']] = kinds.get(cs['p'], 0) + 1
        print(f'rs/{backend}: {len(cases)} cases {kinds}, {len(diffs)} unexplained differences {by}; '
              f'KD-1 (ASCII trim) judged by spec: {kd}')
        for d in diffs[:10]:
            print('  DIFF', d)
        failed |= bool(diffs)
    return failed


# ---------------------------------------------------------------- mutants (string edits of root.pruv)
MUTANTS = [
    ('name_len_513', 'length > 512 || offset + length > n', 'length > 513 || offset + length > n'),
    ('budget_le', '    if budget < 0 {', '    if budget <= 0 {'),
    ('name_id_17', '(name_id != 1 && name_id != 16)', '(name_id != 1 && name_id != 17)'),
    ('mac_wins', 'if !has16 || platform != 1 {', 'if !has16 {'),
    ('enc_11', 'encoding == 1 || encoding == 10)', 'encoding == 1 || encoding == 11)'),
    ('trim_end_space_only', 'while e > a && is_space(t[e - 1])', 'while e > a && t[e - 1] == 32'),
    ('pair_low_dffe', 'if w >= 56320 && w <= 57343 {', 'if w >= 56320 && w <= 57342 {'),
    ('mac_ca_space', '8230, 160, 192,', '8230, 32, 192,'),
    ('weight_lt_1000', 'if klass >= 1 && klass <= 1000 {', 'if klass >= 1 && klass < 1000 {'),
    ('sfnt_strict_end', '    if offset + length <= n {', '    if offset + length < n {'),
    ('woff2_no_glyf_rule', '    if class == 1 {\n      transformed = version == 0;\n    }\n', ''),
    ('woff2_push_transformed', 'if class >= 2 && !transformed {', 'if class >= 2 {'),
    ('base128_4', '  while i < 5\n', '  while i < 4\n'),
]


def run_mutants(cases, expect):
    src = (HERE / 'root.pruv').read_text()
    mdir = WORK / 'mutants'
    mdir.mkdir(exist_ok=True)
    (mdir / 'pruv.json').write_text((HERE / 'pruv.json').read_text())
    results = []
    global FLAGS
    for name, old, new in MUTANTS:
        assert src.count(old) == 1, name
        (mdir / 'root.pruv').write_text(src.replace(old, new))
        saved, FLAGS = FLAGS, ['--manifest', str(mdir / 'pruv.json')]
        try:
            exe, err = build('rust', mdir / 'root.pruv', f'mut_{name}')
        finally:
            FLAGS = saved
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
    for _, backend in PAIRS:
        exe, err = build(backend, HERE / 'root.pruv', f'rs_{backend}')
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
        print(f'\nrs/{backend} perf (median ns over {args.rounds} rounds, hand and Pruv alternating per round; ratio = Pruv / hand; allocs per round)')
        for (lane, n), j in sorted(rows.items(), key=lambda kv: (kv[0][1], kv[0][0])):
            if lane.endswith('_pruv'):
                h = rows[(lane[:-5] + '_hand', n)]
                same = 'same' if h['check'] == j['check'] else 'CHECK DIFFERS'
                print(f"  {lane[:-5]:<8} n={n:<8} pruv {j['median_ns']:>12} hand {h['median_ns']:>12} "
                      f"ratio {j['median_ns'] / max(h['median_ns'], 1):6.3f} allocs {j['allocs_per_round']}/{h['allocs_per_round']} {same}")


failed = False
if args.only in (None, 'cases', 'mutants'):
    cases, expect, kd = judged_cases()
    if args.only in (None, 'cases'):
        failed |= run_cases(cases, expect, kd)
    if args.only in (None, 'mutants'):
        failed |= run_mutants(cases, expect)
if args.only in (None, 'perf'):
    run_perf()
sys.exit(1 if failed else 0)
