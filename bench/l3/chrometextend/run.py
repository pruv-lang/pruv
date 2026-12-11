#!/usr/bin/env python3
"""Judge UTF-16 text chunk boundaries against the pinned Lair sources."""
import argparse
import hashlib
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
SOURCES = {
    'src/renderer/browser-chrome-view.ts':
        'dca06575ad96d2a526c25fc395e6ddb8d462e1d785e473ca532cc4201f86f8e4',
    'src/shared/browser-chrome.ts':
        '610504a54dcd175f1862dcfcc6bcc9be72af57ce2536928ab3e0ae2275809126',
}
ENTRY = 'chunk_end'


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

    blobs = {}
    for path, sha in SOURCES.items():
        blob = ((args.lair_copy / path).read_bytes() if args.lair_copy else
                run(['git', '-C', args.lair, 'show', f'{PIN}:{path}'], capture_output=True).stdout)
        digest = hashlib.sha256(blob).hexdigest()
        if digest != sha:
            parser.error(f'{path}: expected {sha}, got {digest}')
        print(f'PIN {"copy" if args.lair_copy else "git"} {PIN} {path} {digest}', flush=True)
        blobs[path] = blob
    if args.pin_only:
        return 0

    with tempfile.TemporaryDirectory(prefix='lmap_ajg_') as tmp:
        out = Path(tmp)
        print(f'TEMP {out}', flush=True)
        sources = []
        for path, blob in blobs.items():
            file = out / Path(path).name
            file.write_bytes(blob)
            sources.append(file)
        oracle_cases = run([args.node, '--disable-warning=ExperimentalWarning',
                            HERE / 'judge.mjs', *sources, str(args.count)],
                           stdout=subprocess.PIPE, text=True).stdout
        cases = [line.split('\t', 1) for line in oracle_cases.splitlines()]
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
                     '--backend', lane, '-o', artifact, *flags],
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
