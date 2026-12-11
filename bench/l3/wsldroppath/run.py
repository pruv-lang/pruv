#!/usr/bin/env python3
"""Compare wsl_path against Lair fc7754176:src/renderer/terminal.ts:982–985."""
import argparse
import json
import os
from pathlib import Path
import platform
import shutil
import statistics
import subprocess
import sys
import tempfile

sys.dont_write_bytecode = True

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
ROOT = HERE / 'root.pruv'
HAND = HERE / 'hand/wsldroppath.rs'
WORK = HERE / 'work'
sys.path.insert(0, str(REPO / 'tests'))
import llvm_lto


def tool(name):
    return os.environ.get(name.upper()) or shutil.which(name) or Path.home() / '.cargo/bin' / name


def execute(command, **kwargs):
    return subprocess.run([str(arg) for arg in command], cwd=HERE, encoding='utf-8',
                          capture_output=True, timeout=900, **kwargs)


def passed(result):
    if result.returncode:
        raise RuntimeError(f'{result.args[0]} exited {result.returncode}:\n{result.stdout}{result.stderr}')
    return result.stdout


def build_port(directory, backend, source=ROOT):
    directory.mkdir()
    binding = directory / 'port.rs'
    ir = directory / 'port.ll'
    compiler = os.environ.get('PRUVC_RS') or REPO / 'pruvc-rs/target/release' / (
        'pruvc.exe' if os.name == 'nt' else 'pruvc')
    command = [compiler, source, '--manifest', source.with_name('pruv.json'),
               '--proof-cache', directory / 'proof', '--backend', backend]
    if backend == 'llvm':
        command += ['--emit', 'll', '-o', ir, '--rust-bindings', binding]
    else:
        command += ['--emit', 'rs', '-o', binding]
    return execute(command), binding, ir


def build_host(directory, binding=None, ir=None, count_alloc=False):
    directory.mkdir()
    link = []
    cfg = []
    source = (HERE / 'harness.rs').read_text(encoding='utf-8').replace('@HAND@', HAND.as_posix())
    if binding:
        source = source.replace('@PORT@', binding.as_posix())
        cfg += ['--cfg', 'port_lane']
    if count_alloc:
        cfg += ['--cfg', 'count_alloc']
    rustc = str(tool('rustc'))
    if ir:
        clang = os.environ.get('PRUV_CLANG') or str(tool('clang'))
        link, error = llvm_lto.host_objects(rustc, clang, str(ir), str(REPO / 'pruvc/runtime.c'),
                                           str(directory), 'port')
        if error:
            raise RuntimeError(error)
    main = directory / 'main.rs'
    main.write_text(source, encoding='utf-8')
    exe = directory / ('runner.exe' if os.name == 'nt' else 'runner')
    passed(execute([rustc, '--edition=2021', '-O', *cfg, main, '-o', exe, *link]))
    return exe


def judged(args):
    copy = str(args.lair_copy.resolve()) if args.lair_copy else ''
    result = execute([tool('node'), HERE / 'judge.mjs', copy, args.seed, args.random])
    rows = [line.split('\t') for line in passed(result).splitlines()]
    print(result.stderr.rstrip(), flush=True)
    inputs, expected = zip(*rows)
    return '\n'.join(inputs) + '\n', expected


def mismatches(exe, lane, cases):
    inputs, expected = cases
    actual = passed(execute([exe, 'cases', lane], input=inputs)).splitlines()
    if len(actual) != len(expected):
        raise RuntimeError(f'{lane}: expected {len(expected)} results, received {len(actual)}')
    return [(i, want, got) for i, (want, got) in enumerate(zip(expected, actual), 1) if want != got]


def compare(exe, lane, label, cases):
    errors = mismatches(exe, lane, cases)
    print(f'{label}: {len(cases[1])} compared, {len(errors)} differences', flush=True)
    for row, expected, actual in errors[:5]:
        path = cases[0].splitlines()[row - 1]
        print(f'  {row}: input {path[:160]}, expected {expected[:160]}, actual {actual[:160]}')
    return not errors


TAIL_LOOP = """    for c in tail.chars()
      invariant len(output) == index(c) + 7
    {
        if c == '\\\\' {
"""
MUTANTS = [
    ('no-drive-fold', 'if upper {', 'if false {'),
    ('accept-digit-drive', 'let lower: bool = 97 <= drive && drive <= 122;',
     'let lower: bool = (97 <= drive && drive <= 122) || (48 <= drive && drive <= 57);'),
    ('accept-line-terminators', "if c == '\\n' || c == '\\r' || c == '\\u{2028}' || c == '\\u{2029}' {",
     'if false {'),
    ('collapse-separators', TAIL_LOOP,
     """    let mut previous_sep: bool = true;
    for c in tail.chars()
      invariant len(output) == index(c) + 7
    {
        let sep: bool = c == '\\\\' || c == '/';
        if sep && previous_sep {
            continue;
        }
        previous_sep = sep;
        if c == '\\\\' {
"""),
    ('replace-only-first-backslash', TAIL_LOOP,
     """    let mut replaced: bool = false;
    for c in tail.chars()
      invariant len(output) == index(c) + 7
    {
        if !replaced && c == '\\\\' {
            replaced = true;
"""),
]


