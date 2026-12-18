"""Compare pinned Lair scheduling decisions against hand Rust and Pruv."""
import argparse
import json
import os
from pathlib import Path
import shutil
import statistics
import subprocess
import tempfile
import sys

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
sys.dont_write_bytecode = True
sys.path.insert(0, str(REPO / 'tests'))
import llvm_lto

ROOT = HERE / 'root.pruv'
MANIFEST = HERE / 'pruv.json'

MUTANTS = {
    'grid-current-slot': ('/ period + 1) * period', '/ period) * period'),
    'clamp-one-ms-early': ('if next - now > period { return now + period; }',
                           'if next - now > period { return now + period - 1; }'),
    'missed-without-clamp': ('    if to <= from { return 0; }\n', ''),
    'stall-minimum': ('if twice > 10000', 'if twice < 10000'),
    'same-spec-ignores-cwd': ('    if !string_eq(a_cwd, b_cwd) { return 0; }\n', ''),
    'wake-excludes-boundary': ('if stall_at >= start', 'if stall_at > start'),
}


def execute(work, *args):
    return subprocess.run(
        [str(arg) for arg in args], cwd=work, text=True, capture_output=True, timeout=240,
        env={**os.environ, 'TMPDIR': str(work)},
    )


def checked(work, *args):
    result = execute(work, *args)
    if result.returncode:
        raise RuntimeError(f'{args[0]} exited {result.returncode}\n{result.stdout}{result.stderr}')
    return result.stdout


def rust_compiler():
    installed = shutil.which('rustc')
    if installed:
        return installed
    stable = sorted((Path.home() / '.rustup/toolchains').glob('stable-*/bin/rustc'))
    return stable[0] if stable else Path.home() / '.cargo/bin/rustc'


def build(out, rustc, compiler=None, backend='rust', mutation=None, verify=True):
    out.mkdir(exist_ok=True)
    bindings = out / 'binding.rs'
    config = []
    link = []
    if compiler:
        root, manifest = ROOT, MANIFEST
        if mutation:
            old, new = mutation
            source = ROOT.read_text()
            if source.count(old) != 1:
                raise RuntimeError(f'Expected exactly one mutation site for {old!r}')
            root, manifest = out / ROOT.name, out / MANIFEST.name
            root.write_text(source.replace(old, new))
            shutil.copyfile(MANIFEST, manifest)
        options = [] if verify else ['--no-verify']
        output = bindings
        if backend == 'llvm':
            output = out / 'schedgrid.ll'
            options += ['--rust-bindings', bindings]
        result = execute(
            out, compiler, root, '--manifest', manifest, '--backend', backend,
            '-o', output, '--proof-cache', out / 'proof', '--module-cache', out / 'module', *options,
        )
        if result.returncode:
            return None, result.stdout + result.stderr
        config = ['--cfg', 'pruv']
        if backend == 'llvm':
            clang = os.environ.get('CLANG', 'clang')
            link, error = llvm_lto.host_objects(
                rustc, clang, output, REPO / 'pruvc/runtime.c', out, 'schedgrid',
            )
            if error:
                raise RuntimeError(error)
    harness = out / 'main.rs'
    source = (HERE / 'harness.rs').read_text()
    harness.write_text(source.replace('@HAND@', str(HERE / 'hand/schedgrid.rs'))
                       .replace('@SOL@', str(bindings)))
    runner = out / 'runner'
    checked(out, rustc, '-O', '--edition', '2021', *config, harness, '-o', runner, *link)
    return runner, ''


def prepare(work, copy):
    case_file = work / 'cases.txt'
    counts, *values = checked(work, 'node', HERE / 'judge.mjs', copy, case_file).splitlines()
    oracle = list(map(int, values))
    cases = case_file.read_text().splitlines()
    if not oracle or len(oracle) != len(cases):
        raise RuntimeError(f'Node returned {len(oracle)} rows for {len(cases)} cases')
    print(f'Node judge: {len(cases)} cases, pinned source assertions passed', flush=True)
    for entry, count in json.loads(counts).items():
        print(f'  {entry}: {count}', flush=True)
    return case_file, cases, oracle


def compare(work, label, runner, data):
    case_file, cases, oracle = data
    rows = list(map(int, checked(work, runner, 'cases', case_file).splitlines()))
    if len(rows) != len(oracle):
        raise RuntimeError(f'{label}: runner returned {len(rows)} rows, expected {len(oracle)}')
    differences = [(case, expected, actual) for case, expected, actual in zip(cases, oracle, rows)
                   if expected != actual]
    print(f'{label}: {len(cases)} cases, {len(differences)} unexplained differences', flush=True)
    for case, expected, actual in differences[:5]:
        print(f'  {case[:200]}: JS={expected}, port={actual}', flush=True)
    return len(differences)


