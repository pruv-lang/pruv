#!/usr/bin/env python3
"""Judge both reconnect step fields against the pinned Lair code."""

import argparse
from hashlib import sha256
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
sys.path.insert(0, str(REPO / 'tests'))
import llvm_lto


def run(args, *, input=None, env=None, show_stderr=False):
    result = subprocess.run(args, input=input, env=env, text=True, capture_output=True,
                            timeout=240)
    if result.returncode:
        raise RuntimeError(f'{args[0]} exited {result.returncode}\n{result.stdout}{result.stderr}')
    if show_stderr and result.stderr:
        print(result.stderr, end='', flush=True)
    return result.stdout


def compare(runner, lane, cases, payload):
    rows = run([runner], input=payload).splitlines()
    if len(rows) != len(cases):
        raise RuntimeError(f'{lane}: expected {len(cases)} rows, received {len(rows)}')
    for case, row in zip(cases, rows):
        if row != case['expected']:
            raise RuntimeError(f"{lane}/{case['name']}: expected {case['expected']}, got {row}")
    print(f'{lane}: {len(rows)} exact delay/state pairs, 0 differences', flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--lair-copy', type=Path)
    parser.add_argument('--seed', type=int, default=428658689)
    parser.add_argument('--random', type=int, default=20_000)
    parser.add_argument('--oracle-only', action='store_true')
    parser.add_argument('--show-shape', action='store_true')
    args = parser.parse_args()
    if not 0 < args.seed < 2**32 or args.random < 0:
        parser.error('need a nonzero 32-bit seed and a nonnegative random count')
    data = run([os.environ.get('NODE', 'node'), HERE / 'judge.mjs',
                str(args.lair_copy or ''), str(args.seed), str(args.random)], show_stderr=True)
    print(f'fixture SHA-256: {sha256(data.encode()).hexdigest()}', flush=True)
    if args.oracle_only:
        return
    cases = json.loads(data)
    payload = ''.join(case['wire'] + '\n' for case in cases)
    compiler = Path(os.environ.get('PRUVC_RS', REPO / 'pruvc-rs/target/release/pruvc')).resolve()
    rustc = shutil.which('rustc') or str(Path.home() / '.cargo/bin/rustc')
    clang = os.environ.get('PRUV_CLANG') or shutil.which('clang')
    env = dict(os.environ, PIECE_DIR=str(HERE))
    blocked = []
    with tempfile.TemporaryDirectory(prefix='termreconnectstep-') as temporary:
        work = Path(temporary)
        hand = work / 'hand'
        rust_args = [rustc, '--edition=2021', '-O', HERE / 'harness.rs']
        run([*rust_args, '-o', hand], env=env)
        compare(hand, 'hand Rust', cases, payload)
        if args.show_shape:
            print('hand Rust linked observe_step:')
            print(run(['objdump', '--disassemble=observe_step', hand]))
        for backend in ('rust', 'llvm'):
            build = work / backend
            build.mkdir()
            binding = build / 'port.rs'
            artifact = build / 'port.ll' if backend == 'llvm' else binding
            command = [compiler, HERE / 'root.pruv', '--manifest', HERE / 'pruv.json',
                       '--backend', backend, '--trust-callers', '-o', artifact]
            if backend == 'llvm':
                command += ['--rust-bindings', binding]
            try:
                run(command)
            except RuntimeError as error:
                print(f'{backend} blocked: {error}', flush=True)
                blocked.append(backend)
                continue
            link = []
            if backend == 'llvm':
                link = llvm_lto.bench_link_args(clang, artifact, REPO / 'pruvc/runtime.c',
                                               stem='port', rustc=rustc)
            exe = build / 'runner'
            run([*rust_args, '--cfg', 'port', '-o', exe, *link],
                env=dict(env, PIECE_BINDINGS=str(binding)))
            compare(exe, f'verified {backend}', cases, payload)
            if args.show_shape:
                if backend == 'rust':
                    print(binding.read_text())
                else:
                    for path in (binding, artifact):
                        print('\n'.join(line for line in path.read_text().splitlines()
                                        if 'reconnect_step' in line))
                print(f'{backend} linked observe_step:')
                print(run(['objdump', '--disassemble=observe_step', exe]))
    if blocked:
        raise SystemExit(f'verified lanes blocked: {", ".join(blocked)}')


if __name__ == '__main__':
    main()
