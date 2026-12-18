#!/usr/bin/env python3
"""Compare the settings-topic ports with Lair 85998d42."""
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
LAIR = Path(os.environ.get('LAIR_REPO', str(Path.home() / 'Projects/lair')))
COMMIT = '85998d42'
SOURCES = ('src/logic/settings-topics.ts', 'src/shared/settings-topics.ts')
BACKENDS = ('rust', 'llvm')
MUTANTS = (
    ('skip_first_turn', 'let mut index: i64 = 0;', 'let mut index: i64 = len(turn_ids);'),
    ('pending_is_done', 'if state == 0 { return false; }', 'if state == 0 { return true; }'),
    ('ignore_stored', 'if has_stored && string_eq(stored_turn_id, last_id) { return stored_show; }',
     'if false { return stored_show; }'),
    ('hide_current', 'flag(current == topic)', 'flag(false)'),
)


def driver(work):
    spec = importlib.util.spec_from_file_location('settopics_common', HERE.parent / 'supervisor/common.py')
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    tools, _ = module.configure(work)
    return tools


def fixtures(args, work):
    tree = args.lair_copy
    if tree is None:
        tree = HERE / 'lair-copy'
        if not tree.is_dir():
            tree = work / 'oracle'
            for name in SOURCES:
                path = tree / name
                path.parent.mkdir(parents=True, exist_ok=True)
                path.write_bytes(subprocess.check_output(
                    ['git', '-C', LAIR, 'show', f'{COMMIT}:{name}'], timeout=30))
    raw = subprocess.check_output(
        ['node', HERE / 'judge.mjs', tree, str(args.seed), str(args.random)], timeout=120)
    return json.loads(raw)


def build(tools, backend, source, out):
    out.mkdir()
    result = tools.compile_pruv('rs', str(source), str(out), backend,
                                ['--manifest', str(source.with_name('pruv.json'))])
    if result['rc']:
        return None, result
    link = []
    if backend == 'llvm':
        link, error = tools.build_llvm_objects(result['ll'], 'settopics', str(out))
        if error:
            raise RuntimeError(error)
    harness = out / 'main.rs'
    harness.write_text((HERE / 'harness.rs').read_text()
                       .replace('@SOL@', result['rs'])
                       .replace('@HAND@', str(HERE / 'hand/settopics.rs')))
    binary = out / 'runner'
    subprocess.run([tools.RUSTC, '-O', '--edition', '2021', harness, '-o', binary, *link],
                   check=True, timeout=120)
    return binary, None


def describe(error):
    return error['errors'] or error['stderr'] or f"exit {error['rc']}"


def check(binary, cases):
    payload = ''.join(case['input'] + '\n' for case in cases)
    process = subprocess.run([binary, 'cases'], input=payload, text=True, capture_output=True, timeout=120)
    if process.returncode:
        raise RuntimeError(f'runner exit {process.returncode}: {process.stderr}')
    rows = [line.split('|') for line in process.stdout.splitlines()]
    if len(rows) != len(cases) or any(len(row) != 2 for row in rows):
        raise RuntimeError(f'invalid runner output ({len(rows)} rows for {len(cases)} cases)')
    return [
        [(i, case['input'], case['expected'], row[lane])
         for i, (case, row) in enumerate(zip(cases, rows)) if case['expected'] != row[lane]]
        for lane in range(2)
    ]


def baseline(binary, cases, backend):
    failed = False
    for name, bad in zip(('hand', 'Pruv'), check(binary, cases)):
        print(f'rs/{backend} {name}: {len(cases) - len(bad)} passed, {len(bad)} failed', flush=True)
        for mismatch in bad[:5]:
            print('  case index, input, expected, actual:', mismatch)
        failed |= bool(bad)
    return failed


