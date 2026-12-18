#!/usr/bin/env python3
"""Check the compaction decision ports against Lair 5d1a968f."""
import argparse
from collections import defaultdict
import importlib.util
import json
import os
from pathlib import Path
import shutil
from statistics import median
import subprocess
import sys
import tempfile

sys.dont_write_bytecode = True
HERE = Path(__file__).resolve().parent
SOURCE = Path('src/backend/store-compactions.ts')
BACKENDS = ('rust', 'llvm')
CELLS = ('drop_append', 'insert_middle', 'swap', 'migrate')

MUTANTS = (
    ('ignore_conflict', ' || !string_eq(vec_get::<String>(texts, first), vec_get::<String>(texts, i))', ''),
    ('duplicate_insert', '          kind = 1;', '          kind = 0;'),
    ('group_max_floor', 'let mut max_seq: i64 = -1;', 'let mut max_seq: i64 = 0;'),
    ('keep_early_duplicates', 'if at == i {', 'if at >= i {'),
    ('ignore_new_before_old', 'if saw_new {', 'if false {'),
    ('skip_retained', 'while cursor < k && !map_contains', 'while cursor < k && map_contains'),
    ('forget_increment', 'new_max = new_max + 1;', 'new_max = new_max + 0;'),
    ('delete_retained', 'if !map_contains::<String, i64>(last, vec_get::<String>(known_ids, i))',
     'if map_contains::<String, i64>(last, vec_get::<String>(known_ids, i))'),
)


def driver(work):
    path = HERE.parent / 'supervisor' / 'common.py'
    spec = importlib.util.spec_from_file_location('compseqplan_common', path)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    tools, _ = module.configure(work)
    return tools


def fixtures(args, work):
    lair = args.lair_copy
    if lair is None:
        lair = work / 'lair'
        path = lair / SOURCE
        path.parent.mkdir(parents=True)
        path.write_bytes(subprocess.check_output(
            ['git', '-C', str(Path.home() / 'Projects/lair'), 'show', f'5d1a968f:{SOURCE}'],
            timeout=120))
    node = os.environ.get('REQ_NODE') or shutil.which('node') or '/opt/homebrew/bin/node'
    return json.loads(subprocess.check_output(
        [node, HERE / 'judge.mjs', lair, str(args.seed), str(args.random)], timeout=120))


def build(tools, backend, source, out):
    out.mkdir()
    result = tools.compile_pruv('rs', str(source), str(out), backend,
                                ['--manifest', str(source.with_name('pruv.json'))])
    if result['rc']:
        return None, result
    link = []
    cfg = []
    if backend == 'llvm':
        link, error = tools.build_llvm_objects(result['ll'], 'compseqplan', str(out))
        if error:
            raise RuntimeError(error)
        cfg = ['--cfg', 'llvm_backend']
    harness = out / 'main.rs'
    harness.write_text((HERE / 'harness.rs').read_text()
                       .replace('@SOL@', result['rs'])
                       .replace('@HAND@', str(HERE / 'hand/compseqplan.rs')))
    binary = out / 'runner'
    subprocess.run([tools.RUSTC, '-O', '--edition', '2021', *cfg, harness,
                    '-o', binary, *link], check=True, timeout=120)
    return binary, None


def describe(error):
    return error['errors'] or error['stderr'] or f"exit {error['rc']}"


def answers(binary, payload, count):
    run = subprocess.run([binary, 'cases'], input=payload, text=True, capture_output=True, timeout=120)
    if run.returncode:
        raise RuntimeError(f'runner exit {run.returncode}: {run.stderr}')
    rows = [line.split('|') for line in run.stdout.splitlines()]
    if len(rows) != count or any(len(row) != 2 for row in rows):
        raise RuntimeError(f'invalid runner output ({len(rows)} rows for {count} fixtures)')
    return rows


def differences(rows, cases, lane):
    return [(case['input'], case['expected'], row[lane])
            for case, row in zip(cases, rows) if case['expected'] != row[lane]]


