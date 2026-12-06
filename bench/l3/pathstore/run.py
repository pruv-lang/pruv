"""LMAP-OX source comparison, mutation checks and performance smoke."""
import argparse
import importlib.util
import itertools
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
HAND = HERE / 'hand/pathstore.rs'
MANIFEST = HERE / 'pruv.json'
LAIR = Path('/Users/spica4345/Projects/lair')
LAIR_COMMIT = 'ebf521df'

# Pinned source lines, grouped at host injection points.
EXCERPTS = [
    ("src/backend/engine-paths.ts", 27, r'''function usable(value: unknown): value is string {
  return typeof value === 'string' && value.length > 0 && value.length <= ENGINE_PATH_MAX && isAbsolute(value);
}
'''),
    ("src/backend/engine-paths.ts", 32, r'''export function initEnginePaths(dataDirectory: string): void {
  directory = dataDirectory;
  paths = {};
  try {
    const parsed = JSON.parse(readFileSync(join(dataDirectory, FILE_NAME), 'utf8')) as Partial<StoredFile> | null;
    if (!parsed || typeof parsed !== 'object' || parsed.version !== 1) return;
    if (parsed.platform !== process.platform || parsed.home !== homedir()) return;
    const record = parsed.paths;
    if (!record || typeof record !== 'object' || Array.isArray(record)) return;
    for (const id of ENGINE_IDS) {
      const value = (record as Record<string, unknown>)[id];
      if (usable(value)) paths[id] = value;
    }
'''),
    ("src/backend/engine-paths.ts", 45, r'''  } catch { /* 없거나 깨졌으면 자동 찾기 */ }
}
'''),
    ("src/backend/engine-paths.ts", 61, r'''function writeCause(error: unknown): string {
  const code = (error as NodeJS.ErrnoException | undefined)?.code;
  const head = error instanceof Error ? /^([A-Z0-9_]+: [^,]+)/.exec(error.message)?.[1] : undefined;
  return head ?? (typeof code === 'string' ? code : 'unknown error');
}
'''),
    ("src/backend/engine-paths.ts", 86, r'''export async function setEnginePath(engine: EngineId, path: string | null): Promise<void> {
  if (path !== null && !usable(path)) throw new Error('엔진 실행 파일 경로 모양이 올바르지 않아.');
  const before = paths[engine];
  if (path === null) delete paths[engine]; else paths[engine] = path;
  const turn = writeTail.then(persist);
  writeTail = turn.catch(() => undefined);
  try { await turn; }
  catch (error) {
    if (before === undefined) delete paths[engine]; else paths[engine] = before;
    throw error;
  }
}
'''),
    ("src/backend/input-limits.ts", 2, r'''export const ENGINE_PATH_MAX = 4096;
'''),
    ("src/shared/contracts.ts", 463, r'''export const ENGINE_IDS: readonly EngineId[] = ['codex', 'claude', 'agy', 'grok', 'opencode', 'kiro', 'qwen', 'gemini', 'copilot', 'cursor'];
'''),
]
ENGINE_IDS = ('codex', 'claude', 'agy', 'grok', 'opencode', 'kiro', 'qwen', 'gemini', 'copilot', 'cursor')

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
    sources = {}
    for path, first, excerpt in EXCERPTS:
        if path not in sources:
            sources[path] = ((Path(copy) / path).read_text() if copy else subprocess.check_output(
                ['git', '-C', str(LAIR), 'show', f'{LAIR_COMMIT}:{path}'], text=True)).split('\n')
        for number, line in enumerate(excerpt.split('\n')[:-1], first):
            if sources[path][number - 1:number] != [line]:
                raise ValueError(f'{path}:{number} differs from the pinned judge line')
    dst = WORK / 'lair'
    dst.mkdir(parents=True, exist_ok=True)
    usable, init, init_tail, cause, setter, limit, ids = (excerpt for _, _, excerpt in EXCERPTS)
    (dst / 'lair.ts').write_text(
        PRELUDE + limit + ids + usable + init + '    accepted = true;\n' + init_tail +
        cause + setter + '\nexport { usable, writeCause };\n', encoding='utf-8')
    return dst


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


def case_line(c):
    op = c['op']
    win = int(c.get('win', False))
    if op == 'U':
        return f"U {win} {token(c['value'])}"
    if op == 'L':
        p = c['parsed'] if isinstance(c['parsed'], dict) else {}
        record = p.get('paths')
        kind = 0 if isinstance(record, dict) else 1 if isinstance(record, list) else 2
        version = p.get('version')
        version_ok = type(version) in (int, float) and version == 1
        fields = (win, int(version_ok), int(p.get('platform') == ('win32' if win else 'linux')),
                  int(p.get('home') == '/home/fixture'), kind)
        items = record if kind == 0 else {}
        return ' '.join(['L', *map(str, fields), *(token(items.get(id_)) for id_ in ENGINE_IDS)])
    if op == 'S':
        return f"S {win} {token(c['value'])} {token(c['before'])} {int(c['fail'])}"
    return f"C {token(c.get('message'))} {token(c.get('code'))}"


def judged_cases(args):
    cases = list(fixtures(args.seed, args.random))
    path = WORK / 'cases.json'
    path.write_text(json.dumps(cases))
    output = subprocess.check_output(
        ['node', str(HERE / 'judge.mjs'), str(lair_copy(args.lair_copy)), str(path)], text=True)
    rows = [line.split('\t') for line in output.splitlines()]
    if len(rows) != len(cases):
        raise ValueError(f'Node returned {len(rows)} rows for {len(cases)} cases')
    expected = []
    for index, (lair, spec) in enumerate(rows):
        if lair != spec:
            raise ValueError(f'case {index}: Lair {lair!r} differs from spec {spec!r}')
        expected.append(spec)
    inputs = WORK / 'cases.txt'
    inputs.write_text(''.join(case_line(c) + '\n' for c in cases))
    print(f'Node source and spec agree on {len(expected)} cases', flush=True)
    return inputs, expected

MUTANTS = [
    ('max_boundary', 'if units > max {', 'if units >= max {'),
    ('drive_colon', 'bytes[1] == 58', 'bytes[1] == 59'),
    ('empty_match', 'if bytes[i] == 44 { return 0; }', ''),
    ('uppercase_range', '65 <= byte && byte <= 90) || (48', '65 <= byte && byte < 90) || (48'),
    ('set_codes', 'if is_null { return 1; }\n  if usable { return 0; }',
     'if is_null { return 0; }\n  if usable { return 1; }'),
    ('rollback_codes', 'if before_present { return 0; }\n  return 1;',
     'if before_present { return 1; }\n  return 0;'),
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
        extra, error = g.build_llvm_objects(compiled['ll'], 'pathstore', str(out))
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
                  f"{'' if match else ' CHECK MISMATCH'}")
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
