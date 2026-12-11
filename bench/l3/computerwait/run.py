#!/usr/bin/env python3
"""Compare both Lair wait consumers, hand Rust and verified Pruv host entries."""
import argparse
import hashlib
import os
from pathlib import Path
import subprocess
import sys
import tempfile

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
sys.path.insert(0, str(REPO / 'tests'))
import llvm_lto  # noqa: E402

PIN = 'f6ea7f964f9a016a39715027a4406d667bcb9eba'
SOURCE = 'src/renderer/screen-ai-computers.ts'
DIGEST = '8cb6e566bf2c30067466be3aee8d2d269f2aae9eae6fd102bff222375a412ce8'


def run(argv, payload=None):
    return subprocess.run(argv, input=payload, stdout=subprocess.PIPE,
                          check=True, timeout=300).stdout


def pin(args, out):
    if args.lair_copy:
        source = (args.lair_copy / SOURCE).read_bytes()
    else:
        source = run(['git', '-C', args.lair, 'show', f'{PIN}:{SOURCE}'])
    digest = hashlib.sha256(source).hexdigest()
    if digest != DIGEST:
        raise RuntimeError(f'{SOURCE}: expected {DIGEST}, got {digest}')
    print(f'PIN {"copy" if args.lair_copy else "git"} {PIN} {SOURCE} {digest}', flush=True)
    dest = out / Path(SOURCE).name
    dest.write_bytes(source)
    return dest


def compare(args, out, lane, module, link, expected):
    harness = out / f'{lane}_harness.rs'
    harness.write_text((HERE / 'harness.rs').read_text().replace('@MODULE@', str(module)))
    exe = out / f'{lane}_runner'
    run([args.rustc, '--edition=2021', '-O', harness, '-o', exe, *link])
    payload = b'\n'.join(b' '.join(row.split()[:3]) for row in expected) + b'\n'
    rows = run([exe], payload).splitlines()
    if len(rows) != len(expected):
        raise RuntimeError(f'{lane}: got {len(rows)} rows, expected {len(expected)}')
    for want, got in zip(expected, rows):
        if got != want:
            raise RuntimeError(f'{lane}: expected {want!r}, got {got!r}')
    print(f'{lane}: {len(rows)} complete result / clock count pairs agree', flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    origin = parser.add_mutually_exclusive_group(required=True)
    origin.add_argument('--lair', type=Path)
    origin.add_argument('--lair-copy', type=Path)
    parser.add_argument('--pin-only', action='store_true')
    parser.add_argument('--pruvc', default=REPO / 'pruvc-rs/target/release/pruvc')
    parser.add_argument('--rustc', default='rustc')
    parser.add_argument('--clang', default='clang')
    parser.add_argument('--node', default=os.environ.get('NODE', 'node'))
    args = parser.parse_args()

    with tempfile.TemporaryDirectory(prefix='ahh_', dir='/tmp') as scratch:
        out = Path(scratch)
        print(f'TEMP {out}', flush=True)
        source = pin(args, out)
        if args.pin_only:
            return
        expected = run([args.node, HERE / 'judge.mjs', source]).splitlines()
        names = {row.split(maxsplit=1)[0] for row in expected}
        if len(expected) != 20032 or len(names) != len(expected):
            raise RuntimeError('missing or duplicate judge cases')
        compare(args, out, 'hand', HERE / 'hand.rs', [], expected)
        rejected = []
        for backend in ('rust', 'llvm'):
            binding = out / f'{backend}.rs'
            artifact = out / 'solution.ll' if backend == 'llvm' else binding
            direction = ['--rust-bindings', binding] if backend == 'llvm' else []
            result = subprocess.run(
                [args.pruvc, HERE / 'root.pruv', '--manifest', HERE / 'pruv.json',
                 '--backend', backend, '-o', artifact, *direction],
                capture_output=True, text=True, timeout=300,
            )
            if result.returncode:
                errors = result.stdout + result.stderr
                print(f'{backend} compiler rejected the original entry:\n{errors}', flush=True)
                missing_f64_constant = '"code": "const_type"' in errors and 'f64' in errors
                missing_llvm_float_option = (
                    backend == 'llvm' and '"code": "unsupported_type"' in errors and 'f64' in errors
                )
                if missing_f64_constant or missing_llvm_float_option:
                    rejected.append(backend)
                    continue
                raise RuntimeError(f'{backend}: unexpected compilation failure')
            link = llvm_lto.bench_link_args(args.clang, artifact, REPO / 'pruvc/runtime.c',
                                           rustc=args.rustc) if backend == 'llvm' else []
            if backend == 'rust':
                lines = binding.read_text().splitlines()
                for index, line in enumerate(lines):
                    if 'pub fn wait_within(' in line:
                        print('rust entry:\n' + '\n'.join(lines[index:index+10]), flush=True)
            compare(args, out, backend, binding, link, expected)
        if rejected:
            sys.exit(2)


if __name__ == '__main__':
    main()
