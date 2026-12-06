#!/usr/bin/env python3
"""Case, mutant, structure and perf-smoke checks for the Lair action runner port."""
import argparse
from collections import defaultdict
import importlib.util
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
HAND = HERE / 'hand/actionrun.rs'
BACKENDS = ('rust', 'llvm')
MUTANTS = (
    ('note_limit', 'return cut_units(note, 500);', 'return cut_units(note, 499);'),
    ('unit_width', 'if b < 240 { return 1; }\n    return 2;', 'if b < 240 { return 1; }\n    return 1;'),
    ('cut_boundary', 'if units + w > max_units { return i; }', 'if units + w >= max_units { return i; }'),
    ('pump_gate_order', 'if closed || closing { return 0; }\n    if running { return 1; }', 'if running { return 1; }\n    if closed || closing { return 0; }'),
    ('pump_head_order', 'if claimed { return 1; }\n    if head_state == 1 { return 2; }', 'if head_state == 1 { return 2; }\n    if claimed { return 1; }'),
    ('pump_due_equal', 'if due > now_ms { return 3; }', 'if due >= now_ms { return 3; }'),
    ('pump_manual', 'let rewrite: bool = manual && has_next_at;', 'let rewrite: bool = manual || has_next_at;'),
    ('pump_blocked', 'if rewrite { return 7; }', 'if rewrite { return 4; }'),
    ('arm_clamp', 'if at_ms > now_ms { return at_ms - now_ms; }', 'if at_ms > now_ms { return at_ms; }'),
    ('launch_delivery_gate', 'if has_session && has_deliver_fn { return 1; }', 'if has_session || has_deliver_fn { return 1; }'),
    ('launch_claim', 'if scheduled { return 2; }', 'if !scheduled { return 2; }'),
    ('launch_keep', 'return has_outcome && !closed && gen_now == gen_start && !outcome_aborted;', 'return has_outcome && !closed && gen_now == gen_start;'),
    ('run_record_timeout', 'if timed_out { return 2; }', 'if timed_out { return 0; }'),
    ('run_record_retry', 'if res == 4 { return 1; }', 'if res == 4 { return 0; }'),
    ('crash_generation', 'return !closed && gen_now == gen_start;', 'return !closed;'),
    ('crash_attempt', 'return attempts + 1;', 'return attempts;'),
    ('finally_wake', 'let missed: bool = has_woken && woken == gen_now;', 'let missed: bool = has_woken && woken == gen_start;'),
    ('retry_boundary', 'return res == 4 && attempts + 1 > retry_max && !deliver_failed;', 'return res == 4 && attempts + 1 >= retry_max && !deliver_failed;'),
    ('retry_delivery', 'if attempts + 1 > retry_max { return 5; }', 'if attempts > retry_max { return 5; }'),
    ('retry_exponent', 'while i < next_attempts && seconds < 3600', 'while i + 1 < next_attempts && seconds < 3600'),
    ('retry_cap', 'if seconds > 3600 { seconds = 3600; }', 'if seconds > 3600 { seconds = 3599; }'),
    ('trace_limit', 'if steps_len > 30 { return steps_len - 30; }', 'if steps_len > 30 { return steps_len - 29; }'),
    ('trace_number', 'return index + 1;', 'return index;'),
    ('commit_callback', 'if saved_state == 2 && saved_has_result && has_closed_cb', 'if saved_state == 2 && has_closed_cb'),
    ('commit_report', '{ return !reported; }', '{ return reported; }'),
    ('close_unsaved_mask', '(state_mask / divisor) % 2 == 1 { mask = mask + 1; }', '(state_mask / divisor) % 2 == 0 { mask = mask + 1; }'),
    ('stop_close_unsaved', 'if has_slot { mask = mask + 4; }', 'if !has_slot { mask = mask + 4; }'),
    ('comeback_match', 'if has_head && has_waiting && string_eq(head_id, waiting_id) {', 'if has_head && has_waiting {'),
)
PERF_CELLS = ('fold_both_M', 'fold_sequence_L', 'pump_head_tiny', 'settle_kind_tiny')


