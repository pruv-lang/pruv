#!/usr/bin/env python3
"""Compare the pinned loader, hand Rust and verified generated host entries."""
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

PIN = 'f6ea7f964f9a016a39715027a4406d667bcb9eba'
BLOBS = {
    'src/desktop/board-image-file.ts': '2f9152ecd3b8411501790462933841d851c5595473c4cef72248a5af5c6362ce',
    'src/shared/contracts.ts': '495b10e8395c5409b3575cd0eea50fb2650679d8eab5ef29494b26d58bf4374e',
}


def run(argv, payload=None, check=True):
    return subprocess.run(argv, input=payload, stdout=subprocess.PIPE, check=check, timeout=300)


def pin(args, out):
    paths = []
    for path, expected in BLOBS.items():
        if args.lair_copy:
            source = (args.lair_copy / path).read_bytes()
        else:
            source = run(['git', '-C', args.lair, 'show', f'{PIN}:{path}']).stdout
        actual = hashlib.sha256(source).hexdigest()
        if actual != expected:
            raise RuntimeError(f'{path}: expected {expected}, got {actual}')
        print(f'PIN {"copy" if args.lair_copy else "git"} {PIN} {path} {actual}', flush=True)
        dest = out / Path(path).name
        dest.write_bytes(source)
        paths.append(dest)
    return paths


def compare(args, out, name, module, link, cases, payload):
    harness = out / f'{name}_harness.rs'
    harness.write_text((HERE / 'harness.rs').read_text().replace('@MODULE@', str(module)))
    exe = out / f'{name}_runner'
    run([args.rustc, '--edition=2021', '-O', harness, '-o', exe, *link])
    actual = run([exe], payload).stdout.decode('ascii').splitlines()
    if len(actual) != len(cases):
        raise RuntimeError(f'{name}: got {len(actual)} outputs for {len(cases)} cases')
    for (name_in_case, _, _, expected), row in zip(cases, actual):
        expected_row = '-' if expected is None else ' '.join(map(str, expected))
        if row != expected_row:
            raise RuntimeError(f'{name}: {name_in_case} expected {expected_row!r}, got {row!r}')
    print(f'{name}: {len(cases)} complete results agree', flush=True)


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
    with tempfile.TemporaryDirectory(prefix='ahg_', dir='/tmp') as scratch:
        out = Path(scratch)
        print(f'TEMP {out}', flush=True)
        sources = pin(args, out)
        if args.pin_only:
            return
        rows = run([args.node, HERE / 'judge.mjs', *sources]).stdout.splitlines()
        cases = [json.loads(row) for row in rows]
        if len(cases) != 20018 or len({case[0] for case in cases}) != len(cases):
            raise RuntimeError('missing or duplicate judge cases')
        payload = ''.join(f'{length} {head}\n' for _, head, length, _ in cases).encode('ascii')
        compare(args, out, 'hand', HERE / 'hand.rs', [], cases, payload)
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
                if backend == 'llvm' and 'small_int_unsupported' in errors:
                    rejected.append(backend)
                    continue
                raise RuntimeError(f'{backend}: unexpected compilation failure')
            link = llvm_lto.bench_link_args(args.clang, artifact, REPO / 'pruvc/runtime.c',
                                           rustc=args.rustc) if backend == 'llvm' else []
            if backend == 'rust':
                for line in binding.read_text().splitlines():
                    if '1099511627776' in line or 'fn png_dimensions' in line:
                        print(f'rust entry: {line.strip()}', flush=True)
            compare(args, out, backend, binding, link, cases, payload)
        if rejected:
            sys.exit(2)


if __name__ == '__main__':
    main()
