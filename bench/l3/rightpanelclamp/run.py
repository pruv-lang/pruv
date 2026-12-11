#!/usr/bin/env python3
"""Compare the numeric right panel width policy with the pinned Lair function."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import platform
import shutil
import statistics
import subprocess
import sys
import tempfile

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
sys.path.insert(0, str(REPO / 'tests'))
import llvm_lto  # noqa: E402

SEED = 0x6B17CA4D
MUTANTS = {
    'round_ratio_cap': (
        'f64_floor(area * 0.7), area - 360.0), 320.0)',
        'f64_round(area * 0.7), area - 360.0), 320.0)',
        'floor-ratio-cap',
    ),
    'omit_center_reserve': (
        'f64_min(f64_floor(area * 0.7), area - 360.0), 320.0)',
        'f64_floor(area * 0.7), 320.0)',
        'fractional-center-cap',
    ),
    'truncate_request': (
        'f64_min(f64_round(width), ceiling)',
        'f64_min(if width < 0.0 { f64_ceil(width) } else { f64_floor(width) }, ceiling)',
        'positive-half',
    ),
}


def run(command, payload=None, allow_failure=False):
    result = subprocess.run(
        [str(part) for part in command], cwd=HERE, input=payload, capture_output=True,
        text=True, encoding='utf-8', timeout=300,
    )
    if result.returncode and not allow_failure:
        raise RuntimeError(f'{command[0]} exited {result.returncode}\n{result.stdout}{result.stderr}')
    return result


def sha256(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def judge(args):
    if args.lair_copy:
        mode, source = 'copy', args.lair_copy.expanduser().resolve()
    else:
        mode = 'git'
        source = Path(os.environ.get('LAIR_REPO', Path.home() / 'Projects/lair')).expanduser().resolve()
    node = os.environ.get('NODE', 'node')
    data = json.loads(run([node, HERE / 'judge.mjs', mode, source, args.seed, args.generated]).stdout)
    print(f'JS {run([node, "--version"]).stdout.strip()} via {mode}: '
          f'{data["revision"]}:{data["sourcePath"]} SHA-256 {data["sha256"]}; '
          f'seed {args.seed:#010x}, {data["fixed"]} fixed + {data["generated"]} generated', flush=True)
    return data


def compile_port(backend, source, out, tools, *, flags=()):
    compiler, rustc, clang = tools
    out.mkdir()
    root = out / 'root.pruv'
    root.write_text(source, encoding='utf-8')
    manifest = out / 'pruv.json'
    shutil.copyfile(HERE / 'pruv.json', manifest)
    binding = out / 'port.rs'
    artifact = out / 'gen.ll' if backend == 'llvm' else binding
    command = [
        compiler, root, '--manifest', manifest, '--backend', backend, '-o', artifact,
        '--proof-cache', out.parent / 'proof', '--module-cache', out.parent / 'modules', *flags,
    ]
    if backend == 'llvm':
        command += ['--rust-bindings', binding]
    run(command)

    link = []
    if backend == 'llvm':
        link = llvm_lto.bench_link_args(clang, artifact, REPO / 'pruvc/runtime.c', rustc=rustc)
    main = out / 'main.rs'
    harness = (HERE / 'harness.rs').read_text(encoding='utf-8')
    main.write_text(harness.replace('@PORT@', str(binding)).replace('@HAND@', str(HERE / 'hand.rs')),
                    encoding='utf-8')
    executable = out / 'runner'
    run([rustc, '--edition=2021', '-O', main, '-o', executable, *link])
    return executable


def encode(cases):
    return ''.join(f'{width} {area}\n' for _, width, area, _ in cases)


def compare(executable, cases, payload):
    lines = run([executable], payload).stdout.splitlines()
    if len(lines) != len(cases):
        raise RuntimeError(f'{executable}: got {len(lines)} lines for {len(cases)} cases')
    mismatches = {}
    for (name, _, _, expected), line in zip(cases, lines):
        hand, port = line.split()
        if hand != expected:
            raise RuntimeError(f'{name}: independent Rust {hand} != JS {expected}')
        if port != expected:
            mismatches[name] = (port, expected)
    return mismatches


def exercise_mutants(backend, source, work, tools, cases, payload):
    for name, (old, new, witness) in MUTANTS.items():
        if source.count(old) != 1:
            raise RuntimeError(f'{name}: expected exactly one mutation site')
        changed = source.replace(old, new)
        # Diagnostic builds exercise runtime witnesses even when a mutant violates a proven contract.
        executable = compile_port(backend, changed, work / f'{backend}-{name}', tools, flags=('--no-verify',))
        mismatches = compare(executable, cases, payload)
        if witness not in mismatches:
            raise RuntimeError(f'{backend} {name}: fixed witness {witness} survived')
        print(f'{backend} {name}: JS killed at {witness}, got/expected bits '
              f'{mismatches[witness]}, {len(mismatches)} differing cases', flush=True)


def time_run(executable, lane, repetitions, fixture):
    with tempfile.TemporaryFile() as output:
        fixture.seek(0)
        proc = subprocess.Popen(
            [str(executable), lane, str(repetitions)], cwd=HERE,
            stdin=fixture, stdout=output, stderr=output,
        )
        _, status, usage = os.wait4(proc.pid, 0)
        proc.returncode = os.waitstatus_to_exitcode(status)
        output.seek(0)
        reply = output.read().decode('utf-8').strip()
    if proc.returncode:
        raise RuntimeError(f'{executable} {lane} exited {proc.returncode}: {reply}')
    ns, allocations, peak, rss_kib = reply.split()
    rusage_kib = usage.ru_maxrss / 1024 if sys.platform == 'darwin' else usage.ru_maxrss
    return float(ns), int(allocations), int(peak), float(rss_kib) or rusage_kib


def measure(executables, data, rounds):
    lanes = {
        'hand': (executables['rust'], 'hand'),
        'rust': (executables['rust'], 'port'),
        'llvm': (executables['llvm'], 'port'),
        'control': (executables['rust'], 'control'),
    }
    seeded = data['cases'][data['fixed']:]
    for group, cell in enumerate(('css-mixed', 'half-tie', 'cap-transition')):
        cases = seeded[group::5][:2048]
        repetitions = 4096
        samples = {lane: [] for lane in lanes}
        order = tuple(lanes)
        with tempfile.TemporaryFile() as fixture:
            fixture.write(encode(cases).encode('ascii'))
            for round_index in range(rounds):
                start = round_index % len(order)
                rotated = order[start:] + order[:start]
                if (round_index // len(order)) % 2:
                    rotated = rotated[::-1]
                for lane in rotated:
                    executable, mode = lanes[lane]
                    samples[lane].append(time_run(executable, mode, repetitions, fixture))
        print(f'{cell}: {len(cases)} predecoded pairs, {len(cases) * repetitions} calls/sample '
              f'(smoke, {platform.system()})', flush=True)
        hand_times = [sample[0] for sample in samples['hand']]
        hand_rss = statistics.median(sample[3] for sample in samples['hand'])
        for lane, values in samples.items():
            ns, allocations, peak, rss = map(statistics.median, zip(*values))
            ratio = ''
            if lane in ('rust', 'llvm'):
                paired_ratio = statistics.median(first[0] / second for first, second in zip(values, hand_times))
                ratio = f'; time/hand {paired_ratio:.6f}, RSS/hand {rss / hand_rss:.6f}'
            print(f'  {lane}: {ns:.4f} ns/call, {allocations:g} allocations, {peak:g} B timed peak heap, '
                  f'{rss:g} KiB max RSS{ratio}')
            print(f'    samples (ns/call, allocations, peak B, max RSS KiB) {values}')


def verify(args, data, work):
    compiler = Path(os.environ.get('PRUVC_RS', REPO / 'pruvc-rs/target/release/pruvc')).expanduser().resolve()
    if not compiler.is_file():
        raise RuntimeError('release pruvc missing; set PRUVC_RS to the existing release binary')
    rustc = os.environ.get('RUSTC') or shutil.which('rustc') or str(Path.home() / '.cargo/bin/rustc')
    clang = os.environ.get('PRUV_CLANG') or shutil.which('clang') or 'clang'
    tools = compiler, rustc, clang
    print(f'host {platform.platform()}; pruvc SHA-256 {sha256(compiler)}; '
          f'checkout {run(["git", "rev-parse", "HEAD"]).stdout.strip()}; '
          f'{run([rustc, "--version"]).stdout.strip()}', flush=True)
    print(f'Pruv SHA-256 {sha256(HERE / "root.pruv")}; hand SHA-256 {sha256(HERE / "hand.rs")}', flush=True)
    if 'llvm' in args.backends:
        plan = llvm_lto.plan(rustc, clang)
        print('LLVM link:', f'ThinLTO (LLVM {plan["major"]})' if 'major' in plan else plan['reason'], flush=True)

    cases = data['cases']
    payload = encode(cases)
    source = (HERE / 'root.pruv').read_text(encoding='utf-8')
    measured = {}
    for backend in args.backends:
        executable = compile_port(backend, source, work / backend, tools)
        mismatches = compare(executable, cases, payload)
        if mismatches:
            raise RuntimeError(f'{backend}: {len(mismatches)} mismatches: {list(mismatches.items())[:5]}')
        print(f'{backend}: {len(cases)} exact f64 results matched pinned JS and hand Rust', flush=True)
        if not args.no_mutants:
            exercise_mutants(backend, source, work, tools, cases, payload)
        if args.bench:
            trusted = compile_port(backend, source, work / f'{backend}-trusted', tools, flags=('--trust-callers',))
            mismatches = compare(trusted, cases, payload)
            if mismatches:
                raise RuntimeError(f'{backend} trusted entries changed outputs: {list(mismatches.items())[:5]}')
            measured[backend] = trusted
    if args.bench:
        measure(measured, data, args.bench)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--lair-copy', type=Path, help='root preserving the pinned Lair source path')
    parser.add_argument('--oracle-only', action='store_true', help='check pinned JS and fixtures without compiling')
    parser.add_argument('--seed', type=lambda value: int(value, 0), default=SEED)
    parser.add_argument('--generated', type=int, default=20_000)
    parser.add_argument('--backend', dest='backends', action='append', choices=('rust', 'llvm'))
    parser.add_argument('--no-mutants', action='store_true')
    parser.add_argument('--bench', type=int, default=0, metavar='ROUNDS')
    parser.add_argument('--shape-checked', action='store_true', help='confirm zero reviewed structural differences')
    args = parser.parse_args()
    args.backends = tuple(dict.fromkeys(args.backends or ('rust', 'llvm')))
    if args.generated < 0 or not 0 < args.seed < 2**32:
        parser.error('expected a nonnegative generated count and a nonzero unsigned 32-bit seed')
    if args.bench and (args.bench < 5 or args.generated < 10_240 or not args.shape_checked
                      or args.oracle_only or set(args.backends) != {'rust', 'llvm'}):
        parser.error('smoke needs five rounds, both compiled lanes, 10240 seeded cases and --shape-checked')
    data = judge(args)
    if not args.oracle_only:
        with tempfile.TemporaryDirectory(prefix='ahb_', dir='/tmp') as temp:
            print(f'temporary build: {temp} (removed on exit)', flush=True)
            verify(args, data, Path(temp))


if __name__ == '__main__':
    main()
