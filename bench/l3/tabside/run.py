#!/usr/bin/env python3
"""Verify and exercise both tab-side ports against the pinned Lair decisions."""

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
COMMIT = '8bd72631'
SOURCES = ('src/renderer/browser-bridge.ts', 'src/remote/shared.ts')
BACKENDS = ('rust', 'llvm')
MUTANTS = (
    ('prefix', 'move out, "host:");', 'move out, "Host:");'),
    ('short_prefix', 'return len(id) >= 5 && eq_range', 'return len(id) > 5 && eq_range'),
    ('participant_bypass', 'return !participant && sup_remote;', 'return sup_remote;'),
    ('hold_owns_tab', 'let after_tab: bool = tab_side_host(true, new_tab);',
     'let after_tab: bool = tab_side_host(true, new_tab || new_hold);'),
    ('attach_ignores_check', 'if !has_browser || !has_attach_tab || !has_attach_check {',
     'if !has_browser || !has_attach_tab {'),
    ('strip_local', 'if mixed && is_host_tab_id(tab_id) {', 'if is_host_tab_id(tab_id) {'),
    ('web_relay_code', 'if has_web_relay {\n        return 1;', 'if has_web_relay {\n        return 2;'),
    ('empty_clear_local', 'return library_side_host(mixed, side_tab, side_hold);', 'return false;'),
)


class CompileFailure(RuntimeError):
    def __init__(self, result):
        self.diagnostics = result['errors']
        super().__init__(self.diagnostics or result['stderr'] or f"exit {result['rc']}")


def driver(work):
    path = HERE.parent / 'supervisor' / 'common.py'
    spec = importlib.util.spec_from_file_location('tabside_common', path)
    common = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(common)
    tools, _ = common.configure(work)
    return tools


def fixtures(args, work):
    tree = args.lair_copy
    if tree is None:
        tree = work / 'lair'
        for name in SOURCES:
            dest = tree / name
            dest.parent.mkdir(parents=True, exist_ok=True)
            dest.write_bytes(subprocess.check_output(
                ['git', '-C', str(LAIR), 'show', f'{COMMIT}:{name}']))
    rows = subprocess.check_output(
        ['node', HERE / 'judge.mjs', tree, str(args.seed), str(args.random)], timeout=120)
    cases = json.loads(rows)
    return cases, ''.join(case['input'] + '\n' for case in cases)


def build(tools, backend, source, out):
    out.mkdir()
    result = tools.compile_pruv('rs', str(source), str(out), backend,
                                ['--manifest', str(source.with_name('pruv.json'))])
    if result['rc']:
        raise CompileFailure(result)
    cfg, link = [], []
    if backend == 'llvm':
        link, error = tools.build_llvm_objects(result['ll'], 'tabside', str(out))
        if error:
            raise RuntimeError(error)
        cfg = ['--cfg', 'llvm_backend']
    main = out / 'main.rs'
    main.write_text((HERE / 'harness.rs').read_text().replace('@SOL@', result['rs'])
                    .replace('@HAND@', str(HERE / 'hand/tabside.rs')))
    binary = out / 'runner'
    subprocess.run([tools.RUSTC, '-O', '--edition', '2021', *cfg, main, '-o', binary, *link],
                   check=True, timeout=120)
    return binary


def answers(binary, cases, payload):
    result = subprocess.run([binary, 'cases'], input=payload, text=True,
                            stdout=subprocess.PIPE, check=True, timeout=120)
    rows = [line.split('|') for line in result.stdout.splitlines()]
    if len(rows) != len(cases) or any(len(row) != 2 for row in rows):
        raise RuntimeError(f'Invalid runner output ({len(rows)} rows for {len(cases)} fixtures)')
    return rows


def differences(cases, rows, lane):
    return [(index, case['input'][:100], case['expected'][:100], row[lane][:100])
            for index, (case, row) in enumerate(zip(cases, rows))
            if case['expected'] != row[lane]]


