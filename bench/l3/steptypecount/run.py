#!/usr/bin/env python3
"""Judge a browser type-action scalar count against the pinned Lair source."""
import argparse
import hashlib
import json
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
SEED = 0xA1120206
BACKENDS = ('rust', 'llvm')
sys.path.insert(0, str(REPO / 'tests'))
import llvm_lto  # noqa: E402


def run(command, *, payload=None, check=True):
    result = subprocess.run(list(map(str, command)), cwd=REPO, input=payload,
                            capture_output=True, text=True, encoding='utf-8', timeout=300)
    if check and result.returncode:
        raise RuntimeError(f'{command[0]} exited {result.returncode}\n{result.stdout}{result.stderr}')
    return result


def sha256(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def judge(args):
    mode = 'copy' if args.lair_copy else 'git'
    location = args.lair_copy or os.environ.get('LAIR_REPO', Path.home() / 'Projects/lair')
    node = os.environ.get('NODE', 'node')
    data = json.loads(run([node, HERE / 'judge.mjs', mode, Path(location).resolve(),
                           args.seed, args.random]).stdout)
    print(f'JS {run([node, "--version"]).stdout.strip()} via {mode}: '
          f'{data["revision"]}:{data["sourcePath"]} SHA-256 {data["sha256"]}; '
          f'seed {args.seed:#010x}; {data["fixed"]} fixed + {data["generated"]} generated', flush=True)
    print('adapter zero:', ', '.join(data['adapter']))
    print('JS-only surrogate cases:', data['excluded'])
    for name, witness, expected, actual in data['mutants']:
        print(f'oracle killed {name} at {witness}: expected {expected}, mutant {actual}')
    return data['cases']


def build(compiler, backend, root, directory, bindings, *, check=True):
    directory.mkdir()
    artifact = directory / ('generated.rs' if backend == 'rust' else 'generated.ll')
    binding = artifact if backend == 'rust' else directory / 'generated.rs'
    command = [compiler, root, '--backend', backend, '-o', artifact]
    if bindings:
        command += ['--manifest', HERE / 'pruv.json']
        if backend == 'llvm':
            command += ['--rust-bindings', binding]
    return artifact, binding, run(command, check=check)


def check_iterator_count(compiler, backend, work):
    root = HERE / 'repro/iterator_count.pruv'
    _, _, result = build(compiler, backend, root, work / f'{backend}-repro', False, check=False)
    if result.returncode == 0:
        raise RuntimeError(f'{backend}: iterator count now compiles; revisit the structural comparison')
    diagnostics = result.stdout + result.stderr
    if 'unknown_method' not in diagnostics or 'chars' not in diagnostics:
        raise RuntimeError(f'{backend}: unexpected repro diagnostic\n{diagnostics}')
    print(f'{backend} iterator count repro: {diagnostics.strip()}', flush=True)


def build_runner(compiler, backend, work, rustc, clang):
    directory = work / backend
    artifact, binding, result = build(compiler, backend, HERE / 'root.pruv', directory, True)
    if result.stdout or result.stderr:
        print(f'{backend} verified compile: {(result.stdout + result.stderr).strip()}', flush=True)
    link = []
    if backend == 'llvm':
        link = llvm_lto.bench_link_args(clang, artifact, REPO / 'pruvc/runtime.c', rustc=rustc)
    main = directory / 'main.rs'
    main.write_text((HERE / 'harness.rs').read_text(encoding='utf-8')
                    .replace('@HAND@', str(HERE / 'hand.rs')).replace('@SOL@', str(binding)),
                    encoding='utf-8')
    executable = directory / 'runner'
    run([rustc, '--edition=2021', '-O', main, '-o', executable, *link])
    return executable, artifact, binding


def compare(executable, cases, payload):
    rows = run([executable], payload=payload).stdout.splitlines()
    if len(rows) != len(cases):
        raise RuntimeError(f'expected {len(cases)} outputs, received {len(rows)}')
    for row, (name, text, expected) in zip(rows, cases):
        hand, generated = map(int, row.split())
        for lane, actual in (('hand', hand), ('generated', generated)):
            if actual != expected or not 0 <= actual <= len(text) // 2 or (actual == 0) != (text == ''):
                raise RuntimeError(f'{lane}, {name}: expected {expected}, got {actual}')
    return len(rows)


def measure_memory(executable, cases, payload):
    expected_checksum = sum(expected for _, _, expected in cases)
    samples = {'hand': [], 'generated': []}
    for repeat in range(6):
        order = ('hand', 'generated') if repeat % 2 == 0 else ('generated', 'hand')
        for lane in order:
            row = run([executable, f'{lane}-memory'], payload=payload).stdout.split()
            checksum, allocs, peak, before, after = map(int, row)
            if checksum != expected_checksum:
                raise RuntimeError(f'{lane}: memory run checksum {checksum}, expected {expected_checksum}')
            samples[lane].append((allocs, peak, before, after))
    medians = {}
    for lane, values in samples.items():
        medians[lane] = tuple(map(statistics.median, zip(*values)))
        print(f'  {lane} memory samples (allocations, heap B, VmHWM before/after KiB): {values}')
    print(f'  memory medians: {medians}; checksum {expected_checksum}', flush=True)


def show_shape(work, rustc, clang, artifacts):
    hand_ir = work / 'hand.ll'
    rust_ir = work / 'rust.ll'
    native_ir = work / 'llvm-opt.ll'
    rust_command = [rustc, '--edition=2021', '--crate-type=lib', '-O', '--emit=llvm-ir']
    run([*rust_command, '--crate-name', 'steptypecount_hand', HERE / 'hand.rs', '-o', hand_ir])
    rust_source, _ = artifacts['rust']
    llvm_source, llvm_binding = artifacts['llvm']
    # The generated wrapper is inline(always); an exported caller keeps its
    # inlined body visible in the optimized library IR.
    probe = work / 'shape_probe.rs'
    probe.write_text(
        '#[path = "rust/generated.rs"] mod generated;\n'
        '#[no_mangle] pub fn rust_scalar_count(text: &str) -> usize {\n'
        '    generated::scalar_count(text)\n}\n',
        encoding='utf-8',
    )
    run([*rust_command, probe, '-o', rust_ir])
    ir_clang = llvm_lto.plan(rustc, clang).get('clang', clang)
    run([ir_clang, '-S', '-emit-llvm', '-O2', '-Wno-override-module', llvm_source, '-o', native_ir])
    for path in (hand_ir, rust_source, rust_ir, llvm_binding, llvm_source, native_ir):
        print(f'\n--- {path.name} ({path.parent.name}) ---')
        print(path.read_text(encoding='utf-8'), end='')


def judge_implementations(cases, work, show):
    compiler = Path(os.environ.get('PRUVC_RS', REPO / 'pruvc-rs/target/release/pruvc')).expanduser().resolve()
    if not compiler.is_file():
        raise RuntimeError('release pruvc missing; set PRUVC_RS to a release build')
    os.environ['PRUVC_RS'] = str(compiler)
    rustc = os.environ.get('RUSTC') or shutil.which('rustc') or str(Path.home() / '.cargo/bin/rustc')
    clang = os.environ.get('PRUV_CLANG') or shutil.which('clang') or 'clang'
    plan = llvm_lto.plan(rustc, clang)
    print(f'host {platform.platform()}; checkout {run(["git", "rev-parse", "HEAD"]).stdout.strip()}; '
          f'{run([rustc, "--version"]).stdout.strip()}; {run([clang, "--version"]).stdout.splitlines()[0]}',
          flush=True)
    print(f'release compiler SHA-256 {sha256(compiler)}; LLVM link {plan.get("reason") or plan["clang"]}')
    print(f'inputs: root.pruv {sha256(HERE / "root.pruv")}; hand.rs {sha256(HERE / "hand.rs")}', flush=True)
    payload = ''.join(case[1] + '\n' for case in cases)
    artifacts = {}
    for backend in BACKENDS:
        check_iterator_count(compiler, backend, work)
        executable, artifact, binding = build_runner(compiler, backend, work, rustc, clang)
        artifacts[backend] = artifact, binding
        matched = compare(executable, cases, payload)
        print(f'{backend}: {matched} JS / hand / verified generated exact counts; 0 differences', flush=True)
        measure_memory(executable, cases, payload)
    print('Timing gated: iterator count expression differs in both generated entries.', flush=True)
    if show:
        show_shape(work, rustc, clang, artifacts)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--lair-copy', type=Path, help='root containing the full pinned TypeScript file')
    parser.add_argument('--seed', type=lambda value: int(value, 0), default=SEED)
    parser.add_argument('--random', type=int, default=20000)
    parser.add_argument('--oracle-only', action='store_true')
    parser.add_argument('--show-shape', action='store_true', help='print generated sources and optimized IR')
    args = parser.parse_args()
    if not 0 < args.seed <= 0xffffffff or args.random < 0:
        parser.error('use a nonzero u32 seed and a nonnegative case count')
    cases = judge(args)
    if not args.oracle_only:
        with tempfile.TemporaryDirectory(prefix='steptypecount-') as directory:
            judge_implementations(cases, Path(directory), args.show_shape)


if __name__ == '__main__':
    main()
