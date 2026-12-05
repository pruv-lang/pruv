"""LMAP-FH runner: generated cases (boundaries + random) judged by Node on the Lair source at efbc399e
(src/backend/transfer/package.ts l17-24 and l250-337, src/backend/transfer/schema.ts l12, with a stub for imports, fs,
valibot, sessionBlobName, the validators and the clock), hand Rust and Pruv compared on rs/rust and rs/llvm (the
constants, safeId through safe_id, openPackage through the host flow of harness.rs over safe_id / header_problem /
kind_ok / blobs_problem / items_problem, sweepTransferPackages through the host walk over sweep_old / stage_dir);
mutants of root.pruv; a structure check; perf smoke cells against hand (blobs_problem over 100,000 blobs (L);
items_problem over 10,000 items x 10 files (M); safe_id on 100,000 ids (L)).
usage: run.py [--only cases|mutants|perf] [--seed N] [--random N] [--rounds N] [--cells M,L] [--lair-copy DIR]
          [--no-verify] [--mutants a:b]"""
import sys
sys.dont_write_bytecode = True
import argparse, hashlib, importlib.util, itertools, json, random, re, shutil, subprocess
from pathlib import Path
HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
LAIR = Path('/Users/spica4345/Projects/lair')
LAIR_COMMIT = 'efbc399e'
spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
c = importlib.util.module_from_spec(spec); spec.loader.exec_module(c)

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['cases', 'mutants', 'perf'])
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=3000)
ap.add_argument('--rounds', type=int, default=11)
ap.add_argument('--cells', default='M,L', help='perf cells')
ap.add_argument('--lair-copy', help='a folder holding the SOURCES files at LAIR_COMMIT (lanes without the Lair repo)')
ap.add_argument('--mutants', help='a slice a:b of MUTANTS')
ap.add_argument('--no-verify', action='store_true', help='pass --no-verify to pruvc')
args = ap.parse_args()

WORK.mkdir(exist_ok=True)
g, run = c.configure(WORK)
ROOT, MANIFEST, HAND = HERE / 'root.pruv', HERE / 'pruv.json', HERE / 'hand/xferpkg.rs'

# The judged lines at LAIR_COMMIT per file: (line count, [(first line, last line, sha256 prefix of the lines joined by
# '\n' plus a final '\n', the first line's start)]). Each range is asserted by number, text and hash.
SOURCES = {
    'src/backend/transfer/schema.ts': (197, [
        (12, 12, '2ab544a8be9c43ae', 'export const ID = /^[a-zA-Z0-9_-]{1,200}$/;'),
    ]),
    'src/backend/transfer/package.ts': (338, [
        (17, 24, 'e5b2e663c0645589', "const MAGIC = 'LAIRPKG1';"),
        (250, 337, '65bdc1b1b5c85f34', 'export function openPackage(root: string, packageId: string'),
    ]),
}

# The imports (package.ts l1-15, schema.ts l1-11) are not copied: this stub (not Lair lines) gives the real posix join,
# the types, a valibot `v` whose parse returns the case manifest (`__manifest`), fake openRegular / packagePath (it calls
# the real safeId as the Lair packagePath does) / fstatSync (`__size`) / readExact (the 12 prefix bytes `__prefix` at
# position 0, else 'null') / closeSync, sessionBlobName over `__sess`, no-op validators, a `Date` whose now() is
# `__now`, `directory` as a join, and readdirSync / lstatSync / rmSync over `__tree` (removals recorded in `__ops` as
# `r:<side>/<hex name>[/<hex child>]`). The other imported names are only reached inside the stage / extract closures,
# which no case calls. harness.rs uses the same codes.
STUB = r'''import { join } from 'node:path';
type TransferManifest = any;
const G = globalThis as any;
const v = { parse: (_schema: unknown, _value: unknown) => G.__manifest };
const manifestSchema = {};
const Date = { now: () => G.__now };
const directory = (parent: string, name: string) => join(parent, name);
const packagePath = (root: string, side: string, id: string) => join(directory(directory(root, 'transfer'), side), `${safeId(id)}.lairpkg`);
const openRegular = (_path: string) => 7;
const fstatSync = (_fd: number) => ({ size: G.__size });
const readExact = (_fd: number, length: number, position: number) => position === 0 ? G.__prefix.subarray(0, length) : Buffer.from('null');
const closeSync = (_fd: number) => {};
const sessionBlobName = (name: string) => G.__sess.get(name) === true;
const validateFolder = (..._a: unknown[]) => {};
const checkSessions = (..._a: unknown[]) => {};
const validateSkills = (..._a: unknown[]) => {};
const validateMcp = (..._a: unknown[]) => {};
const checkPaneSets = (..._a: unknown[]) => {};
const entry = (p: string) => { const e = G.__tree.get(p); if (!e || e.kind === 3) throw new Error('ENOENT'); return e; };
const readdirSync = (p: string) => [...entry(p).children];
const lstatSync = (p: string) => { const e = entry(p); return { isFile: () => e.kind === 0, isDirectory: () => e.kind === 1, mtimeMs: e.mtime }; };
const rmSync = (p: string, _o?: unknown) => {
  const [side, ...rest] = p.slice('/root/transfer/'.length).split('/');
  G.__ops.push(`r:${side}/` + rest.map(x => Buffer.from(x, 'utf8').toString('hex')).join('/'));
};
'''
TAIL = '''export { MAGIC, MAX_HEADER };
'''


