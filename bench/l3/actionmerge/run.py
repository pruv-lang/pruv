#!/usr/bin/env python3
"""Compare the task action settings port against the pinned Lair implementation."""
import argparse
from collections import defaultdict
import importlib.util
import json
import os
import shutil
from pathlib import Path
import statistics
import subprocess
import sys
import tempfile

sys.dont_write_bytecode = True
HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
sys.path.insert(0, str(REPO / 'tests'))
import llvm_lto  # noqa: E402
LAIR = Path(os.environ.get('LAIR_REPO', str(Path.home() / 'Projects/lair')))
COMMIT = 'dc75b4738'
SOURCES = ('src/backend/automation/action-requests.ts', 'src/shared/task-actions.ts',
           'src/shared/schedules.ts')
BACKENDS = ('rust', 'llvm')
MUTANTS = (
    ('command_limit', 'if count < 1 || count > command_max()', 'if count < 1 || count >= command_max()'),
    ('c1_end', 'u8(s[i + 1]) <= 159)\n        ||', 'u8(s[i + 1]) < 159)\n        ||'),
    ('session_tab', '|| has_control(session, start, end, false)',
     '|| has_control(session, start, end, true)'),
    ('idle_min', 'if !within(n.idle, field_min(Field::Idle), field_max(Field::Idle)) {',
     'if !within(n.idle, field_min(Field::Idle) + 1, field_max(Field::Idle)) {'),
    ('stored_before_patch', 'Patch::Value => { return Pick::Patch; }',
     'Patch::Value => { if has_stored { return Pick::Stored; } return Pick::Patch; }'),
    ('retry_before_idle', """    if !within(n.idle, field_min(Field::Idle), field_max(Field::Idle)) {
        return Check::Range(Field::Idle);
    }
    if !within(n.retry, field_min(Field::RetryMax), field_max(Field::RetryMax)) {
        return Check::Range(Field::RetryMax);
    }
""", """    if !within(n.retry, field_min(Field::RetryMax), field_max(Field::RetryMax)) {
        return Check::Range(Field::RetryMax);
    }
    if !within(n.idle, field_min(Field::Idle), field_max(Field::Idle)) {
        return Check::Range(Field::Idle);
    }
"""),
    ('chain_before_deliver', """    let deliver_result: Check = deliver_check(deliver, session, prefix);
""", """    let chain_first: Check = chain_check(chain);
    if chain_first != Check::Ok {
        return chain_first;
    }
    let deliver_result: Check = deliver_check(deliver, session, prefix);
"""),
    ('session_limit_199', 'units(session, start, end) > session_max()', 'units(session, start, end) > session_max() - 1'),
    ('prefix_uses_session_max', 'if units(prefix, 0, usize(len(prefix))) > value_max() {',
     'if units(prefix, 0, usize(len(prefix))) > session_max() {'),
    ('null_chain_absent', """        Some(c) => {
""", """        Some(c) => {
            if c.depth == None && c.root == None && c.hour == None {
                return Check::Ok;
            }
"""),
)


def driver(work):
    spec = importlib.util.spec_from_file_location(
        'actionmerge_common', HERE.parent / 'supervisor' / 'common.py')
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    tools, _ = module.configure(work)
    return tools


def write_harness(target, generated=''):
    target.write_text((HERE / 'harness.rs').read_text()
                      .replace('@HAND@', str(HERE / 'hand' / 'actionmerge.rs'))
                      .replace('@SOL@', generated))


def build_hand(work):
    harness = work / 'harness.rs'
    write_harness(harness)
    runner = work / 'hand-runner'
    rustc = (os.environ.get('RUSTC') or shutil.which('rustc')
             or Path.home() / '.cargo/bin/rustc')
    subprocess.run([rustc, '-O', '--edition', '2021', '--cfg', 'hand_only',
                    harness, '-o', runner], check=True, timeout=120)
    return runner


def fixtures(work, args):
    lair = args.lair_copy
    if lair is None:
        lair = work / 'lair'
        if not LAIR.is_dir():
            raise RuntimeError(f'{LAIR} is missing. Supply --lair-copy at {COMMIT}.')
        for source in SOURCES:
            target = lair / source
            target.parent.mkdir(parents=True, exist_ok=True)
            target.write_bytes(subprocess.check_output(
                ['git', '-C', LAIR, 'show', f'{COMMIT}:{source}'], timeout=30))
    stdout = subprocess.check_output(
        ['node', HERE / 'judge.mjs', lair, str(args.seed), str(args.random)],
        text=True, timeout=120)
    return json.loads(stdout)


def build(tools, source, target, backend):
    target.mkdir()
    manifest = source.with_name('pruv.json')
    result = tools.compile_pruv('rs', str(source), str(target), backend,
                                ['--manifest', str(manifest)])
    if result['rc']:
        return None, result
    harness = target / 'harness.rs'
    write_harness(harness, result['rs'])
    args = []
    if backend == 'llvm':
        clang = os.environ.get('PRUV_CLANG') or shutil.which('clang') or 'clang'
        args = llvm_lto.bench_link_args(clang, result['ll'], REPO / 'pruvc' / 'runtime.c', rustc=tools.RUSTC)
    runner = target / 'runner'
    subprocess.run([tools.RUSTC, '-O', '--edition', '2021', harness, '-o', runner, *args],
                   check=True, timeout=120)
    return runner, None


def runner_output(runner, *args, input=None):
    result = subprocess.run([runner, *args], input=input, text=True,
                            capture_output=True, timeout=180)
    if result.returncode:
        raise RuntimeError(f'runner exit {result.returncode}: {result.stderr}')
    return result.stdout


