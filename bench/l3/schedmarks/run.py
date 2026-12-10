#!/usr/bin/env python3
"""Build and judge the schedule-marks ports against Lair 2572645e."""
import argparse
from collections import defaultdict
import importlib.util
import json
import os
from pathlib import Path
import statistics
import subprocess
import sys
import tempfile

sys.dont_write_bytecode = True
HERE = Path(__file__).resolve().parent
LAIR = Path(os.environ.get('LAIR_REPO', str(Path.home() / 'Projects/lair')))
COMMIT = '2572645e'
SOURCE = 'src/logic/schedule-marks.ts'
BACKENDS = ('rust', 'llvm')
MUTANTS = [
    ('ignore_done', 'if done || chat_none {', 'if chat_none {'),
    ('ignore_same', 'if has_same && same_alive {', 'if false {'),
    ('nonbinary_alive', 'if run_alive[i] == 1 {', 'if run_alive[i] != 0 {'),
    ('all_new', 'if has_same && picked_equals_same { return 0; }',
     'if has_same && picked_equals_same { return 1; }'),
    ('include_empty', 'flags[i] != skip_flag && !empty(vec_get::<String>(ids, i))',
     'flags[i] != skip_flag'),
    ('keep_duplicates', 'if !seen_in_group(seen, vec_get::<String>(schedule_ids, member), group) {',
     'if true {'),
]


def driver(work):
    path = HERE.parent / 'supervisor' / 'common.py'
    spec = importlib.util.spec_from_file_location('schedmarks_common', path)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    tools, _ = module.configure(work)
    return tools


def fixture_source(args, work):
    copy = args.lair_copy
    if copy is None and (HERE / 'lair-copy').is_dir():
        copy = HERE / 'lair-copy'
    if copy is not None:
        return copy.resolve() / SOURCE
    path = work / 'schedule-marks.ts'
    path.write_bytes(subprocess.check_output(['git', '-C', str(LAIR), 'show', f'{COMMIT}:{SOURCE}']))
    return path


def build(tools, backend, source, out):
    out.mkdir()
    compiled = tools.compile_pruv('rs', str(source), str(out), backend,
                                  ['--manifest', str(source.with_name('pruv.json'))])
    if compiled['rc']:
        return None, compiled
    link = []
    if backend == 'llvm':
        link, error = tools.build_llvm_objects(compiled['ll'], 'schedmarks', str(out))
        if error:
            raise RuntimeError(error)
    harness = out / 'main.rs'
    harness.write_text((HERE / 'harness.rs').read_text()
                       .replace('@SOL@', compiled['rs'])
                       .replace('@HAND@', str(HERE / 'hand' / 'schedmarks.rs')))
    binary = out / 'runner'
    subprocess.run([tools.RUSTC, '-O', '--edition', '2021', harness, '-o', binary, *link],
                   check=True, timeout=120)
    return binary, None


def judge(binary, lane, source, args):
    result = subprocess.run(['node', HERE / 'judge.mjs', source, str(args.seed), str(args.random),
                             binary, lane], text=True, capture_output=True, timeout=180)
    if result.returncode:
        raise RuntimeError(result.stderr or f'judge exited {result.returncode}')
    if result.stderr:
        print(result.stderr.rstrip(), file=sys.stderr)
    return json.loads(result.stdout)


def describe(error):
    return error['errors'] or error['stderr'] or f"exit {error['rc']}"


def mutants(tools, backend, work, fixture, args):
    original = (HERE / 'root.pruv').read_text()
    killed = 0
    for name, old, new in MUTANTS:
        try:
            if original.count(old) != 1:
                raise RuntimeError('mutation site is missing or ambiguous')
            directory = work / name
            directory.mkdir()
            source = directory / 'root.pruv'
            source.write_text(original.replace(old, new))
            (directory / 'pruv.json').write_bytes((HERE / 'pruv.json').read_bytes())
            binary, error = build(tools, backend, source, directory / 'build')
            if error:
                codes = error['errors']
                if codes and all(item.get('stage') == 'verify' for item in codes):
                    killed += 1
                    status = f"killed by proof ({codes[0]['code']})"
                else:
                    status = f'ERROR {describe(error)}'
            else:
                differences = judge(binary, 'pruv', fixture, args)['differences']
                killed += bool(differences)
                status = f'killed by judge ({differences} differences)' if differences else 'SURVIVED'
        except (RuntimeError, subprocess.SubprocessError) as error:
            status = f'ERROR {error}'
        print(f'rs/{backend} {name}: {status}', flush=True)
    print(f'rs/{backend} mutants: {killed}/{len(MUTANTS)} killed', flush=True)
    return killed != len(MUTANTS)


def perf(binary, backend, rounds):
    data = subprocess.check_output([binary, 'perf', str(rounds)], text=True, timeout=180)
    times = defaultdict(list)
    for row in data.splitlines():
        lane, cell, ns = row.split()
        times[lane, cell].append(int(ns))
    for cell in ('group_marks', 'group_linked', 'pick'):
        hand = times['hand', cell]
        pruv = times['pruv', cell]
        if len(hand) != rounds or len(pruv) != rounds:
            raise RuntimeError(f'incomplete smoke rounds for {cell}')
        h, p = statistics.median(hand), statistics.median(pruv)
        print(f'rs/{backend} {cell} median ms: hand {h / 1e6:.3f}, Pruv {p / 1e6:.3f}, ratio {p / h:.3f}',
              flush=True)


def main():
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument('--only', choices=('cases', 'mutants', 'perf'))
    cli.add_argument('--seed', type=int, default=1)
    cli.add_argument('--random', type=int, default=2000)
    cli.add_argument('--rounds', type=int, default=5)
    cli.add_argument('--lair-copy', type=Path, help=f'source tree containing the pinned file at {COMMIT}')
    args = cli.parse_args()
    if args.random < 0 or args.rounds < 1:
        cli.error('random must be nonnegative and rounds must be positive')
    failed = False
    with tempfile.TemporaryDirectory(prefix='run-', dir=HERE) as tmp:
        work = Path(tmp)
        tools = driver(work)
        fixture = fixture_source(args, work) if args.only != 'perf' else None
        for backend in BACKENDS:
            try:
                binary, error = build(tools, backend, HERE / 'root.pruv', work / backend)
                if error:
                    raise RuntimeError(describe(error))
                if args.only != 'perf':
                    for lane in ('hand', 'pruv'):
                        result = judge(binary, lane, fixture, args)
                        failed |= bool(result['differences'])
                        print(f'rs/{backend} {lane} Lair {COMMIT}: {result}', flush=True)
                if args.only in (None, 'mutants'):
                    failed |= mutants(tools, backend, work / backend, fixture, args)
                if args.only in (None, 'perf'):
                    perf(binary, backend, args.rounds)
            except (RuntimeError, subprocess.SubprocessError) as error:
                print(f'rs/{backend}: ERROR {error}', flush=True)
                failed = True
    return int(failed)


if __name__ == '__main__':
    sys.exit(main())
