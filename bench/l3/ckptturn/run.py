"""Compare checkpoint-turn ports to hash-pinned Lair slices."""
import os
import argparse
import hashlib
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
HAND = HERE / 'hand/ckptturn.rs'
MANIFEST = HERE / 'pruv.json'
LAIR = Path(os.environ.get('LAIR_REPO', str(Path.home() / 'Projects/lair')))
COMMIT = '7ef7449c'
SOURCES = {
    'src/backend/checkpoint-turn.ts': (300, [
        (18, 18, '2d9ec6ce4c418915', 'export const CONCURRENT_LIMIT'),
        (25, 34, '046a4f9d409e97cf', 'export function mergeConcurrentInto'),
        (39, 47, '87dfad3ae3728620', 'export function mergedPeersRecord'),
        (159, 165, '930e2a57db061513', '      if (direct) {'),
        (193, 200, 'c9523acb229c3bb9', 'export async function directChanges'),
        (206, 299, '3be7fe49064443f3', 'export async function checkpointFiles'),
    ]),
    'src/backend/git-changes.ts': (1253, [
        (31, 31, '3c87c6d087cafa2b', 'export const NAME_STATUS_KIND'),
    ]),
}
STUB = """import { isAbsolute, join, relative, resolve, sep } from 'node:path/posix';
const realpath = async (path: string) => path;
const excludedAt = (record: any, _path: string) => Boolean(record.excluded);
const holdAbove = (a: string, b: string) => a === '/repo' ? b.split(':')[1] === '1' : a.split(':')[0] === '1';
const within = (key: string, _path: string) => key.split(':')[2] === '1';
"""

MUTANTS = [
    ('hold_cap_early', 'len(known) >= 50 - len(out)', 'len(known) >= 49 - len(out)'),
    ('hold_known_duplicate', '!contains_prefix(known, len(known), id) && ', ''),
    ('hold_incoming_duplicate', ' && !contains_prefix(incoming, i, id)', ''),
    ('peer_record_duplicate', 'if !contains_prefix(record_peers, i, id) {', 'if true {'),
    ('peer_overflow_only', 'let mut need: bool = slot_overflow && !record_overflow;', 'let mut need: bool = false;'),
    ('change_delete', 'if direct_overflow { return -1; }', 'if direct_overflow { return 0; }'),
    ('walk_limit', 'if step >= 20 ||', 'if step > 20 ||'),
    ('status_type_change', 'if first == 77 || first == 84 {', 'if first == 77 {'),
    ('foreign_both', 'if source == 3 { uncertain = true; }', 'if source == 2 { uncertain = true; }'),
    ('list_limit', 'vec_push::<i64>(move out, total - 100)', 'vec_push::<i64>(move out, total - 99)'),
]


def lair_copy(copy):
    dst = WORK / 'lair'
    dst.mkdir(exist_ok=True)
    parts = [STUB]
    for file, (count, ranges) in SOURCES.items():
        source = ((copy / file).read_bytes() if copy else subprocess.check_output(
            ['git', '-C', str(LAIR), 'show', f'{COMMIT}:{file}']))
        lines = source.split(b'\n')
        if len(lines) != count:
            raise ValueError(f'{file}: expected {count} lines including final newline marker')
        for first, last, digest, prefix in ranges:
            snippet = b'\n'.join(lines[first - 1:last]) + b'\n'
            if not snippet.startswith(prefix.encode()) or not hashlib.sha256(snippet).hexdigest().startswith(digest):
                raise ValueError(f'{file}:{first}-{last} differs from {COMMIT}')
            if (first, last) == (159, 165):
                parts.append("export function changed(slot: any, after: any, direct: any): number {\n"
                             "  slot.changed = 'stale';\n" + snippet.decode() +
                             "  return ({yes: 1, no: 0} as Record<string, number>)[slot.changed] ?? -1;\n}")
            else:
                parts.append(snippet.decode())
    (dst / 'lair.ts').write_text('\n'.join(parts), encoding='utf-8')
    return dst


