#!/usr/bin/env python3
"""Case, mutant, structure and perf-smoke checks for the Lair local model input port."""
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
NAME = 'localmodelin'
ROOT = HERE / 'root.pruv'
HAND = HERE / 'hand' / f'{NAME}.rs'
BACKENDS = ('rust', 'llvm')
OUTIMPL = 'impl Bytes for pruv::pruv_owned::PruvOwned<u8> { fn bytes(&self) -> &[u8] { self.as_slice() } }'
MUTANTS = (
    ('dedupe_flag', 'lines[start] == 49', 'lines[start] == 48'),
    ('dedupe_no_seen', 'if !seen(lines, ks, ke, lo, k) {', 'if true {'),
    ('dedupe_cap', 'if len(ks) >= max { break; }', 'if len(ks) > max { break; }'),
    ('dedupe_sep', r'if len(ks) > 0 { out = string_push_str(move out, "\n"); }',
     'if len(ks) > 0 { out = string_push_str(move out, " "); }'),
    ('product_path', 'if !(len(path) == 1 && path[0] == 47) { return 0; }',
     'if len(path) == 0 { return 0; }'),
    ('product_port', 'if v == 5000 { return 8; }', 'if v == 5000 { return 7; }'),
    ('product_zero', 'if len(p) > 1 && p[0] == 48 { return -1; }', 'if false { return -1; }'),
    ('product_fold', 'if b >= 65 && b <= 90 { f = b + 32; }\n        if f != lit[i]',
     'if b >= 66 && b <= 90 { f = b + 32; }\n        if f != lit[i]'),
    ('failed_swap', 'if down { return 0; }\n    return 2;', 'if down { return 2; }\n    return 0;'),
    ('name_cut', 'let cut: i64 = cut_cp(host, 28);', 'let cut: i64 = cut_cp(host, 27);'),
    ('name_lead', 'if b < 128 || b >= 192 {', 'if b < 128 || b >= 224 {'),
    ('name_prefix', 'let lit: str = "local · ";', 'let lit: str = "locAl · ";'),
    ('name_digit', 'if t[hi - 1 - c] != 48 + m % 10 { return false; }',
     'if t[hi - 1 - c] != 48 + m % 9 { return false; }'),
    ('name_first', 'if n >= 2 { tail = 1 + num_len(n); }', 'if n >= 3 { tail = 1 + num_len(n); }'),
    ('sample_sep', 'if taken > 0 { s = string_push_str(move s, ", "); }',
     'if taken > 0 { s = string_push_str(move s, ","); }'),
    ('sample_cap', 'while i < hi && taken < max', 'while i < hi && taken <= max'),
    ('scan_sep', 'out = string_push_str(move out, " / ");', 'out = string_push_str(move out, " | ");'),
    ('scan_colon', 'out = string_push_str(move out, ": ");', 'out = string_push_str(move out, ":");'),
)
PERF_CELLS = ('dedupe_urls_L', 'default_name_L', 'product_of_tiny')


def structure():
    hand, pruv = (path.read_text() for path in (HAND, ROOT))
    function = r'^\s*(?:pub )?fn (\w+)\('
    loop = r'^\s*while\s+'
    hand_names, pruv_names = (re.findall(function, body, re.M) for body in (hand, pruv))
    hand_loops, pruv_loops = (len(re.findall(loop, body, re.M)) for body in (hand, pruv))
    if not hand_names or hand_names != pruv_names or hand_loops != pruv_loops:
        raise RuntimeError(f'structure differs: hand {hand_names}, loops {hand_loops} / Pruv {pruv_names}, loops {pruv_loops}')
    print(f'function order and loop count match: {len(pruv_names)} functions, {pruv_loops} loops', flush=True)


def driver(work):
    spec = importlib.util.spec_from_file_location(f'{NAME}_common', HERE.parent / 'supervisor/common.py')
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    tools, _ = module.configure(work)
    return tools


def fixtures(args):
    command = [os.environ.get('REQ_NODE', 'node'), HERE / 'judge.mjs', str(args.lair_copy or ''),
               str(args.seed), str(args.random)]
    return json.loads(subprocess.check_output(command, encoding='utf-8', timeout=120))