def case_results(runner, cases, lanes=2):
    payload = ''.join(case['input'] + '\n' for case in cases)
    rows = [row.split('|') for row in runner_output(runner, 'cases', input=payload).splitlines()]
    if len(rows) != len(cases) or any(len(row) != lanes for row in rows):
        raise RuntimeError(f'malformed runner output: {len(rows)} rows for {len(cases)} cases')
    return rows


def differences(cases, rows, lane):
    return [(case['input'], case['expected'], row[lane])
            for case, row in zip(cases, rows) if case['expected'] != row[lane]]


def report_cases(cases, rows, lane, name):
    bad = differences(cases, rows, lane)
    print(f'{name}: {len(cases) - len(bad)} passed, {len(bad)} failed')
    for row, expected, actual in bad[:5]:
        print(f'  {row[:200]}: expected {expected}, got {actual}')
    return bool(bad)


def describe(error):
    return error['errors'] or error['stderr'] or f"exit {error['rc']}"


def mutants(tools, work, cases):
    original = (HERE / 'root.pruv').read_text()
    killed = 0
    for name, before, after in MUTANTS:
        folder = work / name
        folder.mkdir()
        source = folder / 'root.pruv'
        if original.count(before) != 1:
            print(f'{name}: missing or ambiguous mutation site')
            continue
        source.write_text(original.replace(before, after))
        (folder / 'pruv.json').write_bytes((HERE / 'pruv.json').read_bytes())
        try:
            runner, error = build(tools, source, folder / 'build', 'rust')
            if error:
                errors = error['errors']
                if errors and all(item.get('stage') == 'verify' for item in errors):
                    killed += 1
                    print(f"{name}: killed by proof ({errors[0]['code']})")
                else:
                    print(f'{name}: ERROR {describe(error)}')
                continue
            bad = differences(cases, case_results(runner, cases), 1)
            killed += bool(bad)
            print(f'{name}: killed by judge ({len(bad)} cases)' if bad else f'{name}: SURVIVED')
        except (RuntimeError, subprocess.SubprocessError) as error:
            print(f'{name}: ERROR {error}')
    print(f'{killed}/{len(MUTANTS)} mutants killed')
    return killed != len(MUTANTS)


def perf(runner, backend, rounds):
    samples = defaultdict(list)
    for row in runner_output(runner, 'perf', str(rounds)).splitlines():
        lane, cell, ns = row.split()
        samples[lane, cell].append(int(ns))
    for cell, count in (('command_L', 100_000), ('check_all_M', 100_000), ('merge_pick', 1_000_000),
                        ('numbers_M', 1_000_000)):
        hand, pruv = (samples[lane, cell] for lane in ('hand', 'pruv'))
        if len(hand) != rounds or len(pruv) != rounds:
            raise RuntimeError(f'incomplete perf samples for {cell}')
        h, p = statistics.median(hand), statistics.median(pruv)
        print(f'rs/{backend} {cell}: smoke n={count}, hand={h:g} ns, Pruv={p:g} ns, {p/h:.3f}x')
        memory = {lane: runner_output(runner, 'mem', lane, cell).split() for lane in ('hand', 'pruv')}
        print(f'rs/{backend} {cell}: ' + ', '.join(
            f'{name} hand={memory["hand"][i]} Pruv={memory["pruv"][i]}'
            for i, name in enumerate(('allocs', 'peak_heap_bytes', 'max_rss_bytes'))))


def main():
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument('--only', choices=('cases', 'mutants', 'perf'))
    cli.add_argument('--hand-only', action='store_true', help='compare the handwritten Rust to the judge without Pruv')
    cli.add_argument('--rounds', type=int, default=5)
    cli.add_argument('--lair-copy', type=Path, help=f'source tree containing the pinned files at {COMMIT}')
    cli.add_argument('--seed', type=int, default=1)
    cli.add_argument('--random', type=int, default=2000)
    args = cli.parse_args()
    if args.rounds < 1 or args.random < 0:
        cli.error('rounds must be positive and random must be nonnegative')
    if args.hand_only and args.only not in (None, 'cases'):
        cli.error('--hand-only supports only cases')
    with tempfile.TemporaryDirectory(prefix='run-', dir=HERE) as folder:
        work = Path(folder)
        os.environ['TMPDIR'] = str(work)
        cases = None
        if args.only != 'perf':
            report = fixtures(work, args)
            cases = report['cases']
            print(f"Lair {COMMIT}: {len(cases)} fixtures ({report['fixed']} fixed odd-input cases, seed {args.seed}), "
                  f"{report['kd1']} KD-1 differences between spec and original", flush=True)
            for example in report['kd1Examples']:
                print(f"  {example['label']}: spec={example['expected']}, original={example['original']}")
        if args.hand_only:
            runner = build_hand(work)
            return int(report_cases(cases, case_results(runner, cases, 1), 0, 'hand'))
        tools = driver(work)
        failed = False
        if args.only != 'mutants':
            for backend in BACKENDS:
                try:
                    runner, error = build(tools, HERE / 'root.pruv', work / backend, backend)
                    if error:
                        raise RuntimeError(describe(error))
                    if cases is not None:
                        rows = case_results(runner, cases)
                        for lane, name in enumerate(('hand', 'Pruv')):
                            failed |= report_cases(cases, rows, lane, f'rs/{backend} {name}')
                    if args.only in (None, 'perf'):
                        perf(runner, backend, args.rounds)
                except (RuntimeError, subprocess.SubprocessError) as error:
                    print(f'rs/{backend}: ERROR {error}', flush=True)
                    failed = True
        if args.only in (None, 'mutants'):
            failed |= mutants(tools, work, cases)
        return int(failed)


if __name__ == '__main__':
    sys.exit(main())
