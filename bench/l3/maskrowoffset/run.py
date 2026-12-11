#!/usr/bin/env python3
"""Judge the pinned host and both verified scalar backends."""
import argparse
import os
from pathlib import Path
import platform
import re
import shutil
import statistics
import subprocess
import sys
import tempfile
import time

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
sys.path.insert(0, str(REPO / 'tests'))
sys.dont_write_bytecode = True
import llvm_lto


def tool(name):
    return shutil.which(name) or str(Path.home() / '.cargo' / 'bin' / name)


def run(argv, **kwargs):
    result = subprocess.run([str(arg) for arg in argv], cwd=REPO, text=True,
                            stdout=subprocess.PIPE, timeout=600, **kwargs)
    result.check_returncode()
    return result.stdout


def build(directory, compiler, backend, show_shape):
    directory.mkdir()
    binding = directory / 'port.rs'
    output = directory / 'port.ll' if backend == 'llvm' else binding
    command = [compiler, HERE / 'root.pruv', '--manifest', HERE / 'pruv.json',
               '--backend', backend, '--trust-callers', '-o', output]
    if backend == 'llvm':
        command.extend(['--rust-bindings', binding])
    run(command)
    rustc = os.environ.get('RUSTC') or tool('rustc')
    link = []
    if backend == 'llvm':
        clang = os.environ.get('PRUV_CLANG') or tool('clang')
        print(f'LLVM link: {llvm_lto.plan(rustc, clang)}', flush=True)
        link = llvm_lto.bench_link_args(clang, output, REPO / 'pruvc' / 'runtime.c', rustc=rustc)
    if show_shape:
        functions = re.findall(r'^(?:pub )?fn byte_offset[^\n]*\{\n.*?^\}', binding.read_text(), re.M | re.S)
        assert functions
        print('\n'.join(functions), flush=True)
        if backend == 'llvm':
            definitions = re.findall(r'^define [^\n]*byte_offset[^\n]*\{\n.*?^\}', output.read_text(), re.M | re.S)
            assert definitions
            print('\n'.join(definitions), flush=True)
    host = directory / 'main.rs'
    hand = HERE / 'hand' / f'{HERE.name}.rs'
    host.write_text((HERE / 'harness.rs').read_text().replace('@HAND@', str(hand)).replace('@PORT@', str(binding)))
    executable = directory / ('runner.exe' if os.name == 'nt' else 'runner')
    run([rustc, '--edition=2021', '-O', host, '-o', executable, *link])
    return executable


def quiet_cpu():
    if sys.platform != 'linux':
        return []

    def ticks():
        lines = Path('/proc/stat').read_text().splitlines()
        return {int(row[0][3:]): (sum(map(int, row[1:9])), int(row[4]))
                for row in map(str.split, lines) if re.fullmatch(r'cpu[0-9]+', row[0])}

    before = ticks()
    time.sleep(0.25)
    after = ticks()
    candidates = []
    for cpu in os.sched_getaffinity(0):
        total = after[cpu][0] - before[cpu][0]
        idle = after[cpu][1] - before[cpu][1]
        if total:
            candidates.append((idle / total, cpu, idle, total))
    fraction, cpu, idle, total = max(candidates)
    if fraction < 0.9:
        raise RuntimeError(f'No quiet CPU available; best CPU {cpu} idle {idle}/{total} ticks')
    print(f'Smoke CPU {cpu}, sampled idle {idle}/{total} ticks', flush=True)
    return ['taskset', '-c', str(cpu)]


def sample(executable, lane, payload, affinity):
    mac = sys.platform == 'darwin'
    timer = ['/usr/bin/time', '-l'] if mac else ['/usr/bin/time', '-f', '%M']
    result = subprocess.run([*affinity, *timer, str(executable), f'time-{lane}'], input=payload,
                            capture_output=True, text=True, check=True, timeout=90)
    ns, allocations, peak = map(float, result.stdout.split())
    rss = (int(re.search(r'(\d+)\s+maximum resident set size', result.stderr)[1]) / 1024
           if mac else int(result.stderr.strip()))
    return ns, allocations, peak, rss


def bench(executable, backend, payload, rounds):
    affinity = quiet_cpu()
    samples = {'hand': [], 'port': []}
    for repeat in range(rounds):
        order = ('hand', 'port') if repeat % 2 == 0 else ('port', 'hand')
        for lane in order:
            samples[lane].append(sample(executable, lane, payload, affinity))
    print(f'smoke {backend} samples (ns/call, allocations, peak heap bytes, max RSS KiB): {samples}', flush=True)
    for metric, hand, port in zip(('ns/call', 'allocations', 'peak-bytes', 'max-rss-KiB'),
                                  zip(*samples['hand']), zip(*samples['port'])):
        h, p = statistics.median(hand), statistics.median(port)
        ratio = f'{p / h:.6f}x' if h else ('equal-zero' if not p else 'infinite')
        print(f'smoke {backend}/mixed {metric}: hand {h:.6f}, port {p:.6f}, ratio {ratio}', flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--lair-copy', type=Path)
    parser.add_argument('--seed', type=int, default=0x414B4701)
    parser.add_argument('--random', type=int, default=20_000)
    parser.add_argument('--backend', action='append', choices=('rust', 'llvm'))
    parser.add_argument('--oracle-only', action='store_true')
    parser.add_argument('--show-shape', action='store_true')
    parser.add_argument('--bench', type=int, default=0, metavar='ROUNDS',
                        help='run smoke after reviewing zero structural differences')
    args = parser.parse_args()
    if args.random < 20_000 or (args.bench and (args.bench < 5 or os.name == 'nt')):
        parser.error('need at least 20,000 seeded inputs and, for Unix smoke, at least five rounds')

    def judge(executable=''):
        copy = args.lair_copy.resolve() if args.lair_copy else ''
        return run([os.environ.get('NODE') or tool('node'), HERE / 'judge.mjs',
                    copy, executable, args.seed, args.random])

    if args.oracle_only:
        judge()
        return
    compiler = Path(os.environ.get('PRUVC_RS', REPO / 'pruvc-rs/target/release/pruvc')).resolve()
    print(f'machine: {platform.node()} {platform.system()} {platform.machine()}; compiler: {compiler}', flush=True)
    with tempfile.TemporaryDirectory(prefix=f'{HERE.name}_') as temp:
        for backend in dict.fromkeys(args.backend or ('rust', 'llvm')):
            print(f'verified release {backend}', flush=True)
            exe = build(Path(temp) / backend, compiler, backend, args.show_shape)
            payload = judge(exe)
            if args.bench:
                bench(exe, backend, payload, args.bench)


if __name__ == '__main__':
    main()