def source_text(f):
    if args.lair_copy:
        return (Path(args.lair_copy) / f).read_text()
    return subprocess.run(['git', '-C', str(LAIR), 'show', f'{LAIR_COMMIT}:{f}'], capture_output=True, text=True,
                          check=True).stdout


def lair_copy():
    dst = WORK / 'lair'
    if dst.exists():
        shutil.rmtree(dst)
    dst.mkdir()
    parts, count = [], 0
    for f, (n, ranges) in SOURCES.items():
        lines = source_text(f).split('\n')
        assert len(lines) == n, (f, len(lines))
        for a, b, h, first in ranges:
            w = '\n'.join(lines[a - 1:b])
            assert lines[a - 1].startswith(first), (f, a, lines[a - 1][:60])
            assert hashlib.sha256((w + '\n').encode()).hexdigest()[:16] == h, (f, a, b)
            parts.append(w)
            count += b - a + 1
    print(f'source: {count} lines in {sum(len(r) for _, r in SOURCES.values())} ranges of {len(SOURCES)} files match '
          f'{LAIR_COMMIT} (number, first line, hash)')
    (dst / 'lair.ts').write_text(STUB + '\n' + '\n\n'.join(parts) + '\n\n' + TAIL)
    return dst


# ---------------------------------------------------------------- cases
def fx(s):
    """a text: `-` '', else the hex of its UTF-8 bytes"""
    return s.encode('utf-8').hex() or '-'


MAGIC = b'LAIRPKG1'
IDCH = 'abcxyzABCXYZ0189_-'
BADCH = [' ', '.', '/', '\\', '\n', '\r', '\t', '\x00', '+', '=', '~', '`', '@', 'é', 'ı', 'K', 'K', '장', '😀',
         ' ', '$', '^', '[', ']', '{', '}', ':']
IDS = ['', 'a', 'Z', '0', '_', '-', '--', '__', 'a-b_c', 'A' * 199, 'b' * 200, 'c' * 201, 'd' * 400, 'acc_0b5c1d0c4a557dc4',
       'x\n', '\nx', 'x\r\n', 'a b', 'a.b', '.', '..', 'a/b', '../x', 'é', 'ı', 'abK', '장면', '😀',
       'a' * 199 + 'é', 'é' + 'a' * 199, '0' * 200 + '\n']


def prefix(length, magic=MAGIC):
    return (magic + length.to_bytes(4, 'big')).hex()


def P(cases, *, pid='pkg-1', size, pre, kind, counts, blobs=(), notes=(), cards=()):
    # the fake manifest keeps the host columns consistent: notes hold counts[0] items, cards only under boards[0]
    if counts[0] >= 0 and len(notes) != counts[0]:
        assert not notes
        notes = [f'n{i}' for i in range(counts[0])]
    assert counts[0] >= 0 or not notes
    assert counts[1] >= 1 or not cards
    w = ['P', fx(pid), str(size), pre, str(kind)] + [str(x) for x in counts] + [str(len(blobs))]
    for name, off, by, ss in blobs:
        w += [fx(name), str(off), str(by), str(int(ss))]
    w.append(str(len(notes)))
    w += [fx(n) for n in notes]
    w.append(str(len(cards)))
    for cid, ver, files in cards:
        w += [fx(cid), str(ver), str(len(files))] + [fx(f) for f in files]
    cases.append(' '.join(w))


def counts_for(kind):
    """the smallest counts a kind accepts"""
    cs = [-1] * 7
    if kind == 0: cs[0] = 0
    elif kind == 1: cs[1] = 1
    elif kind == 2: cs[2] = 0
    elif kind == 3: cs[2], cs[3] = 0, 0
    elif kind == 4: cs[4] = 0
    else: cs[kind] = 1
    return cs


