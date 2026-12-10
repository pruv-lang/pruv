#!/usr/bin/env python3
"""Compare the board clip port against the pinned Lair implementation."""
import os
import argparse
from collections import defaultdict
import importlib.util
import json
from pathlib import Path
import statistics
import subprocess
import sys
import tempfile

sys.dont_write_bytecode = True
HERE = Path(__file__).resolve().parent
LAIR = Path(os.environ.get('LAIR_REPO', str(Path.home() / 'Projects/lair')))
COMMIT = '2572645e'
SOURCES = ('src/backend/board-media.ts', 'src/shared/board-video.ts',
           'src/shared/contracts.ts', 'src/shared/schedule-lists.ts')
BACKENDS = ('rust', 'llvm')
MUTANTS = (
    ('duration_limit', 'if ms > 602000.0', 'if ms >= 602000.0'),
    ('jpeg_four_bytes', 'return len(head) >= 3', 'return len(head) >= 4'),
    ('trailing_bytes', 'if first_frame + total + video_bytes != size',
     'if first_frame + total + video_bytes > size'),
    ('wrong_variant', 'if mime == 0 { return 2; }', 'if mime == 0 { return 3; }'),
    ('next_file_version', 'string_push_int(move out, version)',
     'string_push_int(move out, version + 1)'),
)


def driver(work):
    spec = importlib.util.spec_from_file_location(
        'boardclip_common', HERE.parent / 'supervisor' / 'common.py')
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    tools, _ = module.configure(work)
    return tools


def fixtures(work, args):
    lair = args.lair_copy
    if lair is None:
        lair = work / 'lair'
        if not LAIR.is_dir():
            raise RuntimeError(f'{LAIR} is missing. Supply --lair-copy at {COMMIT}.')
        for source in SOURCES:
            target = lair / source
            target.parent.mkdir(parents=True, exist_ok=True)
            target.write_bytes(subprocess.check_output(
                ['git', '-C', LAIR, 'show', f'{COMMIT}:{source}'], timeout=30))
    stdout = subprocess.check_output(
        ['node', HERE / 'judge.mjs', lair, str(args.seed), str(args.random)],
        text=True, timeout=120)
    return json.loads(stdout)


def build(tools, source, target, backend):
    target.mkdir()
    manifest = source.with_name('pruv.json')
    result = tools.compile_pruv('rs', str(source), str(target), backend,
                                ['--manifest', str(manifest)])
    if result['rc']:
        return None, result
    harness = target / 'harness.rs'
    harness.write_text((HERE / 'harness.rs').read_text()
                       .replace('@HAND@', str(HERE / 'hand' / 'boardclip.rs'))
                       .replace('@SOL@', result['rs']))
    args = []
    if backend == 'llvm':
        objects, error = tools.build_llvm_objects(result['ll'], 'boardclip', str(target))
        if error:
            raise RuntimeError(error)
        args = ['--cfg', 'llvm_backend', *objects]
    runner = target / 'runner'
    subprocess.run([tools.RUSTC, '-O', '--edition', '2021', harness, '-o', runner, *args],
                   check=True, timeout=120)
    return runner, None


def runner_output(runner, *args, input=None):
    result = subprocess.run([runner, *args], input=input, text=True,
                            capture_output=True, timeout=180)
    if result.returncode:
        raise RuntimeError(f'runner exit {result.returncode}: {result.stderr}')
    return result.stdout


def case_results(runner, cases):
    payload = ''.join(case['input'] + '\n' for case in cases)
    rows = [row.split('|') for row in runner_output(runner, 'cases', input=payload).splitlines()]
    if len(rows) != len(cases) or any(len(row) != 2 for row in rows):
        raise RuntimeError(f'malformed runner output: {len(rows)} rows for {len(cases)} cases')
    return rows


def differences(cases, rows, lane):
    return [(case['input'], case['expected'], row[lane])
            for case, row in zip(cases, rows) if case['expected'] != row[lane]]


