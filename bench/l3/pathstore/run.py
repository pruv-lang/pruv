"""LMAP-ACB source comparison, proof mutants, structure check and performance smoke.

Judged Lair code: `usable`, `initEnginePaths`, `writeCause` and `setEnginePath` of src/backend/engine-paths.ts,
`ENGINE_PATH_MAX` of src/backend/input-limits.ts and the engine id list of src/shared/contracts.ts.
No Lair text is kept here: ranges are cut by number and hash.
"""
import argparse
import hashlib
import importlib.util
import itertools
import json
import os
import random
import re
import shutil
import subprocess
import sys
from pathlib import Path

sys.dont_write_bytecode = True
HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
sys.path.insert(0, str(REPO / 'tests'))
import llvm_lto  # noqa: E402

WORK = HERE / 'work'
ROOT = HERE / 'root.pruv'
HAND = HERE / 'hand/pathstore.rs'
MANIFEST = HERE / 'pruv.json'
LAIR_COMMIT = 'dc75b4738'
LAIR = Path(os.environ.get('LAIR_REPO') or Path.home() / 'Projects/lair')
PATHS = 'src/backend/engine-paths.ts'
LIMITS = 'src/backend/input-limits.ts'
CONTRACTS = 'src/shared/contracts.ts'
# (path, first line, last line, sha256 of those lines joined by '\n')
RANGES = (
    (PATHS, 27, 29, 'a4bed0acb53610ba6eb212e5bc089463011f329cc47f9876d458a4fa1146a392'),
    (PATHS, 32, 44, 'afa1b43ec83c872bc25b007012bd02389d8ca4f7a36da1a2e7a318a1c62cf844'),
    (PATHS, 45, 46, '0fa59f6db122d4082263876674d338da653619491d2879bff10091b5d9f0bad8'),
    (PATHS, 61, 65, '37fb02c27399dd0eb04bcd55b47db128b64d505f2c316098173680610ad8219e'),
    (PATHS, 86, 97, '213a7f77513a2008dd608e4f0c88ccaa9f0bd89db35d1b1efea6a0d0105cffb0'),
    (LIMITS, 2, 2, 'a367f781be6ad999c04fed26b6e99a0d29c49f2ecd7fb322ee2f0a0227bf0ae8'),
    (CONTRACTS, 466, 466, '9c51e8a54c67ca399e6e5891cad0669ad2a768c08487cf99ededdde0fda36f42'),
)

PRELUDE = '''
import { posix, win32 } from 'node:path';

type EngineId = string;
type StoredFile = { version: 1; platform: string; home: string; paths: Record<string, string> };
const FILE_NAME = 'engine-paths.json';
const join = posix.join;
let process = { platform: 'linux' };
let isAbsolute = posix.isAbsolute;
let directory: string | undefined;
let paths: Partial<Record<EngineId, string>> = {};
let writeTail: Promise<void> = Promise.resolve();
let parsedFixture: unknown;
let accepted = false;
let writeFailure: Error | undefined;
const homedir = () => '/home/fixture';
const readFileSync = (_path: string, _encoding: string) => JSON.stringify(parsedFixture);
async function persist() {
  if (writeFailure) throw writeFailure;
}
export function setStyle(windows: boolean) {
  isAbsolute = windows ? win32.isAbsolute : posix.isAbsolute;
  process.platform = windows ? 'win32' : 'linux';
}
export function loadFixture(value: unknown) { parsedFixture = value; accepted = false; }
export function loadAccepted() { return accepted; }
export function pathAt(id: EngineId) { return paths[id]; }
export function setFixture(before: string | undefined, fail: boolean) {
  paths = before === undefined ? {} : { codex: before };
  writeTail = Promise.resolve();
  writeFailure = fail ? new Error('fixture write failure') : undefined;
  return writeFailure;
}
'''


