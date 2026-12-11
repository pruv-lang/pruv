#!/usr/bin/env python3
"""Judge the AHF hand Rust and proof-checked release Rust/LLVM ports."""
import argparse
import hashlib
import os
from pathlib import Path
import platform
import re
import shutil
import subprocess
import sys
import tempfile

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
sys.path.insert(0, str(REPO / 'tests'))
import llvm_lto


def run(*args, payload=None):
    result = subprocess.run([str(x) for x in args], cwd=HERE, input=payload,
                            text=True, stdout=subprocess.PIPE, timeout=900)
    if result.returncode:
        raise RuntimeError(f'{args[0]} exited {result.returncode}\n{result.stdout}')
    return result.stdout


def build(directory, compiler, backend, rustc, clang, show_structure):
    directory.mkdir()
    binding = directory / 'port.rs'
    link = []
    if backend:
        artifact = directory / 'port.ll' if backend == 'llvm' else binding
        extra = ['--rust-bindings', binding] if backend == 'llvm' else []
        log = run(compiler, HERE / 'root.pruv', '--manifest', HERE / 'pruv.json',
                  '--backend', backend, '--proof-cache', directory.parent / 'proof',
                  '-o', artifact, *extra)
        print(log, end='', flush=True)
        if show_structure:
            pattern = (r'^define [^\n]*@\S*(?:sidebar_max_width|clamp_sidebar_width)[^\n]*\n.*?^}'
                       if backend == 'llvm' else
                       r'^(?:pub )?fn \w*(?:sidebar_max_width|clamp_sidebar_width)\w*\([^\n]*\n.*?^}')
            for body in re.findall(pattern, artifact.read_text(), re.MULTILINE | re.DOTALL):
                print(body, flush=True)
        if backend == 'llvm':
            link = llvm_lto.bench_link_args(clang, artifact, REPO / 'pruvc/runtime.c', rustc=rustc)

    shutil.copyfile(HERE / 'harness.rs', directory / 'harness.rs')
    shutil.copytree(HERE / 'hand', directory / 'hand')
    exe = directory / ('runner.exe' if os.name == 'nt' else 'runner')
    cfg = ['--cfg', 'port_lane'] if backend else []
    run(rustc, '--edition=2021', '-O', *cfg, directory / 'harness.rs', '-o', exe, *link)
    return exe


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--lair-copy', type=Path)
    parser.add_argument('--oracle-only', action='store_true')
    parser.add_argument('--show-structure', action='store_true')
    parser.add_argument('--seed', type=int, default=257006)
    parser.add_argument('--random', type=int, default=20_000)
    args = parser.parse_args()
    if not 0 <= args.seed <= 2**32 - 1 or args.random < 0:
        parser.error('seed must fit in u32 and random must be nonnegative')
    oracle = run(os.environ.get('NODE', 'node'), '--disable-warning=ExperimentalWarning',
                 HERE / 'judge.mjs', args.lair_copy.resolve() if args.lair_copy else '',
                 args.seed, args.random)
    print(f'fixture SHA-256: {hashlib.sha256(oracle.encode()).hexdigest()}', flush=True)
    if args.oracle_only:
        return

    name = 'pruvc.exe' if os.name == 'nt' else 'pruvc'
    compiler = Path(os.environ.get('PRUVC_RS', REPO / 'pruvc-rs/target/release' / name)).resolve()
    rustc = os.environ.get('RUSTC', 'rustc')
    clang = os.environ.get('PRUV_CLANG', 'clang')
    inputs, expected = zip(*(row.split('\t') for row in oracle.splitlines()))
    payload = ''.join(value + '\n' for value in inputs)
    print(f'machine: {platform.node()} {platform.system()} {platform.machine()}; compiler: {compiler}',
          flush=True)
    with tempfile.TemporaryDirectory(prefix='ahf_', dir='/tmp') as temp:
        print(f'temporary build: {temp}', flush=True)
        for backend in (None, 'rust', 'llvm'):
            label = backend or 'hand'
            exe = build(Path(temp) / label, compiler, backend, rustc, clang, args.show_structure)
            actual = run(exe, payload=payload).splitlines()
            if len(actual) != len(expected):
                raise RuntimeError(f'{label}: expected {len(expected)} rows, got {len(actual)}')
            for i, (want, got) in enumerate(zip(expected, actual)):
                if want != got:
                    raise RuntimeError(f'{label} row {i} ({inputs[i]}): expected {want}, got {got}')
            print(f'{label}: {len(expected)} matched, no exclusions', flush=True)


if __name__ == '__main__':
    main()