def build(tools, source, target, backend):
    target.mkdir()
    result = tools.compile_pruv('rs', str(source), str(target), backend,
                                ['--manifest', str(source.with_name('pruv.json'))])
    if result['rc']:
        return None, result
    link = []
    if result['ll']:
        link, error = tools.build_llvm_objects(result['ll'], NAME, str(target))
        if error:
            raise RuntimeError(error)
    harness = target / 'main.rs'
    harness.write_text((HERE / 'harness.rs').read_text()
                       .replace('@HAND@', str(HAND)).replace('@SOL@', result['rs'])
                       .replace('@OUTIMPL@', OUTIMPL if result['ll'] else ''))
    binary = target / 'runner'
    subprocess.run([tools.RUSTC, '-O', '--edition', '2021', harness, '-o', binary, *link],
                   check=True, timeout=120)
    return binary, None


def build_hand(work):
    rustc = shutil.which('rustc') or Path.home() / '.cargo/bin/rustc'
    harness = work / 'main.rs'
    harness.write_text((HERE / 'harness.rs').read_text().replace('@HAND@', str(HAND)).replace('@OUTIMPL@', ''))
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
            print(f"  {case['label']} input {case['input']}")
            print(f"  expected {case['expected']}")
            print(f'  got {output}')
        failed |= bool(bad)
    return failed


def mutants(tools, work, cases, baseline):
    if baseline is None:
        baseline, error = build(tools, ROOT, work / 'baseline', 'rust')
        if error:
            raise RuntimeError(describe(error))
    if any(compare(baseline, cases)):
        raise RuntimeError('unmutated baseline differs from the Node judge')
    original = ROOT.read_text(encoding='utf-8')
    killed = 0
    for name, old, new in MUTANTS:
        if original.count(old) != 1:
            raise RuntimeError(f'{name}: mutation site is not unique')
        folder = work / name
        folder.mkdir()
        source = folder / ROOT.name
        source.write_text(original.replace(old, new, 1), encoding='utf-8')
        (folder / 'pruv.json').write_bytes((HERE / 'pruv.json').read_bytes())
        try:
            binary, error = build(tools, source, folder / 'build', 'rust')
            if error:
                diagnostics = error['errors']
                killed += 1
                if diagnostics and all(item.get('stage') == 'verify' for item in diagnostics):
                    status = f'killed by proof ({describe(error)})'
                else:
                    status = f'killed by build ({describe(error)})'
            else:
                hand_bad, pruv_bad = compare(binary, cases)
                if hand_bad:
                    raise RuntimeError('hand result differs from the Node judge')
                killed += bool(pruv_bad)
                status = f'killed by the judge ({len(pruv_bad)} cases)' if pruv_bad else 'survived'
        except subprocess.CalledProcessError as error:
            killed += 1
            status = f'killed by build ({error})'
        except (RuntimeError, OSError, subprocess.SubprocessError) as error:
            status = f'error {error}'
        print(f'{name}: {status}', flush=True)
    print(f'mutants killed {killed}/{len(MUTANTS)}', flush=True)
    return killed != len(MUTANTS)


def perf(binary, backend, rounds, reps):
    platform = 'PC Linux' if os.environ.get('LOCALMODELIN_PC_LINUX') == '1' else 'loaded'
    for cell in PERF_CELLS:
        samples = defaultdict(list)
        for row in run(binary, 'perf', cell, str(rounds), str(reps)):
            name, lane, ns, allocs = row.split()
            if name != cell or lane not in ('hand', 'pruv'):
                raise RuntimeError(f'unexpected sample: {row}')
            samples[lane].append((float(ns), float(allocs)))
        h, p = (samples[lane] for lane in ('hand', 'pruv'))
        if len(h) != rounds or len(p) != rounds:
            raise RuntimeError(f'{cell}: wrong number of smoke samples')
        ht, ha = map(median, zip(*h))
        pt, pa = map(median, zip(*p))
        maximum = max(pt_round / ht_round for (ht_round, _), (pt_round, _) in zip(h, p))
        print(f'rs/{backend} {cell}: hand {ht:.1f} ns/call, Pruv {pt:.1f} ns/call, '
              f'median alloc/realloc per call {ha:g}/{pa:g}, '
              f'max paired Pruv/hand {maximum:.3f}x (smoke, {platform})', flush=True)


def main():
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument('--only', choices=('structure', 'cases', 'hand', 'mutants', 'perf'))
    cli.add_argument('--lair-copy', type=Path, help='source tree of Lair 417befa1')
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
        cases = None if args.only == 'perf' else fixtures(args)
        if cases is not None:
            print(f'Lair 417befa1: {len(cases)} cases (seed {args.seed})', flush=True)
        with tempfile.TemporaryDirectory(prefix='run-', dir=HERE) as folder:
            work = Path(folder)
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
                        if not case_failure and args.only in (None, 'perf'):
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