def cases_run(tools, work, cases, payload):
    failed = False
    print(f'Lair 5d1a968f: {len(cases)} fixtures', flush=True)
    for backend in BACKENDS:
        try:
            binary, error = build(tools, backend, HERE / 'root.pruv', work / backend)
            if error:
                raise RuntimeError(describe(error))
            rows = answers(binary, payload, len(cases))
            for lane, name in enumerate(('hand', 'Pruv')):
                bad = differences(rows, cases, lane)
                print(f'rs/{backend} {name}: {len(cases) - len(bad)} passed, {len(bad)} failed', flush=True)
                for diff in bad[:5]:
                    print('  input, expected, actual', diff)
                failed |= bool(bad)
        except (RuntimeError, OSError, subprocess.SubprocessError) as error:
            print(f'rs/{backend}: ERROR {error}', flush=True)
            failed = True
    return failed


def mutants_run(tools, work, cases, payload):
    original = (HERE / 'root.pruv').read_text()
    killed = 0
    for name, old, new in MUTANTS:
        if original.count(old) != 1:
            print(f'{name}: ERROR mutation site is ambiguous or missing', flush=True)
            continue
        folder = work / name
        folder.mkdir()
        source = folder / 'root.pruv'
        source.write_text(original.replace(old, new, 1))
        shutil.copyfile(HERE / 'pruv.json', folder / 'pruv.json')
        try:
            binary, error = build(tools, 'rust', source, folder / 'build')
            if error:
                diagnostics = error['errors']
                if diagnostics and all(item.get('stage') == 'verify' and item.get('code') not in ('verify_unknown', 'verify_resource_limit', 'verify_timeout')
                                       for item in diagnostics):
                    status = f"killed by proof ({diagnostics[0]['code']})"
                    killed += 1
                else:
                    status = f'ERROR {describe(error)}'
            else:
                bad = differences(answers(binary, payload, len(cases)), cases, 1)
                status = f'killed by judge ({len(bad)} fixtures)' if bad else 'SURVIVED'
                killed += bool(bad)
        except (RuntimeError, OSError, subprocess.SubprocessError) as error:
            status = f'ERROR {error}'
        print(f'{name}: {status}', flush=True)
    print(f'{killed} killed, {len(MUTANTS) - killed} failed', flush=True)
    return killed != len(MUTANTS)


def perf_run(tools, work, rounds, size):
    failed = False
    for backend in BACKENDS:
        try:
            binary, error = build(tools, backend, HERE / 'root.pruv', work / f'perf_{backend}')
            if error:
                raise RuntimeError(describe(error))
            rows = subprocess.check_output([binary, 'perf', str(rounds), str(size)], text=True, timeout=600)
            times = defaultdict(list)
            for row in rows.splitlines():
                _, lane, cell, ns = row.split()
                times[lane, cell].append(int(ns))
            for cell in CELLS:
                hand, pruv = (median(times[lane, cell]) for lane in ('hand', 'pruv'))
                print(f'rs/{backend} {cell} median ns: hand {hand:g}, Pruv {pruv:g}')
        except (RuntimeError, ValueError, OSError, subprocess.SubprocessError) as error:
            print(f'rs/{backend}: ERROR {error}', flush=True)
            failed = True
    return failed


def main():
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument('--only', choices=('cases', 'mutants', 'perf'))
    cli.add_argument('--lair-copy', type=Path, help='tree containing src/backend/store-compactions.ts at 5d1a968f')
    cli.add_argument('--random', type=int, default=2000, help='random fixtures per entry')
    cli.add_argument('--seed', type=int, default=1)
    cli.add_argument('--rounds', type=int, default=5)
    cli.add_argument('--size', type=int, default=32, help='perf payload width in bytes, not row count')
    args = cli.parse_args()
    if args.random < 0 or args.rounds < 1 or args.size < 1:
        cli.error('random must be nonnegative, rounds and size must be positive')

    with tempfile.TemporaryDirectory(prefix='run-', dir=HERE) as tmp:
        work = Path(tmp)
        tools = driver(work)
        failed = False
        if args.only != 'perf':
            cases = fixtures(args, work)
            payload = ''.join(case['input'] + '\n' for case in cases)
            if args.only != 'mutants':
                failed |= cases_run(tools, work, cases, payload)
            if args.only != 'cases':
                failed |= mutants_run(tools, work, cases, payload)
        if args.only in (None, 'perf'):
            failed |= perf_run(tools, work, args.rounds, args.size)
        return int(failed)


if __name__ == '__main__':
    sys.exit(main())
