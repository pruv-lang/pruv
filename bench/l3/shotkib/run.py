#!/usr/bin/env python3
"""Judge hand Rust and both proof-checked screenshot size backends against pinned Lair."""

import argparse
import json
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

MUTANTS = {
    'floor': 'bytes / 1024',
    'decimal-kilobyte': 'bytes.div_ceil(1000)',
    'adds-one': 'bytes / 1024 + 1',
}


def run(command, *, payload=None, check=True):
    result = subprocess.run(
        list(map(str, command)), input=payload, capture_output=True, text=True, timeout=180,
    )
    if check and result.returncode:
        raise RuntimeError(f'{command[0]} exited {result.returncode}\n{result.stdout}{result.stderr}')
    return result


def compare(out, cases, link=()):
    shutil.copyfile(HERE / 'harness.rs', out / 'main.rs')
    binary = out / 'judge'
    run(['rustc', '--edition=2021', '-O', out / 'main.rs', '-o', binary, *link])
    payload = ''.join(f'{length}\n' for length, _ in cases)
    lines = run([binary], payload=payload).stdout.splitlines()
    if len(lines) != len(cases):
        raise RuntimeError(f'{out.name}: expected {len(cases)} results, got {len(lines)}')
    return [length for (length, expected), output in zip(cases, lines)
            if int(output) != expected]


def hand(work, cases):
    source = (HERE / 'hand/shotkib.rs').read_text(encoding='utf-8')
    versions = {'hand': source}
    site = 'bytes.div_ceil(1024)'
    if source.count(site) != 1:
        raise RuntimeError('missing unique mutation site')
    for label, replacement in MUTANTS.items():
        versions[label] = source.replace(site, replacement)

    for name, code in versions.items():
        out = work / name
        out.mkdir()
        (out / 'solution.rs').write_text(code, encoding='utf-8')
        differences = compare(out, cases)
        if name == 'hand':
            if differences:
                raise RuntimeError(f'hand: {len(differences)} differences; first {differences[0]}')
            print(f'hand: {len(cases)} cases, 0 differences', flush=True)
        elif not differences:
            raise RuntimeError(f'{name}: survived')
        else:
            print(f'{name}: killed ({len(differences)} differences; first {differences[0]})',
                  flush=True)


def generated(work, cases, compiler, backend, show_entries):
    out = work / backend
    out.mkdir()
    solution = out / 'solution.rs'
    command = [compiler, HERE / 'root.pruv', '--manifest', HERE / 'pruv.json',
               '--backend', backend, '--proof-cache', work / 'proof',
               '--module-cache', work / 'modules']
    if backend == 'llvm':
        artifact = out / 'generated.ll'
        command += ['--rust-bindings', solution]
    else:
        artifact = solution
    result = run([*command, '-o', artifact], check=False)
    if result.returncode:
        diagnostic = result.stdout + result.stderr
        print(f'{backend}: {len(cases)} cases blocked\n{diagnostic}', flush=True)
        error = json.loads(diagnostic)
        if (error.get('stage'), error.get('code')) != ('type', 'unknown_method') or (
            "no method 'div_ceil'" not in error.get('message', '')
        ):
            raise RuntimeError(f'{backend}: unexpected rejection')
        return False

    link = []
    if backend == 'llvm':
        clang = os.environ.get('PRUV_CLANG', 'clang')
        link, error = llvm_lto.host_objects('rustc', clang, artifact, REPO / 'pruvc/runtime.c',
                                            out, 'generated')
        if error:
            raise RuntimeError(error)
    if show_entries:
        for file in dict.fromkeys([solution, artifact]):
            print(f'--- {backend} {file.name} ---')
            printing = False
            for line in file.read_text(encoding='utf-8').splitlines():
                if 'shot_kib' in line and ('fn ' in line or line.startswith('define ')):
                    printing = True
                if printing:
                    print(line)
                    if line == '}':
                        printing = False

    differences = compare(out, cases, link)
    if differences:
        raise RuntimeError(f'{backend}: {len(differences)} differences; first {differences[0]}')
    print(f'{backend}: {len(cases)} cases, 0 differences', flush=True)
    return True


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--lair-copy', type=Path)
    parser.add_argument('--seed', type=int, default=27602)
    parser.add_argument('--random', type=int, default=20000)
    parser.add_argument('--compiler', type=Path, default=os.environ.get(
        'PRUVC_RS', REPO / 'pruvc-rs/target/release/pruvc',
    ))
    parser.add_argument('--show-entries', action='store_true')
    args = parser.parse_args()
    if not 0 <= args.seed < 2**32 or args.random < 20000:
        parser.error('require an unsigned 32-bit seed and at least 20000 generated cases')
    copy = [args.lair_copy] if args.lair_copy else []
    oracle = run(['node', HERE / 'judge.mjs', args.seed, args.random, *copy])
    print(oracle.stderr, end='', flush=True)
    cases = json.loads(oracle.stdout)
    print(f'judge: {len(cases)} cases, {args.random} generated, seed {args.seed}', flush=True)
    with tempfile.TemporaryDirectory(prefix='lmap-air-') as directory:
        work = Path(directory)
        hand(work, cases)
        if args.show_entries:
            assembly = work / 'hand.s'
            inspect = work / 'inspect.rs'
            source = (HERE / 'hand/shotkib.rs').read_text(encoding='utf-8')
            inspect.write_text(source + '''
#[no_mangle]
pub fn inspect_shot_kib(bytes: usize) -> usize {
    shot_kib(bytes)
}
''', encoding='utf-8')
            run(['rustc', '--edition=2021', '-O', '--crate-type=lib', '--emit=asm',
                 inspect, '-o', assembly])
            print(assembly.read_text(encoding='utf-8'), end='', flush=True)
        outcomes = [generated(work, cases, args.compiler.resolve(), backend, args.show_entries)
                    for backend in ('rust', 'llvm')]
    if not all(outcomes):
        print('Timing gated: the exact div_ceil body must compile and match the host entry shape.')
    return 0


if __name__ == '__main__':
    raise SystemExit(main())
