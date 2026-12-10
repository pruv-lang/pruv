#!/usr/bin/env python3
"""Compare the context-cap decision ports with Lair dc75b4738."""
import argparse
from collections import Counter, defaultdict
import importlib.util
import json
import os
from pathlib import Path
import statistics
import re
import shutil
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
SOURCES = ('src/backend/context-cap.ts', 'src/shared/context-limits.ts')
BACKENDS = ('rust', 'llvm')

MUTANTS = [
    ('default_off', 'Stored::Inherit => { return Some(auto_compact_default()); }',
     'Stored::Inherit => { return None; }'),
    ('default_250000', 'Stored::Inherit => { return Some(auto_compact_default()); }',
     'Stored::Inherit => { return Some(250000); }'),
    # The port has no token list; the mutant drops 200000 from the values `effective` accepts.
    ('no_200000', 'Stored::Tokens(n) => { return Some(n); }',
     'Stored::Tokens(n) => { if n == 200000 { return Some(150000); } return Some(n); }'),
    ('walk_ignores_off', 'Stored::Inherit => {}\n', 'Stored::Inherit => {}\n            Stored::Off => {}\n'),
    ('skip_parent_step', 'Some(parent) => { at = parent; }', 'Some(parent) => { return project; }'),
    ('step_bound_n_minus_1', 'while steps < n\n', 'while steps + 1 < n\n'),
    ('exclusive_cap', 'if tokens >= context_cap_tokens() { return Level::Cap; }',
     'if tokens > context_cap_tokens() { return Level::Cap; }'),
    ('skip_last_execution', 'if has_exec[i] { return Some(i); }',
     'if has_exec[i] && i + 1 < usize(len(has_exec)) { return Some(i); }'),
    ('ignore_slot', 'if has_exec[i] && same_slot[i] && has_max[i]', 'if has_exec[i] && has_max[i]'),
    ('ignore_failed_auto', 'return string_eq(vec_get::<String>(after_ids, i), turn) || auto_failed[i];',
     'return string_eq(vec_get::<String>(after_ids, i), turn);'),
    ('ignore_completed_record', 'if string_eq(vec_get::<String>(rec_after, i), turn) && rec_completed[i] { return false; }',
     'if string_eq(vec_get::<String>(rec_after, i), turn) && !rec_completed[i] { return false; }'),
    ('drain_active', 'return started && !active;\n', 'return started;\n'),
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
    if lair is None:
        lair = work / 'lair'
        for name in SOURCES:
            shown = subprocess.run(['git', '-C', str(LAIR), 'show', f'{COMMIT}:{name}'], capture_output=True)
            if shown.returncode:
                sys.exit(f'cannot read {COMMIT}:{name} from {LAIR}; pass --lair-copy DIR '
                         '(python3 work/gapfix14c7/prep_lair_copy.py bench/l3/ctxcapjudge)')
            path = lair / name
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_bytes(shown.stdout)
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
    if backend == 'llvm':
        clang = os.environ.get('PRUV_CLANG') or shutil.which('clang') or 'clang'
        link = llvm_lto.bench_link_args(clang, result['ll'], REPO / 'pruvc/runtime.c', 'gen', rustc=tools.RUSTC)
    harness = out / 'main.rs'
    harness.write_text(
        (HERE / 'harness.rs').read_text()
        .replace('@SOL@', result['rs']).replace('@HAND@', str(HERE / 'hand' / 'ctxcapjudge.rs'))
    )
    binary = out / 'runner'
    subprocess.run([tools.RUSTC, '-O', '--edition', '2021', str(harness),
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
    print(f"Fixed cases: {sum(1 for case in cases if case.get('fixed'))}", flush=True)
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


def measure(binary, lane, rounds):
    """One lane in its own process: ({cell: (ns, allocs, peak heap)}, max RSS in bytes)."""
    command = [str(binary), 'perf', lane, str(rounds)]
    linux = sys.platform.startswith('linux')
    if linux:
        command = ['/usr/bin/time', '-v', *command]
    else:
        child = ('import resource,subprocess,sys; c=subprocess.run(sys.argv[1:]); '
                 'print(resource.getrusage(resource.RUSAGE_CHILDREN).ru_maxrss, file=sys.stderr); sys.exit(c.returncode)')
        command = [sys.executable, '-c', child, *command]
    done = subprocess.run(command, capture_output=True, text=True, timeout=600, check=True)
    cells = {}
    for row in done.stdout.splitlines():
        _, cell, ns, allocs, peak = row.split()
        cells[cell] = (int(ns), int(allocs), int(peak))
    pattern = r'Maximum resident set size \(kbytes\):\s+(\d+)' if linux else r'(?m)^(\d+)$'
    rss = int(re.search(pattern, done.stderr)[1]) * (1024 if linux else 1)
    return cells, rss


def perf_run(tools, work, rounds, repeats):
    failed = False
    for backend in BACKENDS:
        try:
            binary, error = build(tools, backend, HERE / 'root.pruv', work / f'perf_{backend}')
            if error:
                raise RuntimeError(describe(error))
            runs = defaultdict(list)
            for k in range(repeats):
                for lane in (('hand', 'pruv') if k % 2 == 0 else ('pruv', 'hand')):
                    runs[lane].append(measure(binary, lane, rounds))
            for cell in runs['hand'][0][0]:
                hand, pruv = (statistics.median(cells[cell][0] for cells, _ in runs[lane]) for lane in ('hand', 'pruv'))
                ratios = [p[0][cell][0] / h[0][cell][0] for h, p in zip(runs['hand'], runs['pruv'])]
                memory = [runs[lane][0][0][cell][1:] for lane in ('hand', 'pruv')]
                print(f'smoke only | rs/{backend} {cell} median ns: hand {hand:g}, Pruv {pruv:g}, ratio {pruv / hand:.3f} '
                      f'(per run {min(ratios):.3f}-{max(ratios):.3f}); allocs/peak heap hand {memory[0]}, Pruv {memory[1]}')
            rss = [max(r for _, r in runs[lane]) for lane in ('hand', 'pruv')]
            print(f'smoke only | rs/{backend} max RSS hand {rss[0]}, Pruv {rss[1]}, ratio {rss[1] / rss[0]:.3f}')
        except (RuntimeError, subprocess.SubprocessError) as error:
            print(f'rs/{backend}: ERROR {error}', flush=True)
            failed = True
    return failed


def main():
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument('--only', choices=('cases', 'mutants', 'perf'))
    cli.add_argument('--seed', type=int, default=1)
    cli.add_argument('--random', type=int, default=2000)
    cli.add_argument('--rounds', type=int, default=15)
    cli.add_argument('--repeats', type=int, default=5, help='alternating hand / Pruv processes per back end')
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
            failed |= perf_run(tools, work, args.rounds, args.repeats)
        return int(failed)


if __name__ == '__main__':
    sys.exit(main())
