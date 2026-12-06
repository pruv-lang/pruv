"""Compare the work-undo ports with pinned Lair decisions."""
import argparse
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile

sys.path.insert(0, str(Path(__file__).resolve().parent))
from cases import MUTANTS, generate, words

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
ROOT = HERE / 'root.pruv'


def execute(*cmd):
    return subprocess.run(list(map(str, cmd)), capture_output=True, text=True, timeout=240, cwd=WORK, env={**os.environ, 'TMPDIR': str(WORK)})


def checked(*cmd):
    result = execute(*cmd)
    if result.returncode:
        raise RuntimeError(f'{cmd[0]} exited {result.returncode}\n{result.stdout}{result.stderr}')
    return result.stdout


def build(out, rustc, compiler=None, backend='rust', mutant=None, flags=()):
    out.mkdir(exist_ok=True)
    binding = out / 'binding.rs'
    link = []
    if compiler:
        root = ROOT
        manifest = HERE / 'pruv.json'
        if mutant:
            old, new = mutant
            source = ROOT.read_text()
            assert source.count(old) == 1
            root = out / ROOT.name
            root.write_text(source.replace(old, new))
            manifest = out / manifest.name
            shutil.copyfile(HERE / manifest.name, manifest)
        output = binding
        opts = []
        if backend == 'llvm':
            output = out / 'tomlfacts.ll'
            opts = ['--rust-bindings', binding]
        compiled = execute(compiler, root, '--manifest', manifest, '--backend', backend,
                           '-o', output, *opts, *flags)
        if compiled.returncode:
            return None, compiled.stdout + compiled.stderr
        if backend == 'llvm':
            clang = os.environ.get('PRUV_CLANG') or shutil.which('clang') or 'clang'
            for source, opts in [(output, ['-Wno-override-module']),
                                 (REPO / 'pruvc/runtime.c', ['-std=c11', '-DPRUV_RUST_ALLOCATOR'])]:
                obj = out / (source.stem + '.o')
                checked(clang, '-O2', *opts, '-c', source, '-o', obj)
                link.extend(['-C', 'link-arg=' + str(obj)])
    harness = out / 'main.rs'
    harness.write_text((HERE / 'harness.rs').read_text().replace('@HAND@', str(HERE / 'hand/tomlfacts.rs'))
                       .replace('@SOL@', str(binding)))
    runner = out / 'runner'
    checked(rustc, '-O', '--edition', '2021', *(['--cfg', 'pruv'] if compiler else []), harness, '-o', runner, *link)
    return runner, ''


def differences(runner, expected, cases, pruv=False):
    rows = checked(runner, 'cases', WORK / 'cases.txt').splitlines()
    if len(rows) != len(expected):
        raise RuntimeError(f'Runner returned {len(rows)} rows, expected {len(expected)}')
    mismatches = []
    for i, (row, want) in enumerate(zip(rows, expected)):
        columns = row.split('|')
        if len(columns) != 1 + pruv:
            raise RuntimeError(f'Invalid output at case {i}: {row}')
        if any(column != want for column in columns):
            mismatches.append((i, cases[i][0], want, columns[-1]))
    return mismatches


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--lair-copy', type=Path, default=HERE / '_lair')
    parser.add_argument('--only', choices=('cases', 'mutants', 'perf'))
    parser.add_argument('--backend', choices=('rust', 'llvm', 'both'), default='both')
    parser.add_argument('--hand-only', action='store_true')
    parser.add_argument('--random', type=int, default=1000)
    parser.add_argument('--seed', type=int, default=1)
    parser.add_argument('--rounds', type=int, default=5)
    parser.add_argument('--pruvc', type=Path, default=os.environ.get('PRUVC_RS', REPO / 'pruvc-rs/target/release/pruvc'))
    args = parser.parse_args()
    if args.random < 0 or args.rounds < 1 or (args.hand_only and args.only not in (None, 'cases')):
        parser.error('Use nonnegative random count, positive rounds, and hand-only for cases')
    args.lair_copy = args.lair_copy.resolve()
    with tempfile.TemporaryDirectory(prefix='work-', dir=HERE) as directory:
        global WORK
        WORK = Path(directory)
        return run(args)


def run(args):
    rustc = shutil.which('rustc') or Path.home() / '.cargo/bin/rustc'
    failed = False
    if args.only != 'perf':
        cases = generate(args.seed, args.random)
        (WORK / 'cases.json').write_text(json.dumps(cases))
        (WORK / 'cases.txt').write_text(''.join(words(case) + '\n' for case in cases))
        oracle = execute('node', HERE / 'judge.mjs', args.lair_copy.resolve(), WORK / 'cases.json')
        if oracle.returncode:
            raise RuntimeError(oracle.stderr)
        expected = oracle.stdout.splitlines()
        if len(expected) != len(cases):
            raise RuntimeError(f'Judge returned {len(expected)} rows for {len(cases)} cases')
        print(f'Node judge: {len(cases)} results across {len({case[0] for case in cases})} entries', flush=True)
        print(oracle.stderr, end='', flush=True)
        runner, _ = build(WORK / 'hand', rustc)
        bad = differences(runner, expected, cases)
        print(f'hand: {len(bad)} unexplained differences {bad[:5]}', flush=True)
        failed = bool(bad)
    if args.hand_only:
        return int(failed)
    backends = ('rust', 'llvm') if args.backend == 'both' else (args.backend,)
    for backend in backends:
        try:
            compiler = args.pruvc.resolve()
            runner, error = build(WORK / backend, rustc, compiler, backend)
            if error:
                raise RuntimeError(error)
            if args.only in (None, 'cases'):
                bad = differences(runner, expected, cases, pruv=True)
                print(f'rs/{backend}: {len(cases)} cases, {len(bad)} unexplained differences {bad[:5]}', flush=True)
                failed |= bool(bad)
            if args.only in (None, 'perf'):
                print(f'rs/{backend} perf\n{checked(runner, "perf", args.rounds)}', end='', flush=True)
            if backend == backends[0] and args.only in (None, 'mutants'):
                for name, mutation in MUTANTS.items():
                    dest = WORK / f'mut_{name}_{backend}'
                    mutant, error = build(dest, rustc, compiler, backend, mutation)
                    diagnostics = [json.loads(line) for line in error.splitlines() if line.startswith('{')]
                    if diagnostics and all(row.get('stage') == 'verify' for row in diagnostics):
                        if any(row.get('code') != 'verify_unknown' for row in diagnostics):
                            print(f'{name}: killed by verifier', flush=True)
                            continue
                        mutant, error = build(dest, rustc, compiler, backend, mutation, ('--no-verify',))
                    if error:
                        raise RuntimeError(f'{name}: {error}')
                    bad = differences(mutant, expected, cases, pruv=True)
                    print(f'{name}: {"killed by judge" if bad else "SURVIVED"} ({len(bad)} differences)', flush=True)
                    failed |= not bad
        except (RuntimeError, OSError, subprocess.TimeoutExpired) as error:
            print(f'rs/{backend}: {error}', file=sys.stderr, flush=True)
            failed = True
    return int(failed)


if __name__ == '__main__':
    sys.exit(main())
