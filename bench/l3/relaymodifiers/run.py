#!/usr/bin/env python3
"""Compare the LMAP-AGT relay modifier port against the pinned Lair helper."""

import argparse
from hashlib import sha256
import json
import os
from pathlib import Path
import platform
import shutil
import subprocess
import sys
import tempfile

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
sys.dont_write_bytecode = True
sys.path.insert(0, str(REPO / 'tests'))
import llvm_lto  # noqa: E402

COMMIT = '8dd71329923844de248a3b5fe9bb167ccb9ba07f'
SOURCE = 'src/renderer/browser-relay-input.ts'
SOURCE_SHA = '951842c6641fcf4c1200e445f700f5c0553dcce0a09a52e2cad960b21abbff46'
DEFAULT_LAIR = REPO.parent / 'lair'
if REPO.parent.name == '.lair-worktrees':
    DEFAULT_LAIR = REPO.parent.parent / 'lair'
SEED = 0xA674112B


def run(command, data=None):
    result = subprocess.run([str(arg) for arg in command], input=data, capture_output=True, timeout=300)
    if result.returncode:
        detail = (result.stdout + result.stderr).decode(errors='replace')
        raise RuntimeError(f'{command[0]} exited {result.returncode}\n{detail}')
    return result.stdout


def read_helper(args, work):
    if args.lair_copy:
        source = (args.lair_copy / SOURCE).read_bytes()
    else:
        source = run(['git', '-C', args.lair_git, 'show', f'{COMMIT}:{SOURCE}'])
    actual = sha256(source).hexdigest()
    if actual != SOURCE_SHA:
        raise RuntimeError(f'{SOURCE}: SHA-256 {actual}, expected {SOURCE_SHA}')
    helper = work / 'modifiersOf.ts'
    helper.write_bytes(b''.join(source.splitlines(keepends=True)[19:29]))
    print(f'Lair {COMMIT}:{SOURCE}:20–29, whole-file SHA-256 {actual}', flush=True)
    return helper


def compare(exe, lane, cases, wire):
    rows = run([exe, lane], wire).decode().split('\n')
    if len(rows) != len(cases) + 1 or rows[-1] != '':
        raise RuntimeError(f'{lane}: malformed output, expected {len(cases)} lines')
    for case, row in zip(cases, rows):
        actual = row.split(',') if row else []
        if actual != case['expected']:
            raise RuntimeError(f"{lane} {case['name']} ({case['wire']}): {actual!r} != {case['expected']!r}")
    print(f'{lane}: {len(cases)} complete ordered results compared, 0 differences, 0 excluded', flush=True)


def host(rustc, out, *, pruv=False, link=()):
    shutil.copyfile(HERE / 'harness.rs', out / 'harness.rs')
    (out / 'hand').mkdir()
    shutil.copyfile(HERE / 'hand/relaymodifiers.rs', out / 'hand/relaymodifiers.rs')
    exe = out / 'runner'
    cfg = ['--cfg', 'pruv'] if pruv else []
    run([rustc, '--edition=2021', '-O', '-C', 'target-cpu=native', *cfg,
         out / 'harness.rs', '-o', exe, *link])
    return exe


