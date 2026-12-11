#!/usr/bin/env python3
"""Case, mutant, structure and perf-smoke checks for the Lair fc7754176 action runner port (src/backend/automation/action-runner.ts)."""
import argparse
from collections import defaultdict
import importlib.util
import itertools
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
COMMIT = 'fc7754176'
MUTANTS = (
    ('pump_gate_order', 'if closed || closing { return PumpGate::Stop; }\n    if running { return PumpGate::Mark; }', 'if running { return PumpGate::Mark; }\n    if closed || closing { return PumpGate::Stop; }'),
    ('pump_head_order', 'if claimed { return HeadVerdict::Interrupted; }\n    if state == EventState::Waiting { return HeadVerdict::Hold; }', 'if state == EventState::Waiting { return HeadVerdict::Hold; }\n    if claimed { return HeadVerdict::Interrupted; }'),
    ('pump_due_equal', 'if due > now_ms { return HeadVerdict::WaitDue; }', 'if due >= now_ms { return HeadVerdict::WaitDue; }'),
    ('pump_manual', 'rewrite = manual;\n', 'rewrite = true;\n'),
    ('pump_blocked', 'if rewrite { return HeadVerdict::RewriteBlocked; }', 'if rewrite { return HeadVerdict::Blocked; }'),
    ('arm_clamp', 'if at_ms > now_ms { return Some(at_ms - now_ms); }', 'if at_ms > now_ms { return Some(at_ms); }'),
    ('launch_delivery_gate', 'if has_session && has_deliver_fn { return LaunchHead::Deliver; }', 'if has_session || has_deliver_fn { return LaunchHead::Deliver; }'),
    ('launch_claim', 'if scheduled { return LaunchTail::ClaimRun; }', 'if !scheduled { return LaunchTail::ClaimRun; }'),
    ('launch_keep', 'Some(a) => { return !a && !closed && gen_now == gen_start; }', 'Some(a) => { return !closed && gen_now == gen_start; }'),
    ('run_record_timeout', 'if timed_out { return RunRecord::Timeout; }', 'if timed_out { return RunRecord::Ok; }'),
    ('run_record_retry', 'if res == ScriptResult::Retry { return RunRecord::Fail; }', 'if res == ScriptResult::Retry { return RunRecord::Ok; }'),
    ('unchanged_as_ok', 'if res == ScriptResult::Unchanged { return RunRecord::Empty; }', 'if res == ScriptResult::Unchanged { return RunRecord::Ok; }'),
    ('crash_generation', 'return !closed && gen_now == gen_start;\n}', 'return !closed;\n}'),
    ('crash_attempt', 'return attempts + 1; }', 'return attempts; }'),
    ('finally_wake', 'Some(w) => { missed = w == gen_now; }', 'Some(w) => { missed = w == gen_start; }'),
    ('retry_boundary', 'return res == ScriptResult::Retry && attempts + 1 > retry_max && !deliver_failed;', 'return res == ScriptResult::Retry && attempts + 1 >= retry_max && !deliver_failed;'),
    ('retry_delivery', 'if attempts + 1 > retry_max { return SettleKind::GaveUp; }', 'if attempts > retry_max { return SettleKind::GaveUp; }'),
    ('retry_exponent', 'while i < next_attempts && seconds < 3600', 'while i + 1 < next_attempts && seconds < 3600'),
    ('retry_cap', 'if seconds > 3600 { seconds = 3600; }', 'if seconds > 3600 { seconds = 3599; }'),
    ('trace_limit', 'if steps_len > 30 { return steps_len - 30; }', 'if steps_len > 30 { return steps_len - 29; }'),
    ('trace_number', 'None => { return index + 1; }', 'None => { return index; }'),
    ('commit_callback', 'closed_cb: closed_state && has_result && has_closed_cb', 'closed_cb: closed_state && has_closed_cb'),
    ('calm_when_closed', 'calm: closed_state && unchanged && !closed', 'calm: closed_state && unchanged'),
    ('commit_report', '{ return !reported; }', '{ return reported; }'),
    ('close_unsaved_states', 'if e == EventState::Pending { rewrite = states.pending; }', 'if e == EventState::Pending { rewrite = !states.pending; }'),
    ('stop_close_unsaved', 'close_events: !closed, close_unsaved: has_slot }', 'close_events: !closed, close_unsaved: !has_slot }'),
    ('comeback_match', 'if string_eq(head, waiting) {', 'if true {'),
)
PERF_CELLS = ('fold_both_M', 'fold_sequence_L', 'pump_head_tiny', 'settle_kind_tiny')


