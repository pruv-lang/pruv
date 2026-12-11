#!/usr/bin/env python3
"""Compare pinned Lair history traces with both verified release backends."""
import argparse
import hashlib
import os
from pathlib import Path
import platform
import shutil
import statistics
import subprocess
import sys
import tempfile

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
sys.path.insert(0, str(REPO / 'tests'))
import llvm_lto  # noqa: E402


def run(cmd):
    result = subprocess.run(list(map(str, cmd)), check=True, text=True, capture_output=True, timeout=300)
    return result.stdout.strip()


def build(directory, clang, rustc, compiler):
    executables = []
    for backend in ('rust', 'llvm'):
        out = directory / backend
        out.mkdir()
        binding = out / 'solution.rs'
        artifact = binding if backend == 'rust' else out / 'generated.ll'
        command = [compiler, HERE / 'root.pruv', '--manifest', HERE / 'pruv.json',
                   '--backend', backend, '--trust-callers', '-o', artifact]
        if backend == 'llvm':
            command += ['--rust-bindings', binding]
        run(command)
        link = llvm_lto.bench_link_args(clang, artifact, REPO / 'pruvc/runtime.c', rustc=rustc) if backend == 'llvm' else []
        main = out / 'main.rs'
        main.write_text((HERE / 'harness.rs').read_text().replace('@HAND@', str(HERE / 'hand.rs'))
                        .replace('@SOL@', str(binding)))
        executable = out / 'runner'
        run([rustc, '--edition=2021', '-O', main, '-o', executable, *link])
        executables.append(executable)
    return executables


def sample(exe, lane):
    with tempfile.TemporaryFile() as output:
        child = subprocess.Popen([exe, 'bench', lane, '8192'], stdout=output, stderr=output)
        _, status, usage = os.wait4(child.pid, 0)
        child.returncode = os.waitstatus_to_exitcode(status)
        output.seek(0)
        row = output.read().decode()
        if child.returncode:
            raise RuntimeError(row)
    ns, alloc, peak, checksum = row.split()
    rss = usage.ru_maxrss if sys.platform == 'darwin' else usage.ru_maxrss * 1024
    return float(ns), int(alloc), int(peak), rss, int(checksum)


def measure(rust, llvm):
    lanes = {'hand': (rust, 'hand'), 'Rust': (rust, 'gen'), 'LLVM': (llvm, 'gen')}
    samples = {name: [] for name in lanes}
    for round_index in range(5):
        order = list(lanes) if round_index % 2 == 0 else list(reversed(lanes))
        for name in order:
            samples[name].append(sample(*lanes[name]))
    assert len({row[-1] for values in samples.values() for row in values}) == 1
    hand = None
    for name, values in samples.items():
        medians = list(map(statistics.median, zip(*values)))
        hand = hand or medians
        ratios = [m / h if h else (None if m else 1.0) for m, h in zip(medians[:4], hand)]
        print(f'smoke {name}: samples (ns/call, allocs, peak B, max RSS B, checksum) = {values}')
        print(f'smoke {name}: medians={medians}; ratios={ratios}', flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--lair-repo', type=Path, default=Path.home() / 'Projects/lair')
    parser.add_argument('--lair-copy', type=Path)
    parser.add_argument('--both-sources', action='store_true')
    parser.add_argument('--artifacts', type=Path, help='keep generated sources in a new directory')
    parser.add_argument('--smoke-reviewed', action='store_true', help='measure only after hand and emissions match')
    parser.add_argument('--measure-only', action='store_true', help='measure existing, previously judged --artifacts')
    args = parser.parse_args()
    if args.measure_only:
        if not args.artifacts or not args.smoke_reviewed:
            parser.error('--measure-only requires --artifacts and --smoke-reviewed')
        measure(args.artifacts / 'rust/runner', args.artifacts / 'llvm/runner')
        return

    compiler = Path(os.environ.get('PRUVC_RS', REPO / 'pruvc-rs/target/release/pruvc')).resolve()
    rustc = os.environ.get('RUSTC') or shutil.which('rustc') or str(Path.home() / '.cargo/bin/rustc')
    clang = os.environ.get('PRUV_CLANG', 'clang')
    os.environ['PRUVC_RS'] = str(compiler)
    print(f'{platform.platform()}; release compiler SHA-256 {hashlib.sha256(compiler.read_bytes()).hexdigest()}; '
          f'{run([rustc, "--version"])}; tree {run(["git", "rev-parse", "HEAD"])}', flush=True)
    modes = [('copy', args.lair_copy)] if args.lair_copy else [('git', args.lair_repo)]
    if args.both_sources:
        if not args.lair_copy:
            parser.error('--both-sources requires --lair-copy')
        modes.append(('git', args.lair_repo))

    def verify(directory):
        executables = build(directory, clang, rustc, compiler)
        for mode, path in modes:
            result = run([os.environ.get('NODE', 'node'), HERE / 'judge.mjs',
                          mode, path, '0xA4A1294', 20000, *executables])
            print(result, flush=True)
        if args.smoke_reviewed:
            measure(*executables)

    if args.artifacts:
        args.artifacts.mkdir()
        verify(args.artifacts.resolve())
    else:
        with tempfile.TemporaryDirectory(prefix='navhistoryindex-') as directory:
            verify(Path(directory))


if __name__ == '__main__':
    try:
        main()
    except subprocess.CalledProcessError as error:
        sys.stderr.write(error.stdout + error.stderr)
        sys.exit(error.returncode)