def gen_cases(seed, count):
    rng = random.Random(seed)
    cases = []

    def encode(value):
        if isinstance(value, str):
            return ['x' + value.encode().hex()]
        if isinstance(value, list):
            return [str(len(value)), *(encode(item)[0] for item in value)]
        return [str(value)]

    def add(op, *values):
        cases.append(' '.join([op, *(token for value in values for token in encode(value))]))

    widths = dict(A=7, B=5, U=8, C=10, G=4, W=2, R=2)
    for op, width in widths.items():
        for bits in itertools.product(range(2), repeat=width):
            add(op, *bits)
    for step in (0, 19, 20, 21):
        for bits in itertools.product(range(2), repeat=9):
            add('T', step, *bits)
    statuses = ['', 'A', 'A100', 'D', 'M', 'T', 'R100', 'C', 'a', 'é', '😀', '\0']
    for status in statuses:
        for bits in itertools.product(range(2), repeat=4):
            add('K', status, *bits)
    for bits in itertools.product(range(2), repeat=2):
        for kind in range(1, 5):
            add('E', *bits, kind)
    for source in range(1, 4):
        for bits in itertools.product(range(2), repeat=4):
            add('F', source, *bits)
    for flags in itertools.product(range(2), repeat=2):
        for cap in (0, 1, 49, 50, 51):
            known = [str(i) for i in range(cap)]
            for incoming in ([], ['new'], ['new', 'new', ''], known[-1:] * 3 + ['new'], known[-1:]):
                add('H', known, incoming, flags[0])
                add('P', known, incoming, *flags)
                add('P', known + known, incoming, *flags)
    for total in (0, 1, 99, 100, 101, 200):
        add('L', total)
    for unrelated in (0, 1):
        for peers, holds in (([], []), (['a'], []), (['a'], ['a', 'a']), (['a', 'é'], ['a'])):
            add('S', peers, holds, unrelated)
    add('X')

    def bits(n):
        return [rng.randrange(2) for _ in range(n)]

    def ids():
        return [rng.choice(pool) for _ in range(rng.randrange(64))]

    pool = ['', 'é', 'e\u0301', '😀', 'a b', '\0', *map(str, range(80))]
    choices = [*widths, 'H', 'P', 'S', 'K', 'T', 'E', 'F', 'L']
    for _ in range(count):
        op = rng.choice(choices)
        if op in widths:
            add(op, *bits(widths[op]))
        elif op == 'H':
            add(op, ids(), ids(), *bits(1))
        elif op == 'P':
            add(op, ids(), ids(), *bits(2))
        elif op == 'S':
            add(op, ids(), ids(), *bits(1))
        elif op == 'K':
            add(op, rng.choice(statuses), *bits(4))
        elif op == 'T':
            add(op, rng.randrange(24), *bits(9))
        elif op == 'E':
            add(op, *bits(2), rng.randrange(1, 5))
        elif op == 'F':
            add(op, rng.randrange(1, 4), *bits(4))
        elif op == 'L':
            add(op, rng.randrange(240))
    return cases


def build(driver, backend, tag, root=ROOT, no_verify=False):
    out = WORK / tag
    out.mkdir(exist_ok=True)
    manifest = MANIFEST
    if root != ROOT:
        manifest = root.parent / 'pruv.json'
        manifest.write_text(MANIFEST.read_text())
    flags = ['--manifest', str(manifest), '--proof-cache', str(out / 'proofs'),
             '--module-cache', str(out / 'modules')]
    if no_verify:
        flags.append('--no-verify')
    sol = driver.compile_pruv('rs', str(root), str(out), backend, flags)
    if sol['rc']:
        raise RuntimeError(sol['errors'] or sol['stderr'])
    extra = []
    if sol['ll']:
        extra, error = driver.build_llvm_objects(sol['ll'], 'ckptturn', str(out))
        if error:
            raise RuntimeError(error)
    harness = out / 'main.rs'
    harness.write_text((HERE / 'harness.rs').read_text()
                       .replace('@HAND@', str(HAND)).replace('@SOL@', sol['rs']))
    runner = out / 'runner'
    run([driver.RUSTC, '-O', '--edition', '2021', harness, '-o', runner, *extra])
    return runner