def shapes(path):
    """Every fn (name, parameter names, in order), every type (fields / variants) and the loop count of one file."""
    body = path.read_text()
    fns = [(name, re.findall(r'(?:^|,)\s*(?:(?:mut|take|inout) )?(\w+)\s*:', params))
           for name, params in re.findall(r'^(?:pub )?fn (\w+)\(([^)]*)\)', body, re.M)]
    types = []
    for kind, name, members in re.findall(r'^pub (enum|struct) (\w+)\s*\{([^}]*)}', body, re.M):
        pattern = r'(\w+)\s*:' if kind == 'struct' else r'\w+'
        types.append((kind, name, re.findall(pattern, members)))
    return fns, types, len(re.findall(r'^\s*while\s+', body, re.M))


def structure():
    hand, pruv = shapes(HAND), shapes(ROOT)
    differences = [pair for index in (0, 1) for pair in itertools.zip_longest(hand[index], pruv[index])
                   if pair[0] != pair[1]]
    differences += [] if hand[2] == pruv[2] else [(f'{hand[2]} loops', f'{pruv[2]} loops')]
    for hand_item, pruv_item in differences[:4]:
        print(f'  hand {hand_item}\n  pruv {pruv_item}')
    if not hand[0] or differences:
        raise RuntimeError(f'structure differs: {len(differences)}')
    source = ROOT.read_text()
    invalid = [name for name, old, _ in MUTANTS if source.count(old) != 1]
    if invalid:
        raise RuntimeError(f'non-unique mutation sites: {invalid}')
    print(f'structure: {len(pruv[0])} fns, {len(pruv[1])} types, {pruv[2]} loops, differences=0', flush=True)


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
    judged = subprocess.run(command, text=True, capture_output=True, timeout=120)
    if judged.returncode:
        raise RuntimeError(f'judge exit code {judged.returncode}: {judged.stderr}')
    print(next(line for line in judged.stderr.splitlines() if line.startswith('fixed cases:')), flush=True)
    for row in judged.stdout.splitlines():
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
            name, lane, ns, allocs, peak = row.split()
            if name != cell or lane not in ('hand', 'pruv'):
                raise RuntimeError(f'unexpected sample: {row}')
            samples[lane].append((float(ns), float(allocs), float(peak)))
        h, p = (samples[lane] for lane in ('hand', 'pruv'))
        if len(h) != rounds or len(p) != rounds:
            raise RuntimeError(f'{cell}: wrong number of smoke samples')
        ht, ha, hp = map(median, zip(*h))
        pt, pa, pp = map(median, zip(*p))
        paired = [b[0] / a[0] for a, b in zip(h, p)]
        rss = defaultdict(list)
        for turn in range(rounds):
            for lane in ('hand', 'pruv') if turn % 2 == 0 else ('pruv', 'hand'):
                rss[lane].append(int(run(binary, 'rss', cell, lane, str(reps))[0]))
        hr, pr = (median(rss[lane]) for lane in ('hand', 'pruv'))
        resident = f'{hr:g}/{pr:g} kB ({pr / hr:.3f}x)' if hr else 'not read'
        print(f'rs/{backend} {cell}: hand {ht:.2f} ns/call, Pruv {pt:.2f} ns/call, median ratio {median(paired):.3f}x, '
              f'max paired {max(paired):.3f}x, allocs/call {ha:g}/{pa:g}, peak heap {hp:g}/{pp:g} B, '
              f'max RSS {resident} (smoke, {platform})', flush=True)


def main():
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument('--only', choices=('structure', 'cases', 'hand', 'mutants', 'perf'))
    cli.add_argument('--lair-copy', type=Path, help=f'source tree of Lair {COMMIT}')
    cli.add_argument('--backend', choices=BACKENDS, help='run cases or smoke on this back end only')
    cli.add_argument('--seed', type=int, default=1)
    cli.add_argument('--random', type=int, default=1000)
    cli.add_argument('--rounds', type=int, default=9)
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
                print(f'Lair {COMMIT}: {len(cases)} cases (seed {args.seed})', flush=True)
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
