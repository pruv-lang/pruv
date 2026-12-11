#!/usr/bin/env python3
"""Judge the AGP hand implementation and reproduce the exact-shape Pruv gap."""
import argparse
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile

HERE = Path(__file__).resolve().parent
MUTANTS = {
    'overscan': ('LayoutMode::Grid => 1.0', 'LayoutMode::Grid => 0.0'),
    'upper-inclusion': ('from..=to', 'from..to'),
    'focus-before': ('wanted.insert(0, index);', ''),
    'focus-after': ('} else if to.is_none_or(|to| index > to) {', '} else if false {'),
}


def tool(name):
    return shutil.which(name) or str(Path.home() / '.cargo/bin' / name)


def run(cmd, work, payload=None, check=True):
    result = subprocess.run(
        list(map(str, cmd)), cwd=HERE, input=payload, capture_output=True, text=True,
        env=dict(os.environ, TMPDIR=str(work), TMP=str(work), TEMP=str(work),
                 PYTHONDONTWRITEBYTECODE='1'),
        timeout=180,
    )
    if check and result.returncode:
        raise RuntimeError(f'{cmd[0]} exited {result.returncode}\n{result.stdout}{result.stderr}')
    return result


def compare(work, name, source, cases):
    folder = work / name
    folder.mkdir()
    (folder / 'solution.rs').write_text(source, encoding='utf-8')
    harness = folder / 'harness.rs'
    shutil.copyfile(HERE / 'harness.rs', harness)
    binary = folder / 'judge'
    run([tool('rustc'), '--edition=2021', '-O', harness, '-o', binary], work)
    payload = ''.join(case['input'] + '\n' for case in cases)
    lines = run([binary], work, payload).stdout.splitlines()
    if len(lines) != len(cases):
        raise RuntimeError(f'{name}: expected {len(cases)} results, got {len(lines)}')
    first = None
    mismatches = 0
    for case, line in zip(cases, lines):
        actual = list(map(int, line.split()))
        _, _, _, _, n, _, _, focus = case['input'].split()
        valid = (
            all(0 <= index < int(n) for index in actual)
            and all(left < right for left, right in zip(actual, actual[1:]))
            and (focus == '-' or actual.count(int(focus)) == 1)
        )
        if actual != case['expected'] or not valid:
            mismatches += 1
            if first is None:
                first = f'{case["name"]} ({case["input"]}): expected {case["expected"]}, got {actual}'
    return mismatches, first


def probe(work, compiler, repo):
    for backend in ('rust', 'llvm'):
        folder = work / backend
        folder.mkdir()
        common = [compiler, '--backend', backend, '--proof-cache', folder / 'proof',
                  '--module-cache', folder / 'modules']
        binding = folder / 'solution.rs'
        rejected = run([*common, HERE / 'repro/float-index.pruv', '-o', folder / 'rejected'],
                       work, check=False)
        diagnostics = []
        for line in (rejected.stdout + rejected.stderr).splitlines():
            if line.startswith('{'):
                diagnostics.append(json.loads(line))
        expected = ('type', 'type_mismatch', 'no conversion from f64 to usize')
        if not rejected.returncode or [
            (item.get('stage'), item.get('code'), item.get('message')) for item in diagnostics
        ] != [expected]:
            raise RuntimeError(f'{backend}: unexpected float-index outcome\n'
                               f'{rejected.stdout}{rejected.stderr}')
        print(f'{backend} exact-shape repro: {"/".join(expected[:2])}: {expected[2]}', flush=True)

        extra = []
        artifact = binding
        if backend == 'llvm':
            artifact = folder / 'generated.ll'
            extra = ['--rust-bindings', binding]
        run([*common, HERE / 'repro/float-entry.pruv', '-o', artifact, *extra], work)
        print(f'{backend} mixed-entry control: verified and emitted', flush=True)
        link = []
        if backend == 'llvm':
            if repo is None:
                print('llvm mixed-entry control execution skipped (no Pruv checkout)', flush=True)
                continue
            link_script = (
                'import json, sys; sys.path.insert(0, sys.argv[1]); '
                'import llvm_lto; '
                'print(json.dumps(llvm_lto.bench_link_args(*sys.argv[2:5], rustc=sys.argv[5])))'
            )
            clang = os.environ.get('PRUV_CLANG') or shutil.which('clang') or 'clang'
            link = json.loads(run([sys.executable, '-c', link_script, repo / 'tests',
                                   clang, artifact, repo / 'pruvc/runtime.c', tool('rustc')],
                                  work).stdout)
        control = folder / 'control.rs'
        shutil.copyfile(HERE / 'repro/control.rs', control)
        binary = folder / 'control'
        run([tool('rustc'), '--edition=2021', '-O', control, '-o', binary, *link], work)
        run([binary], work)
        print(f'{backend} mixed-entry control: 2 release assertions passed', flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--lair-copy', type=Path, help='copy containing the pinned Lair source tree')
    parser.add_argument('--seed', type=int, default=1)
    parser.add_argument('--random', type=int, default=20000)
    parser.add_argument('--pruv-repo', type=Path, help='Pruv checkout containing tests/llvm_lto.py')
    parser.add_argument('--compiler', type=Path, default=os.environ.get('PRUVC_RS'))
    parser.add_argument('--hand-only', action='store_true')
    args = parser.parse_args()
    if not 0 <= args.seed <= 0xffffffff or args.random < 20000:
        parser.error('require an unsigned 32-bit seed and at least 20000 random cases')
    repo = args.pruv_repo or next((p for p in HERE.parents if (p / 'tests/llvm_lto.py').is_file()), None)
    repo = repo.resolve() if repo else None

    with tempfile.TemporaryDirectory(prefix='.agp-', dir=HERE) as directory:
        work = Path(directory)
        oracle = ['node', HERE / 'judge.mjs', args.seed, args.random]
        if args.lair_copy:
            oracle.append(args.lair_copy.resolve())
        cases = json.loads(run(oracle, work).stdout)
        source = (HERE / 'hand/librarywindow.rs').read_text(encoding='utf-8')
        mismatches, first = compare(work, 'hand', source, cases)
        if mismatches:
            raise RuntimeError(f'hand: {mismatches} differences, first: {first}')
        print(f'hand: {len(cases)} cases, {args.random} seeded (seed {args.seed}), 0 differences',
              flush=True)
        for name, (old, new) in MUTANTS.items():
            if source.count(old) != 1:
                raise RuntimeError(f'{name}: mutation site is missing or ambiguous')
            mismatches, first = compare(work, name, source.replace(old, new), cases)
            if not mismatches:
                raise RuntimeError(f'{name}: mutant survived')
            print(f'{name}: killed ({mismatches} differences), first: {first}', flush=True)

        if not args.hand_only:
            compiler = args.compiler or (repo / 'pruvc-rs/target/release/pruvc' if repo else None)
            if not compiler or not compiler.is_file():
                parser.error('provide an existing release pruvc via --compiler or PRUVC_RS')
            probe(work, compiler.resolve(), repo)
        print('AGP timing ineligible: direct f64-to-usize cast required by the hand shape.', flush=True)


if __name__ == '__main__':
    main()
