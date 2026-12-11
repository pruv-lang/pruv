#!/usr/bin/env python3
"""Judge the font table intersection against the complete pinned Lair source."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import subprocess
import sys
import tempfile

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
sys.path.insert(0, str(REPO / 'tests'))
import llvm_lto  # noqa: E402

PIN = 'a72d4253d93aaa32c1b320870041bf4ed9f6e91c'
SOURCE = 'src/desktop/theme/font-import.ts'
SHA256 = 'ce44496b47ad131cf51597fed982408abf1a801aee40143fdf45d04ac41cc83a'
ENTRY = 'copy_table_chunk'


def run(command, **kwargs):
    return subprocess.run(command, check=True, timeout=180, **kwargs)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    oracle = parser.add_mutually_exclusive_group(required=True)
    oracle.add_argument('--lair', type=Path)
    oracle.add_argument('--lair-copy', type=Path)
    parser.add_argument('--pruvc', default=REPO / 'pruvc-rs/target/release/pruvc')
    parser.add_argument('--node', default=os.environ.get('NODE', 'node'))
    parser.add_argument('--rustc', default=os.environ.get('RUSTC', 'rustc'))
    parser.add_argument('--clang', default=os.environ.get('PRUV_CLANG', 'clang'))
    parser.add_argument('--count', type=int, default=20_000)
    parser.add_argument('--pin-only', action='store_true')
    parser.add_argument('--show-entries', action='store_true')
    args = parser.parse_args()
    if args.count < 0:
        parser.error('--count must be nonnegative')

    if args.lair_copy:
        blob = (args.lair_copy / SOURCE).read_bytes()
    else:
        blob = run(['git', '-C', args.lair, 'show', f'{PIN}:{SOURCE}'], capture_output=True).stdout
    digest = hashlib.sha256(blob).hexdigest()
    if digest != SHA256:
        parser.error(f'{SOURCE}: expected {SHA256}, got {digest}')
    print(f'PIN {"copy" if args.lair_copy else "git"} {PIN} {SOURCE} {digest}', flush=True)
    if args.pin_only:
        return 0

    with tempfile.TemporaryDirectory(prefix='lmap_aiw_') as tmp:
        out = Path(tmp)
        print(f'TEMP {out}', flush=True)
        source = out / Path(SOURCE).name
        source.write_bytes(blob)
        oracle_cases = run([args.node, HERE / 'judge.mjs', source, str(args.count)],
                           stdout=subprocess.PIPE, text=True).stdout
        cases = [json.loads(line) for line in oracle_cases.splitlines()]
        payload = ''.join(line + '\n' for line, _ in cases)
        expected = [result for _, result in cases]

        failed = False
        for lane in ('hand', 'rust', 'llvm'):
            binding = out / f'{lane}.rs'
            generated = lane != 'hand'
            link = []
            if generated:
                artifact = out / 'solution.ll' if lane == 'llvm' else binding
                flags = ['--rust-bindings', binding] if lane == 'llvm' else []
                compiled = subprocess.run(
                    [args.pruvc, HERE / 'root.pruv', '--manifest', HERE / 'pruv.json',
                     '--backend', lane, '--trust-callers', '-o', artifact, *flags],
                    timeout=180,
                )
                if compiled.returncode:
                    failed = True
                    print(f'{lane}: unavailable ({compiled.returncode})', flush=True)
                    continue
                if args.show_entries:
                    pattern = (r'^define[^\n]*' + ENTRY + r'[^\n]*\{\n.*?^\}'
                               if lane == 'llvm' else
                               r'^(?:pub )?fn ' + ENTRY + r'[^\n]*\{\n.*?^\}')
                    entries = re.findall(pattern, artifact.read_text(), re.MULTILINE | re.DOTALL)
                    for entry in entries:
                        print(entry, flush=True)
                if lane == 'llvm':
                    link = llvm_lto.bench_link_args(args.clang, artifact, REPO / 'pruvc/runtime.c',
                                                    rustc=args.rustc)
            runner = out / lane
            flags = ['--cfg', 'generated'] if generated else []
            run([args.rustc, '--edition=2021', '-O', HERE / 'harness.rs', '-o', runner, *flags, *link],
                env={**os.environ, 'PIECE_BINDING': str(binding)})
            actual = run([runner], input=payload, stdout=subprocess.PIPE, text=True).stdout.splitlines()
            if len(actual) != len(expected):
                raise RuntimeError(f'{lane}: expected {len(expected)} outputs, got {len(actual)}')
            mismatches = [i for i, (got, want) in enumerate(zip(actual, expected)) if got != want]
            print(f'{lane}: {len(actual)} cases, {len(mismatches)} full-output differences', flush=True)
            if mismatches:
                print(f'{lane}: first differing indices {mismatches[:5]}', flush=True)
                failed = True
        return int(failed)


if __name__ == '__main__':
    sys.exit(main())
