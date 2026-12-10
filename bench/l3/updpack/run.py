"""LMAP-ACG (was LMAP-PE) source comparison, mutation checks, structure check and performance smoke.

Judged at LAIR_COMMIT: `archiveExtension`, `rangeMatches` and `downloadAsset` of src/desktop/update/download.ts, and
`linuxJob` of src/desktop/update/apply.ts. The lines are cut by number and checked by sha256; no Lair text is kept here.
"""
import argparse
import hashlib
import importlib.util
import json
import os
import random
import re
import subprocess
import sys
from pathlib import Path

sys.dont_write_bytecode = True
HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
ROOT = HERE / 'root.pruv'
HAND = HERE / 'hand/updpack.rs'
MANIFEST = HERE / 'pruv.json'
LAIR = Path(os.environ.get('LAIR_REPO', str(Path.home() / 'Projects/lair')))
LAIR_COMMIT = 'dc75b4738'
DOWNLOAD = 'src/desktop/update/download.ts'
APPLY = 'src/desktop/update/apply.ts'

# (file, first line, last line, sha256 of those lines joined by '\n', no final newline)
RANGES = [
    (DOWNLOAD, 55, 58, 'e0be999eef97913376f042f21e0a0277ad5cc2d8eeb57f0ce3b97317476fef99'),   # rangeMatches
    (DOWNLOAD, 79, 83, 'daa8335be170e70312a8b9d6693e36219171ebe4f3de3794761142f6752b285e'),   # archiveExtension
    (DOWNLOAD, 91, 100, 'c9b78df30e53c16c61c1eb973ac688f08cbe84c9628298455728f85f8ac2876d'),  # downloadAsset prechecks
    (APPLY, 16, 18, '3bf18765f7e538afcbacbe49cadcfe2fc12da069b7be0b6305f3052d03a0f857'),      # linuxJob
]

# Host glue around the cut precheck lines (fake filesystem, the async wrapper and the error parse).
PRELUDE = '''

export async function prechecks(names, sha, part, size, freeBytes) {
  const directory = '/fixture';
  const asset = { sha256: sha, size };
  const join = (dir, name) => dir + '/' + name;
  const partPath = join(directory, sha + '.part');
  const readdirSync = () => names;
  const existsSync = path => path === partPath && part !== null;
  const statSync = () => ({ size: part });
  const statfs = async () => ({ bavail: BigInt(freeBytes), bsize: 1n });
  const removedNames = [];
  let reset = false;
  const rmSync = path => {
    if (path === partPath) reset = true;
    else removedNames.push(path.slice(directory.length + 1));
  };
  const uiLocale = () => 'en-US';
  const t = (key, { mb }) => key + ':' + mb;
  try {
'''

POSTLUDE = '''
  } catch (error) {
    const match = /^desktopSystem[.]update[.]noSpace:([0-9,]+)$/.exec(error.message);
    if (!match) throw error;
    return { removedNames, reset, mb: Number(match[1].replaceAll(',', '')) };
  }
  return { removedNames, reset, mb: 0 };
}
export { rangeMatches, linuxJob };
'''


def lair_copy(copy):
    sources, blocks, count = {}, [], 0
    for path, first, last, digest in RANGES:
        if path not in sources:
            sources[path] = ((Path(copy) / path).read_text() if copy else subprocess.check_output(
                ['git', '-C', str(LAIR), 'show', f'{LAIR_COMMIT}:{path}'], text=True)).split('\n')
        block = '\n'.join(sources[path][first - 1:last])
        if hashlib.sha256(block.encode()).hexdigest() != digest:
            raise ValueError(f'{path}:{first}-{last} differs from the pinned judge lines')
        blocks.append(block + '\n')
        count += last - first + 1
    print(f'source: {count} lines in {len(RANGES)} ranges match {LAIR_COMMIT} (number, sha256)', flush=True)
    dst = WORK / 'lair'
    dst.mkdir(parents=True, exist_ok=True)
    range_match, archive, prechecks, linux = blocks
    (dst / 'lair.ts').write_text(PRELUDE + prechecks + POSTLUDE + range_match + archive + linux,
                                 encoding='utf-8')
    return dst


SAFE = 9007199254740991
SIZE_MAX = 2251799813685248


