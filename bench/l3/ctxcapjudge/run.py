#!/usr/bin/env python3
"""Compare the context-cap decision ports with Lair 5d1a968f."""
import argparse
from collections import Counter, defaultdict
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
LAIR = Path('/Users/spica4345/Projects/lair')
COMMIT = '5d1a968f'
SOURCES = ('src/backend/context-cap.ts', 'src/shared/context-limits.ts')
BACKENDS = ('rust', 'llvm')

MUTANTS = [
    ('default_off', 'if !has_stored { return auto_compact_default(); }',
     'if !has_stored { return -1; }'),
    ('exclusive_cap', 'if tokens >= context_cap_tokens() { return 2; }',
     'if tokens > context_cap_tokens() { return 2; }'),
    ('skip_last_execution', 'if has_exec[i] != 0 { return i; }',
     'if has_exec[i] != 0 && i + 1 < len(has_exec) { return i; }'),
    ('ignore_slot', 'if has_exec[i] != 0 && same_slot[i] != 0 && has_max[i] != 0',
     'if has_exec[i] != 0 && has_max[i] != 0'),
    ('ignore_failed_auto', 'return string_eq(vec_get::<String>(after_ids, i), turn) || auto_failed[i] != 0;',
     'return string_eq(vec_get::<String>(after_ids, i), turn);'),
    ('ignore_completed_record', 'if string_eq(vec_get::<String>(rec_after, i), turn) && rec_completed[i] != 0 { return false; }',
     'if string_eq(vec_get::<String>(rec_after, i), turn) && rec_completed[i] == 0 { return false; }'),
    ('drain_active', 'if started && !active { return 1; }', 'if started { return 1; }'),
]


def driver(work):
    path = HERE.parent / 'supervisor' / 'common.py'
    spec = importlib.util.spec_from_file_location('ctxcapjudge_common', path)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    tools, _ = module.configure(work)
    return tools


def fixtures(args, work):
    lair = args.lair_copy
    if lair is None and (HERE / 'lair-copy').is_dir():
        lair = HERE / 'lair-copy'
    if lair is None:
        lair = work / 'lair'
        for name in SOURCES:
            path = lair / name
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_bytes(subprocess.check_output(['git', '-C', str(LAIR), 'show', f'{COMMIT}:{name}']))
    result = subprocess.check_output(
        ['node', str(HERE / 'judge.mjs'), str(lair), str(args.seed), str(args.random)],
        timeout=120,
    )
    return json.loads(result)


def build(tools, backend, source, out):
    out.mkdir()
    manifest = source.parent / 'pruv.json'
    result = tools.compile_pruv('rs', str(source), str(out), backend, ['--manifest', str(manifest)])
    if result['rc']:
        return None, result
    link = []
    cfg = []
    if backend == 'llvm':
        link, error = tools.build_llvm_objects(result['ll'], 'ctxcapjudge', str(out))
        if error:
            raise RuntimeError(error)
        cfg = ['--cfg', 'llvm_backend']
    harness = out / 'main.rs'
    harness.write_text(
        (HERE / 'harness.rs').read_text()
        .replace('@SOL@', result['rs']).replace('@HAND@', str(HERE / 'hand' / 'ctxcapjudge.rs'))
    )
    binary = out / 'runner'
    subprocess.run([tools.RUSTC, '-O', '--edition', '2021', *cfg, str(harness),
                    '-o', str(binary), *link], check=True, timeout=120)
    return binary, None


def answers(binary, payload, expected):
    process = subprocess.run([binary, 'cases'], input=payload, text=True, capture_output=True, timeout=120)
    if process.returncode:
        raise RuntimeError(f'runner exit {process.returncode}: {process.stderr}')
    rows = [row.split('|') for row in process.stdout.splitlines()]
    if len(rows) != expected or any(len(row) != 2 for row in rows):
        raise RuntimeError(f'invalid runner output ({len(rows)} rows for {expected} fixtures)')
    return rows


def compare(rows, cases, lane):
    return [(i, case['input'][:120], case['expected'][:120], row[lane][:120])
            for i, (case, row) in enumerate(zip(cases, rows))
            if case['expected'] != row[lane]]


def describe(error):
    return error['errors'] or error['stderr'] or f"exit {error['rc']}"


