#!/usr/bin/env python3
"""Judge the borrowed chunk length and probe the exact-shape compiler gaps."""

import argparse
import json
import os
from pathlib import Path
import shutil
import subprocess
import tempfile

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
MUTANTS = {
    'floor': ('(units + 3) / 4', 'units / 4'),
    'padding-precedence': (
        'data.ends_with("==") {\n        2\n    } else if data.ends_with(\'=\') {\n        1',
        'data.ends_with(\'=\') {\n        1\n    } else if data.ends_with("==") {\n        2',
    ),
    'utf8-bytes': ('data.encode_utf16().count()', 'data.len()'),
}


def run(command, *, payload=None, check=True):
    result = subprocess.run(
        list(map(str, command)), input=payload, capture_output=True, text=True, timeout=180,
    )
    if check and result.returncode:
        raise RuntimeError(f'{command[0]} exited {result.returncode}\n{result.stdout}{result.stderr}')
    return result


def judge_hand(work, cases, source, label):
    out = work / label
    out.mkdir()
    shutil.copyfile(HERE / 'harness.rs', out / 'main.rs')
    (out / 'solution.rs').write_text(source, encoding='utf-8')
    binary = out / 'judge'
    run(['rustc', '--edition=2021', '-O', out / 'main.rs', '-o', binary])
    result = run([binary], payload=''.join(case['input'] + '\n' for case in cases))
    values = list(map(int, result.stdout.splitlines()))
    if len(values) != len(cases):
        raise RuntimeError(f'{label}: expected {len(cases)} results, got {len(values)}')
    differences = [case['name'] for case, actual in zip(cases, values)
                   if actual != case['expected']]
    return differences, result.stdout


def probe(work, compiler, show_entries):
    for backend in ('rust', 'llvm'):
        base = [compiler, '--backend', backend, '--proof-cache', work / 'proof',
                '--module-cache', work / 'modules']
        for unit in ('root.pruv', 'repro/suffix_method.pruv', 'repro/borrowed_suffix.pruv'):
            emitted = work / (Path(unit).stem + ('.rs' if backend == 'rust' else '.ll'))
            manifest = ['--manifest', HERE / 'pruv.json'] if unit == 'root.pruv' else []
            result = run([*base, HERE / unit, *manifest, '-o', emitted], check=False)
            if unit == 'repro/borrowed_suffix.pruv':
                if result.returncode:
                    raise RuntimeError(result.stdout + result.stderr)
                print(f'{backend} {unit}: verified and emitted', flush=True)
                code = emitted.read_text(encoding='utf-8')
                if '1099511627776' not in code and '1u64 << 40' not in code:
                    raise RuntimeError(f'{backend}: expected public borrow length guard')
                if show_entries:
                    for line in code.splitlines():
                        if any(part in line for part in (
                            'suffix', '1099511627776', '1u64 << 40', 'eqr.', 'boundary', 'memcmp',
                        )):
                            print(line)
                continue
            if not result.returncode:
                raise RuntimeError(f'{backend} {unit}: previously blocked shape now compiles; judge this lane')
            diagnostics = result.stdout + result.stderr
            print(f'{backend} {unit}: {diagnostics.strip()}', flush=True)
            if 'encode_utf16' not in diagnostics and 'ends_with' not in diagnostics:
                raise RuntimeError(f'{backend} {unit}: unexpected rejection')


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--lair-copy', type=Path)
    parser.add_argument('--seed', type=int, default=27401)
    parser.add_argument('--random', type=int, default=20000)
    parser.add_argument('--compiler', type=Path, default=os.environ.get(
        'PRUVC_RS', REPO / 'pruvc-rs/target/release/pruvc',
    ))
    parser.add_argument('--show-entries', action='store_true')
    args = parser.parse_args()
    if not 0 <= args.seed < 2**32 or args.random < 20000:
        parser.error('require an unsigned 32-bit seed and at least 20000 generated cases')
    copy = [args.lair_copy] if args.lair_copy else []
    judge = ['node', HERE / 'judge.mjs']
    tail = [args.seed, args.random, *copy]
    cases = json.loads(run([*judge, 'fixtures', *tail]).stdout)
    source = (HERE / 'hand/themechunklength.rs').read_text(encoding='utf-8')
    with tempfile.TemporaryDirectory(prefix='lmap-aim-') as directory:
        work = Path(directory)
        differences, values = judge_hand(work, cases, source, 'hand')
        if differences:
            raise RuntimeError(f'hand differences ({len(differences)}): {differences[:5]}')
        print(f'hand: {len(cases)} cases, {args.random} generated, seed {args.seed}, 0 differences',
              flush=True)
        print(run([*judge, 'guard', *tail], payload=values).stdout, end='', flush=True)
        for label, (old, new) in MUTANTS.items():
            if source.count(old) != 1:
                raise RuntimeError(f'{label}: missing unique mutation site')
            differences, _ = judge_hand(work, cases, source.replace(old, new), label)
            if not differences:
                raise RuntimeError(f'{label}: survived')
            print(f'{label}: killed ({len(differences)} differences; first {differences[0]})',
                  flush=True)
        probe(work, args.compiler.resolve(), args.show_entries)
    print('AIM timing gated: exact Rust and LLVM entries did not compile.')


if __name__ == '__main__':
    main()