def run(cmd):
    result = subprocess.run(cmd, capture_output=True, text=True, timeout=600)
    if result.returncode:
        raise RuntimeError(result.stderr.strip() or result.stdout.strip())
    return result.stdout.splitlines()


def compare(exe, case_path, cases, expected, lanes=(0, 1)):
    output = run([exe, 'cases', case_path])
    if len(output) != len(expected):
        raise RuntimeError(f'expected {len(expected)} answers, got {len(output)}')
    differences = []
    for case, want, line in zip(cases, expected, output):
        answers = line.split('\t')
        if len(answers) != 2:
            raise RuntimeError(f'expected two answers for {case[:120]}')
        for lane in lanes:
            if answers[lane] != want:
                differences.append((('hand', 'pruv')[lane], case[:120], want, answers[lane]))
    return differences


def run_mutants(driver, case_path, cases, expected):
    source = ROOT.read_text()
    results = {}
    for name, old, new in MUTANTS:
        if source.count(old) != 1:
            raise ValueError(f'{name}: edit must match exactly once')
        root = WORK / f'mut_{name}' / 'root.pruv'
        root.parent.mkdir(exist_ok=True)
        root.write_text(source.replace(old, new))
        # Use the oracle to kill these mutations even when a proof could reject them.
        try:
            exe = build(driver, 'rust', root.parent.name, root, no_verify=True)
            differences = compare(exe, case_path, cases, expected, lanes=(1,))
            results[name] = 'killed' if differences else 'survived'
            print(f'{name}: {results[name]} ({len(differences)} differences)')
        except RuntimeError as error:
            results[name] = 'error'
            print(f'{name}: {error}')
    (WORK / 'mutants.json').write_text(json.dumps(results, indent=2) + '\n')
    return any(result != 'killed' for result in results.values())


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--only', choices=['cases', 'mutants', 'perf'])
    parser.add_argument('--lair-copy', type=Path)
    parser.add_argument('--cells', default='M,L')
    parser.add_argument('--rounds', type=int, default=11)
    parser.add_argument('--seed', type=int, default=1)
    parser.add_argument('--random', type=int, default=3000)
    parser.add_argument('--no-verify', action='store_true')
    args = parser.parse_args()
    cells = args.cells.split(',')
    if args.rounds < 1 or args.random < 0 or any(cell not in ('M', 'L') for cell in cells):
        parser.error('expected positive rounds, nonnegative random count, and cells M,L')

    WORK.mkdir(exist_ok=True)
    names = re.compile(r'^(?:pub )?fn (\w+)', re.M)
    if names.findall(ROOT.read_text()) != names.findall(HAND.read_text()):
        raise RuntimeError('hand and Pruv function names differ')
    if args.only != 'perf':
        cases = gen_cases(args.seed, args.random)
        case_path = WORK / 'cases.txt'
        case_path.write_text('\n'.join(cases) + '\n', encoding='utf-8')
        expected = run(['node', HERE / 'judge.mjs', lair_copy(args.lair_copy), case_path])
        if len(expected) != len(cases):
            raise RuntimeError(f'oracle answered {len(expected)} of {len(cases)} cases')
        (WORK / 'expected.txt').write_text('\n'.join(expected) + '\n')
        print(f'Lair {COMMIT}: {len(expected)} oracle answers', flush=True)

    spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
    common = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(common)
    driver, _ = common.configure(WORK)
    failed = False
    if args.only != 'mutants':
        for _, backend in common.PAIRS:
            try:
                exe = build(driver, backend, f'rs_{backend}', no_verify=args.no_verify)
                if args.only != 'perf':
                    differences = compare(exe, case_path, cases, expected)
                    print(f'rs/{backend}: {len(differences)} unexplained differences')
                    for difference in differences[:8]:
                        print(difference)
                    failed |= bool(differences)
                if args.only == 'perf':
                    for cell in cells:
                        for row in run([exe, 'perf', str(args.rounds), cell]):
                            print(backend, row)
            except RuntimeError as error:
                print(f'rs/{backend}: {error}', file=sys.stderr)
                failed = True
    if args.only in (None, 'mutants'):
        failed |= run_mutants(driver, case_path, cases, expected)
    return int(failed)


if __name__ == '__main__':
    sys.exit(main())