def fixtures(seed, count):
    for url in ('.tar.gz', 'x.TAR.GZ', 'x.Tar.Gz', 'tar.gz', 'x.tar.gz/', 'x.zip', '',
                '한😀.tar.gz', '한.TÁR.GZ', 'x' * 3993 + '.tar.gz', 'x' * 3993 + '.tar.gx',
                'https://example.test/x.TAR.GZ?format=.zip#tail',
                'https://example.test/x.zip?q=.tar.gz#.tar.gz',
                'https://example.test/x%2Etar.gz', 'file:///tmp/a.tar.gz', 'invalid url?.tar.gz'):
        yield dict(op='A', url=url)
    for url in ('K.TAR.GZ', 'x.tar.gK', 'x.tİr.gz'):
        yield dict(op='A', url=url, kd=True)

    for header, offset, total in (
        ('bytes 7-8/9', 7, 9), ('bytes 7-8/9', 6, 9), ('bytes 7-8/9', 8, 9),
        ('bytes 7-8/9', 7, 8), ('bytes 7-8/9', 7, 10), ('bytes 007-000/009', 7, 9),
        ('bytes 7-1/9', 7, 9), ('bytes 0-0/0', 0, 0), ('bytes 0-0/0', 1, 0),
        ('7-8/9', 7, 9), ('Bytes 7-8/9', 7, 9), ('bytes  7-8/9', 7, 9),
        ('bytes\t7-8/9', 7, 9), ('bytes 7 -8/9', 7, 9), ('bytes 7-8/ 9', 7, 9),
        ('bytes 7:8/9', 7, 9), ('bytes 7-8:9', 7, 9), ('bytes -8/9', 0, 9),
        ('bytes 7-/9', 7, 9), ('bytes 7-8/', 7, 0), ('bytes +7-8/9', 7, 9),
        ('bytes ７-8/9', 7, 9), ('bytes 7-８/9', 7, 9), ('bytes 7-8/９', 7, 9),
        ('bytes 7-8/9!', 7, 9), ('bytes 7-8/9\nx', 7, 9),
        ('\t \nbytes 7-8/9\r\v\f', 7, 9), ('bytes 1-2/3\n', 1, 3),
        ('bytes 0-99999999999999999999/0', 0, 0), ('bytes ' + '0' * 128 + '7-8/9', 7, 9),
        ('', 0, 0), (None, 0, 0), ('\r\n', 0, 0),
    ):
        yield dict(op='R', header=header, offset=offset, total=total)
    for digits in (SAFE, SAFE + 1, SAFE + 2, 99999999999999999999):
        yield dict(op='R', header=f'bytes {digits}-0/9', offset=SAFE, total=9)
        yield dict(op='R', header=f'bytes 7-0/{digits}', offset=7, total=SAFE)
    for header in ('\u00a0bytes 1-2/3', 'bytes 1-2/3\ufeff', '\u2028bytes 1-2/3\u2029'):
        yield dict(op='R', header=header, offset=1, total=3, kd=True)

    for name, sha in (
        ('abc.part', 'abc'), ('abd.part', 'abc'), ('ab.part', 'abc'), ('abcdef.part', 'abc'),
        ('abc.PART', 'abc'), ('abc.part.bak', 'abc'), ('abc.zip', 'abc'), ('abc', 'abc'),
        ('.part', 'abc'), ('.part', ''), ('a.part', ''), ('', ''), ('part', ''),
        ('한😀.part', '한😀'), ('한😁.part', '한😀'), ('é.part', 'e\u0301'),
    ):
        yield dict(op='P', name=name, sha=sha)
    for part, size in ((0, 0), (0, 1), (1, 0), (7, 6), (7, 7), (7, 8),
                       (SAFE, SAFE), (SAFE, SAFE - 1), (SAFE - 1, SAFE)):
        yield dict(op='D', part=part, size=size)
    for size in (0, 1, 349525, 349526, 699050, 699051, 1048575, 1048576, 1048577, SIZE_MAX):
        for offset in sorted({0, size // 2, size}):
            need = (size - offset) * 3
            for free in sorted({0, max(0, need - 1), need, need + 1, SAFE}):
                yield dict(op='S', size=size, offset=offset, free=free)
    for platform in ('linux-', 'linux-x64', 'linux-한😀', 'linux', 'linux_', 'Linux-x64',
                     'xlinux-x64', 'darwin-arm64', 'win32-x64', '', 'lіnux-'):
        yield dict(op='L', platform=platform)

    rng = random.Random(seed)
    for _ in range(count):
        op = rng.choice('ARPDSL')
        text = ''.join(rng.choices('abAB09._-é한😀', k=rng.randrange(40)))
        if op == 'A':
            yield dict(op=op, url=rng.choice(('', 'https://example.test/')) + text +
                       rng.choice(('.tar.gz', '.TAR.GZ', '.zip', '/', '.tar.gz?q=.zip#x')))
        elif op == 'R':
            start, end, total = (rng.randrange(SAFE + 1) for _ in range(3))
            header = rng.choice(('bytes ', 'bytes  ', 'Bytes ', '')) + f'00{start}-{end}/{total}'
            header = rng.choice(('', '\t\r ')) + header + rng.choice(('', '\n', text))
            yield dict(op=op, header=header, offset=rng.choice((0, start)), total=total)
        elif op == 'P':
            sha = rng.choice((text, text + 'x', text[:-1]))
            yield dict(op=op, name=text + rng.choice(('.part', '.PART', '.zip', '')), sha=sha)
        elif op == 'D':
            size = rng.randrange(SAFE + 1)
            yield dict(op=op, size=size, part=max(0, min(SAFE, size + rng.choice((-1, 0, 1)))))
        elif op == 'S':
            size = rng.randrange(SIZE_MAX + 1)
            offset = rng.randrange(size + 1)
            free = max(0, (size - offset) * 3 + rng.choice((-1, 0, 1)))
            yield dict(op=op, size=size, offset=offset, free=free)
        else:
            yield dict(op=op, platform=rng.choice(('linux-', 'linux', 'Linux-', '')) + text)


def boundary_cases():
    """Fixed boundary inputs (GAPS LMAPWXWY-T1), counted apart from the older fixtures."""
    for header, offset, total in (
        (' \t bytes 7-8/9 \t ', 7, 9), ('bytes 0-0/0', 0, 0),
        ('bytes 100000000000000000-0/9', SAFE, 9), ('bytes 7-0/999999999999999999', 7, SAFE),
        ('bytes ' + '9' * 128 + '-0/9', SAFE, 9), ('bytes 7-0/' + '9' * 128, 7, SAFE),
    ):
        yield dict(op='R', header=header, offset=offset, total=total)
    for offset in (SAFE, SAFE - 1):
        for total in (SAFE, SAFE - 1):
            yield dict(op='R', header=f'bytes {offset}-0/{total}', offset=offset, total=total)
    sha = '0123456789abcdef' * 4
    for name, digest in (('.part', sha), (sha + '.part', sha), (sha + 'x.part', sha), (sha[:-1] + '.part', sha),
                         (sha + '.part', '')):
        yield dict(op='P', name=name, sha=digest)
    for size, offset in ((0, 0), (SIZE_MAX, 0), (SIZE_MAX, SIZE_MAX)):
        need = (size - offset) * 3
        for free in sorted({need, max(0, need - 1)}):
            yield dict(op='S', size=size, offset=offset, free=free)
    for platform in ('linux-', 'linux', 'Linux-', 'linux_'):
        yield dict(op='L', platform=platform)


def judged_cases(args):
    boundary = list(boundary_cases())
    cases = list(fixtures(args.seed, args.random)) + boundary
    print(f'cases: {len(cases)} ({len(boundary)} added boundary cases)', flush=True)
    path = WORK / 'cases.json'
    path.write_text(json.dumps(cases), encoding='utf-8')
    inputs = WORK / 'cases.txt'
    output = subprocess.check_output(
        ['node', str(HERE / 'judge.mjs'), str(lair_copy(args.lair_copy)), str(path), str(inputs)],
        text=True, timeout=120)
    rows = output.splitlines()
    if len(rows) != len(cases):
        raise ValueError(f'Node returned {len(rows)} rows for {len(cases)} cases')
    expected = []
    kd = 0
    observed = 0
    for index, (row, case) in enumerate(zip(rows, cases)):
        lair, spec = row.split('\t')
        known = case.get('kd', False)
        kd += int(known)
        observed += int(known and lair != spec)
        if lair != spec and not known:
            raise ValueError(f'case {index}: Lair {lair!r} differs from spec {spec!r}: {case!r}')
        expected.append(spec)
    print(f'Node checked {len(expected)} cases, {kd} known-difference cases '
          f'({observed} differing outputs)', flush=True)
    return inputs, expected


MUTANTS = [
    ('archive_case', 'ascii_lower(u8(bytes[n - 6])) == 116', 'bytes[n - 6] == 116'),
    ('range_dash', 'bytes[dash] != 45', 'bytes[dash] != 58'),
    ('range_slash', 'bytes[slash] != 47', 'bytes[slash] != 58'),
    ('range_total', 'total_field.value == total &&', 'total_field.value != total &&'),
    ('part_prefix', 'if bytes[i] != hash[i] {', 'if bytes[i] == hash[i] {'),
    ('reset_equal', 'return part_size > asset_size;', 'return part_size >= asset_size;'),
    ('space_exact', 'if free >= (size - offset) * 3 {', 'if free > (size - offset) * 3 {'),
    ('linux_dash', '&& bytes[5] == 45;', '&& bytes[5] == 95;'),
    ('space_mib_offset', 'return Some((size * 3 + 1048575) / 1048576);',
     'return Some(((size - offset) * 3 + 1048575) / 1048576);'),
    ('part_keep_other', 'if n - 5 != len(hash) {\n        return PartAction::Delete;',
     'if n - 5 != len(hash) {\n        return PartAction::Keep;'),
]


def check_structure(source):
    """root.pruv against the hand: the same fns and the same types (structs / enums with member names) in file order,
    and per fn the same count of loops."""
    hand = re.sub(r'(?m)//[^\n]*', '', HAND.read_text())
    root = re.sub(r'(?m)//[^\n]*', '', source)

    def fns(src):
        return re.findall(r'^(?:pub )?fn (\w+)', src, re.M)

    def types(src):
        out = []
        for kind, name, body in re.findall(r'^(?:pub )?(struct|enum) (\w+) \{(.*?)\}', src, re.M | re.S):
            out.append((kind, name, tuple(m.strip().removeprefix('pub ') for m in body.split(',') if m.strip())))
        return out

    def loops(src, name):
        start = re.search(rf'^(?:pub )?fn {name}\b', src, re.M).start()
        return len(re.findall(r'\bwhile ', src[start:src.index('\n}\n', start)]))

    differences = []
    if fns(hand) != fns(root):
        differences.append(f'fns: hand {fns(hand)}, root {fns(root)}')
    if types(hand) != types(root):
        differences.append(f'types: hand {types(hand)}, root {types(root)}')
    differences += [f'{name}: loop count' for name in fns(hand)
                    if name in fns(root) and loops(hand, name) != loops(root, name)]
    print(f'structure diff vs hand: {len(differences)} ({len(fns(hand))} fns, {len(types(hand))} types)', flush=True)
    if differences:
        raise ValueError('; '.join(differences))
    for name, old, _ in MUTANTS:
        if source.count(old) != 1:
            raise ValueError(f'mutant {name}: expected exactly one edit site')


def build(g, backend, root, out):
    out.mkdir(parents=True, exist_ok=True)
    manifest = root.parent / MANIFEST.name
    if root != ROOT:
        manifest.write_text(MANIFEST.read_text())
    compiled = g.compile_pruv('rs', str(root), str(out), backend, ['--manifest', str(manifest)])
    if compiled['rc']:
        if compiled['errors']:
            return None, compiled['errors']
        raise RuntimeError(compiled['stderr'])
    extra = []
    if compiled['ll']:
        extra, error = g.build_llvm_objects(compiled['ll'], 'updpack', str(out))
        if error:
            raise RuntimeError(error)
    harness = out / 'main.rs'
    harness.write_text((HERE / 'harness.rs').read_text().replace('@SOL@', compiled['rs']).replace('@HAND@', str(HAND)))
    exe = out / 'runner'
    subprocess.run([g.RUSTC, '-O', '--edition', '2021', str(harness), '-o', str(exe), *extra], check=True)
    return exe, None


def compare(exe, inputs, expected, *, mutant=False):
    output = subprocess.check_output([str(exe), 'cases', str(inputs)], text=True, timeout=1200)
    rows = output.splitlines()
    if len(rows) != len(expected):
        raise ValueError(f'runner returned {len(rows)} rows for {len(expected)} cases')
    differences = []
    for index, (row, want) in enumerate(zip(rows, expected)):
        hand, pruv = row.split('\t')
        for name, actual in [('hand', hand), ('pruv', pruv)]:
            if actual != want:
                if mutant and name == 'hand':
                    raise ValueError(f'hand disagrees with Node in case {index}')
                differences.append((index, name, want, actual))
    return differences


def run_mutants(g, source, inputs, expected):
    results = {}
    for name, old, new in MUTANTS:
        directory = WORK / 'mutants' / name
        directory.mkdir(parents=True, exist_ok=True)
        root = directory / ROOT.name
        root.write_text(source.replace(old, new))
        exe, rejection = build(g, 'rust', root, directory / 'build')
        if rejection:
            status = f'rejected ({rejection[0]})'
        else:
            differences = compare(exe, inputs, expected, mutant=True)
            status = f'killed ({len(differences)} cases)' if differences else 'SURVIVED'
        results[name] = status
        print(f'{name}: {status}', flush=True)
    (WORK / 'mutants.json').write_text(json.dumps(results, indent=2))
    return 'SURVIVED' in results.values()


def run_perf(exe, cells, rounds):
    failed = False
    for cell in cells:
        output = subprocess.check_output([str(exe), 'perf', str(rounds), cell], text=True, timeout=1800)
        rows = {}
        for line in output.splitlines():
            row = json.loads(line)
            rows.setdefault(row['name'], {})[row['lane']] = row
        for name, lanes in rows.items():
            hand, pruv = lanes['hand'], lanes['pruv']
            match = hand['check'] == pruv['check']
            failed |= not match
            ratio = pruv['median_ns'] / max(hand['median_ns'], 1)
            print(f"{cell} {name}: hand {hand['per_call_ns']:.2f} ns, Pruv {pruv['per_call_ns']:.2f} ns, "
                  f"ratio {ratio:.3f}, allocs/round {hand['allocs_per_round']}/{pruv['allocs_per_round']}, "
                  f"peak heap {hand['peak']}/{pruv['peak']} B"
                  f"{'' if match else ' CHECK MISMATCH'}")
        rss = {lane: int(subprocess.check_output([str(exe), 'rss', cell, lane], text=True, timeout=1800).split()[-1])
               for lane in ('hand', 'pruv')}
        print(f"{cell} max RSS (one pass, own process): hand {rss['hand']} B, Pruv {rss['pruv']} B, "
              f"ratio {rss['pruv'] / rss['hand']:.3f}")
    return failed


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--only', choices=('cases', 'mutants', 'perf'))
    parser.add_argument('--seed', type=int, default=1)
    parser.add_argument('--random', type=int, default=4000)
    parser.add_argument('--rounds', type=int, default=5)
    parser.add_argument('--cells', default='M,L')
    parser.add_argument('--lair-copy', help='directory containing src/ from the pinned Lair commit')
    args = parser.parse_args()
    cells = args.cells.split(',')
    if args.rounds < 1 or args.random < 0 or any(cell not in ('M', 'L') for cell in cells):
        parser.error('expected positive rounds, non-negative random count, and cells M,L')
    source = ROOT.read_text()
    check_structure(source)
    WORK.mkdir(exist_ok=True)
    if args.only != 'perf':
        inputs, expected = judged_cases(args)

    common = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
    shared = importlib.util.module_from_spec(common)
    common.loader.exec_module(shared)
    g, _ = shared.configure(WORK)
    failed = False
    for compiler, backend in shared.PAIRS:
        exe, rejection = build(g, backend, ROOT, WORK / f'{compiler}_{backend}')
        if rejection:
            print(f'{compiler}/{backend}: compile/verify failed: {rejection}')
            failed = True
            continue
        if args.only in (None, 'cases', 'mutants'):
            differences = compare(exe, inputs, expected)
            print(f'{compiler}/{backend}: {len(expected)} cases, {len(differences)} unexplained differences')
            for index, lane, want, actual in differences[:8]:
                print(f'  {index} {lane}: expected {want[:100]}, got {actual[:100]}')
            failed |= bool(differences)
        if args.only in (None, 'perf'):
            print(f'{compiler}/{backend}: performance smoke')
            failed |= run_perf(exe, cells, args.rounds)
    if not failed and args.only in (None, 'mutants'):
        failed |= run_mutants(g, source, inputs, expected)
    return int(failed)


if __name__ == '__main__':
    sys.exit(main())