def sess_of(name):
    """sessionBlobName stand-in: a fixed answer per name (the real one is a pure fn of the name)"""
    return name.startswith('s')


def blob_list(sizes, names=None, kind=2):
    out, end = [], 0
    for i, by in enumerate(sizes):
        name = names[i] if names else ('s' if kind in (2, 3) else 'b') + str(i)
        out.append((name, end, by, sess_of(name)))
        end += by
    return out, end


def gen_cases():
    r = random.Random(args.seed)
    cases = ['K']

    # safeId: the length bounds, every char class edge, non-ASCII, line ends, random mixes around 200
    for s in IDS:
        cases.append(f'I {fx(s)}')
    for code in range(0, 256):
        cases.append(f'I {fx(chr(code))}')
        cases.append(f'I {fx("ab" + chr(code) + "cd")}')
    for ch in BADCH:
        cases += [f'I {fx(ch + "a")}', f'I {fx("a" + ch)}', f'I {fx("a" * 199 + ch)}']
    for _ in range(args.random):
        n = r.choice([0, 1, 2, 5, 199, 200, 201, r.randint(0, 260)])
        s = ''.join(r.choice(IDCH) if r.random() < 0.97 else r.choice(BADCH) for _ in range(n))
        cases.append(f'I {fx(s)}')

    # the header: sizes around 12 and MAX_BYTES, every magic byte off, lengths around MAX_HEADER and size - 12
    kinds_ok = counts_for(2)
    for size in [0, 1, 11, 12, 13, 100, 2 ** 31 - 1, 2 ** 31, 2 ** 31 + 1, 2 ** 32, 2 ** 53]:
        for length in [0, 1, size - 12, size - 11, 64 * 2 ** 20, 64 * 2 ** 20 + 1, 2 ** 32 - 1]:
            if 0 <= length < 2 ** 32:
                P(cases, size=size, pre=prefix(length), kind=2, counts=kinds_ok)
    for k in range(8):
        for b in [0, 0x20, 0x7f, 0x80, 0xff, MAGIC[k] ^ 0x20, MAGIC[k] + 1]:
            m = bytearray(MAGIC); m[k] = b
            P(cases, size=12, pre=prefix(0, bytes(m)), kind=2, counts=kinds_ok)
    for pre in [b'lairpkg1', b'LAIRPKG2', b'LAIRPKG\x00', b'\xef\xbb\xbfLAIRP', b'LAIRPK\xc3\x87', b'\xff' * 8, b' LAIRPKG']:
        P(cases, size=12, pre=prefix(0, pre), kind=2, counts=kinds_ok)
    for raw in ['00' * 12, 'ff' * 12, MAGIC.hex() + '80000000', MAGIC.hex() + '04000000', MAGIC.hex() + '04000001',
                MAGIC.hex() + '00000100', MAGIC.hex() + '01020304']:
        for size in [12, 12 + 256, 12 + 0x04000000, 12 + 0x04000001, 12 + 0x01020304, 2 ** 31]:
            P(cases, size=size, pre=raw, kind=2, counts=kinds_ok)

    # the package id: packagePath's safeId comes first
    for pid in IDS:
        P(cases, pid=pid, size=11, pre=prefix(0), kind=2, counts=kinds_ok)

    # kind: every kind over every count pattern from {-1, 0, 1} plus boards 2, with 0 / 1 blobs
    for kind in range(7):
        for cs in itertools.product([-1, 0, 1], repeat=7):
            cs = list(cs)
            nb = r.randrange(2)
            bl, end = blob_list([0] * nb, kind=kind)
            P(cases, size=12 + end, pre=prefix(0), kind=kind, counts=cs, blobs=bl)
        for _ in range(200):
            cs = [r.choice([-1, 0, 1, 2, 3]) for _ in range(7)]
            P(cases, size=12, pre=prefix(0), kind=kind, counts=cs)
        cs = counts_for(kind)
        for nb in (0, 1, 2):
            bl, end = blob_list([1] * nb, kind=kind)
            P(cases, size=12 + end, pre=prefix(0), kind=kind, counts=cs, blobs=bl)

    # blobs: duplicates, offset gaps, sizes past the end, the session-name answer, the total size
    for kind in (2, 3, 4, 5):
        cs = counts_for(kind)
        for sizes in [[0], [0, 0], [5], [1, 2, 3], [0, 7, 0]]:
            bl, end = blob_list(sizes, kind=kind)
            for hdr in (0, 3):
                for extra in (-1, 0, 1):
                    P(cases, size=12 + hdr + end + extra, pre=prefix(hdr), kind=kind, counts=cs, blobs=bl)
            if bl:
                b0 = bl[-1]
                for d_off in (-1, 1):
                    P(cases, size=12 + end, pre=prefix(0), kind=kind, counts=cs, blobs=bl[:-1] + [(b0[0], b0[1] + d_off, b0[2], b0[3])])
                P(cases, size=12 + end, pre=prefix(0), kind=kind, counts=cs, blobs=bl[:-1] + [(b0[0], b0[1], b0[2] + 1, b0[3])])
                P(cases, size=12 + end + 1, pre=prefix(0), kind=kind, counts=cs, blobs=bl[:-1] + [(b0[0], b0[1], b0[2] + 1, b0[3])])
                P(cases, size=12 + end, pre=prefix(0), kind=kind, counts=cs, blobs=bl + [(b0[0], end, 0, b0[3])])
                other = ('b' if b0[0].startswith('s') else 's') + b0[0][1:] + 'x'
                P(cases, size=12 + end, pre=prefix(0), kind=kind, counts=cs, blobs=bl[:-1] + [(other, b0[1], b0[2], sess_of(other))])
        for names in [['s0', 'S0'], ['b', 'b'], ['', ''], ['s', 's '], ['s장', 's장'], ['sa', 'sb', 'sa'], ['b1', 's1']]:
            bl, end = blob_list([1] * len(names), names=names, kind=kind)
            P(cases, size=12 + end, pre=prefix(0), kind=kind, counts=cs, blobs=bl)
    for _ in range(args.random):
        kind = r.choice([2, 3, 4, 5])
        n = r.randint(0, 8)
        names = [r.choice(['s', 'b']) + str(r.randint(0, 6)) for _ in range(n)]
        bl, end = blob_list([r.choice([0, 1, 2, 9]) for _ in range(n)], names=names, kind=kind)
        bl = [(nm, off + (r.choice([-1, 1]) if r.random() < 0.05 else 0), by, ss if r.random() > 0.05 else not ss)
              for nm, off, by, ss in bl]
        hdr = r.choice([0, 0, 5])
        P(cases, size=12 + hdr + end + (r.choice([-1, 1, -5]) if r.random() < 0.1 else 0), pre=prefix(hdr), kind=kind,
          counts=counts_for(kind), blobs=bl)

    # items: case-folded duplicates, the `${id}/${version}-` prefix at every version digit count
    ITEM_IDS = ['a', 'A', 'ab', 'aB', 'Ab', 'a-b', 'a_b', 'n1', 'N1', 'x' * 200, 'X' * 200, '0', '00']
    for kind in (0, 1):
        cs = counts_for(kind)
        for ids in [[], ['a'], ['a', 'b'], ['a', 'A'], ['ab', 'aB'], ['a-b', 'A-B'], ['a', 'b', 'c', 'B'], ['x' * 200, 'X' * 200],
                    ['0', '00'], ['n1', 'm1', 'N1']]:
            if kind == 0:
                P(cases, size=12, pre=prefix(0), kind=0, counts=[len(ids)] + cs[1:], notes=ids)
            else:
                P(cases, size=12, pre=prefix(0), kind=1, counts=cs, cards=[(i, 0, []) for i in ids])
    VERSIONS = [0, 1, 7, 9, 10, 11, 99, 100, 101, 1000, 123456789, 2 ** 31, 2 ** 53 - 1]
    for cid in ['a', 'Ab', 'x-y_z', 'b' * 200]:
        for ver in VERSIONS:
            vs = str(ver)
            names = [f'{cid}/{vs}-original.png', f'{cid}/{vs}-', f'{cid}/{vs}', f'{cid}/{vs}x', f'{cid}/{vs}0-x',
                     f'{cid}/0{vs}-x', f'{cid}{vs}-x', f'{cid}/', cid, '', f'{cid.upper()}/{vs}-x', f'{cid.lower()}/{vs}-x',
                     f'{cid}x/{vs}-x', f'/{vs}-x', f'{cid}/{vs[:-1]}-x', f'{cid}/{vs[1:]}-x', f'{cid}/-{vs}-x',
                     f'{cid}/{int(vs) + 1}-x', f'{cid}/{vs}-thumb.webp', f'{cid}/{vs}-장면', f'{cid}//{vs}-x',
                     f'{cid}/ {vs}-x', f'{cid}/{vs} -x', f'{cid}/{vs}.0-x', f'{cid}/+{vs}-x']
            for nm in names:
                P(cases, size=12, pre=prefix(0), kind=1, counts=counts_for(1), cards=[(cid, ver, [nm])])
            P(cases, size=12, pre=prefix(0), kind=1, counts=counts_for(1), cards=[(cid, ver, names[:1] * 3)])
            P(cases, size=12, pre=prefix(0), kind=1, counts=counts_for(1), cards=[(cid, ver, names[:1] + names[2:3])])
    # notes before cards in one list: a note id repeated by a card (kind boards, notes [] only), the order of failures
    for files in [[], ['q/1-x'], ['a/1-x', 'a/2-x']]:
        P(cases, size=12, pre=prefix(0), kind=1, counts=[0] + counts_for(1)[1:], cards=[('a', 1, files), ('A', 1, [])])
        P(cases, size=12, pre=prefix(0), kind=1, counts=counts_for(1), cards=[('a', 1, files), ('b', 2, ['b/2-x']), ('a', 3, [])])
    for _ in range(args.random):
        n = r.randint(0, 6)
        pool = ['a', 'A', 'b', 'B', 'c1', 'C1', 'd_d', 'e-e']
        cards = []
        for _ in range(n):
            cid, ver = r.choice(pool), r.choice([0, 1, 9, 10, 99, 12345])
            files = []
            for _ in range(r.randint(0, 4)):
                good = f'{cid}/{ver}-' + r.choice(['original.png', 'thumb.webp', 'clip.mp4', 'frame-0.jpg'])
                files.append(good if r.random() < 0.85 else r.choice([f'{cid}/{ver + 1}-x', f'{cid.swapcase()}/{ver}-x', f'{cid}/{ver}', 'x/1-y']))
            cards.append((cid, ver, files))
        if r.random() < 0.3:
            P(cases, size=12, pre=prefix(0), kind=0, counts=[n] + [-1] * 6, notes=[c_[0] for c_ in cards])
        else:
            P(cases, size=12, pre=prefix(0), kind=1, counts=counts_for(1), cards=cards)

    # a full flow: blobs and items together, the first failure in the TS order wins
    for _ in range(args.random // 2):
        kind = r.choice([0, 1, 2, 3])
        cs = counts_for(kind)
        hdr = r.choice([0, 9])
        nb = 0 if kind == 0 else r.randint(0, 3)
        bl, end = blob_list([r.randint(0, 4) for _ in range(nb)], kind=kind)
        if r.random() < 0.2 and bl:
            bl[0] = (bl[0][0], bl[0][1], bl[0][2], not bl[0][3])
        cards = [(r.choice(['a', 'A', 'b']), 1, [r.choice(['a/1-x', 'b/1-x', 'A/1-x'])]) for _ in range(r.randint(0, 3))] if kind == 1 else []
        notes = [r.choice(['n', 'N', 'm']) for _ in range(r.randint(0, 3))] if kind == 0 else []
        if kind == 0:
            cs = [len(notes)] + cs[1:]
        size = 12 + hdr + end + (r.choice([-1, 1]) if r.random() < 0.15 else 0)
        pid = r.choice(['p', 'p', 'p', 'bad id', ''])
        P(cases, pid=pid, size=size, pre=prefix(hdr) if r.random() > 0.1 else prefix(hdr, b'LAIRPKG0'), kind=kind,
          counts=cs, blobs=bl, notes=notes, cards=cards)

    # sweep: files around the 24 h edge (integer and fractional mtimes), stage folders on both sides, failing lstats
    NOW = 1764900000000
    K = 86400000
    EDGE = [NOW - K - 2, NOW - K - 1, NOW - K - 0.5, NOW - K - 0.001, NOW - K, NOW - K + 0.25, NOW - K + 1, NOW, NOW + 5,
            0, 0.5, NOW - K - 1.75]

    def W(now, ins, outs):
        def enc(entries):
            w = [str(len(entries))]
            for name, kind, mt, kids in entries:
                w += [fx(name), str(kind), repr(mt)]
                if kind == 1:
                    w.append(str(len(kids)))
                    for cn, cm in kids:
                        w += [fx(cn), 'T' if cm is None else repr(cm)]
            return w
        cases.append(' '.join(['W', str(now)] + enc(ins) + enc(outs)))

    for mt in EDGE:
        for kind in range(4):
            W(NOW, [('f.lairpkg', kind, mt, [])], [('g', kind, mt, [])])
        W(NOW, [('stage', 1, NOW, [('1', mt), ('2', NOW - 2 * K)])], [('stage', 1, NOW, [('1', mt)])])
    for name in ['stage', 'Stage', 'stage ', 'stag', 'stages', 'x', 'stage.lairpkg']:  # readdir never yields ''
        for kind in range(4):
            W(NOW, [(name, kind, 0, [('a', 0), ('b', None), ('c', 0)])], [(name, kind, 0, [('a', 0)])])
    W(NOW, [], [])
    W(NOW, [('stage', 1, 0, [])], [])
    W(NOW, [('a', 3, 0, []), ('b', 0, 0, []), ('stage', 1, 0, [('x', None), ('y', 0)]), ('c', 0, 0, [])], [('d', 0, 0, [])])
    for _ in range(args.random // 3):
        def ents():
            names = r.sample(['a', 'b', 'c.lairpkg', 'stage', 'Stage', 'tmp'], r.randint(0, 4))
            return [(n, r.choice([0, 0, 1, 2, 3]), r.choice(EDGE),
                     [(str(j), r.choice(EDGE + [None])) for j in range(r.randint(0, 3))]) for n in names]
        W(NOW + r.choice([0, 1, -1, 1000]), ents(), ents())
    return cases


OUT_LLVM = ('impl Bytes for sol::pruv_owned::PruvOwned<u8> { fn bytes(&self) -> &[u8] { self.as_slice() } }\n'
            'impl Codes for sol::pruv_owned::PruvOwned<i64> { fn codes(&self) -> &[i64] { self.as_slice() } }\n'
            'type SolInts = sol::pruv_owned::PruvOwned<i64>;\n'
            'fn sol_ints(v: &[i64]) -> SolInts { SolInts::from_slice(v) }\n'
            'type SolBools = sol::pruv_owned::PruvOwned<bool>;\n'
            'fn sol_bools(v: &[bool]) -> SolBools { SolBools::from_slice(v) }')
OUT_RUST = ('type SolInts = Vec<i64>;\nfn sol_ints(v: &[i64]) -> SolInts { v.to_vec() }\n'
            'type SolBools = Vec<bool>;\nfn sol_bools(v: &[bool]) -> SolBools { v.to_vec() }')


def manifest(root):
    root = Path(root)
    if root == ROOT:
        return MANIFEST
    m = root.parent / 'pruv.json'
    m.write_text(json.dumps({**json.loads(MANIFEST.read_text()), 'root': root.name}))
    return m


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
        extra, err = g.build_llvm_objects(sol['ll'], 'xferpkg', str(out))
        if err:
            raise RuntimeError(err)
    harness = out / 'main.rs'
    harness.write_text((HERE / 'harness.rs').read_text().replace('@SOL@', sol['rs']).replace('@HAND@', str(HAND))
                       .replace('@OUTIMPL@', OUT_LLVM if sol['ll'] else OUT_RUST))
    exe = out / 'runner'
    p = subprocess.run([g.RUSTC, '-O', '--edition', '2021', str(harness), '-o', str(exe), *extra], capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-3000:])
    return exe, None


def judged_cases():
    cases = gen_cases()
    (WORK / 'cases.txt').write_text('\n'.join(cases) + '\n')
    lair = lair_copy()
    p = subprocess.run(['node', str(HERE / 'judge.mjs'), str(lair), str(WORK / 'cases.txt')], capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-2000:])
    lines = p.stdout.split('\n')[:-1]
    assert len(lines) == len(cases), (len(lines), len(cases))
    ts = [x.split('|')[0] for x in lines]
    expect = [x.split('|')[1] for x in lines]
    kd = [cs for cs, t, e in zip(cases, ts, expect) if t != e]
    print(f'judge: {len(cases)} cases, {len(kd)} where the spec column differs from the TS')
    return cases, expect


