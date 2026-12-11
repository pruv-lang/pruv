"""Check Lair fc7754176 against hand Rust and both verified Pruv backends."""

import argparse
import importlib.util
from collections import Counter
from pathlib import Path
import subprocess
import sys
from tempfile import TemporaryDirectory

LAIR_COMMIT = 'fc7754176'
# Paths for external oracle-copy tools. Actual assertions live in judge.mjs.
ORACLE_FILES = (
    'src/backend/attachment-pick.ts',
    'src/backend/requests/common.ts',
    'src/shared/i18n/wire.ts',
)
HERE = Path(__file__).resolve().parent
sys.dont_write_bytecode = True


def run(command, **kwargs):
    return subprocess.run(command, check=True, text=True, timeout=300, **kwargs)


def checked(lane, name, lines, expected, labels, operations=None):
    if len(lines) != len(expected):
        raise ValueError(f'{lane} {name}: expected {len(expected)} rows, got {len(lines)}')
    counts = Counter()
    for row, (got, want, label) in enumerate(zip(lines, expected, labels)):
        if got != want:
            raise ValueError(f'{lane} {name} {label}: expected {want}, got {got}')
        if operations is None or operations[row] == 'P':
            counts['seeded' if label.startswith('seed-') else 'fixed'] += 1
    print(f'{lane} {name}: {counts["fixed"]} fixed + {counts["seeded"]} seeded compared, '
          f'{len(lines) - sum(counts.values())} excluded', flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--lair-copy', type=Path)
    parser.add_argument('--seed', type=int, default=223)
    parser.add_argument('--random', type=int, default=20000)
    parser.add_argument('--backend', choices=('both', 'rust', 'llvm', 'hand'), default='both')
    args = parser.parse_args()
    if args.random < 0:
        parser.error('--random must be nonnegative')

    spec = importlib.util.spec_from_file_location('common', HERE.parent / 'supervisor/common.py')
    common = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(common)
    with TemporaryDirectory(prefix='aeq_') as tmp:
        work = Path(tmp)
        judge = HERE / 'judge.mjs'
        run(['node', judge, work, str(args.lair_copy.resolve()) if args.lair_copy else '',
             str(args.seed), str(args.random)])
        cases = work / 'cases.txt'
        operations = [line[0] for line in cases.read_text().splitlines()]
        expected = (work / 'expected.txt').read_text().splitlines()
        auxiliary = (work / 'auxiliary.txt').read_text().splitlines()
        labels = (work / 'labels.txt').read_text().splitlines()
        assert len(labels) == len(expected) == len(auxiliary) == len(operations)
        print(f'fixture operations: {dict(Counter(operations))}', flush=True)

        driver, _ = common.configure(work)
        template = (HERE / 'harness.rs').read_text().replace('@HAND@', str(HERE / 'hand/attachpick.rs'))
        backends = ('rust', 'llvm') if args.backend == 'both' else (args.backend,)
        for lane in ('hand', *(backend for backend in backends if backend != 'hand')):
            out = work / lane
            out.mkdir()
            if lane == 'hand':
                bindings, extra, cfg = 'hand.rs', [], ['--cfg', 'hand_only']
            else:
                comp = driver.compile_pruv('rs', str(HERE / 'root.pruv'), str(out), lane,
                                           ['--manifest', str(HERE / 'pruv.json')])
                if comp['rc']:
                    raise RuntimeError(f'{lane}: {comp["errors"] or comp["stderr"]}')
                bindings, extra, cfg = comp['rs'], [], []
                if comp['ll']:
                    extra, error = driver.build_llvm_objects(comp['ll'], 'attachpick', str(out))
                    if error:
                        raise RuntimeError(error)
                print(f'rs/{lane}: release compiler accepted proofs', flush=True)
            entry = out / 'main.rs'
            entry.write_text(template.replace('@SOL@', bindings))
            exe = out / 'attachpick'
            run([driver.RUSTC, '--edition', '2021', '-O', *cfg, entry, '-o', exe, *extra],
                stderr=subprocess.PIPE)
            rows = run([exe, cases], stdout=subprocess.PIPE).stdout.splitlines()
            answers, aux = map(list, zip(*(row.split('\t') for row in rows)))
            oracle = expected if lane == 'hand' else [
                result if op == 'P' else '-' for op, result in zip(operations, expected)
            ]
            checked(lane, 'full', answers, oracle, labels, None if lane == 'hand' else operations)
            checked(lane, 'validation and in-list lookup', aux, auxiliary, labels,
                    ['P' if op != 'P' else '-' for op in operations])


if __name__ == '__main__':
    try:
        main()
    except subprocess.CalledProcessError as error:
        sys.exit(error.stderr or str(error))