def check_cases(binary, cases, payload):
    rows = answers(binary, cases, payload)
    failed = False
    for lane, name in enumerate(('hand', 'Pruv')):
        bad = differences(cases, rows, lane)
        print(f'{name}: {len(cases) - len(bad)} passed, {len(bad)} differences')
        for example in bad[:5]:
            print('  fixture, input, expected, actual:', example)
        failed |= bool(bad)
    return failed


def check_mutants(tools, backend, work, cases, payload):
    original = (HERE / 'root.pruv').read_text()
    work.mkdir()
    killed = 0
    for name, old, new in MUTANTS:
        if original.count(old) != 1:
            print(f'{name}: ERROR missing or ambiguous mutation site')
            continue
        directory = work / name
        directory.mkdir()
        source = directory / 'root.pruv'
        source.write_text(original.replace(old, new))
        (directory / 'pruv.json').write_bytes((HERE / 'pruv.json').read_bytes())
        try:
            binary = build(tools, backend, source, directory / 'build')
            bad = differences(cases, answers(binary, cases, payload), 1)
            print(f'{name}: killed by judge ({len(bad)} fixtures)' if bad else f'{name}: SURVIVED')
            killed += bool(bad)
        except CompileFailure as error:
            if error.diagnostics and all(item.get('stage') == 'verify' for item in error.diagnostics):
                print(f"{name}: killed by proof ({error.diagnostics[0]['code']})")
                killed += 1
            else:
                print(f'{name}: ERROR {error}')
        except (RuntimeError, OSError, subprocess.SubprocessError) as error:
            print(f'{name}: ERROR {error}')
    print(f'{killed}/{len(MUTANTS)} mutants killed')
    return killed != len(MUTANTS)


def perf(binary, rounds, size):
    output = subprocess.check_output([binary, 'perf', str(rounds), str(size)], text=True, timeout=120)
    times = defaultdict(list)
    for line in output.splitlines():
        _, lane, cell, ns = line.split()
        times[lane, cell].append(int(ns))
    for cell in ('host_tab_id', 'is_host_tab_id'):
        hand, pruv = (statistics.median(times[lane, cell]) / size for lane in ('hand', 'pruv'))
        print(f'{cell} n={size} median ns/call: hand {hand:.2f}, Pruv {pruv:.2f}')


def main():
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument('--only', choices=('cases', 'mutants', 'perf'))
    cli.add_argument('--seed', type=int, default=1)
    cli.add_argument('--random', type=int, default=2000)
    cli.add_argument('--rounds', type=int, default=5)
    cli.add_argument('--size', type=int, default=100000)
    cli.add_argument('--lair-copy', type=Path, help=f'tree containing the pinned sources at {COMMIT}')
    args = cli.parse_args()
    if args.random < 0 or args.rounds < 1 or args.size < 1:
        cli.error('random must be nonnegative, rounds and size must be positive')
    with tempfile.TemporaryDirectory(prefix='run-', dir=HERE) as tmp:
        work = Path(tmp)
        os.environ['TMPDIR'] = str(work)
        try:
            if args.only != 'perf':
                cases, payload = fixtures(args, work)
                print(f'Lair {COMMIT}: {len(cases)} fixtures')
            tools = driver(work)
        except (RuntimeError, OSError, subprocess.SubprocessError) as error:
            print(f'ERROR {error}', file=sys.stderr)
            return 1
        failed = False
        for backend in BACKENDS:
            print(f'rs/{backend}', flush=True)
            if args.only != 'mutants':
                try:
                    binary = build(tools, backend, HERE / 'root.pruv', work / backend)
                    if args.only != 'perf':
                        failed |= check_cases(binary, cases, payload)
                    if args.only != 'cases':
                        perf(binary, args.rounds, args.size)
                except (RuntimeError, OSError, subprocess.SubprocessError) as error:
                    print(f'ERROR {error}')
                    failed = True
            if args.only in (None, 'mutants'):
                failed |= check_mutants(tools, backend, work / f'mutants_{backend}', cases, payload)
        return int(failed)


if __name__ == '__main__':
    sys.exit(main())