def lair_copy(copy):
    """Cut the judged ranges into work/lair/lair.ts. Returns (directory, path limit, engine ids)."""
    sources, cuts = {}, []
    for path, first, last, want in RANGES:
        if path not in sources:
            sources[path] = ((Path(copy) / path).read_text(encoding='utf-8') if copy else subprocess.check_output(
                ['git', '-C', str(LAIR), 'show', f'{LAIR_COMMIT}:{path}'], encoding='utf-8')).split('\n')
        cut = sources[path][first - 1:last]
        if len(cut) != last - first + 1 or hashlib.sha256('\n'.join(cut).encode()).hexdigest() != want:
            raise ValueError(f'{path}:{first}-{last} differs from {LAIR_COMMIT}')
        cuts.append('\n'.join(cut) + '\n')
    usable, init, init_tail, cause, setter, limit, ids_line = cuts
    max_units = int(re.search(r'=\s*(\d+)', limit).group(1))
    ids = re.findall(r"'(\w+)'", ids_line)
    if not ids:
        raise ValueError('no engine ids in the cut line')
    dst = WORK / 'lair'
    dst.mkdir(parents=True, exist_ok=True)
    (dst / 'lair.ts').write_text(
        PRELUDE + limit + ids_line + usable + init + '    accepted = true;\n' + init_tail +
        cause + setter + '\nexport { usable, writeCause };\n', encoding='utf-8')
    print(f'source: {len(RANGES)} ranges match {LAIR_COMMIT} (number, sha256)')
    return dst, max_units, ids


