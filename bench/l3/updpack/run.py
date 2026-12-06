"""LMAP-PE source comparison, mutation checks and performance smoke."""
import argparse
import importlib.util
import json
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
LAIR = Path('/Users/spica4345/Projects/lair')
LAIR_COMMIT = '509849fc'
DOWNLOAD = 'src/desktop/update/download.ts'
APPLY = 'src/desktop/update/apply.ts'

EXCERPTS = [
    (DOWNLOAD, 55, r'''function rangeMatches(response: IncomingMessage, offset: number, total: number): boolean {
  const match = /^bytes (\d+)-(\d+)\/(\d+)$/.exec(String(response.headers['content-range'] ?? '').trim());
  return Boolean(match) && Number(match![1]) === offset && Number(match![3]) === total;
}
'''),
    (DOWNLOAD, 79, r'''export function archiveExtension(url: string): '.tar.gz' | '.zip' {
  let path = url;
  try { path = new URL(url).pathname; } catch { /* 주소 확인은 받을 때 한다 */ }
  return path.toLowerCase().endsWith('.tar.gz') ? '.tar.gz' : '.zip';
}
'''),
    (DOWNLOAD, 91, r'''  // 다른 꾸러미의 남은 부분 파일은 지운다.
  for (const name of readdirSync(directory)) if (name.endsWith('.part') && name !== `${asset.sha256}.part`) rmSync(join(directory, name), { force: true });
  let offset = existsSync(partPath) ? statSync(partPath).size : 0;
  if (offset > asset.size) { rmSync(partPath, { force: true }); offset = 0; }
  // 공간: 꾸러미 크기의 3배(받은 ZIP·푼 것·여유)가 남아 있어야 받기 시작한다.
  const space = await statfs(directory);
  const free = Number(space.bavail) * Number(space.bsize);
  if (free < (asset.size - offset) * 3) {
    throw new Error(t('desktopSystem.update.noSpace', { mb: Math.ceil(asset.size * 3 / 1048576).toLocaleString(uiLocale()) }));
  }
'''),
    (APPLY, 16, r'''function linuxJob(job: UpdateJob): boolean {
  return job.platform.startsWith('linux-');
}
'''),
]

PRELUDE = '''
type IncomingMessage = { headers: Record<string, string | undefined> };
type UpdateJob = { platform: string };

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
    sources = {}
    for path, first, excerpt in EXCERPTS:
        if path not in sources:
            sources[path] = ((Path(copy) / path).read_text() if copy else subprocess.check_output(
                ['git', '-C', str(LAIR), 'show', f'{LAIR_COMMIT}:{path}'], text=True)).split('\n')
        for number, line in enumerate(excerpt.splitlines(), first):
            if sources[path][number - 1:number] != [line]:
                raise ValueError(f'{path}:{number} differs from the pinned judge line')
    dst = WORK / 'lair'
    dst.mkdir(parents=True, exist_ok=True)
    range_match, archive, prechecks, linux = (excerpt for _, _, excerpt in EXCERPTS)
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


def judged_cases(args):
    cases = list(fixtures(args.seed, args.random))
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
    ('range_total', 'total_field.1 == total &&', 'total_field.1 != total &&'),
    ('part_prefix', 'if bytes[i] != hash[i] {', 'if bytes[i] == hash[i] {'),
    ('reset_equal', 'return part_size > asset_size;', 'return part_size >= asset_size;'),
    ('space_exact', 'if free >= (size - offset) * 3 {', 'if free > (size - offset) * 3 {'),
    ('linux_dash', '&& bytes[5] == 45;', '&& bytes[5] == 95;'),
]


def check_structure(source):
    pattern = re.compile(r'^(?:pub )?fn (\w+)', re.M)
    pruv, hand = pattern.findall(source), pattern.findall(HAND.read_text())
    if pruv != hand:
        raise ValueError(f'function order mismatch: {pruv} vs {hand}')
    print(f'structure: {len(pruv)} functions in the same order')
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
                  f"ratio {ratio:.3f}, allocs/round {hand['allocs_per_round']}/{pruv['allocs_per_round']}"
                  f"{'' if match else ' CHECK MISMATCH'}"
                  f"{' (LMAPJE-P1)' if name.endswith('_tiny') and ratio > 1.5 else ''}")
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
