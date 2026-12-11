#!/usr/bin/env python3
"""Judge the pinned board text wrapper and its native implementations."""

import argparse
import hashlib
import json
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile

sys.dont_write_bytecode = True
HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
sys.path.insert(0, str(REPO / 'tests'))
import llvm_lto  # noqa: E402

PIN = '1f721b8cbb1aa173a92073f4153a8ff3426b502e'
SOURCE = 'src/renderer/board-images.ts'
SHA256 = '7ea9a9f40e1639146d7a214987e60e8522b324d7258079c3db83fe81959a3792'
CASE_COUNT = 20_021


def run(*argv, payload=None):
    return subprocess.run(argv, input=payload, stdout=subprocess.PIPE, check=True, timeout=300).stdout


def pinned_source(args):
    content = ((args.lair_copy / SOURCE).read_bytes() if args.lair_copy else
               run('git', '-C', args.lair, 'show', f'{PIN}:{SOURCE}'))
    digest = hashlib.sha256(content).hexdigest()
    if digest != SHA256:
        raise RuntimeError(f'{SOURCE}: expected {SHA256}, got {digest}')
    print(f'PIN {"copy" if args.lair_copy else "git"} {PIN} {SOURCE} {digest}', flush=True)
    return content


def hex_text(text):
    return text.encode('utf-8').hex()


def encode_strings(strings):
    return str(len(strings)) + ''.join(':' + hex_text(text) for text in strings)


def compare(args, out, lane, metrics, cases, payload, link=()):
    exe = out / f'{lane}_runner'
    run(args.rustc, '--edition=2021', '-O', out / 'harness.rs', '--extern', metrics, '-o', exe, *link)
    rows = run(exe, payload=payload).decode('ascii').splitlines()
    if len(rows) != len(cases):
        raise RuntimeError(f'{lane}: expected {len(cases)} rows, got {len(rows)}')
    for (name, _, _, lines, queries), row in zip(cases, rows):
        expected = encode_strings(lines) + '\t' + encode_strings(queries)
        if row != expected:
            raise RuntimeError(f'{lane} {name}: expected {expected!r}, got {row!r}')
    print(f'{lane}: {len(rows)} complete line arrays and ordered metric traces agree', flush=True)


def compile_pruv(args, root, backend, path, metrics, binding):
    bindings = ['--rust-bindings', binding] if backend == 'llvm' else []
    return subprocess.run(
        [args.pruvc, root, '--manifest', root.with_suffix('.json') if root.parent != HERE else HERE / 'pruv.json',
         '--trust-callers', '--rust-extern', metrics, '--backend', backend, '-o', path, *bindings],
        capture_output=True, text=True, timeout=300,
    )


def show_entry(lane, path):
    markers = ('fn wrap_lines', '1099511627776', '1u64 << 40', 'split(', '.chars()', 'previous_len',
               '.push(', 'truncate', 'measure_text', 'ForeignGuard', '@pruv_abi_wrap_lines')
    for row in path.read_text().splitlines():
        if any(marker in row for marker in markers):
            print(f'{lane}: {row.strip()}', flush=True)


def probe_gaps(args, out, metrics):
    for name in ('metrics_boundary', 'split_nonempty'):
        for backend in ('rust', 'llvm'):
            root = HERE / 'repro' / (name + '.pruv')
            binding = out / f'{name}_{backend}.rs'
            artifact = binding if backend == 'rust' else binding.with_suffix('.ll')
            result = compile_pruv(args, root, backend, artifact, metrics, binding)
            if result.returncode:
                print(f'PROBE {name} {backend} rejected:\n{result.stdout}{result.stderr}', flush=True)
            else:
                print(f'PROBE {name} {backend} verified', flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    origin = parser.add_mutually_exclusive_group(required=True)
    origin.add_argument('--lair', type=Path)
    origin.add_argument('--lair-copy', type=Path)
    parser.add_argument('--pruvc', type=Path, default=REPO / 'pruvc-rs/target/release/pruvc')
    parser.add_argument('--rustc', default='rustc')
    parser.add_argument('--clang', default='clang')
    parser.add_argument('--node', default='node')
    parser.add_argument('--pin-only', action='store_true')
    parser.add_argument('--show-entries', action='store_true')
    parser.add_argument('--probe-gaps', action='store_true')
    args = parser.parse_args()

    source = pinned_source(args)
    if args.pin_only:
        return 0
    with tempfile.TemporaryDirectory(prefix='aie_', dir='/tmp') as scratch:
        out = Path(scratch)
        print(f'TEMP {out}', flush=True)
        oracle = out / 'board-images.ts'
        oracle.write_bytes(source)
        cases = [json.loads(row) for row in run(args.node, HERE / 'judge.mjs', oracle).splitlines()]
        if len(cases) != CASE_COUNT or len({case[0] for case in cases}) != CASE_COUNT:
            raise RuntimeError('missing or duplicate judge cases')
        payload = ''.join(f'{width}\t{hex_text(text)}\n' for _, width, text, _, _ in cases).encode('ascii')
        library = out / 'libboard_metrics.rlib'
        metrics = f'board_metrics={library}'
        run(args.rustc, '--edition=2021', '-O', '--crate-type=rlib', '--crate-name=board_metrics',
            HERE / 'metrics.rs', '-o', library)
        shutil.copyfile(HERE / 'harness.rs', out / 'harness.rs')
        binding = out / 'implementation.rs'
        shutil.copyfile(HERE / 'hand.rs', binding)
        compare(args, out, 'hand', metrics, cases, payload)
        failed = False
        for backend in ('rust', 'llvm'):
            artifact = binding if backend == 'rust' else out / 'wrap.ll'
            result = compile_pruv(args, HERE / 'root.pruv', backend, artifact, metrics, binding)
            if result.returncode:
                print(f'{backend} exact entry rejected:\n{result.stdout}{result.stderr}', flush=True)
                failed = True
                continue
            print(f'{backend} exact entry verified', flush=True)
            if args.show_entries:
                show_entry(backend, binding)
                if backend == 'llvm':
                    show_entry(backend, artifact)
            link = (llvm_lto.bench_link_args(args.clang, artifact, REPO / 'pruvc/runtime.c',
                                            rustc=args.rustc) if backend == 'llvm' else ())
            compare(args, out, backend, metrics, cases, payload, link)
        if args.probe_gaps:
            probe_gaps(args, out, metrics)
        return 2 if failed else 0


if __name__ == '__main__':
    sys.exit(main())
