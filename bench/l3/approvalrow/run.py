#!/usr/bin/env python3
"""Verify the approval row port and judge them against Lair 2572645e."""
import argparse
from collections import defaultdict
import importlib.util
import json
import os
from pathlib import Path
import re
import shutil
from statistics import median
import subprocess
import sys
import tempfile

sys.dont_write_bytecode = True
HERE = Path(__file__).resolve().parent
ROOT = HERE / 'root.pruv'
HAND = HERE / 'hand/approvalrow.rs'
BACKENDS = ('rust', 'llvm')
MUTANTS = (
    ('include_plan', 'return 3 <= code', 'return 2 <= code'),
    ('include_unaccepted', '&& vec_get::<bool>(accepted, i)', ''),
    ('first_approval_wins', 'if len(vec_get::<String>(item_ids, i)) > 0 {',
     'if len(vec_get::<String>(item_ids, i)) > 0 && !map_contains::<String, i64>(last, vec_get::<String>(item_ids, i)) {'),
    ('include_non_tools', 'if vec_get::<bool>(tool_kind, i) {', 'if true {'),
    ('ignore_approval_identity', 'return shown(true, true, last_index, index);',
     'return shown(true, true, index, index);'),
)
BOOL_INPUT = {
    'rust': 'fn bool_input(v: &[bool]) -> Vec<bool> { v.to_vec() }',
    'llvm': ('fn bool_input(v: &[bool]) -> sol::pruv_owned::PruvOwned<bool> '
             '{ sol::pruv_owned::PruvOwned::from_slice(v) }'),
}


def structure():
    pattern = r'^(?:pub )?fn (\w+)[<(]'
    pruv, hand = (re.findall(pattern, path.read_text(), re.M) for path in (ROOT, HAND))
    # `own` is Pruv-only: its sets and maps take owned keys, hand borrows (LMAPDO-G1 / LMAPEX-P1).
    pruv = [name for name in pruv if name != 'own']
    if not pruv or pruv != hand:
        raise RuntimeError(f'function order differs: {pruv} vs {hand}')
    print(f'structure: {len(pruv)} functions in matching order', flush=True)


def driver(work):
    path = HERE.parent / 'supervisor/common.py'
    spec = importlib.util.spec_from_file_location('approvalrow_common', path)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    tools, _ = module.configure(work)
    return tools


def fixtures(args):
    node = os.environ.get('REQ_NODE') or shutil.which('node')
    if not node:
        raise RuntimeError('Node is required (set REQ_NODE or PATH)')
    command = [node, HERE / 'judge.mjs', str(args.lair_copy or ''), str(args.seed), str(args.random)]
    return json.loads(subprocess.check_output(command, timeout=120))


def build(tools, backend, source, out):
    out.mkdir()
    result = tools.compile_pruv('rs', str(source), str(out), backend,
                                ['--manifest', str(source.with_name('pruv.json'))])
    if result['rc']:
        return None, result
    link = []
    if backend == 'llvm':
        link, error = tools.build_llvm_objects(result['ll'], 'approvalrow', str(out))
        if error:
            raise RuntimeError(error)
    harness = out / 'main.rs'
    harness.write_text((HERE / 'harness.rs').read_text()
                       .replace('@SOL@', result['rs']).replace('@HAND@', str(HAND))
                       .replace('@BOOL_INPUT@', BOOL_INPUT[backend]))
    binary = out / 'runner'
    subprocess.run([tools.RUSTC, '-O', '--edition', '2021', harness, '-o', binary, *link],
                   check=True, timeout=120)
    return binary, None


def describe(error):
    return error['errors'] or error['stderr'] or f"exit {error['rc']}"


def compare(binary, cases):
    payload = ''.join(case['input'] + '\n' for case in cases)
    run = subprocess.run([binary, 'cases'], input=payload, text=True, capture_output=True, timeout=120)
    if run.returncode:
        raise RuntimeError(f'runner exit {run.returncode}: {run.stderr}')
    rows = [line.split('|') for line in run.stdout.splitlines()]
    if len(rows) != len(cases) or any(len(row) != 2 for row in rows):
        raise RuntimeError(f'invalid runner output ({len(rows)} rows for {len(cases)} cases)')
    return [[(case['input'], case['expected'], row[lane])
             for case, row in zip(cases, rows) if case['expected'] != row[lane]] for lane in (0, 1)]


