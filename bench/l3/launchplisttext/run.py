#!/usr/bin/env python3
"""Compare an exact Lair cut with hand Rust and both verified Pruv backends."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import platform
import re
import shutil
import statistics
import subprocess
import sys
import tempfile

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
sys.dont_write_bytecode = True
sys.path.insert(0, str(REPO / 'tests'))
import llvm_lto

BACKENDS = ('rust', 'llvm')
EXE = 'runner.exe' if os.name == 'nt' else 'runner'


def tool(name):
    return shutil.which(name) or str(Path.home() / '.cargo' / 'bin' / name)


def run(argv, payload=None, show_stderr=False):
    proc = subprocess.run([str(arg) for arg in argv], cwd=HERE, input=payload,
                          capture_output=True, text=True, encoding='utf-8', timeout=900)
    if proc.returncode:
        raise RuntimeError(f'{argv[0]} exited {proc.returncode}\n{proc.stdout}{proc.stderr}')
    if show_stderr and proc.stderr:
        print(proc.stderr.strip(), flush=True)
    return proc.stdout


def build(directory, compiler, backend):
    directory.mkdir()
    binding = directory / 'port.rs'
    artifact = directory / 'port.ll' if backend == 'llvm' else binding
    command = [compiler, HERE / 'root.pruv', '--manifest', HERE / 'pruv.json',
               '--backend', backend, '--proof-cache', directory.parent / 'proof',
               '-o', artifact]
    if backend == 'llvm':
        command += ['--rust-bindings', binding]
    run(command)
    rustc = tool('rustc')
    link = []
    if backend == 'llvm':
        clang = os.environ.get('PRUV_CLANG') or tool('clang')
        plan = llvm_lto.plan(rustc, clang)
        print('llvm-link:', f'ThinLTO ({plan["clang"]})' if 'clang' in plan else plan['reason'],
              flush=True)
        link, error = llvm_lto.host_objects(rustc, clang, artifact,
                                           REPO / 'pruvc' / 'runtime.c', directory, 'port')
        if error:
            raise RuntimeError(error)
    host = directory / 'main.rs'
    harness = (HERE / 'harness.rs').read_text(encoding='utf-8')
    hand = HERE / 'hand' / 'launchplisttext.rs'
    host.write_text(harness.replace('@HAND@', str(hand)).replace('@PORT@', str(binding)),
                    encoding='utf-8')
    exe = directory / EXE
    cfg = ['--cfg', 'pruv_llvm'] if backend == 'llvm' else []
    run([rustc, '--edition=2021', '-O', host, '-o', exe, *cfg, *link])
    return exe


def input_text(cases):
    return ''.join(case['wire'] + '\n' for case in cases)


def verify(exe, label, cases, payload):
    actual = run([exe, label.split('/')[-1]], payload).splitlines()
    if len(actual) != len(cases):
        raise RuntimeError(f'{label}: {len(actual)} results for {len(cases)} cases')
    for case, value in zip(cases, actual):
        if value != case['expected']:
            raise RuntimeError(f'{label}/{case["name"]}: expected hex {case["expected"][:96]} '
                               f'({len(case["expected"])} digits), got {value[:96]} ({len(value)} digits)')
    print(f'{label}: {len(cases)} compared, 0 excluded, 0 differences', flush=True)


def measure(exe, lane, payload):
    mac = sys.platform == 'darwin'
    timer = ['/usr/bin/time', '-l'] if mac else ['/usr/bin/time', '-f', '%M']
    proc = subprocess.run([*timer, str(exe), f'time-{lane}'], input=payload,
                          capture_output=True, text=True, check=True, timeout=90)
    ns, allocations, peak, calls, checksum = proc.stdout.split()
    rss = (int(re.search(r'(\d+)\s+maximum resident set size', proc.stderr)[1]) / 1024
           if mac else int(proc.stderr.strip()))
    return float(ns), int(allocations), int(peak), rss, int(calls), int(checksum)


def bench(exe, backend, cases, rounds):
    groups = {cell: [case for case in cases if case.get('cell') == cell]
              for cell in ('clean', 'expansion')}
    for cell, group in groups.items():
        payload = input_text(group)
        samples = {'hand': [], 'port': []}
        for repeat in range(rounds):
            order = ('hand', 'port') if repeat % 2 == 0 else ('port', 'hand')
            for lane in order:
                samples[lane].append(measure(exe, lane, payload))
        calls, = {sample[-2] for lane in samples.values() for sample in lane}
        checksum, = {sample[-1] for lane in samples.values() for sample in lane}
        expected_sum = sum(sum(bytes.fromhex(case['expected'])) for case in group)
        if checksum != (expected_sum * (calls // len(group))) % (2**64):
            raise RuntimeError(f'{backend}/{cell}: full-output sum differs from the oracle')
        print(f'samples {backend}/{cell}: {len(group)} inputs, {calls} calls/run, '
              f'{json.dumps(samples)}', flush=True)
        for metric, hand, port in zip(('ns/call', 'allocations', 'peak-bytes', 'max-rss-KiB'),
                                      zip(*samples['hand']), zip(*samples['port'])):
            h = statistics.median(hand)
            p = statistics.median(port)
            ratio = f'{p / h:.6f}x' if h else ('equal-zero' if not p else 'infinite')
            print(f'perf {backend}/{cell} {metric}: hand {h:.6f}, port {p:.6f}, ratio {ratio}',
                  flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    oracle = parser.add_mutually_exclusive_group()
    oracle.add_argument('--lair', type=Path, help='repository containing the pinned Git object')
    oracle.add_argument('--lair-copy', type=Path, help='directory with the exact pinned source bytes')
    parser.add_argument('--oracle-only', action='store_true')
    parser.add_argument('--backend', action='append', choices=BACKENDS)
    artifacts = parser.add_mutually_exclusive_group()
    artifacts.add_argument('--emit-dir', type=Path, help='keep checked artifacts in a new directory')
    artifacts.add_argument('--use-build', type=Path, help='use previously checked and inspected artifacts')
    parser.add_argument('--bench', type=int, metavar='ROUNDS')
    args = parser.parse_args()
    if (args.bench is None) != (args.use_build is None):
        parser.error('--bench and --use-build are required together')
    if args.bench is not None and (args.bench < 5 or os.name == 'nt'):
        parser.error('timing requires at least five rounds on a quiet Unix machine')

    mode = 'copy' if args.lair_copy else 'git'
    default_lair = Path(os.environ.get('LAIR_REPO', Path.home() / 'Projects' / 'lair'))
    directory = (args.lair_copy or args.lair or default_lair).resolve()
    raw = run([os.environ.get('NODE') or tool('node'), HERE / 'judge.mjs', mode, directory],
              show_stderr=True)
    print(f'Fixture SHA-256 {hashlib.sha256(raw.encode()).hexdigest()}', flush=True)
    if args.oracle_only:
        return
    cases = json.loads(raw)
    backends = dict.fromkeys(args.backend or BACKENDS)
    print(f'machine: {platform.node()} {platform.system()} {platform.machine()}', flush=True)
    if args.use_build:
        for backend in backends:
            bench(args.use_build.resolve() / backend / EXE, backend, cases, args.bench)
        return

    pruv = REPO / 'pruvc-rs'
    compiler = os.environ.get('PRUVC_RS')
    if compiler is None:
        run([tool('cargo'), 'build', '--release', '--manifest-path', pruv / 'Cargo.toml', '--bin', 'pruvc'])
        compiler = pruv / 'target' / 'release' / ('pruvc.exe' if os.name == 'nt' else 'pruvc')
    compiler = Path(compiler).resolve()
    print(f'proof-enabled compiler: {compiler}', flush=True)
    payload = input_text(cases)

    def check(root):
        for backend in backends:
            exe = build(root / backend, compiler, backend)
            for lane in ('hand', 'port'):
                verify(exe, f'{backend}/{lane}', cases, payload)

    if args.emit_dir:
        root = args.emit_dir.resolve()
        root.mkdir(parents=True, exist_ok=False)
        check(root)
    else:
        with tempfile.TemporaryDirectory(prefix='lmapagb_') as tmp:
            check(Path(tmp))


if __name__ == '__main__':
    main()
