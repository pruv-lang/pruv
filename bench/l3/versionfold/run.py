#!/usr/bin/env python3
"""Case, mutant, structure and perf-smoke checks for the Lair version listing port."""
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
HAND = HERE / 'hand/versionfold.rs'
REPO = HERE.parents[2]
sys.path.insert(0, str(REPO / 'tests'))
import llvm_lto  # noqa: E402
BACKENDS = ('rust', 'llvm')
MUTANTS = (
    ('freeze_full_merge', 'vec_get::<String>(ats, last)) > 0 {', 'vec_get::<String>(ats, last)) > 1 {'),
    ('drop_folded_source', 'source_take(vec_get::<i64>(lines, last + 3), sources)', 'source_take(vec_get::<i64>(lines, last + 3), 0)'),
    ('foreign_pred_counts', '&& pred_same_key[i] != 0 &&', '&&'),
)


def structure():
    hand, pruv = (path.read_text() for path in (HAND, ROOT))
    function = r'^\s*(?:pub )?fn (\w+)\('
    loop = r'^\s*(?:while|for|loop)\b'

    def shape(source):
        functions = list(re.finditer(function, source, re.M))
        ends = [match.start() for match in functions[1:]] + [len(source)]
        return [(match[1], len(re.findall(loop, source[match.start():end], re.M)))
                for match, end in zip(functions, ends)]

    hand_shape, pruv_shape = map(shape, (hand, pruv))
    if not hand_shape or hand_shape != pruv_shape:
        raise RuntimeError(f'structure differs: hand {hand_shape} / Pruv {pruv_shape}')
    print(f'function order and loop count match: {len(pruv_shape)} functions, '
          f'{sum(loops for _, loops in pruv_shape)} loops', flush=True)


def driver(work):
    spec = importlib.util.spec_from_file_location('versionfold_common', HERE.parent / 'supervisor/common.py')
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    tools, _ = module.configure(work)
    return tools


def fixtures(args, work):
    command = [os.environ.get('REQ_NODE', 'node'), HERE / 'judge.mjs', str(args.lair_copy or ''),
               str(args.seed), str(args.random)]
    return json.loads(subprocess.check_output(command, text=True, timeout=120,
                                              env=dict(os.environ, TMPDIR=str(work))))


def build(tools, source, target, backend):
    target.mkdir()
    result = tools.compile_pruv('rs', str(source), str(target), backend,
                                ['--manifest', str(source.with_name('pruv.json'))])
    if result['rc']:
        return None, result
    link = []
    if result['ll']:
        # The shared bench/l3 host link (ThinLTO when the plan allows it), so the host inlines the entries as it
        # does for the hand Rust; plain clang objects kept the calls opaque and warned about mixed target triples.
        link = llvm_lto.bench_link_args(tools.CLANG, result['ll'], REPO / 'pruvc/runtime.c', rustc=tools.RUSTC)
    harness = target / 'main.rs'
    harness.write_text((HERE / 'harness.rs').read_text()
                       .replace('@HAND@', str(HAND)).replace('@SOL@', result['rs']))
    binary = target / 'runner'
    cfg = ['--cfg', 'llvm'] if backend == 'llvm' else []
    subprocess.run([tools.RUSTC, '-O', '--edition', '2021', harness, '-o', binary, *cfg, *link],
                   check=True, timeout=120)
    return binary, None


def build_hand(work):
    rustc = shutil.which('rustc') or Path.home() / '.cargo/bin/rustc'
    harness = work / 'main.rs'
    harness.write_text((HERE / 'harness.rs').read_text().replace('@HAND@', str(HAND)))
    binary = work / 'runner'
    subprocess.run([rustc, '-O', '--edition', '2021', '--cfg', 'hand_only', harness, '-o', binary],
                   env=dict(os.environ, TMPDIR=str(work)), check=True, timeout=120)
    return binary


def describe(error):
    return error['errors'] or error['stderr'] or f"exit code {error['rc']}"


def run(binary, *args, payload=None):
    result = subprocess.run([binary, *args], input=payload, text=True, capture_output=True, timeout=120)
    if result.returncode:
        raise RuntimeError(f'harness exit code {result.returncode}: {result.stderr}')
    return result.stdout.splitlines()


def compare(binary, cases, lanes=2):
    payload = ''.join(case['input'] + '\n' for case in cases)
    rows = [line.split('|') for line in run(binary, 'cases', payload=payload)]
    if len(rows) != len(cases) or any(len(row) != lanes for row in rows):
        raise RuntimeError(f'bad harness output: {len(cases)} cases, {len(rows)} result rows')
    return [[(case, row[lane]) for case, row in zip(cases, rows) if case['expected'] != row[lane]]
            for lane in range(lanes)]


def report_cases(binary, cases, backend=None):
    names = ('hand', 'Pruv') if backend else ('hand',)
    prefix = f'rs/{backend} ' if backend else ''
    failed = False
    for name, bad in zip(names, compare(binary, cases, len(names))):
        print(f'{prefix}{name}: {len(cases) - len(bad)}/{len(cases)} match, {len(bad)} differences', flush=True)
        for case, output in bad[:3]:
            print(f"  {case['label']} input {case['input'][:200]}")
            want, got = case['expected'].split(','), output.split(',')
            index = next((i for i, (a, b) in enumerate(zip(want, got)) if a != b), min(len(want), len(got)))
            print(f'  first difference at word {index}: expected {want[index:index+8]}, got {got[index:index+8]}')
        failed |= bool(bad)
    return failed