def compare(exe, cases, expect, lanes=('hand', 'pruv')):
    try:
        p = subprocess.run([str(exe), 'cases', str(WORK / 'cases.txt')], capture_output=True, text=True, timeout=300)
    except subprocess.TimeoutExpired:
        return None, 'timeout 300 s'
    if p.returncode:
        return None, p.stderr[-500:]
    got = p.stdout.split('\n')[:-1]
    assert len(got) == len(cases)
    diffs = []
    for cs, want, line in zip(cases, expect, got):
        h, s = line.split('\t')
        res = {'hand': h, 'pruv': s}
        for lane in lanes:
            if res[lane] != want:
                diffs.append((lane, cs[:200], want, res[lane]))
    return diffs, None


def run_cases(cases, expect):
    failed = False
    per = {}
    for cs in cases:
        k = cs.split(' ')[0]
        per[k] = per.get(k, 0) + 1
    dist = {}
    for e in expect:
        k = e.split(':')[0] if e.startswith('ok:') else e if not e.startswith('r:') else 'removals'
        dist[k] = dist.get(k, 0) + 1
    print('judge results:', len(set(expect)), 'distinct texts;', {k: v for k, v in sorted(dist.items()) if v > 20 or k.startswith('transfer')})
    for _, backend in c.PAIRS:
        exe, err = build(backend, f'rs_{backend}')
        if err:
            print(f'rs/{backend}: compile/verify failed: {err}'); failed = True; continue
        diffs, err = compare(exe, cases, expect)
        if err:
            print(f'rs/{backend}: runner failed: {err}'); failed = True; continue
        by = {}
        for lane, cs, _, _ in diffs:
            by[lane] = by.get(lane, 0) + 1
        print(f'rs/{backend}: {len(cases)} cases {per}, {len(diffs)} unexplained differences {by}')
        for d in diffs[:8]:
            print('  DIFF', d)
        failed |= bool(diffs)
    return failed


