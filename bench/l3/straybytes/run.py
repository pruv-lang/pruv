#!/usr/bin/env python3
"""Judge hand Rust and both proof-checked stray byte backends against pinned Lair."""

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
    'ignores-last': 'sizes.iter().take(sizes.len().saturating_sub(1)).sum()',
    'counts-entries': 'sizes.len() as i64',
    'accumulates-u32': 'sizes.iter().fold(0u32, |sum, &size| sum.wrapping_add(size as u32)) as i64',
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
    payload = ''.join(case['input'] + '\n' for case in cases)
    lines = run([binary], payload=payload).stdout.splitlines()
    if len(lines) != len(cases):
        raise RuntimeError(f'{out.name}: expected {len(cases)} results, got {len(lines)}')
    return [case['name'] for case, output in zip(cases, lines)
            if list(map(int, output.split())) != case['expected']]


def hand(work, cases):
    source = (HERE / 'hand/straybytes.rs').read_text(encoding='utf-8')
    versions = {'hand': source}
    site = 'sizes.iter().sum()'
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
            "no method 'iter'" not in error.get('message', '')
        ):
            raise RuntimeError(f'{backend}: unexpected rejection')
        probe = out / ('borrowed_length.rs' if backend == 'rust' else 'borrowed_length.ll')
        run([compiler, HERE / 'repro/borrowed_length.pruv', '--backend', backend,
             '--trust-callers', '-o', probe])
        entries = probe.read_text(encoding='utf-8')
        guard = '1u64 << 40' if backend == 'rust' else '1099511627776'
        if guard not in entries:
            raise RuntimeError(f'{backend}: expected public slice representation guard')
        print(f'{backend}: borrowed length verifies; public guard {guard}', flush=True)
        if show_entries:
            print('\n'.join(line for line in entries.splitlines() if guard in line))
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
                if 'stray_bytes' in line and ('fn ' in line or line.startswith('define ')):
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
    parser.add_argument('--seed', type=int, default=27601)
    parser.add_argument('--random', type=int, default=20000)
    parser.add_argument('--compiler', type=Path, default=os.environ.get(
        'PRUVC_RS', REPO / 'pruvc-rs/target/release/pruvc',
    ))
    parser.add_argument('--show-entries', action='store_true')
    args = parser.parse_args()
    if not 0 <= args.seed < 2**32 or args.random < 20000:
        parser.error('require an unsigned 32-bit seed and at least 20000 generated cases')
    copy = [args.lair_copy] if args.lair_copy else []
    cases = json.loads(run(['node', HERE / 'judge.mjs', args.seed, args.random, *copy]).stdout)
    print(f'judge: {len(cases)} cases, {args.random} generated, seed {args.seed}', flush=True)
    with tempfile.TemporaryDirectory(prefix='lmap-aiq-') as directory:
        work = Path(directory)
        hand(work, cases)
        if args.show_entries:
            assembly = work / 'hand.s'
            run(['rustc', '--edition=2021', '-O', '--crate-type=lib', '--emit=asm',
                 HERE / 'hand/straybytes.rs', '-o', assembly])
            print(assembly.read_text(encoding='utf-8'), end='', flush=True)
        outcomes = [generated(work, cases, args.compiler.resolve(), backend, args.show_entries)
                    for backend in ('rust', 'llvm')]
    if not all(outcomes):
        print('Timing gated: the exact iterator body must compile and match the host entry shape.')
    return 0


if __name__ == '__main__':
    raise SystemExit(main())