def describe(error):
    return error['errors'] or error['stderr'] or f"exit {error['rc']}"


def mutants(tools, work, cases):
    original = (HERE / 'root.pruv').read_text()
    killed = 0
    for name, before, after in MUTANTS:
        folder = work / name
        folder.mkdir()
        source = folder / 'root.pruv'
        if original.count(before) != 1:
            print(f'{name}: missing or ambiguous mutation site')
            continue
        source.write_text(original.replace(before, after))
        (folder / 'pruv.json').write_bytes((HERE / 'pruv.json').read_bytes())
        try:
            runner, error = build(tools, source, folder / 'build', 'rust')
            if error:
                errors = error['errors']
                if errors and all(item.get('stage') == 'verify' for item in errors):
                    killed += 1
                    print(f"{name}: killed by proof ({errors[0]['code']})")
                else:
                    print(f'{name}: ERROR {describe(error)}')
                continue
            bad = differences(cases, case_results(runner, cases), 1)
            killed += bool(bad)
            print(f'{name}: killed by judge ({len(bad)} cases)' if bad else f'{name}: SURVIVED')
        except (RuntimeError, subprocess.SubprocessError) as error:
            print(f'{name}: ERROR {error}')
    print(f'{killed}/{len(MUTANTS)} mutants killed')
    return killed != len(MUTANTS)


def perf(runner, backend, rounds):
    count = 1_000_000
    samples = defaultdict(list)
    for row in runner_output(runner, 'perf', str(rounds), str(count)).splitlines():
        lane, cell, ns = row.split()
        samples[lane, cell].append(int(ns))
    for cell in ('signatures', 'layout', 'frame_code'):
        hand, pruv = (samples[lane, cell] for lane in ('hand', 'pruv'))
        if len(hand) != rounds or len(pruv) != rounds:
            raise RuntimeError(f'incomplete perf samples for {cell}')
        h, p = statistics.median(hand), statistics.median(pruv)
        print(f'rs/{backend} {cell}: smoke n={count}, hand={h:g} ns, Pruv={p:g} ns, {p/h:.3f}x')


def main():
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument('--only', choices=('cases', 'mutants', 'perf'))
    cli.add_argument('--rounds', type=int, default=5)
    cli.add_argument('--lair-copy', type=Path, help=f'source tree containing the pinned files at {COMMIT}')
    cli.add_argument('--seed', type=int, default=1)
    cli.add_argument('--random', type=int, default=2000)
    args = cli.parse_args()
    if args.rounds < 1 or args.random < 0:
        cli.error('rounds must be positive and random must be nonnegative')
    with tempfile.TemporaryDirectory(prefix='run-', dir=HERE) as folder:
        work = Path(folder)
        tools = driver(work)
        cases = None if args.only == 'perf' else fixtures(work, args)
        failed = False
        if cases is not None:
            print(f'Lair {COMMIT}: {len(cases)} fixtures (seed {args.seed})', flush=True)
        if args.only != 'mutants':
            for backend in BACKENDS:
                try:
                    runner, error = build(tools, HERE / 'root.pruv', work / backend, backend)
                    if error:
                        raise RuntimeError(describe(error))
                    if cases is not None:
                        rows = case_results(runner, cases)
                        for lane, name in enumerate(('hand', 'Pruv')):
                            bad = differences(cases, rows, lane)
                            failed |= bool(bad)
                            print(f'rs/{backend} {name}: {len(cases)-len(bad)} passed, {len(bad)} failed')
                            for diff in bad[:5]:
                                print('  input, expected, actual:', diff)
                    if args.only in (None, 'perf'):
                        perf(runner, backend, args.rounds)
                except (RuntimeError, subprocess.SubprocessError) as error:
                    print(f'rs/{backend}: ERROR {error}', flush=True)
                    failed = True
        if args.only in (None, 'mutants'):
            failed |= mutants(tools, work, cases)
        return int(failed)


if __name__ == '__main__':
    sys.exit(main())
