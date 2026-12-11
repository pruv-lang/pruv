#!/usr/bin/env python3
"""Judge the hand Rust kernel and reproduce the blocking release-compiler gaps."""
import argparse
import json
import os
from pathlib import Path
import platform
import re
import subprocess
import tempfile

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]


def run(*args, check=True):
    result = subprocess.run([str(x) for x in args], cwd=HERE, timeout=900,
                            capture_output=True, text=True)
    if check and result.returncode:
        raise RuntimeError(f'{args[0]} exited {result.returncode}\n{result.stdout}{result.stderr}')
    return result


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--lair-copy', type=Path)
    parser.add_argument('--seed', type=int, default=257005)
    parser.add_argument('--random', type=int, default=20_000)
    parser.add_argument('--oracle-only', action='store_true')
    args = parser.parse_args()
    if not 0 <= args.seed <= 2**32 - 1 or args.random < 0:
        parser.error('seed must fit in u32 and random must be nonnegative')
    node = os.environ.get('NODE', 'node')
    copy = args.lair_copy.resolve() if args.lair_copy else ''
    judge = [node, HERE / 'judge.mjs', copy, args.seed, args.random]
    if args.oracle_only:
        print(run(*judge).stdout, end='')
        return
    name = 'pruvc.exe' if os.name == 'nt' else 'pruvc'
    compiler = Path(os.environ.get('PRUVC_RS', REPO / 'pruvc-rs/target/release' / name)).resolve()
    rustc = os.environ.get('RUSTC', 'rustc')
    print(f'machine: {platform.node()} {platform.system()} {platform.machine()}; compiler: {compiler}',
          flush=True)

    with tempfile.TemporaryDirectory(prefix='ahe_', dir='/tmp') as temp:
        print(f'temporary build: {temp}', flush=True)
        work = Path(temp)
        exe = work / ('hand.exe' if os.name == 'nt' else 'hand')
        run(rustc, '--edition=2021', '-O', HERE / 'harness.rs', '-o', exe)
        print(run(*judge, exe).stdout, end='', flush=True)

        for backend, suffix in [('rust', 'rs'), ('llvm', 'll')]:
            rejected = run(compiler, HERE / 'repro/chunks_exact.pruv', '--backend', backend,
                           '-o', work / f'chunks.{suffix}', check=False)
            diagnostic = rejected.stdout + rejected.stderr
            print(f'{backend} chunks_exact (exit {rejected.returncode}): {diagnostic}', end='', flush=True)
            if rejected.returncode != 1 or 'chunks_exact' not in diagnostic:
                raise RuntimeError(f'{backend}: expected a rejection of the chunks_exact adapter')
            messages = []
            for line in diagnostic.splitlines():
                try:
                    messages.append(json.loads(line))
                except json.JSONDecodeError:
                    pass
            if not any(msg.get('stage') == 'parse' and msg.get('code') == 'for_iterable'
                       and msg.get('line') == 6 for msg in messages):
                raise RuntimeError(f'{backend}: missing the expected iterator diagnostic')
            artifact = work / f'guard.{suffix}'
            run(compiler, HERE / 'repro/borrow_length.pruv', '--manifest', HERE / 'repro/pruv.json',
                '--backend', backend, '--trust-callers', '-o', artifact)
            text = artifact.read_text()
            threshold = re.compile(r'109951162777[67]|1_099_511_627_77[67]|1(?:_?u64|_?usize)?\s*<<\s*40')
            if not threshold.search(text):
                raise RuntimeError(f'{backend}: no 2^40 borrowed-slice entry guard')
            for line in text.splitlines():
                if threshold.search(line):
                    print(f'{backend} borrowed slice: {line.strip()}', flush=True)
            print(f'{backend} conversion: blocked before code generation', flush=True)


if __name__ == '__main__':
    main()
