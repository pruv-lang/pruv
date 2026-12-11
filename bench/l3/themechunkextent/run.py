#!/usr/bin/env python3
"""Judge the staged theme asset read on the original host and three scalar lanes."""

import argparse
from pathlib import Path
import re
import shutil
import subprocess
import sys
import tempfile

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
sys.path.insert(0, str(REPO / 'tests'))
import llvm_lto  # noqa: E402


def run(command):
    subprocess.run(command, check=True, timeout=180)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    sources = parser.add_mutually_exclusive_group()
    sources.add_argument('--lair', type=Path, default=Path.home() / 'Projects/lair')
    sources.add_argument('--lair-copy', type=Path)
    parser.add_argument('--pin-only', action='store_true')
    parser.add_argument('--show-entries', action='store_true')
    parser.add_argument('--compiler', type=Path, default=REPO / 'pruvc-rs/target/release/pruvc')
    parser.add_argument('--seed', type=int, default=29301)
    parser.add_argument('--random', type=int, default=20000)
    args = parser.parse_args()
    if not 0 <= args.seed < 2**32 or args.random < 20000:
        parser.error('require a uint32 seed and at least 20000 generated reads')
    mode, source = ('copy', args.lair_copy) if args.lair_copy else ('git', args.lair)
    judge = ['node', HERE / 'judge.mjs', mode, source.resolve()]
    if args.pin_only:
        run(judge)
        return
    with tempfile.TemporaryDirectory(prefix='lmap-ajy-') as directory:
        work = Path(directory)
        runners = []
        for lane in ('hand', 'rust', 'llvm'):
            out = work / lane
            out.mkdir()
            solution = out / 'solution.rs'
            link = []
            if lane == 'hand':
                shutil.copyfile(HERE / 'hand/themechunkextent.rs', solution)
            else:
                artifact = solution if lane == 'rust' else out / 'generated.ll'
                bindings = ['--rust-bindings', solution] if lane == 'llvm' else []
                run([args.compiler, HERE / 'root.pruv', '--manifest', HERE / 'pruv.json',
                     '--backend', lane, '-o', artifact, *bindings])
                if args.show_entries:
                    for text in re.findall(r'^(?:pub fn |fn |define )[^\n]*chunk_len[^\n]*\n.*?^}',
                                           artifact.read_text(), re.MULTILINE | re.DOTALL):
                        print(f'{lane}: {text}', flush=True)
                    if bindings:
                        for line in solution.read_text().splitlines():
                            if 'chunk_len' in line:
                                print(line, flush=True)
                if lane == 'llvm':
                    print(f'LLVM link: {llvm_lto.plan("rustc", "clang")}', flush=True)
                    link = llvm_lto.bench_link_args('clang', artifact, REPO / 'pruvc/runtime.c')
            driver = out / 'main.rs'
            shutil.copyfile(HERE / 'harness.rs', driver)
            binary = out / lane
            run(['rustc', '--edition=2021', '-O', driver, '-o', binary, *link])
            runners.append(binary)
        run([*judge, str(args.seed), str(args.random), *runners])


if __name__ == '__main__':
    main()