def mutants(work, cases):
    source = ROOT.read_text(encoding='utf-8')
    killed = 0
    for name, old, new in MUTANTS:
        if source.count(old) != 1:
            raise RuntimeError(f'stale mutation: {name}')
        folder = work / name
        folder.mkdir()
        root = folder / 'root.pruv'
        root.write_text(source.replace(old, new, 1), encoding='utf-8')
        shutil.copyfile(HERE / 'pruv.json', folder / 'pruv.json')
        result, binding, _ = build_port(folder / 'build', 'rust', root)
        if result.returncode:
            if name != 'collapse-separators' or 'invariant_preserved' not in result.stdout + result.stderr:
                passed(result)
            print(f'mutant {name}: killed by verify/invariant_preserved', flush=True)
            killed += 1
            continue
        host = build_host(folder / 'host', binding)
        errors = mismatches(host, 'port', cases)
        if errors:
            killed += 1
            print(f'mutant {name}: killed by case {errors[0][0]} ({len(errors)} differences)', flush=True)
        else:
            print(f'mutant {name}: survived', flush=True)
    print(f'mutants: {killed}/{len(MUTANTS)} killed', flush=True)
    return killed == len(MUTANTS)


def perf_cases():
    tails = [f"{chr(65 + i % 26)}:/Box{i}:Meta/../葉😀\\" + "Sub\\x/𝄞\\y/" * 114
             for i in range(64)]
    endings = ('\n', '\r', '\u2028', '\u2029')
    prefixes = ('', 'C', 'C:', 'C:foo', '0:/x', 'é:/x', '//box', '\\\\b')
    return {
        'short-prefix-fail': (200_000, [prefixes[i % len(prefixes)] for i in range(64)]),
        'long-valid': (1_000, tails),
        'late-invalid': (1_500, [tail + endings[i % len(endings)] for i, tail in enumerate(tails)]),
    }


def sample(exe, lane, loops, payload):
    return json.loads(passed(execute([exe, 'perf', lane, loops], input=payload)))


def alternating_samples(exe, loops, payload, rounds):
    samples = {'hand': [], 'port': []}
    for round_index in range(rounds):
        order = ('hand', 'port') if round_index % 2 == 0 else ('port', 'hand')
        for lane in order:
            samples[lane].append(sample(exe, lane, loops, payload))
    return samples


def performance(backend, fast, counted, rounds):
    for cell, (loops, inputs) in perf_cases().items():
        payload = ''.join(path.encode('utf-8').hex() + '\n' for path in inputs)
        runs = alternating_samples(fast, loops, payload, rounds)
        memory = alternating_samples(counted, loops, payload, rounds)
        digests = {row['digest']
                   for group in (runs, memory)
                   for samples in group.values() for row in samples}
        if len(digests) != 1:
            raise RuntimeError(f'{backend}/{cell}: consumed-result digests differ')
        summary = {}
        for lane, rows in runs.items():
            times = [row['elapsed_ns'] for row in rows]
            allocations = {row['allocations'] for row in memory[lane]}
            if len(allocations) != 1:
                raise RuntimeError(f'{backend}/{cell}/{lane}: allocation counts differ across pairs')
            summary[lane] = {
                'times_ns': times,
                'median_ns': statistics.median(times),
                'allocations': allocations.pop(),
                'peak_heap_bytes': max(row['peak_heap_bytes'] for row in memory[lane]),
                'max_rss_bytes': max(row['max_rss_bytes'] for row in rows),
            }
        ratio = summary['port']['median_ns'] / summary['hand']['median_ns']
        print(json.dumps({'backend': backend, 'cell': cell, 'calls': loops * len(inputs),
                          'rounds': rounds, 'ratio_port_over_hand': ratio,
                          'digest': digests.pop(), **summary}), flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--only', choices=('cases', 'mutants', 'perf'), default='cases')
    parser.add_argument('--lair-copy', type=Path)
    parser.add_argument('--seed', type=int, default=294243)
    parser.add_argument('--random', type=int, default=20_000)
    parser.add_argument('--rounds', type=int, default=6)
    parser.add_argument('--artifacts', type=Path, help='empty directory for inspecting generated output')
    args = parser.parse_args()
    if args.random < 0 or not 0 < args.seed <= 0xffffffff:
        parser.error('expected a nonnegative count and a nonzero u32 seed')
    if args.rounds < 5:
        parser.error('performance requires at least five paired rounds')

    print(f'machine: {platform.node()} {platform.system()} {platform.machine()} {platform.release()}', flush=True)
    WORK.mkdir(exist_ok=True)
    if args.artifacts:
        work = args.artifacts.resolve()
        work.mkdir(exist_ok=True)
        if any(work.iterdir()):
            parser.error('--artifacts requires an empty directory')
        return run(work, args)
    with tempfile.TemporaryDirectory(prefix='run-', dir=WORK) as temporary:
        return run(Path(temporary), args)


def run(work, args):
    cases = judged(args) if args.only != 'perf' else None
    if args.only == 'mutants':
        return 0 if mutants(work, cases) else 1

    ok = True
    if cases:
        ok = compare(build_host(work / 'hand'), 'hand', 'hand/Rust', cases)
    for backend in ('rust', 'llvm'):
        result, binding, ir = build_port(work / backend, backend)
        if result.returncode:
            print(f'{backend}: 0 compared, {len(cases[1]) if cases else 0} blocked by compiler',
                  file=sys.stderr, flush=True)
            print(result.stdout + result.stderr, file=sys.stderr)
            ok = False
            continue
        ir = ir if backend == 'llvm' else None
        exe = build_host(work / f'{backend}-host', binding, ir)
        if cases:
            matched = compare(exe, 'port', f'pruv/{backend}', cases)
            ok = ok and matched
        else:
            counted = build_host(work / f'{backend}-memory', binding, ir, count_alloc=True)
            performance(backend, exe, counted, args.rounds)
    return 0 if ok else 1


if __name__ == '__main__':
    sys.exit(main())
