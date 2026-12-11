"""Check Lair fc7754176 against hand Rust and both verified Pruv backends."""

import argparse
import importlib.util
from pathlib import Path
import shutil
from statistics import median
import subprocess
import sys
from tempfile import TemporaryDirectory

LAIR_COMMIT = 'fc7754176'
# Paths for external oracle-copy tools. Actual assertions live in judge.mjs.
ORACLE_FILES = (
    'src/backend/source-budget.ts',
    'src/logic/records.ts',
    'src/shared/i18n/wire.ts',
)
HERE = Path(__file__).resolve().parent
sys.dont_write_bytecode = True


def run(command, **kwargs):
    return subprocess.run(command, check=True, text=True, timeout=300, **kwargs)


def measure(work, executables, labels, inputs, rounds, calls):
    cells = ('temporary-with-bound-thread', 'interleaved-engine-and-accounts', 'oldest-of-64')
    timer = shutil.which('/usr/bin/time')
    if sys.platform != 'linux' or not timer:
        raise RuntimeError('performance measurements require Linux GNU time')
    rss_file = work / 'rss.txt'
    lanes = ('hand', 'rust', 'llvm')
    for cell in cells:
        case = work / 'perf-case.txt'
        case.write_text(inputs[labels.index(cell)] + '\n')
        samples = {lane: [] for lane in lanes}
        checksums = set()
        for index in range(rounds):
            order = lanes if index % 2 == 0 else tuple(reversed(lanes))
            for lane in order:
                out = run([timer, '-f', '%M', '-o', rss_file, executables[lane], case, str(calls)],
                          stdout=subprocess.PIPE)
                elapsed, allocations, peak, checksum = map(int, out.stdout.strip().split())
                checksums.add(checksum)
                rss_kib = int(rss_file.read_text())
                samples[lane].append((elapsed / calls, allocations, peak, rss_kib))
        if len(checksums) != 1:
            raise ValueError(f'{cell}: performance checksums differ')
        print(f'{cell} K={rounds} calls={calls} (ns/call, allocations/call, peak bytes, RSS KiB)', flush=True)
        for lane, rows in samples.items():
            print(f'  {lane}: {tuple(round(median(column), 3) for column in zip(*rows))} samples={rows}', flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--lair-copy', type=Path)
    parser.add_argument('--seed', type=int, default=224)
    parser.add_argument('--random', type=int, default=20000)
    parser.add_argument('--backend', choices=('both', 'rust', 'llvm', 'hand'), default='both')
    parser.add_argument('--perf', type=int, metavar='K', help='alternate all three lanes for K >= 5 on quiet Linux')
    parser.add_argument('--calls', type=int, default=100000)
    args = parser.parse_args()
    if args.perf is not None and (args.perf < 5 or args.backend != 'both' or args.calls < 1):
        parser.error('--perf needs K >= 5, both backends and positive --calls')
    if args.random < 0:
        parser.error('--random must be nonnegative')

    spec = importlib.util.spec_from_file_location('common', HERE.parent / 'supervisor/common.py')
    common = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(common)
    with TemporaryDirectory(prefix='aer_') as tmp:
        work = Path(tmp)
        judge = HERE / 'judge.mjs'
        run(['node', judge, 'generate', work, str(args.lair_copy.resolve()) if args.lair_copy else '',
             str(args.seed), str(args.random)])
        cases = work / 'cases.txt'
        expected = (work / 'expected.txt').read_text().splitlines()
        labels = (work / 'labels.txt').read_text().splitlines()
        assert len(labels) == len(expected) == len(cases.read_text().splitlines())

        driver, _ = common.configure(work)
        template = (HERE / 'harness.rs').read_text().replace('@HAND@', str(HERE / 'hand/sourcebudget.rs'))
        executables = {}
        backends = ('rust', 'llvm') if args.backend == 'both' else (args.backend,)
        for lane in ('hand', *(backend for backend in backends if backend != 'hand')):
            out = work / lane
            out.mkdir()
            if lane == 'hand':
                bindings, extra, cfg = 'hand.rs', [], ['--cfg', 'hand_only']
            else:
                comp = driver.compile_pruv('rs', str(HERE / 'root.pruv'), str(out), lane,
                                           ['--manifest', str(HERE / 'pruv.json'), '--trust-callers'])
                if comp['rc']:
                    raise RuntimeError(f'{lane}: {comp["errors"] or comp["stderr"]}')
                bindings, extra, cfg = comp['rs'], [], []
                if comp['ll']:
                    extra, error = driver.build_llvm_objects(comp['ll'], 'sourcebudget', str(out))
                    if error:
                        raise RuntimeError(error)
                print(f'rs/{lane}: release compiler accepted proofs (trusted host string lengths)', flush=True)
            entry = out / 'main.rs'
            entry.write_text(template.replace('@SOL@', bindings).replace('mod perf;', f'#[path = "{HERE / "perf.rs"}"]\nmod perf;'))
            exe = out / 'sourcebudget'
            run([driver.RUSTC, '--edition', '2021', '-O', *cfg, entry, '-o', exe, *extra],
                stderr=subprocess.PIPE)
            raw = run([exe, cases], stdout=subprocess.PIPE).stdout
            rows = run(['node', judge, 'render'], input=raw, stdout=subprocess.PIPE).stdout.splitlines()
            if len(rows) != len(expected):
                raise ValueError(f'{lane}: expected {len(expected)} rows, got {len(rows)}')
            for got, want, label in zip(rows, expected, labels):
                if got != want:
                    raise ValueError(f'{lane} {label}: expected {want}, got {got}')
            print(f'{lane} full: {len(expected) - args.random} fixed + {args.random} seeded compared, 0 excluded', flush=True)
            executables[lane] = exe
        if args.perf:
            measure(work, executables, labels, cases.read_text().splitlines(), args.perf, args.calls)


if __name__ == '__main__':
    try:
        main()
    except subprocess.CalledProcessError as error:
        sys.exit(error.stderr or str(error))
