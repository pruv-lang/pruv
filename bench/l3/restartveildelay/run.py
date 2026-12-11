#!/usr/bin/env python3
"""Judge the native optional-clock delay and the verified compiler lanes."""
import argparse
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
sys.path.insert(0, str(REPO / 'tests'))
import llvm_lto  # noqa: E402


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    oracle = parser.add_mutually_exclusive_group()
    oracle.add_argument('--lair-git', type=Path, default=Path.home() / 'Projects/lair')
    oracle.add_argument('--lair-copy', type=Path)
    parser.add_argument('--show-shape', action='store_true')
    args = parser.parse_args()
    source = ['copy', args.lair_copy.resolve()] if args.lair_copy else ['git', args.lair_git.resolve()]
    node = os.environ.get('NODE', 'node')
    rustc = os.environ.get('RUSTC', 'rustc')
    clang = os.environ.get('PRUV_CLANG', 'clang')
    compiler = Path(os.environ.get('PRUVC_RS', REPO / 'pruvc-rs/target/release/pruvc')).resolve()
    subprocess.run([rustc, '-V'], check=True)
    with tempfile.TemporaryDirectory(prefix='restartveildelay-') as name:
        work = Path(name)
        print(f'temporary build: {work}', flush=True)
        for file in ('hand.rs', 'harness.rs'):
            shutil.copyfile(HERE / file, work / file)
        harness = [rustc, '--edition=2021', '-O', work / 'harness.rs']
        hand = work / 'hand'
        subprocess.run([*harness, '-o', hand], check=True)
        judge = [node, HERE / 'judge.mjs', *source]
        lanes = [hand]
        for backend in ('rust', 'llvm'):
            generated = work / 'generated.rs'
            artifact = generated if backend == 'rust' else work / 'delay.ll'
            options = ['--backend', backend, '-o', artifact, '--proof-cache', work / 'proof',
                       '--module-cache', work / 'modules']
            if backend == 'llvm':
                options += ['--rust-bindings', generated]
            command = [compiler, HERE / 'root.pruv', '--manifest', HERE / 'pruv.json', *options]
            subprocess.run(command, check=True)
            link = []
            if backend == 'llvm':
                link, error = llvm_lto.host_objects(rustc, clang, artifact, REPO / 'pruvc/runtime.c', work, 'delay')
                if error:
                    raise RuntimeError(error)
                print('LLVM link: ' + ('ThinLTO' if any('linker-plugin-lto' in arg for arg in link) else 'objects'),
                      flush=True)
            if args.show_shape:
                print(artifact.read_text(), flush=True)
                if artifact != generated:
                    print(generated.read_text(), flush=True)
            exe = work / backend
            subprocess.run([*harness, '--cfg', 'generated', '-o', exe, *link], check=True)
            lanes.append(exe)
        subprocess.run([*judge, *lanes], check=True)


if __name__ == '__main__':
    main()
