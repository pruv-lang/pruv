#!/usr/bin/env python3
"""Judge the canvas prefix allocation and measure the verified scalar only after shape review."""

import argparse
from pathlib import Path
import re
import shutil
import statistics
import subprocess
import sys
import tempfile

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
sys.path.insert(0, str(REPO / 'tests'))
import llvm_lto  # noqa: E402


def run(command, **kwargs):
    return subprocess.run(command, check=True, timeout=240, **kwargs)


def smoke(work, runners, payload):
    sizes = list(map(int, payload.splitlines()))
    checksum = sum(min(size, 1024) for size in sizes) * 2048 % (1 << 64)
    rss = work / 'rss'
    rows = {runner.name: [] for runner in runners}
    for runner in runners:
        run([runner, 'smoke'], input=payload, capture_output=True)
    for index in range(6):
        turn = index % len(runners)
        for runner in runners[turn:] + runners[:turn]:
            output = run(['/usr/bin/time', '-f', '%M', '-o', rss, runner, 'smoke'],
                         input=payload, capture_output=True).stdout
            ns, actual, allocations, heap, core_heap = map(int, output.split())
            assert actual == checksum, (runner, actual, checksum)
            assert allocations == core_heap == 0, (runner, allocations, core_heap)
            row = (ns, allocations, heap, int(rss.read_text()) * 1024)
            rows[runner.name].append(row)
            print(f'SMOKE Linux {runner.name} #{index + 1} ns/alloc/heap/RSS {row}', flush=True)
    medians = {lane: tuple(statistics.median(col) for col in zip(*rows[lane])) for lane in rows}
    for lane, sample in medians.items():
        ratios = tuple(value / hand if hand else None for value, hand in zip(sample, medians['hand']))
        print(f'SMOKE Linux {lane} medians {sample} ratios {ratios}', flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    sources = parser.add_mutually_exclusive_group()
    sources.add_argument('--lair', type=Path, default=Path.home() / 'Projects/lair')
    sources.add_argument('--lair-copy', type=Path)
    operation = parser.add_mutually_exclusive_group()
    operation.add_argument('--pin-only', action='store_true')
    operation.add_argument('--shape-only', action='store_true')
    operation.add_argument('--smoke', action='store_true', help='require prior zero-difference shape review')
    parser.add_argument('--compiler', type=Path, default=REPO / 'pruvc-rs/target/release/pruvc')
    parser.add_argument('--seed', type=int, default=29302)
    parser.add_argument('--random', type=int, default=20000)
    args = parser.parse_args()
    if not 0 <= args.seed < 2**32 or args.random < 20000:
        parser.error('require a uint32 seed and at least 20000 generated requests')
    mode, source = ('copy', args.lair_copy) if args.lair_copy else ('git', args.lair)
    judge = ['node', HERE / 'judge.mjs', mode, source.resolve()]
    if args.pin_only:
        run(judge)
        return
    with tempfile.TemporaryDirectory(prefix='lmap-ajz-') as directory:
        work = Path(directory)
        print(f'TEMP {work}', flush=True)
        runners = []
        entries = {}
        plan = llvm_lto.plan('rustc', 'clang')
        host_link = llvm_lto.link_args(plan, []) if 'clang' in plan else []
        print(f'Host link (all lanes): {plan}', flush=True)
        for lane in ('hand', 'rust', 'llvm'):
            out = work / lane
            out.mkdir()
            solution = out / 'solution.rs'
            link = host_link
            if lane == 'hand':
                shutil.copyfile(HERE / 'hand/canvasstyleprefix.rs', solution)
            else:
                artifact = solution if lane == 'rust' else out / 'generated.ll'
                bindings = ['--rust-bindings', solution] if lane == 'llvm' else []
                run([args.compiler, HERE / 'root.pruv', '--manifest', HERE / 'pruv.json',
                     '--backend', lane, '-o', artifact, *bindings])
                if args.shape_only:
                    for text in re.findall(r'^(?:pub fn |fn |define )[^\n]*scan_len[^\n]*\n.*?^}',
                                           artifact.read_text(), re.MULTILINE | re.DOTALL):
                        print(f'{lane}: {text}', flush=True)
                if lane == 'llvm':
                    link = llvm_lto.bench_link_args('clang', artifact, REPO / 'pruvc/runtime.c')
            driver = out / 'main.rs'
            shutil.copyfile(HERE / 'harness.rs', driver)
            binary = out / lane
            run(['rustc', '--edition=2021', '-O', driver, '-o', binary, *link])
            runners.append(binary)
            if args.shape_only or args.smoke:
                print(f'SHAPE {lane}', flush=True)
                run([binary, 'shape'], input=b'1025\n')
                asm = run(['objdump', '--disassemble=inspect_scan_len', binary],
                          capture_output=True, text=True).stdout
                print(asm, end='', flush=True)
                instructions = re.findall(r'^\s*[0-9a-f]+:\s*\t([0-9a-f ]+)\t', asm, re.MULTILINE)
                assert instructions, f'{lane}: no linked inspect_scan_len instructions'
                entries[lane] = tuple(code.strip() for code in instructions)
        if args.shape_only:
            return
        if args.smoke:
            assert entries['hand'] == entries['rust'] == entries['llvm'], 'scalar shape gates smoke'
        payload = work / 'sizes.txt'
        run([*judge, str(args.seed), str(args.random), payload, *runners])
        if args.smoke:
            smoke(work, runners, payload.read_bytes())


if __name__ == '__main__':
    main()