def cases_run(tools, work, cases):
    failed = False
    print(f'Lair 2572645e: {len(cases)} fixtures', flush=True)
    for backend in BACKENDS:
        try:
            binary, error = build(tools, backend, ROOT, work / backend)
            if error:
                raise RuntimeError(describe(error))
            for name, bad in zip(('hand', 'Pruv'), compare(binary, cases)):
                print(f'rs/{backend} {name}: {len(cases) - len(bad)} passed, {len(bad)} failed', flush=True)
                for diff in bad[:3]:
                    print('  input, expected, actual', diff)
                failed |= bool(bad)
        except (RuntimeError, OSError, subprocess.SubprocessError) as error:
            print(f'rs/{backend}: ERROR {error}', flush=True)
            failed = True
    return failed


def mutants_run(tools, work, cases):
    original = ROOT.read_text()
    baseline, error = build(tools, 'rust', ROOT, work / 'baseline')
    if error:
        raise RuntimeError(describe(error))
    if any(compare(baseline, cases)):
        raise RuntimeError('the unmutated baseline disagrees with the judge')
    killed = 0
    for name, old, new in MUTANTS:
        if original.count(old) != 1:
            raise RuntimeError(f'{name}: missing or ambiguous mutation site')
        folder = work / name
        folder.mkdir()
        source = folder / ROOT.name
        source.write_text(original.replace(old, new, 1))
        shutil.copyfile(HERE / 'pruv.json', folder / 'pruv.json')
        try:
            binary, error = build(tools, 'rust', source, folder / 'build')
            if error:
                diagnostics = error['errors']
                if diagnostics and all(item.get('stage') == 'verify' and item.get('code') != 'verify_unknown'
                                       for item in diagnostics):
                    status = f"killed by proof ({diagnostics[0]['code']})"
                    killed += 1
                else:
                    status = f'ERROR {describe(error)}'
            else:
                hand_bad, pruv_bad = compare(binary, cases)
                if hand_bad:
                    raise RuntimeError('hand reference disagrees with the judge')
                status = f'killed by judge ({len(pruv_bad)} fixtures)' if pruv_bad else 'SURVIVED'
                killed += bool(pruv_bad)
        except (RuntimeError, OSError, subprocess.SubprocessError) as error:
            status = f'ERROR {error}'
        print(f'{name}: {status}', flush=True)
    print(f'{killed}/{len(MUTANTS)} killed', flush=True)
    return killed != len(MUTANTS)


def perf_run(tools, work, rounds):
    if sys.platform != 'linux':
        raise RuntimeError('run this smoke on the PC Linux lane')
    for backend in BACKENDS:
        binary, error = build(tools, backend, ROOT, work / f'perf_{backend}')
        if error:
            raise RuntimeError(describe(error))
        rows = subprocess.check_output([binary, 'perf', str(rounds)], text=True, timeout=120)
        times = defaultdict(list)
        for row in rows.splitlines():
            _, lane, cell, ns = row.split()
            times[lane, cell].append(int(ns))
        for cell in ('unlisted-L', 'unlisted-M', 'shown-M'):
            hand, pruv = (median(times[lane, cell]) for lane in ('hand', 'pruv'))
            print(f'rs/{backend} {cell}: hand {hand:g} ns, Pruv {pruv:g} ns, ratio {pruv / hand:.3f} (smoke only)')


def main():
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument('--only', choices=('structure', 'cases', 'mutants', 'perf'))
    cli.add_argument('--lair-copy', type=Path, help='Lair source tree at 2572645e')
    cli.add_argument('--random', type=int, default=500)
    cli.add_argument('--seed', type=int, default=1)
    cli.add_argument('--rounds', type=int, default=5)
    args = cli.parse_args()
    if args.random < 0 or args.rounds < 1:
        cli.error('random must be nonnegative and rounds must be positive')

    try:
        if args.only in (None, 'structure'):
            structure()
        if args.only == 'structure':
            return 0
        with tempfile.TemporaryDirectory(prefix='run-', dir=HERE) as tmp:
            work = Path(tmp)
            tools = driver(work)
            if args.only == 'perf':
                perf_run(tools, work, args.rounds)
                return 0
            cases = fixtures(args)
            failed = args.only != 'mutants' and cases_run(tools, work, cases)
            if args.only != 'cases':
                failed |= mutants_run(tools, work, cases)
            return int(failed)
    except (RuntimeError, OSError, subprocess.SubprocessError) as error:
        print(f'ERROR {error}', file=sys.stderr)
        return 1


if __name__ == '__main__':
    sys.exit(main())