def mutants(tools, backend, work, cases):
    root = HERE / 'root.pruv'
    original = root.read_text()
    killed = 0
    for name, old, new in MUTANTS:
        directory = work / f'{backend}-{name}'
        directory.mkdir()
        (directory / 'pruv.json').write_bytes(root.with_name('pruv.json').read_bytes())
        assert original.count(old) == 1, f'{name}: missing or ambiguous mutation site'
        source = directory / root.name
        source.write_text(original.replace(old, new))
        try:
            binary, error = build(tools, backend, source, directory / 'build')
            if error:
                errors = error['errors']
                if errors and all(e.get('stage') == 'verify' and e.get('code') not in ('verify_unknown', 'verify_resource_limit', 'verify_timeout')
                                  for e in errors):
                    status = f"killed by proof ({errors[0]['code']})"
                    killed += 1
                else:
                    status = f'ERROR {describe(error)}'
            else:
                hand_bad, pruv_bad = check(binary, cases)
                if hand_bad:
                    raise RuntimeError('hand result changed during mutant run')
                status = f'killed by judge ({len(pruv_bad)} cases)' if pruv_bad else 'SURVIVED'
                killed += bool(pruv_bad)
        except (RuntimeError, OSError, subprocess.SubprocessError) as error:
            status = f'ERROR {error}'
        print(f'rs/{backend} {name}: {status}', flush=True)
    print(f'rs/{backend}: {killed}/{len(MUTANTS)} mutants killed', flush=True)
    return killed != len(MUTANTS)


def perf(binary, backend, rounds):
    output = subprocess.check_output([binary, 'perf', str(rounds)], text=True, timeout=120)
    times = defaultdict(list)
    for row in output.splitlines():
        _, lane, cell, ns = row.split()
        times[lane, cell].append(int(ns))
    for cell, size in (('topic_of_turn', 'L: 100,000 turns × 10'),
                       ('topic_done', 'M: 10,000 proposals × 10'),
                       ('view', 'M: short conversation × 10,000')):
        hand = statistics.median(times['hand', cell])
        pruv = statistics.median(times['pruv', cell])
        print(f'smoke only, owed to REMEAS-n | rs/{backend} {cell} ({size}) '
              f'median ns: hand {hand:g}, Pruv {pruv:g}, ratio {pruv / hand:.3f}', flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--only', choices=('cases', 'mutants', 'perf'))
    parser.add_argument('--seed', type=int, default=1)
    parser.add_argument('--random', type=int, default=1000)
    parser.add_argument('--rounds', type=int, default=3)
    parser.add_argument('--lair-copy', type=Path, help=f'source tree containing the pinned files at {COMMIT}')
    args = parser.parse_args()
    if args.random < 0 or args.rounds < 1:
        parser.error('random must be nonnegative and rounds positive')
    failed = False
    with tempfile.TemporaryDirectory(prefix='run-', dir=HERE) as tmp:
        work = Path(tmp)
        os.environ['TMPDIR'] = tmp
        try:
            cases = fixtures(args, work) if args.only != 'perf' else None
            tools = driver(work)
        except (RuntimeError, OSError, subprocess.SubprocessError) as error:
            print(f'ERROR {error}', file=sys.stderr)
            return 1
        if cases is not None:
            print(f'Lair {COMMIT}: {len(cases)} cases by entry '
                  f'{dict(Counter(case["input"].split()[0] for case in cases))}', flush=True)
        for backend in BACKENDS:
            try:
                binary, error = build(tools, backend, HERE / 'root.pruv', work / backend)
                if error:
                    raise RuntimeError(describe(error))
                if cases is not None:
                    bad = baseline(binary, cases, backend)
                    failed |= bad
                    if not bad and args.only != 'cases':
                        failed |= mutants(tools, backend, work, cases)
                if args.only in (None, 'perf'):
                    perf(binary, backend, args.rounds)
            except (RuntimeError, OSError, subprocess.SubprocessError) as error:
                print(f'rs/{backend}: ERROR {error}', flush=True)
                failed = True
    return int(failed)


if __name__ == '__main__':
    sys.exit(main())