def mutants(tools, work, cases, baseline):
    if baseline is None:
        baseline, error = build(tools, ROOT, work / 'baseline', 'rust')
        if error:
            raise RuntimeError(describe(error))
    if any(compare(baseline, cases)):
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
        (folder / 'pruv.json').write_bytes((HERE / 'pruv.json').read_bytes())
        try:
            binary, error = build(tools, source, folder / 'build', 'rust')
            if error:
                diagnostics = error['errors']
                definite = [item for item in diagnostics
                            if item.get('stage') == 'verify' and item.get('code') not in ('verify_unknown', 'verify_resource_limit', 'verify_timeout')]
                if definite and all(item.get('stage') == 'verify' for item in diagnostics):
                    killed += 1
                    status = f"killed by the proof ({definite[0]['code']})"
                else:
                    status = f'error {describe(error)}'
            else:
                hand_bad, pruv_bad = compare(binary, cases)
                if hand_bad:
                    raise RuntimeError('hand result differs from the Node judge')
                killed += bool(pruv_bad)
                status = f'killed by the judge ({len(pruv_bad)} cases)' if pruv_bad else 'survived'
        except (RuntimeError, OSError, subprocess.SubprocessError) as error:
            status = f'error {error}'
        print(f'{name}: {status}', flush=True)
    print(f'mutants killed {killed}/{len(MUTANTS)}', flush=True)
    return killed != len(MUTANTS)


def perf(binary, backend, rounds, reps):
    platform = 'Mac fallback' if sys.platform == 'darwin' else sys.platform.capitalize()
    if sys.platform == 'linux' and os.environ.get('VERSIONFOLD_PC_LINUX') == '1':
        platform = 'PC Linux'
    samples = defaultdict(list)
    for row in run(binary, 'perf', str(rounds), str(reps)):
        cell, lane, ns, allocs = row.split()
        samples[cell, lane].append((int(ns) / reps, int(allocs) / reps))
    for cell, n in (('fold-M', 200), ('fold-L', 2000), ('merge-L', 1000)):
        h, p = (samples[cell, lane] for lane in ('hand', 'pruv'))
        if len(h) != rounds or len(p) != rounds:
            raise RuntimeError(f'{cell}: wrong number of smoke samples')
        ht, ha = map(median, zip(*h))
        pt, pa = map(median, zip(*p))
        print(f'rs/{backend} {cell} ({n} inputs): hand {ht:.1f} ns, Pruv {pt:.1f} ns, '
              f'{pt / ht:.3f}x, counted alloc/realloc {ha:g}/{pa:g} (smoke, {platform}, owed to REMEAS-n)',
              flush=True)


def main():
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument('--only', choices=('structure', 'cases', 'hand', 'mutants', 'perf'))
    cli.add_argument('--lair-copy', type=Path, help='source tree of Lair 8bd72631')
    cli.add_argument('--backend', choices=BACKENDS, help='run cases or smoke on this back end only')
    cli.add_argument('--seed', type=int, default=1)
    cli.add_argument('--random', type=int, default=1000)
    cli.add_argument('--rounds', type=int, default=5)
    cli.add_argument('--reps', type=int, default=1000)
    args = cli.parse_args()
    if args.random < 0 or args.rounds < 1 or args.reps < 1:
        cli.error('--random must be >= 0; --rounds and --reps must be >= 1')

    try:
        if args.only in (None, 'structure'):
            structure()
        if args.only == 'structure':
            return 0
        with tempfile.TemporaryDirectory(prefix='run-', dir=HERE) as folder:
            work = Path(folder)
            cases = None if args.only == 'perf' else fixtures(args, work)
            if cases is not None:
                print(f'Lair 8bd72631: {len(cases)} cases (seed {args.seed})', flush=True)
            if args.only == 'hand':
                return int(report_cases(build_hand(work), cases))
            tools = driver(work)
            failed = False
            baseline = None
            if args.only != 'mutants':
                for backend in (args.backend,) if args.backend else BACKENDS:
                    try:
                        binary, error = build(tools, ROOT, work / backend, backend)
                        if error:
                            raise RuntimeError(describe(error))
                        print(f'rs/{backend}: verified and compiled', flush=True)
                        if backend == 'rust':
                            baseline = binary
                        case_failure = cases is not None and report_cases(binary, cases, backend)
                        failed |= case_failure
                        if not case_failure and args.only == 'perf':
                            perf(binary, backend, args.rounds, args.reps)
                    except (RuntimeError, OSError, subprocess.SubprocessError) as error:
                        print(f'rs/{backend}: error {error}', file=sys.stderr, flush=True)
                        failed = True
            if args.only in (None, 'mutants'):
                failed |= mutants(tools, work, cases, baseline)
            return int(failed)
    except (RuntimeError, OSError, subprocess.SubprocessError) as error:
        print(f'error {error}', file=sys.stderr, flush=True)
        return 1


if __name__ == '__main__':
    sys.exit(main())
