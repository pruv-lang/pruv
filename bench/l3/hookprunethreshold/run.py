#!/usr/bin/env python3
"""Judge the next hook-pruning threshold against the pinned Lair source."""
import argparse
import hashlib
import os
from pathlib import Path
import re
import statistics
import subprocess
import sys
import tempfile
import time

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
sys.path.insert(0, str(REPO / 'tests'))
import llvm_lto  # noqa: E402

PIN = 'a72d4253d93aaa32c1b320870041bf4ed9f6e91c'
SOURCE = 'src/renderer/element-hooks.ts'
SHA256 = 'caca8887c71c5981e7095292e73b7c6ca9a1be09065f6c1d2a2bd606db950be1'
ENTRY = 'next_prune_at'


def run(command, **kwargs):
    return subprocess.run(command, check=True, timeout=180, **kwargs)


def cpu_snapshot():
    ticks = {}
    for line in Path('/proc/stat').read_text().splitlines():
        cpu, *columns = line.split()
        if cpu.startswith('cpu') and cpu[3:].isdigit():
            times = list(map(int, columns[:8]))
            ticks[int(cpu[3:])] = (times[3] + times[4], sum(times))
    return ticks


def smoke(benches, payload):
    shapes = {}
    for lane, runner in benches.items():
        dump = run(['objdump', '-d', '--no-show-raw-insn',
                    '--disassemble=prune_threshold_leaf', runner],
                   stdout=subprocess.PIPE, text=True).stdout
        body = dump.split('<prune_threshold_leaf>:', 1)[1]
        instructions = re.findall(r'^\s*[0-9a-f]+:\s+(.+)$', body, re.MULTILINE)
        if not instructions:
            raise RuntimeError(f'{lane}: missing leaf instructions')
        shapes[lane] = tuple(' '.join(line.split()) for line in instructions)
        print(f'SHAPE {lane}: {" | ".join(shapes[lane])}', flush=True)
    if len(set(shapes.values())) != 1:
        print('SHAPE GAP: trusted leaves differ; timing gated', flush=True)
        return False

    first = cpu_snapshot()
    time.sleep(1)
    second = cpu_snapshot()
    idle = {}
    for cpu in os.sched_getaffinity(0):
        before_idle, before_total = first[cpu]
        after_idle, after_total = second[cpu]
        idle[cpu] = (after_idle - before_idle) / (after_total - before_total)
    cpu = max(idle, key=idle.get)
    print(f'PARITY trusted leaves; selected CPU {cpu}, sampled idle {idle[cpu]:.1%}', flush=True)
    if idle[cpu] < 0.95:
        print('SMOKE deferred: no quiet CPU', flush=True)
        return False

    samples = {lane: [] for lane in benches}
    checksums = set()
    lanes = list(benches)
    print(f'SMOKE PC Linux, {1024 * payload.count(chr(10))} calls/sample', flush=True)
    for round_index in range(6):
        shift = round_index % len(lanes)
        for lane in lanes[shift:] + lanes[:shift]:
            rss_file = benches[lane].parent / 'rss'
            stdout = run(['taskset', '-c', str(cpu), '/usr/bin/time', '-f', '%M',
                          '-o', rss_file, benches[lane]],
                         input=payload, stdout=subprocess.PIPE, text=True).stdout
            ns, allocs, peak, extra, checksum = map(int, stdout.split())
            rss = int(rss_file.read_text())
            checksums.add(checksum)
            samples[lane].append((ns, allocs, peak, extra, rss))
            print(f'SAMPLE {lane}: {ns=} {allocs=} {peak=} {extra=} {rss=} {checksum=}', flush=True)
    if len(checksums) != 1:
        raise RuntimeError('smoke results diverged')
    medians = {lane: tuple(map(statistics.median, zip(*values))) for lane, values in samples.items()}
    for lane, values in medians.items():
        ratios = tuple(value / base if base else None for value, base in zip(values, medians['hand']))
        print(f'MEDIAN {lane} (ns, allocs, peak B, extra B, max RSS KiB): {values}; ratios {ratios}',
              flush=True)
    return True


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
    parser.add_argument('--smoke', action='store_true',
                        help='on PC Linux, judge the trusted entry and time only identical linked leaves')
    args = parser.parse_args()
    if args.smoke and (sys.platform != 'linux' or args.count < 20_000):
        parser.error('--smoke requires Linux and at least 20,000 seeded cases')
    if args.count < 0:
        parser.error('--count must be nonnegative')

    blob = ((args.lair_copy / SOURCE).read_bytes() if args.lair_copy else
            run(['git', '-C', args.lair, 'show', f'{PIN}:{SOURCE}'], capture_output=True).stdout)
    digest = hashlib.sha256(blob).hexdigest()
    if digest != SHA256:
        parser.error(f'{SOURCE}: expected {SHA256}, got {digest}')
    print(f'PIN {"copy" if args.lair_copy else "git"} {PIN} {SOURCE} {digest}', flush=True)
    if args.pin_only:
        return 0

    with tempfile.TemporaryDirectory(prefix='lmap_ajh_') as tmp:
        out = Path(tmp)
        print(f'TEMP {out}', flush=True)
        source = out / Path(SOURCE).name
        source.write_bytes(blob)
        oracle_cases = run([args.node, '--disable-warning=ExperimentalWarning',
                            HERE / 'judge.mjs', source, str(args.count)],
                           stdout=subprocess.PIPE, text=True).stdout
        cases = [line.split('\t', 1) for line in oracle_cases.splitlines()]
        payload = ''.join(line + '\n' for line, _ in cases)
        expected = [result for _, result in cases]

        failed = False
        benches = {}
        for lane in ('hand', 'rust', 'llvm'):
            binding = out / f'{lane}.rs'
            generated = lane != 'hand'
            link = []
            if generated:
                artifact = out / 'solution.ll' if lane == 'llvm' else binding
                flags = ['--rust-bindings', binding] if lane == 'llvm' else []
                if args.smoke:
                    flags.append('--trust-callers')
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
            if args.smoke:
                bench = out / f'{lane}_bench'
                run([args.rustc, '--edition=2021', '-O', HERE / 'bench.rs', '-o', bench, *flags, *link],
                    env={**os.environ, 'PIECE_BINDING': str(binding)})
                benches[lane] = bench
        if args.smoke and not failed:
            return 0 if smoke(benches, payload) else 3
        return int(failed)


if __name__ == '__main__':
    sys.exit(main())