def verified_lane(args, work, rustc, compiler, backend, cases, wire):
    out = work / backend
    out.mkdir()
    binding = out / 'solution.rs'
    ir = out / 'solution.ll'
    command = [compiler, HERE / 'root.pruv', '--manifest', HERE / 'pruv.json', '--backend', backend,
               '--proof-cache', work / 'proof', '--module-cache', work / 'modules']
    command += ['-o', ir, '--rust-bindings', binding] if backend == 'llvm' else ['-o', binding]
    try:
        run(command)
        link = ()
        if backend == 'llvm':
            clang = os.environ.get('PRUV_CLANG') or shutil.which('clang') or 'clang'
            link = llvm_lto.bench_link_args(clang, ir, REPO / 'pruvc/runtime.c', rustc=rustc, native=True)
        exe = host(rustc, out, pruv=True, link=link)
        compare(exe, 'pruv', cases, wire)
        baseline, emitted = run([exe, 'layout']).decode().splitlines()
        print(f'{backend}: enum size/alignment in bytes: hand {baseline}, generated {emitted}'
              + ('' if baseline == emitted else ' (structural difference)'), flush=True)
    finally:
        if args.emit_dir:
            destination = args.emit_dir / backend
            destination.mkdir(parents=True, exist_ok=True)
            for artifact in (binding, ir):
                if artifact.is_file():
                    shutil.copyfile(artifact, destination / artifact.name)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    oracle = parser.add_mutually_exclusive_group()
    oracle.add_argument('--lair-git', type=Path, default=DEFAULT_LAIR, help='Lair Git checkout with the pinned commit')
    oracle.add_argument('--lair-copy', type=Path, help='copied Lair tree with the complete pinned source file')
    parser.add_argument('--emit-dir', type=Path, help='retain emitted Rust, LLVM IR, and LLVM Rust bindings')
    parser.add_argument('--compiler', type=Path, help='release pruvc binary (default: $PRUVC_RS or repo release binary)')
    parser.add_argument('--hand-only', action='store_true', help='run the JS oracle and hand Rust without invoking pruvc')
    parser.add_argument('--seed', type=lambda value: int(value, 0), default=SEED)
    parser.add_argument('--random', type=int, default=20_000, help='seeded event stream length after the exhaustive cases')
    args = parser.parse_args()
    if not 0 < args.seed <= 0xffffffff or args.random < 0:
        parser.error('require a nonzero uint32 seed and nonnegative event count')
    if args.hand_only and args.compiler:
        parser.error('--hand-only and --compiler are mutually exclusive')
    compiler = args.compiler or Path(os.environ.get('PRUVC_RS') or REPO / 'pruvc-rs/target/release/pruvc')
    rustc = os.environ.get('RUSTC') or shutil.which('rustc') or Path.home() / '.cargo/bin/rustc'
    node = os.environ.get('NODE') or 'node'
    with tempfile.TemporaryDirectory(prefix='agt_') as scratch:
        work = Path(scratch)
        print(f'Scratch (removed on exit): {work}', flush=True)
        print(f'{platform.node()} {platform.system()} {platform.machine()}; '
              f'{run([rustc, "--version"]).decode().strip()}', flush=True)
        helper = read_helper(args, work)
        judged = json.loads(run([node, HERE / 'judge.mjs', helper, args.seed, args.random]))
        cases = judged['cases']
        wire = ''.join(case['wire'] + '\n' for case in cases).encode()
        expected = ''.join(','.join(case['expected']) + '\n' for case in cases).encode()
        print(f'JS oracle: 64 exhaustive cases + {args.random} seeded events, seed 0x{args.seed:08x}\n'
              f'Wire SHA-256 {sha256(wire).hexdigest()}\nOrdered output SHA-256 {sha256(expected).hexdigest()}', flush=True)
        for mutant, witness in judged['kills'].items():
            print(f'{mutant}: killed by {witness}', flush=True)
        hand_out = work / 'hand'
        hand_out.mkdir()
        compare(host(rustc, hand_out), 'hand', cases, wire)
        if args.hand_only:
            return 0
        compiler = compiler.resolve()
        os.environ['PRUVC_RS'] = str(compiler)
        print(f'Release compiler {compiler}, SHA-256 {sha256(compiler.read_bytes()).hexdigest()}', flush=True)
        errors = []
        for backend in ('rust', 'llvm'):
            try:
                print(f'Verified release {backend}', flush=True)
                verified_lane(args, work, rustc, compiler, backend, cases, wire)
            except RuntimeError as error:
                print(f'{backend}: {error}', file=sys.stderr, flush=True)
                errors.append(backend)
        return int(bool(errors))


if __name__ == '__main__':
    raise SystemExit(main())