# (name, old text in root.pruv, new text): each must be rejected by the verifier or change some judged case.
MUTANTS = [
    ('magic_byte', 'return "LAIRPKG1";', 'return "LAIRPKG2";'),
    ('max_bytes_less', '  return 2147483648;', '  return 2147483647;'),
    ('max_header_more', '  return 67108864;', '  return 67108865;'),
    ('keep_ms_less', '  return 86400000;', '  return 86399999;'),
    ('id_drop_dash', '|| b == 95 || b == 45;\n}', '|| b == 95;\n}'),
    ('id_drop_digit9', '(b >= 48 && b <= 57) || b == 95 || b == 45;\n}', '(b >= 48 && b <= 56) || b == 95 || b == 45;\n}'),
    ('id_len_199', '  if n < 1 || n > 200 {', '  if n < 1 || n > 199 {'),
    ('id_len_0', '  if n < 1 || n > 200 {', '  if n < 0 || n > 200 {'),
    ('size_min_13', '  if size < 12 || size > max_bytes() {', '  if size < 13 || size > max_bytes() {'),
    ('size_max_ge', '  if size < 12 || size > max_bytes() {', '  if size < 12 || size >= max_bytes() {'),
    ('magic_7_bytes', '  while k < 8\n    invariant 0 <= k && k <= 8', '  while k < 7\n    invariant 0 <= k && k <= 8'),
    ('length_shift', '(prefix[9] << 16)', '(prefix[9] << 8)'),
    ('length_ge_header', 'length > max_header()', 'length >= max_header()'),
    ('length_size_ge', 'length + 12 > size', 'length + 12 >= size'),
    ('held_panesets_len', '  if key == 3 || key == 4 {\n    return count >= 0;', '  if key == 4 {\n    return count >= 0;'),
    ('held_ge', '  return count > 0;\n}', '  return count >= 0;\n}'),
    ('allowed_no_sessions', 'return key == kind || (kind == 3 && key == 2);', 'return key == kind;'),
    ('only_skip_mcp', '  while key < 7\n    invariant 0 <= key && key <= 7', '  while key < 6\n    invariant 0 <= key && key <= 7'),
    ('folder_any_kind', '  if vec_get::<i64>(counts, 4) >= 0 {\n    return false;', '  if vec_get::<i64>(counts, 4) > 0 {\n    return false;'),
    ('notes_blobs', 'only(0, counts) && blobs == 0', 'only(0, counts)'),
    ('boards_ge1', 'vec_get::<i64>(counts, 1) == 1', 'vec_get::<i64>(counts, 1) >= 1'),
    ('skills_ge0', 'vec_get::<i64>(counts, 5) > 0', 'vec_get::<i64>(counts, 5) >= 0'),
    ('mcp_blobs', 'only(6, counts) && blobs == 0', 'only(6, counts)'),
    ('sessions_present', 'return vec_get::<i64>(counts, 2) >= 0 && only(2, counts);', 'return only(2, counts);'),
    ('panesets_need', 'vec_get::<i64>(counts, 2) >= 0 && vec_get::<i64>(counts, 3) >= 0 && only(3, counts)', 'vec_get::<i64>(counts, 2) >= 0 && only(3, counts)'),
    ('blob_dup_ignored', 'if !set_insert::<String>(inout seen, move w) || vec_get::<i64>(offsets, i)', 'if !(set_insert::<String>(inout seen, move w) || true) || vec_get::<i64>(offsets, i)'),
    ('blob_offset_le', 'vec_get::<i64>(offsets, i) != end', 'vec_get::<i64>(offsets, i) > end'),
    ('blob_bytes_ge', 'vec_get::<i64>(bytes, i) > size - 12 - header - end', 'vec_get::<i64>(bytes, i) >= size - 12 - header - end'),
    ('blob_sess_panesets', 'let sess: bool = kind == 2 || kind == 3;', 'let sess: bool = kind == 2;'),
    ('blob_total_le', '  if 12 + header + end != size {', '  if 12 + header + end > size {'),
    ('fold_none', '      o = string_push_char(move o, b + 32);', '      o = string_push_char(move o, b);'),
    ('item_dup_ignored', '    if !set_insert::<String>(inout seen, move w) {\n      return -4;', '    if !set_insert::<String>(inout seen, move w) && false {\n      return -4;'),
    ('digits_one', '  while x >= 10 && d < 19', '  while x >= 100 && d < 19'),
    ('file_slash', 'if name[m] != 47 || name[m + d + 1] != 45', 'if name[m + d + 1] != 45'),
    ('file_dash', 'if name[m] != 47 || name[m + d + 1] != 45', 'if name[m] != 47'),
    ('file_digit', '    if name[m + d - j] != 48 + v % 10 {', '    if name[m + d - j] != 48 + v % 10 && j > 0 {'),
    ('file_id_prefix', '    if name[k] != id[k] {\n      return false;\n    }\n    k = k + 1;', '    if name[k] != id[k] && k > 0 {\n      return false;\n    }\n    k = k + 1;'),
    ('sweep_le', '    if vec_get::<i64>(mtimes, i) < cut {', '    if vec_get::<i64>(mtimes, i) <= cut {'),
    ('stage_any_side', 'return is_dir && same(name, "stage") && side == 0;', 'return is_dir && same(name, "stage");'),
    ('stage_prefix', '  if len(t) != len(lit) {\n    return false;\n  }', '  if len(t) < len(lit) {\n    return false;\n  }'),
]