def structure():
    hand, pruv = (path.read_text() for path in (HAND, ROOT))
    function = r'^\s*(?:pub )?fn (\w+)\('
    loop = r'^\s*while\s+'
    hand_names, pruv_names = (re.findall(function, body, re.M) for body in (hand, pruv))
    hand_loops, pruv_loops = (len(re.findall(loop, body, re.M)) for body in (hand, pruv))
    if not hand_names or hand_names != pruv_names or hand_loops != pruv_loops:
        raise RuntimeError(f'structure differs: hand {hand_names}, loops {hand_loops} / Pruv {pruv_names}, loops {pruv_loops}')
    invalid = [name for name, old, _ in MUTANTS if pruv.count(old) != 1]
    if invalid:
        raise RuntimeError(f'non-unique mutation sites: {invalid}')
    print(f'function order and loop count match: {len(pruv_names)} functions, {pruv_loops} loops', flush=True)


def driver(work):
    spec = importlib.util.spec_from_file_location('actionrun_common', HERE.parent / 'supervisor/common.py')
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    tools, _ = module.configure(work)
    return tools


def fixtures(args, work):
    judge = [os.environ.get('REQ_NODE', 'node'), HERE / 'judge.mjs']
    source = work / 'lair.ts'
    prepare = [*judge, '--prepare', source]
    if args.lair_copy:
        prepare.extend(['--lair-copy', args.lair_copy])
    subprocess.run(prepare, check=True, timeout=120)
    command = [*judge, '--lair-ts', source, '--seed', str(args.seed), '--random', str(args.random)]
    cases = []
    for row in subprocess.check_output(command, text=True, timeout=120).splitlines():
        case, expected = row.split('\t')
        cases.append({'input': case, 'expected': expected, 'label': case.split(':', 1)[0]})
    actual = {row['label'] for row in cases}
    entries = set(re.findall(r'^pub fn (\w+)\(', ROOT.read_text(), re.M))
    required = {name for name in entries if not name.startswith('fold_')}
    if actual != required:
        raise RuntimeError(f'judge coverage differs: missing {required - actual}, extra {actual - required}')
    return cases


def build(tools, source, target, backend):
    target.mkdir()
    result = tools.compile_pruv('rs', str(source), str(target), backend,
                                ['--manifest', str(source.with_name('pruv.json'))])
    if result['rc']:
        return None, result
    link = []
    if result['ll']:
        link, error = tools.build_llvm_objects(result['ll'], 'actionrun', str(target))
        if error:
            raise RuntimeError(error)
    harness = target / 'main.rs'
    harness.write_text((HERE / 'harness.rs').read_text()
                       .replace('@HAND@', str(HAND)).replace('@SOL@', result['rs']))
    binary = target / 'runner'
    subprocess.run([tools.RUSTC, '-O', '--edition', '2021', harness, '-o', binary, *link],
                   env=dict(os.environ, TMPDIR=str(target)), check=True, timeout=120)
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


def check_folds(binary):
    cases = [f'{name}:{n} {seed}'
             for name in ('fold_pump', 'fold_settle', 'fold_both', 'fold_sequence')
             for n, seed in ((0, 0), (1, 1), (100, 7), (1000, 2147483647))]
    rows = run(binary, 'cases', payload='\n'.join(cases) + '\n')
    if len(rows) != len(cases):
        raise RuntimeError('wrong number of fold results')
    for case, row in zip(cases, rows):
        hand, pruv = row.split('|')
        if hand != pruv:
            raise RuntimeError(f'{case}: hand {hand}, Pruv {pruv}')


def perf(binary, backend, rounds, reps):
    platform = 'PC Linux' if os.environ.get('ACTIONRUN_PC_LINUX') == '1' else 'loaded'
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
    cli.add_argument('--lair-copy', type=Path, help='source tree of Lair ea9c703a')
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
                print(f'Lair ea9c703a: {len(cases)} cases (seed {args.seed})', flush=True)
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
                        if case_failure:
                            return 1
                        check_folds(binary)
                        if args.only in (None, 'perf'):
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