def fixed_cases():
    """Boundaries that the random generator rarely makes (LMAPWXWY-T1)."""
    paths = ['', '/']
    for units in (4095, 4096, 4097):
        paths.append('/' + 'x' * (units - 1))
        paths.append('/' + 'é' * (units - 1))
        paths.append('/' + 'x' * ((units - 1) % 2) + '😀' * ((units - 1) // 2))
    # one surrogate pair across the limit
    paths.append('/' + 'x' * 4094 + '😀')
    for value in paths:
        yield dict(op='U', win=False, value=value)
    for value in ('C:', 'C:/', 'c:\\', '1:/', '\\\\server\\share', '/', '\\'):
        yield dict(op='U', win=True, value=value)
    yield dict(op='S', win=False, value=None, before='/old', fail=False)
    header = dict(version=1, platform='linux', home='/home/fixture')
    for record in ({'codex': '/x'}, ['/x'], 'text'):
        yield dict(op='L', win=False, parsed=dict(header, paths=record))
    for key, wrong in (('version', 2), ('platform', 'other'), ('home', '/else')):
        yield dict(op='L', win=False, parsed={**header, 'paths': {'codex': '/x'}, key: wrong})
    for before in (None, '/old'):
        yield dict(op='S', win=False, value='/new', before=before, fail=True)
    for message in ('A: x', 'A: ,', 'A:x', 'a: x', 'ABC: x, y', ': x', ''):
        yield dict(op='C', error=True, message=message)
    yield dict(op='C', object=True, code='ONLY')


def fixtures(seed, count):
    paths = ['', '/', '/x', '\\', '\\\\srv\\share', 'C:\\x', 'C:/x', 'z:/', 'Z:/',
             'A:/', 'a:/', 'C:x', 'C:', 'C;/x', '1:/x', 'É:/x', 'relative', '/é😀', '/\0']
    for length in (4095, 4096, 4097):
        paths.extend('/' + ch * (length - 1) for ch in ('x', 'é', '한'))
        paths.append('/' + '😀' * ((length - 1) // 2) + 'x' * ((length - 1) % 2))
    for win in (False, True):
        for value in [*paths, None, 7, [], {}]:
            yield dict(op='U', win=win, value=value)
        platform = 'win32' if win else 'linux'
        for version, pl, home, record in itertools.product(
            (1, '1', True), (platform, 'other'), ('/home/fixture', '/else'), (
                {}, [], None, 1, {'codex': 'C:/x', 'claude': '/a', 'grok': '\\g', 'agy': 'rel',
                                 'copilot': 7, 'qwen': paths[-1], 'cursor': paths[-5], 'unknown': '/skip'})):
            yield dict(op='L', win=win, parsed=dict(version=version, platform=pl, home=home, paths=record))
        for parsed in (None, [], True, 'hi', {}, dict(version=1, platform=platform, home='/home/fixture')):
            yield dict(op='L', win=win, parsed=parsed)
        for value, before, fail in itertools.product([None, *paths], (None, '/old😀'), (False, True)):
            yield dict(op='S', win=win, value=value, before=before, fail=fail)
    for message in (
        "ENOENT: no such file or directory, open '/x'", 'EACCES: permission denied',
        'lowercase: x', 'E: x', ': x', 'ABC:  x', '', 'E: ,x', 'E: ', 'E:😀', 'E: 😀,x',
        'E: \n한\r😀,x', 'A: x', 'Z: x', '0: x', '9: x', '_: x', '@: x', '[: x', ' A: x',
    ):
        for code in ('FALLBACK', '', 7, None):
            yield dict(op='C', error=True, message=message, code=code)
    yield dict(op='C', error=True, message='')
    for code in ('RAW', '', 7, None):
        yield dict(op='C', object=True, code=code)
    for value in (None, 42, 'E: text', False):
        yield dict(op='C', value=value)
    rng = random.Random(seed)
    for _ in range(count):
        win = rng.choice((True, False))
        tail = ''.join(rng.choices('AZaz09_,: /\\\n\0é한😀', k=rng.randrange(50)))
        value = rng.choice(('', '/', 'C:/', 'q:\\', 'C;', '\\')) + tail
        if rng.randrange(3) == 0:
            yield dict(op='U', win=win, value=value)
        elif rng.randrange(2) == 0:
            yield dict(op='S', win=win, value=value, before=rng.choice((None, '/old')), fail=rng.choice((True, False)))
        else:
            message = rng.choice(('', 'E: ', 'z: ', 'A_: ', 'Z9: ')) + tail
            yield dict(op='C', error=True, message=message, code=rng.choice((None, '', 'RAW', 1)))


def token(value):
    if not isinstance(value, str):
        return '-'
    return value.encode('utf-8').hex() or '~'


def case_line(c, ids):
    op = c['op']
    win = 'Win32' if c.get('win') else 'Posix'
    if op == 'U':
        return f"U {win} {token(c['value'])}"
    if op == 'L':
        p = c['parsed'] if isinstance(c['parsed'], dict) else {}
        record = p.get('paths')
        kind = 'Object' if isinstance(record, dict) else 'Array' if isinstance(record, list) else 'Other'
        version = p.get('version')
        version_ok = type(version) in (int, float) and version == 1
        fields = (win, int(version_ok), int(p.get('platform') == ('win32' if c['win'] else 'linux')),
                  int(p.get('home') == '/home/fixture'), kind)
        items = record if kind == 'Object' else {}
        return ' '.join(['L', *map(str, fields), *(token(items.get(id_)) for id_ in ids)])
    if op == 'S':
        return f"S {win} {token(c['value'])} {token(c['before'])} {int(c['fail'])}"
    return f"C {token(c.get('message'))} {token(c.get('code'))}"


def judged_cases(args):
    fixed = list(fixed_cases())
    cases = fixed + list(fixtures(args.seed, args.random))
    lair, max_units, ids = lair_copy(args.lair_copy)
    path = WORK / 'cases.json'
    path.write_text(json.dumps(cases))
    output = subprocess.check_output(
        ['node', str(HERE / 'judge.mjs'), str(lair), str(path)], text=True)
    rows = [line.split('\t') for line in output.splitlines()]
    if len(rows) != len(cases):
        raise ValueError(f'Node returned {len(rows)} rows for {len(cases)} cases')
    expected = []
    for index, (lair, spec) in enumerate(rows):
        if lair != spec:
            raise ValueError(f'case {index}: Lair {lair!r} differs from spec {spec!r}')
        expected.append(spec)
    inputs = WORK / 'cases.txt'
    inputs.write_text(''.join(case_line(c, ids) + '\n' for c in cases))
    print(f'Node source and spec agree on {len(expected)} cases, {len(fixed)} of them new fixed cases', flush=True)
    return (inputs, max_units), expected

MUTANTS = [
    ('max_boundary', 'if units > max {', 'if units >= max {'),
    ('drive_colon', 'bytes[1] == 58', 'bytes[1] == 59'),
    ('empty_match', 'if bytes[i] == 44 { return None; }', ''),
    ('uppercase_range', '65 <= byte && byte <= 90) || (48', '65 <= byte && byte < 90) || (48'),
    ('set_codes', 'None => { return SetVerdict::Clear; }', 'None => { return SetVerdict::Set; }'),
    ('rollback_codes', 'if before_present { return Rollback::Restore; }\n  return Rollback::Delete;',
     'if before_present { return Rollback::Delete; }\n  return Rollback::Restore;'),
    ('posix-backslash', 'Style::Posix => { return bytes[0] == 47; }',
     'Style::Posix => { return bytes[0] == 47 || bytes[0] == 92; }'),
]


def check_structure():
    """root.pruv against the hand: the same types (with member names) and fns in file order, and per fn the same count
    of loops, ifs, matches and equality tests. Each mutant must have exactly one edit site."""
    source = ROOT.read_text(encoding='utf-8')
    hand = re.sub(r'//[^\n]*', '', HAND.read_text(encoding='utf-8'))
    root = re.sub(r'//[^\n]*', '', source)

    def types(src):
        return [(kind, name, tuple(m.strip() for m in body.split(',') if m.strip()))
                for kind, name, body in re.findall(r'^(?:pub )?(struct|enum) (\w+) \{(.*?)\}', src, re.M | re.S)]

    def shape(body):
        # contract lines are not code
        body = re.sub(r'(?m)^\s*(?:requires|ensures|invariant|decreases)\b.*$', '', body)
        return tuple(len(re.findall(p, body)) for p in (r'\bwhile\b', r'\bif\b', r'\bmatch\b', r'==|!='))

    def fns(src):
        return re.findall(r'^(?:pub )?fn (\w+)(.*?)^\}', src, re.M | re.S)

    diffs = 0
    ht, rt = types(hand), types(root)
    hf, rf = fns(hand), fns(root)
    if ht != rt:
        diffs += 1
        print(f'types differ: hand {ht}\n  root {rt}')
    if [n for n, _ in hf] != [n for n, _ in rf]:
        diffs += 1
        print(f'fns differ: hand {[n for n, _ in hf]}\n  root {[n for n, _ in rf]}')
    for (name, h), (_, r) in zip(hf, rf):
        if shape(h) != shape(r):
            diffs += 1
            print(f'  {name}: loop/if/match/eq hand {shape(h)}, root {shape(r)}')
    for name, old, _ in MUTANTS:
        if source.count(old) != 1:
            raise ValueError(f'mutant {name}: expected exactly one edit site')
    print(f'structure diff vs hand: {diffs} ({len(hf)} fns, {len(ht)} types)')
    return bool(diffs) or not hf


def build(g, backend, root, out, flags=()):
    out.mkdir(parents=True, exist_ok=True)
    manifest = root.parent / MANIFEST.name
    if root != ROOT:
        manifest.write_text(MANIFEST.read_text())
    compiled = g.compile_pruv('rs', str(root), str(out), backend, ['--manifest', str(manifest), *flags])
    if compiled['rc']:
        if compiled['errors']:
            return None, compiled['errors']
        raise RuntimeError(compiled['stderr'])
    extra = []
    if compiled['ll']:
        clang = os.environ.get('PRUV_CLANG') or shutil.which('clang') or 'clang'
        extra, error = llvm_lto.host_objects(g.RUSTC, clang, compiled['ll'], REPO / 'pruvc/runtime.c', str(out),
                                             'pathstore')
        if error:
            raise RuntimeError(error)
    harness = out / 'main.rs'
    harness.write_text((HERE / 'harness.rs').read_text().replace('@SOL@', compiled['rs']).replace('@HAND@', str(HAND)))
    exe = out / 'runner'
    subprocess.run([g.RUSTC, '-O', '--edition', '2021', str(harness), '-o', str(exe), *extra], check=True)
    return exe, None


def compare(exe, inputs, expected, *, mutant=False):
    path, max_units = inputs
    output = subprocess.check_output([str(exe), 'cases', str(path), str(max_units)], text=True, timeout=1200)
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


def run_mutants(g, backend, inputs, expected, flags):
    source = ROOT.read_text(encoding='utf-8')
    results = {}
    for name, old, new in MUTANTS:
        directory = WORK / 'mutants' / backend / name
        directory.mkdir(parents=True, exist_ok=True)
        root = directory / ROOT.name
        root.write_text(source.replace(old, new))
        exe, rejection = build(g, backend, root, directory / 'build', flags)
        if rejection:
            first = rejection[0]
            status = f"rejected ({first.get('code') if isinstance(first, dict) else first})"
        else:
            differences = compare(exe, inputs, expected, mutant=True)
            status = f'killed ({len(differences)} cases)' if differences else 'SURVIVED'
        results[name] = status
        print(f'{name}: {status}', flush=True)
    (WORK / f'mutants_{backend}.json').write_text(json.dumps(results, indent=2))
    return 'SURVIVED' in results.values()


def memory(exe, cell, name, lane):
    """allocations and peak heap of one lane run alone, and the max RSS (KB) of that process"""
    p = subprocess.Popen([str(exe), 'mem', cell, name, lane], stdout=subprocess.PIPE, text=True)
    out = p.stdout.read()
    _, status, usage = os.wait4(p.pid, 0)
    p.returncode = os.waitstatus_to_exitcode(status)
    if p.returncode:
        raise RuntimeError(f'mem {cell} {name} {lane}: exit {p.returncode}')
    rss = usage.ru_maxrss // 1024 if sys.platform == 'darwin' else usage.ru_maxrss
    return {**json.loads(out), 'rss_kb': rss}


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
            mh, mp = memory(exe, cell, name, 'hand'), memory(exe, cell, name, 'pruv')
            print(f"{cell} {name}: hand {hand['per_call_ns']:.2f} ns, Pruv {pruv['per_call_ns']:.2f} ns, "
                  f"ratio {ratio:.3f}, allocs {hand['allocs_per_round']}/{pruv['allocs_per_round']}, "
                  f"heap {mh['peak_heap']}/{mp['peak_heap']}, rss {mh['rss_kb']}/{mp['rss_kb']} (hand/pruv)"
                  f"{'' if match else ' CHECK MISMATCH'}")
    return failed


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--only', choices=('cases', 'mutants', 'perf', 'structure'))
    parser.add_argument('--seed', type=int, default=1)
    parser.add_argument('--random', type=int, default=4000)
    parser.add_argument('--rounds', type=int, default=5)
    parser.add_argument('--cells', default='M,L')
    parser.add_argument('--lair-copy', help='directory containing src/ from the pinned Lair commit')
    parser.add_argument('--no-verify', action='store_true', help='pass --no-verify to pruvc (cases must kill mutants)')
    args = parser.parse_args()
    flags = ('--no-verify',) if args.no_verify else ()
    cells = args.cells.split(',')
    if args.rounds < 1 or args.random < 0 or any(cell not in ('M', 'L') for cell in cells):
        parser.error('expected positive rounds, non-negative random count, and cells M,L')
    failed = check_structure()
    if args.only == 'structure':
        return int(failed)
    WORK.mkdir(exist_ok=True)
    if args.only != 'perf':
        inputs, expected = judged_cases(args)

    common = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
    shared = importlib.util.module_from_spec(common)
    common.loader.exec_module(shared)
    g, _ = shared.configure(WORK)
    for compiler, backend in shared.PAIRS:
        exe, rejection = build(g, backend, ROOT, WORK / f'{compiler}_{backend}', flags)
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
            if not differences and args.only in (None, 'mutants'):
                failed |= run_mutants(g, backend, inputs, expected, flags)
        if args.only in (None, 'perf'):
            print(f'{compiler}/{backend}: performance smoke')
            failed |= run_perf(exe, cells, args.rounds)
    return int(failed)


if __name__ == '__main__':
    sys.exit(main())
