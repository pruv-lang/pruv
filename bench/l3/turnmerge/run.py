#!/usr/bin/env python3
"""Check turnmerge structure, Lair cases, mutants and performance smoke."""
import argparse
from collections import defaultdict
import importlib.util
import json
import os
from pathlib import Path
import platform
import re
import shutil
from statistics import median
import subprocess
import sys
import tempfile

sys.dont_write_bytecode = True
HERE = Path(__file__).resolve().parent
ROOT = HERE / 'root.pruv'
HAND = HERE / 'hand/turnmerge.rs'
BACKENDS = ('rust', 'llvm')
MUTANTS = (
    ('reverse_step', 'i = i - 1;\n    if has_sig[i]', 'i = i + 1;\n    if has_sig[i]'),
    ('turn_cap', 'return 1000;', 'return 999;'),
    ('last_kept_turn', '= index_first(kept_ids);', '= index_last(kept_ids);'),
    ('kept_offset', 'move out, -1 - old', 'move out, -old'),
    ('missing_status', 'replace(inout out[0], 2)', 'replace(inout out[0], 1)'),
)
CELLS = ('known_turns/M', 'known_turns/L', 'merge_turns/M', 'merge_turns/L', 'record_diff_result/tiny')


def structure():
    def shape(path):
        body = path.read_text()
        names = re.findall(r'^\s*(?:pub )?fn (\w+)(?:<[^>]+>)?\(', body, re.M)
        return names, len(re.findall(r'^\s*while\s+', body, re.M))

    hand, pruv = shape(HAND), shape(ROOT)
    if not hand[0] or hand != pruv:
        raise RuntimeError(f'structure differs: hand {hand}, Pruv {pruv}')
    print(f'function order and while count match: {len(pruv[0])} functions, {pruv[1]} loops', flush=True)


def driver(work):
    spec = importlib.util.spec_from_file_location('turnmerge_common', HERE.parent / 'supervisor/common.py')
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    tools, _ = module.configure(work)
    return tools


def build(target, tools=None, source=ROOT, backend='rust'):
    target.mkdir()
    link = []
    options = []
    rustc = shutil.which('rustc') or Path.home() / '.cargo/bin/rustc'
    if tools is None:
        options = ['--cfg', 'hand_only']
    else:
        rustc = tools.RUSTC
        result = tools.compile_pruv('rs', str(source), str(target), backend,
                                    ['--manifest', str(source.with_name('pruv.json'))])
        if result['rc']:
            return None, result
        shutil.copyfile(result['rs'], target / 'generated.rs')
        if result['ll']:
            link, error = tools.build_llvm_objects(result['ll'], 'turnmerge', str(target))
            if error:
                raise RuntimeError(error)

    harness = target / 'main.rs'
    # Resolve the hand module from the build directory, without copying or editing it.
    path = json.dumps(str(HAND), ensure_ascii=False)
    harness.write_text((HERE / 'harness.rs').read_text().replace('"hand/turnmerge.rs"', path))
    binary = target / 'runner'
    subprocess.run([rustc, '-O', '--edition', '2021', *options, harness, '-o', binary, *link],
                   env=dict(os.environ, TMPDIR=str(target)), check=True, timeout=120)
    return binary, None


def judge(binary, args, hand_only=False, quiet=False):
    command = [os.environ.get('REQ_NODE', 'node'), HERE / 'judge.mjs', '--runner', binary,
               '--seed=' + str(args.seed), '--random', str(args.random), '--json']
    if args.lair_copy:
        command += ['--lair-copy', args.lair_copy]
    if hand_only:
        command.append('--hand-only')
    if not quiet:
        print(f'Lair 8bd72631 (seed {args.seed})', flush=True)
    result = subprocess.run(command, text=True, stdout=subprocess.PIPE, timeout=150)
    if not result.stdout:
        result.check_returncode()
        raise RuntimeError('judge returned no summary')
    summary = json.loads(result.stdout)
    differences = summary['differences']
    if result.returncode != int(any(differences.values())):
        result.check_returncode()
        raise RuntimeError('judge exit status disagrees with its summary')
    if not quiet:
        for lane, count in differences.items():
            print(f"{lane}: {summary['cases']} cases, {count} differences", flush=True)
    return differences


def describe(error):
    return error['errors'] or error['stderr'] or f"exit code {error['rc']}"