def test_mutants(work, rustc, compiler, backend, data):
    survived = False
    for name, mutation in MUTANTS.items():
        dest = work / f'{backend}-{name}'
        runner, error = build(dest, rustc, compiler, backend, mutation)
        if runner is None:
            diagnostics = [json.loads(line) for line in error.splitlines() if line.startswith('{')]
            if not diagnostics or any(item.get('stage') != 'verify' for item in diagnostics):
                raise RuntimeError(f'{name}:\n{error}')
            if any(item.get('code') not in ('verify_unknown', 'verify_resource_limit', 'verify_timeout') for item in diagnostics):
                print(f'{name}: killed by verifier', flush=True)
                continue
            runner, error = build(dest, rustc, compiler, backend, mutation, verify=False)
            if runner is None:
                raise RuntimeError(f'{name}:\n{error}')
        killed = bool(compare(work, name, runner, data))
        print(f'{name}: {"killed by judge" if killed else "SURVIVED"}', flush=True)
        survived |= not killed
    return survived


def perf_sample(work, runner, rounds, cell, implementation):
    # A file avoids a full pipe blocking the child before wait4 can reap it.
    with tempfile.TemporaryFile(mode='w+t', dir=work) as output:
        with subprocess.Popen(
            [str(runner), 'perf', str(rounds), cell, implementation],
            cwd=work, stdout=output, env={**os.environ, 'TMPDIR': str(work)},
        ) as child:
            _, status, usage = os.wait4(child.pid, 0)
            child.returncode = os.waitstatus_to_exitcode(status)
            if child.returncode:
                raise RuntimeError(f'{cell} {implementation} exited {child.returncode}')
        output.seek(0)
        line = output.read().strip()
    label, port, ns, checksum = line.rsplit(maxsplit=3)
    if (label, port) != (cell, implementation):
        raise RuntimeError(f'Unexpected perf output: {line!r}')
    rss_kib = usage.ru_maxrss / 1024 if sys.platform == 'darwin' else usage.ru_maxrss
    return float(ns), int(checksum), rss_kib


def perf(work, runner, backend, rounds):
    print('| Cell | Backend | Hand ns | Pruv ns | Time ratio | Hand RSS KiB | Pruv RSS KiB | RSS ratio |')
    print('| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: |')
    for cell in checked(work, runner, 'cells').splitlines():
        ports = ('hand', 'pruv')
        samples = {port: [] for port in ports}
        for repeat in range(3):
            for port in ports if repeat % 2 == 0 else reversed(ports):
                samples[port].append(perf_sample(work, runner, rounds, cell, port))
        checksums = {sample[1] for results in samples.values() for sample in results}
        if len(checksums) != 1:
            raise RuntimeError(f'{cell}: inconsistent perf checksums {checksums}')
        hand_ns, pruv_ns = (statistics.median(row[0] for row in samples[port]) for port in ports)
        hand_rss, pruv_rss = (max(row[2] for row in samples[port]) for port in ports)
        print(f'| {cell} | {backend} | {hand_ns:.2f} | {pruv_ns:.2f} | {pruv_ns / hand_ns:.3f} '
              f'| {hand_rss:.1f} | {pruv_rss:.1f} | {pruv_rss / hand_rss:.3f} |', flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--lair-copy', type=Path, default=HERE / '_lair')
    parser.add_argument('--hand-only', action='store_true')
    parser.add_argument('--only', choices=('cases', 'mutants', 'perf'))
    parser.add_argument('--backend', choices=('rust', 'llvm', 'both'), default='both')
    parser.add_argument('--rounds', type=int, default=5)
    parser.add_argument('--pruvc', type=Path,
                        default=os.environ.get('PRUVC_RS', REPO / 'pruvc-rs/target/release/pruvc'))
    args = parser.parse_args()
    if args.rounds < 1 or (args.hand_only and args.only not in (None, 'cases')):
        parser.error('Use positive rounds and hand-only for cases')
    rustc = rust_compiler()
    with tempfile.TemporaryDirectory(prefix='work-', dir=HERE) as directory:
        work = Path(directory)
        os.environ['TMPDIR'] = str(work)
        tempfile.tempdir = str(work)
        failed = False
        if args.only != 'perf':
            data = prepare(work, args.lair_copy.resolve())
            runner, _ = build(work / 'hand', rustc)
            failed = bool(compare(work, 'hand', runner, data))
        if args.hand_only:
            return int(failed)
        backends = ('rust', 'llvm') if args.backend == 'both' else (args.backend,)
        for backend in backends:
            try:
                runner, error = build(work / backend, rustc, args.pruvc.resolve(), backend)
                if runner is None:
                    raise RuntimeError(error)
                if args.only in (None, 'cases'):
                    failed |= bool(compare(work, backend, runner, data))
                if args.only in (None, 'mutants'):
                    failed |= test_mutants(work, rustc, args.pruvc.resolve(), backend, data)
                if args.only in (None, 'perf'):
                    perf(work, runner, backend, args.rounds)
            except (RuntimeError, OSError, subprocess.TimeoutExpired) as error:
                print(f'{backend}: {error}', flush=True)
                failed = True
        return int(failed)


if __name__ == '__main__':
    raise SystemExit(main())
