#!/usr/bin/env python3
"""Compare one pinned TypeScript decision with hand and verified Pruv implementations."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
sys.path.insert(0, str(REPO / 'tests'))
import llvm_lto  # noqa: E402

PIN = '1f721b8cbb1aa173a92073f4153a8ff3426b502e'
SOURCE = 'src/renderer/dictation-microphone.ts'
SHA256 = '5f3146c0e9cbf5af8e4c4b485ad4bd0aca4bea04cb828457d21488c06e534560'
HOST = 'micstreamgate_host'
CASE_COUNT = 20010


def run(argv, **kwargs):
    return subprocess.run(argv, check=True, capture_output=True, timeout=300, **kwargs)


def pin(args):
    if args.lair_copy:
        data = (args.lair_copy / SOURCE).read_bytes()
    else:
        data = run(['git', '-C', args.lair, 'show', f'{PIN}:{SOURCE}']).stdout
    digest = hashlib.sha256(data).hexdigest()
    if digest != SHA256:
        raise RuntimeError(f'{SOURCE}: expected {SHA256}, got {digest}')
    print(f'PIN {"copy" if args.lair_copy else "git"} {PIN} {SOURCE} {digest}', flush=True)
    return data


def compare(args, directory, label, module, foreign, link, cases, payload):
    harness = directory / f'{label}_harness.rs'
    harness.write_text((HERE / 'harness.rs').read_text().replace('@MODULE@', str(module)))
    runner = directory / f'{label}_runner'
    compiled = run([args.rustc, '--edition=2021', '-O', harness, '-o', runner,
                    '--extern', foreign, *link])
    if compiled.stderr and label != 'hand':
        print(compiled.stderr.decode(), file=sys.stderr)
    actual = run([runner], input=payload).stdout.decode().splitlines()
    if len(actual) != len(cases):
        raise RuntimeError(f'{label}: got {len(actual)} outputs for {len(cases)} inputs')
    for (name, _, expected), observed in zip(cases, actual):
        if observed != expected:
            raise RuntimeError(f'{label} {name}: expected {expected!r}, got {observed!r}')
    print(f'{label}: {len(cases)} complete results agree', flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    source = parser.add_mutually_exclusive_group(required=True)
    source.add_argument('--lair', type=Path)
    source.add_argument('--lair-copy', type=Path)
    parser.add_argument('--pin-only', action='store_true')
    parser.add_argument('--show-entries', action='store_true')
    parser.add_argument('--pruvc', default=REPO / 'pruvc-rs/target/release/pruvc')
    parser.add_argument('--rustc', default=os.environ.get('RUSTC', 'rustc'))
    parser.add_argument('--clang', default=os.environ.get('PRUV_CLANG', 'clang'))
    parser.add_argument('--node', default=os.environ.get('NODE', 'node'))
    args = parser.parse_args()
    data = pin(args)
    if args.pin_only:
        return 0
    with tempfile.TemporaryDirectory(prefix='ahy_', dir='/tmp') as scratch:
        out = Path(scratch)
        print(f'TEMP {out}', flush=True)
        source_file = out / Path(SOURCE).name
        source_file.write_bytes(data)
        judge = run([args.node, HERE / 'judge.mjs', source_file])
        print(judge.stderr.decode(), end='', flush=True)
        cases = [json.loads(line) for line in judge.stdout.splitlines()]
        if len(cases) != CASE_COUNT or len({case[0] for case in cases}) != CASE_COUNT:
            raise RuntimeError('missing or duplicate judge cases')
        payload = ''.join(input_row + '\n' for _, input_row, _ in cases).encode()

        rlib = out / f'lib{HOST}.rlib'
        run([args.rustc, '--edition=2021', '--crate-name', HOST, '--crate-type=rlib',
             '-O', HERE / 'test_host.rs', '-o', rlib])
        foreign = f'{HOST}={rlib}'
        compare(args, out, 'hand', HERE / 'hand.rs', foreign, [], cases, payload)

        incomplete = False
        for backend in ('rust', 'llvm'):
            binding = out / f'{backend}.rs'
            artifact = out / 'solution.ll' if backend == 'llvm' else binding
            flags = ['--rust-bindings', binding] if backend == 'llvm' else []
            command = [args.pruvc, HERE / 'root.pruv', '--manifest', HERE / 'pruv.json',
                       '--rust-extern', foreign, '--backend', backend, '-o', artifact, *flags]
            try:
                run(command)
                if args.show_entries:
                    for path in sorted(set(out.glob('*.rs')) | {artifact}):
                        if path == binding or path == artifact or path.name.endswith('.foreign.rs'):
                            print(f'EMITTED {path.name}\n{path.read_text()}')
                link = llvm_lto.bench_link_args(args.clang, artifact, REPO / 'pruvc/runtime.c',
                                               rustc=args.rustc) if backend == 'llvm' else []
                compare(args, out, backend, binding, foreign, link, cases, payload)
            except subprocess.CalledProcessError as exc:
                incomplete = True
                print(f'{backend} failed ({exc.returncode}):\n{exc.stdout.decode()}{exc.stderr.decode()}',
                      file=sys.stderr, flush=True)
        return 2 if incomplete else 0


if __name__ == '__main__':
    try:
        sys.exit(main())
    except subprocess.CalledProcessError as error:
        print(error.stdout.decode() + error.stderr.decode(), file=sys.stderr)
        raise