def mutants(tools, work, args, backend, baseline):
    if baseline is None:
        baseline, error = build(work / 'baseline', tools, ROOT, backend)
        if error:
            raise RuntimeError(describe(error))
        if any(judge(baseline, args).values()):
            raise RuntimeError('unmutated baseline differs from the Node judge')

    original = ROOT.read_text()
    killed = 0
    for name, old, new in MUTANTS:
        if original.count(old) != 1:
            raise RuntimeError(f'{name}: mutation site is not unique')
        folder = work / name
        folder.mkdir()
        source = folder / ROOT.name
        source.write_text(original.replace(old, new, 1))
        shutil.copyfile(ROOT.with_name('pruv.json'), source.with_name('pruv.json'))
        try:
            binary, error = build(folder / 'build', tools, source, backend)
            if error:
                diagnostics = error['errors']
                definite = [item for item in diagnostics
                            if item.get('stage') == 'verify' and item.get('code') not in ('verify_unknown', 'verify_resource_limit', 'verify_timeout')]
                if definite and all(item.get('stage') == 'verify' for item in diagnostics):
                    killed += 1
                    status = f"killed by proof ({definite[0]['code']})"
                else:
                    status = f'error {describe(error)}'
            else:
                counts = judge(binary, args, quiet=True)
                if counts['hand']:
                    raise RuntimeError('hand differs from the Node judge')
                count = counts['Pruv']
                killed += bool(count)
                status = f'killed by judge ({count} cases)' if count else 'survived'
        except (RuntimeError, OSError, subprocess.SubprocessError) as error:
            status = f'error {error}'
        print(f'rs/{backend} {name}: {status}', flush=True)
    print(f'rs/{backend} mutants killed {killed}/{len(MUTANTS)}', flush=True)
    return killed != len(MUTANTS)


def perf(binary, backend, rounds, reps):
    host = 'PC Linux' if os.environ.get('TURNMERGE_PC_LINUX') == '1' else platform.system()
    output = subprocess.check_output([binary, 'perf', str(rounds), str(reps)], text=True, timeout=120)
    samples = defaultdict(list)
    for row in output.splitlines():
        cell, lane, ns, allocs = row.split()
        samples[cell, lane].append((int(ns) / reps, int(allocs) / reps))
    for cell in CELLS:
        h, p = (samples[cell, lane] for lane in ('hand', 'pruv'))
        if len(h) != rounds or len(p) != rounds:
            raise RuntimeError(f'{cell}: wrong number of smoke samples')
        ht, ha = map(median, zip(*h))
        pt, pa = map(median, zip(*p))
        print(f'rs/{backend} {cell}: hand {ht:.1f} ns, Pruv {pt:.1f} ns, '
              f'alloc/realloc per call {ha:g}/{pa:g} (smoke, {host})', flush=True)


def main():
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument('--only', choices=('structure', 'cases', 'hand', 'mutants', 'perf'))
    cli.add_argument('--backend', choices=BACKENDS)
    cli.add_argument('--lair-copy', type=Path)
    cli.add_argument('--seed', type=int, default=1)
    cli.add_argument('--random', type=int, default=1000)
    cli.add_argument('--rounds', type=int, default=5)
    cli.add_argument('--reps', type=int, default=1000)
    args = cli.parse_args()
    if args.random < 0 or min(args.rounds, args.reps) < 1:
        cli.error('--random must be >= 0 and --rounds / --reps must be >= 1')

    if args.only in (None, 'structure'):
        structure()
    if args.only == 'structure':
        return 0
    with tempfile.TemporaryDirectory(prefix='run-', dir=HERE) as folder:
        work = Path(folder)
        if args.only == 'hand':
            binary, _ = build(work / 'hand')
            return int(any(judge(binary, args, hand_only=True).values()))
        tools = driver(work)
        failed = False
        for backend in (args.backend,) if args.backend else BACKENDS:
            lane = work / backend
            lane.mkdir()
            try:
                binary = None
                if args.only != 'mutants':
                    binary, error = build(lane / 'build', tools, ROOT, backend)
                    if error:
                        raise RuntimeError(describe(error))
                    print(f'rs/{backend}: verified and compiled', flush=True)
                    if args.only in (None, 'cases') and any(judge(binary, args).values()):
                        failed = True
                        continue
                    if args.only in (None, 'perf'):
                        perf(binary, backend, args.rounds, args.reps)
                if args.only in (None, 'mutants'):
                    failed |= mutants(tools, lane, args, backend, binary)
            except (RuntimeError, OSError, subprocess.SubprocessError) as error:
                failed = True
                print(f'rs/{backend}: {error}', file=sys.stderr, flush=True)
        return int(failed)


if __name__ == '__main__':
    try:
        sys.exit(main())
    except (RuntimeError, OSError, subprocess.SubprocessError) as error:
        sys.exit(str(error))
