#!/usr/bin/env python3
"""Judge the pane-set revision advancement against the complete pinned Lair source."""
import argparse
import hashlib
import os
from pathlib import Path
import re
import statistics
import subprocess
import sys
import tempfile

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
sys.path.insert(0, str(REPO / 'tests'))
import llvm_lto  # noqa: E402

PIN = 'a72d4253d93aaa32c1b320870041bf4ed9f6e91c'
SOURCE = 'src/backend/requests/pane-sets.ts'
SHA256 = '5ea0134847b0e8e623be1c0b64df72694c9bf3a3f774ed2351a5ecd9af3bbd3d'
ENTRY = 'advance_revision'


def run(command, **kwargs):
    return subprocess.run(command, check=True, timeout=180, **kwargs)


def smoke(runners, payload, expected):
    repetitions = 2048
    checksum = (sum(map(int, expected)) * repetitions) % (1 << 64)
    if checksum >= 1 << 63:
        checksum -= 1 << 64
    order = [
        ('hand', 'rust', 'llvm'), ('rust', 'llvm', 'hand'), ('llvm', 'hand', 'rust'),
        ('hand', 'llvm', 'rust'), ('llvm', 'rust', 'hand'), ('rust', 'hand', 'llvm'),
    ]
    results = {lane: [] for lane in runners}
    print(f'SMOKE: {len(expected) * repetitions} calls per sample, {len(order)} samples per lane', flush=True)
    for round_no, lanes in enumerate(order, start=1):
        for lane in lanes:
            report = runners[lane].parent / 'max-rss.txt'
            values = run(['/usr/bin/time', '-f', '%M', '-o', report, runners[lane], str(repetitions)],
                         input=payload, stdout=subprocess.PIPE, text=True).stdout.split()
            nanos, allocations, peak, extra_peak, actual_checksum = map(int, values)
            if actual_checksum != checksum:
                raise RuntimeError(f'{lane}: unexpected smoke checksum {actual_checksum}')
            rss = int(report.read_text())
            results[lane].append((nanos, allocations, peak, extra_peak, rss))
            print(f'sample {round_no} {lane}: ns={nanos} allocations={allocations} '
                  f'peak_heap_bytes={peak} extra_peak_heap_bytes={extra_peak} max_rss_KiB={rss}', flush=True)
    medians = {lane: tuple(map(statistics.median, zip(*samples))) for lane, samples in results.items()}
    for lane, (nanos, allocations, peak, extra_peak, rss) in medians.items():
        print(f'median {lane}: ns={nanos:.0f} ({nanos / medians["hand"][0]:.6f}x) allocations={allocations:.0f} '
              f'peak_heap_bytes={peak:.0f} ({peak / medians["hand"][2]:.6f}x) extra_peak_heap_bytes={extra_peak:.0f} '
              f'max_rss_KiB={rss:.0f} ({rss / medians["hand"][4]:.6f}x)', flush=True)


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
    parser.add_argument('--trust-callers', action='store_true', help='use the vetted fixture boundary')
    parser.add_argument('--bench', action='store_true', help='run smoke after linked leaf shapes have been reviewed')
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

    with tempfile.TemporaryDirectory(prefix='lmap_ajd_') as tmp:
        out = Path(tmp)
        print(f'TEMP {out}', flush=True)
        source = out / Path(SOURCE).name
        source.write_bytes(blob)
        oracle_cases = run([args.node, HERE / 'judge.mjs', source, str(args.count)],
                           stdout=subprocess.PIPE, text=True).stdout
        cases = [line.rsplit(' ', 1) for line in oracle_cases.splitlines()]
        payload = ''.join(line + '\n' for line, _ in cases)
        expected = [result for _, result in cases]
        runners = {}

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
                     '--backend', lane, '-o', artifact, *flags,
                     *(['--trust-callers'] if args.trust_callers else [])],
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
                    link = llvm_lto.bench_link_args(args.clang, str(artifact), str(REPO / 'pruvc/runtime.c'),
                                                    rustc=args.rustc)
            runner = out / lane
            flags = ['--cfg', 'generated'] if generated else []
            run([args.rustc, '--edition=2021', '-O', HERE / 'harness.rs', '-o', runner, *flags, *link],
                env={**os.environ, 'PIECE_BINDING': str(binding)})
            runners[lane] = runner
            if args.show_entries:
                disassembly = run(['objdump', '-d', '--disassemble=revision_leaf', runner],
                                  stdout=subprocess.PIPE, text=True).stdout
                print(f'Native {lane}:\n{disassembly}', flush=True)
            actual = run([runner], input=payload, stdout=subprocess.PIPE, text=True).stdout.splitlines()
            if len(actual) != len(expected):
                raise RuntimeError(f'{lane}: expected {len(expected)} outputs, got {len(actual)}')
            mismatches = [i for i, (got, want) in enumerate(zip(actual, expected)) if got != want]
            print(f'{lane}: {len(actual)} cases, {len(mismatches)} full-output differences', flush=True)
            if mismatches:
                print(f'{lane}: first differing indices {mismatches[:5]}', flush=True)
                failed = True
        if args.bench and not failed:
            smoke(runners, payload, expected)
        return int(failed)


if __name__ == '__main__':
    sys.exit(main())
