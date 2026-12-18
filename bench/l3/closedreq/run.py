"""Check the closed-request port against the pinned Lair source."""
import argparse
import json
import os
from pathlib import Path
import shutil
import subprocess
import tempfile
import sys

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
ROOT = HERE / 'root.pruv'
MANIFEST = HERE / 'pruv.json'

MUTANTS = {
    'ignore_backup': ('if !is_backup || !has_error {', 'if !has_error {'),
    'require_confirmation': ('== 0 && !confirmed) { return 3;', '== 0 && confirmed) { return 3;'),
    'failed_cause_detail': ('if kind == 2 { return 1; }', 'if kind == 2 { return 2; }'),
    'unknown_cause_empty': ('if kind == 3 && detail_nonempty {', 'if kind == 3 {'),
    'reverse_deleted': ('if deleted { suffix =', 'if !deleted { suffix ='),
    'drop_empty_error': ('if has_error { return string_from(error); }',
                         'if has_error && len(error) > 0 { return string_from(error); }'),
    'drop_generic_close_paren': ('out = string_push_str(move out, ")");', ''),
}


def execute(work, *args):
    return subprocess.run(
        [str(arg) for arg in args], cwd=work, text=True, capture_output=True, timeout=600,
        env={**os.environ, 'TMPDIR': str(work)},
    )


def checked(work, *args):
    result = execute(work, *args)
    if result.returncode:
        raise RuntimeError(f'{args[0]} exited {result.returncode}\n{result.stdout}{result.stderr}')
    return result.stdout


def rust_compiler():
    installed = os.environ.get('RUSTC') or shutil.which('rustc')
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
            output = out / 'closedreq.ll'
            options += ['--rust-bindings', bindings]
        result = execute(
            out, compiler, root, '--manifest', manifest, '--backend', backend,
            '-o', output, *options,
        )
        if result.returncode:
            return None, result.stdout + result.stderr
        config = ['--cfg', 'pruv']
        if backend == 'llvm':
            config += ['--cfg', 'llvm']
            sys.dont_write_bytecode = True
            sys.path.insert(0, str(REPO / 'tests'))
            import llvm_lto

            clang = os.environ.get('PRUV_CLANG') or os.environ.get('CLANG') or 'clang'
            link, error = llvm_lto.host_objects(
                rustc, clang, output, REPO / 'pruvc/runtime.c', out, 'closedreq',
            )
            if error:
                raise RuntimeError(error)
    harness = out / 'main.rs'
    source = (HERE / 'harness.rs').read_text()
    harness.write_text(source.replace('@HAND@', str(HERE / 'hand/closedreq.rs'))
                       .replace('@SOL@', str(bindings)))
    runner = out / 'runner'
    checked(out, rustc, '-O', '--edition', '2021', *config, harness, '-o', runner, *link)
    return runner, ''


def prepare(work, copy):
    cases = work / 'cases.txt'
    expected = work / 'expected.txt'
    print(checked(work, 'node', HERE / 'judge.mjs', copy, cases, expected), end='', flush=True)
    inputs = cases.read_text().splitlines()
    oracle = expected.read_text().splitlines()
    if not oracle or len(inputs) != len(oracle):
        raise RuntimeError(f'Node returned {len(oracle)} rows for {len(inputs)} cases')
    return cases, inputs, oracle


def compare(work, label, runner, data):
    case_file, cases, oracle = data
    rows = checked(work, runner, 'cases', case_file).splitlines()
    if len(rows) != len(oracle):
        raise RuntimeError(f'{label}: runner returned {len(rows)} rows, expected {len(oracle)}')
    differences = 0
    for index, (case, expected, actual) in enumerate(zip(cases, oracle, rows), start=1):
        if expected != actual:
            differences += 1
            if differences <= 5:
                print(f'  row {index} ({case[:160]}): JS={expected[:160]}, port={actual[:160]}', flush=True)
    print(f'{label}: {len(cases)} cases, {differences} unexplained differences', flush=True)
    return differences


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
                    print(f'{backend} {checked(work, runner, "perf", args.rounds)}', end='')
            except (RuntimeError, OSError, subprocess.TimeoutExpired) as error:
                print(f'{backend}: {error}', flush=True)
                failed = True
        return int(failed)


if __name__ == '__main__':
    raise SystemExit(main())