def run_mutants(cases, expect):
    mdir = WORK / 'mutants'
    mdir.mkdir(exist_ok=True)
    results = []
    src = ROOT.read_text()
    a, b = (int(x) if x else None for x in (args.mutants or ':').split(':'))
    for name, old, new in MUTANTS[a:b]:
        assert src.count(old) == 1, name
        d = mdir / name
        d.mkdir(exist_ok=True)
        (d / 'root.pruv').write_text(src.replace(old, new))
        exe, err = build('rust', f'mut_{name}', d / 'root.pruv')
        if err:
            code = err[0].get('code') if isinstance(err, list) and err else str(err)[:60]
            status = f'rejected ({code})'
        else:
            res, rerr = compare(exe, cases, expect, lanes=('pruv',))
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
        for n in args.cells.split(','):
            p = subprocess.run([str(exe), 'perf', str(args.rounds), n], capture_output=True, text=True, timeout=1800)
            if p.returncode:
                print(f'rs/{backend}: perf failed {p.stderr[-500:]}'); break
            for line in p.stdout.splitlines():
                j = json.loads(line)
                rows[(j['lane'], j['n'])] = j
        print(f'\nrs/{backend} perf, smoke, loaded (median ns over {args.rounds} rounds; ratio = Pruv / hand; allocs per round)')
        for (lane, n), j in sorted(rows.items(), key=lambda kv: (kv[0][1], kv[0][0])):
            if lane.endswith('_pruv'):
                h = rows[(lane[:-5] + '_hand', n)]
                print(f"  {lane[:-5]:<10} cell={n:<2} pruv {j['median_ns']:>12} hand {h['median_ns']:>12} "
                      f"ratio {j['median_ns'] / max(h['median_ns'], 1):6.3f} allocs {j['allocs_per_round']}/{h['allocs_per_round']}"
                      f"{'' if j['check'] == h['check'] else '  CHECK MISMATCH'}")


def check_structure():
    pat = re.compile(r'^(?:pub )?fn (\w+)', re.M)
    pv, hd = pat.findall(ROOT.read_text()), pat.findall(HAND.read_text())
    print(f'structure: {len(pv)} fns in root.pruv, {len(hd)} in hand, '
          + ('same names in the same order' if pv == hd else f'DIFFER {pv} != {hd}'))
    return pv != hd


failed = check_structure()
if args.only in (None, 'cases', 'mutants'):
    cases, expect = judged_cases()
    if args.only in (None, 'cases'):
        failed |= run_cases(cases, expect)
    if args.only in (None, 'mutants'):
        failed |= run_mutants(cases, expect)
if args.only in (None, 'perf'):
    run_perf()
sys.exit(1 if failed else 0)