def cases_run(tools, work, cases, payload):
    failed = False
    kd = Counter(case['difference'] for case in cases if case['difference'])
    print(f'Lair {COMMIT}: {len(cases)} fixtures, spec differences {dict(kd)}', flush=True)
    print('Fixtures by entry:', dict(Counter(case['input'].split()[0] for case in cases)), flush=True)
    for backend in BACKENDS:
        try:
            binary, error = build(tools, backend, HERE / 'root.pruv', work / backend)
            if error:
                raise RuntimeError(describe(error))
            rows = answers(binary, payload, len(cases))
            for lane, name in enumerate(('hand', 'Pruv')):
                bad = compare(rows, cases, lane)
                print(f'rs/{backend} {name}: {len(cases)-len(bad)} passed, {len(bad)} failed', flush=True)
                for diff in bad[:5]:
                    print('  fixture, input, expected, actual:', diff)
                failed |= bool(bad)
        except (RuntimeError, subprocess.SubprocessError) as error:
            print(f'rs/{backend}: ERROR {error}', flush=True)
            failed = True
    return failed


def mutants_run(tools, work, cases, payload):
    failed = False
    for backend in BACKENDS:
        directory = work / f'mutants_{backend}'
        directory.mkdir()
        failed |= mutants_backend(tools, backend, directory, cases, payload)
    return failed


def mutants_backend(tools, backend, work, cases, payload):
    original = (HERE / 'root.pruv').read_text()
    killed = 0
    for name, old, new in MUTANTS:
        directory = work / name
        directory.mkdir()
        source = directory / 'root.pruv'
        if original.count(old) != 1:
            print(f'rs/{backend} {name}: ERROR mutation site is ambiguous or missing', flush=True)
            continue
        source.write_text(original.replace(old, new))
        (directory / 'pruv.json').write_bytes((HERE / 'pruv.json').read_bytes())
        try:
            binary, error = build(tools, backend, source, directory / 'build')
            if error:
                codes = error['errors']
                if codes and all(item.get('stage') == 'verify' for item in codes):
                    status = f"killed by proof ({codes[0]['code']})"
                    killed += 1
                else:
                    status = f'ERROR {describe(error)}'
            else:
                bad = compare(answers(binary, payload, len(cases)), cases, 1)
                status = f'killed by judge ({len(bad)} fixtures)' if bad else 'SURVIVED'
                killed += bool(bad)
        except (RuntimeError, subprocess.SubprocessError) as error:
            status = f'ERROR {error}'
        print(f'{name}: {status}', flush=True)
    print(f'rs/{backend}: {killed} killed, {len(MUTANTS)-killed} failed', flush=True)
    return killed != len(MUTANTS)


def perf_run(tools, work, rounds):
    failed = False
    for backend in BACKENDS:
        try:
            binary, error = build(tools, backend, HERE / 'root.pruv', work / f'perf_{backend}')
            if error:
                raise RuntimeError(describe(error))
            stdout = subprocess.check_output([binary, 'perf', str(rounds)], text=True, timeout=600)
            times = defaultdict(list)
            for row in stdout.splitlines():
                _, lane, cell, ns = row.split()
                times[lane, cell].append(int(ns))
            for cell, count in (
                ('compacted_already', 100000), ('cap_fast_reject', 10000), ('context_level', 1000000),
            ):
                hand = statistics.median(times['hand', cell])
                pruv = statistics.median(times['pruv', cell])
                print(f'smoke only, owed to REMEAS-n | rs/{backend} {cell} n={count} median ns: hand {hand:g}, Pruv {pruv:g}, ratio {pruv / hand:.3f}')
        except (RuntimeError, subprocess.SubprocessError) as error:
            print(f'rs/{backend}: ERROR {error}', flush=True)
            failed = True
    return failed


def main():
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument('--only', choices=('cases', 'mutants', 'perf'))
    cli.add_argument('--seed', type=int, default=1)
    cli.add_argument('--random', type=int, default=2000)
    cli.add_argument('--rounds', type=int, default=5)
    cli.add_argument('--lair-copy', type=Path, help=f'source tree containing the pinned files at {COMMIT}')
    args = cli.parse_args()
    if args.random < 0 or args.rounds < 1:
        cli.error('random must be nonnegative and rounds must be positive')
    with tempfile.TemporaryDirectory(prefix='run-', dir=HERE) as tmp:
        work = Path(tmp)
        os.environ['TMPDIR'] = str(work)
        tools = driver(work)
        failed = False
        if args.only != 'perf':
            cases = fixtures(args, work)
            payload = ''.join(case['input'] + '\n' for case in cases)
            failed = cases_run(tools, work, cases, payload)
            if args.only != 'cases' and not failed:
                failed |= mutants_run(tools, work, cases, payload)
        if args.only in (None, 'perf'):
            failed |= perf_run(tools, work, args.rounds)
        return int(failed)


if __name__ == '__main__':
    sys.exit(main())
