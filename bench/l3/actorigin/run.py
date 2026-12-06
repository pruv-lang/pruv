"""Lair의 고정된 TypeScript 출처 판정과 Rust·Pruv 포트를 비교한다."""
import argparse
import itertools
import json
import os
from pathlib import Path
import shutil
import subprocess
import tempfile

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
ROOT = HERE / 'root.pruv'
MANIFEST = HERE / 'pruv.json'

PERSON = '    if has_person { return origin_participant(); }\n'
VIEW = '    if !device_full || (has_live && !live_full) { return origin_view_only(); }\n'
LIVE = '    if has_live { return origin_live(); }\n    return origin_registry();'
MUTANTS = {
    'web_without_live_guard': ('if !has_live && web_credential {', 'if web_credential {'),
    'revision_without_live_guard': ('if !has_live && last_rev_zero {', 'if last_rev_zero {'),
    'view_before_participant': (PERSON + VIEW, VIEW + PERSON),
    'live_permission_without_live_guard': ('|| (has_live && !live_full) {', '|| !live_full {'),
    'ignore_device_revoked': ('|| !has_device || device_revoked {', '|| !has_device {'),
    'ignore_live_revoked': ('    if has_live && live_revoked { return origin_not_connected(); }\n', ''),
    'swap_live_registry': (LIVE, '    if has_live { return origin_registry(); }\n    return origin_live();'),
    'ignore_host_on': ('if !host_on || !has_state', 'if !has_state'),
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
            output = out / 'actorigin.ll'
            options += ['--rust-bindings', bindings]
        result = execute(
            out, compiler, root, '--manifest', manifest, '--backend', backend,
            '-o', output, *options,
        )
        if result.returncode:
            return None, result.stdout + result.stderr
        config = ['--cfg', 'pruv']
        if backend == 'llvm':
            clang = os.environ.get('PRUV_CLANG') or shutil.which('clang') or 'clang'
            for source, flags in (
                (output, ['-Wno-override-module']),
                (REPO / 'pruvc/runtime.c', ['-std=c11', '-DPRUV_RUST_ALLOCATOR']),
            ):
                obj = out / (source.stem + '.o')
                checked(out, clang, '-O2', *flags, '-c', source, '-o', obj)
                link += ['-C', f'link-arg={obj}']
    harness = out / 'main.rs'
    source = (HERE / 'harness.rs').read_text()
    harness.write_text(source.replace('@HAND@', str(HERE / 'hand/actorigin.rs'))
                       .replace('@SOL@', str(bindings)))
    runner = out / 'runner'
    checked(out, rustc, '-O', '--edition', '2021', *config, harness, '-o', runner, *link)
    return runner, ''


def prepare(work, copy):
    origins = [('origin_verdict', *flags) for flags in itertools.product(range(2), repeat=12)]
    windows = [('window_origin_code', flag) for flag in range(2)]
    cases = origins + windows
    case_file = work / 'cases.txt'
    case_file.write_text(''.join(' '.join(map(str, case)) + '\n' for case in cases))
    json_file = work / 'cases.json'
    json_file.write_text(json.dumps(cases))
    oracle = list(map(int, checked(work, 'node', HERE / 'judge.mjs', copy, json_file).splitlines()))
    if len(oracle) != len(cases):
        raise RuntimeError(f'Node returned {len(oracle)} rows for {len(cases)} cases')
    if set(oracle[:len(origins)]) != set(range(6)) or oracle[len(origins):] != [0, 1]:
        raise RuntimeError('Node judge did not exercise every result code')
    print(f'Node judge: {len(cases)} cases ({len(origins)} flag combos + {len(windows)} window cases)', flush=True)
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
        print(f'  {case}: JS={expected}, port={actual}', flush=True)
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
            if any(item.get('code') != 'verify_unknown' for item in diagnostics):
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
