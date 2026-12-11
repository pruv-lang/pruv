#!/usr/bin/env python3
"""Judge hand Rust and both proof-checked frame size backends against pinned Lair."""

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

SHARED_SCALE = 'let scale = 1.0_f64.min(max_width as f64 / sw).min(max_height as f64 / sh);'
MUTANTS = {
    'round-half': (('.floor()', '.round()'),),
    'allows-upscale': ((SHARED_SCALE,
                        'let scale = (max_width as f64 / sw).min(max_height as f64 / sh);'),),
    'independent-axis': (
        (SHARED_SCALE, 'let sx = 1.0_f64.min(max_width as f64 / sw);\n'
                       '    let sy = 1.0_f64.min(max_height as f64 / sh);'),
        ('sw * scale', 'sw * sx'),
        ('sh * scale', 'sh * sy'),
    ),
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
    source = (HERE / 'hand/lockframesize.rs').read_text(encoding='utf-8')
    versions = {'hand': source}
    for label, replacements in MUTANTS.items():
        candidate = source
        for old, new in replacements:
            if old not in candidate:
                raise RuntimeError(f'{label}: mutation site missing')
            candidate = candidate.replace(old, new)
        versions[label] = candidate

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
        print(f'{backend}: {len(cases)} cases blocked\n{result.stdout}{result.stderr}', flush=True)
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
                if 'frame_size' in line and ('fn ' in line or line.startswith('define ')):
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
    parser.add_argument('--seed', type=int, default=27402)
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
    with tempfile.TemporaryDirectory(prefix='lmap-ain-') as directory:
        work = Path(directory)
        hand(work, cases)
        outcomes = [generated(work, cases, args.compiler.resolve(), backend, args.show_entries)
                    for backend in ('rust', 'llvm')]
    return 0 if all(outcomes) else 1


if __name__ == '__main__':
    raise SystemExit(main())
