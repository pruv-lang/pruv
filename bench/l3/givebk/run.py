"""Compare the give-back ports with pinned Lair timer decisions."""
import argparse
import itertools
import json
import os
from pathlib import Path
import random
import shutil
import subprocess
import sys

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
WORK = HERE / 'work'
ROOT = HERE / 'root.pruv'
MAX_MS = 10_000_000_000_000
IDLE = 120_000
MUTANTS = {
    'rearm_at_due': ('    if left > 0 {', '    if left >= 0 {'),
    'skip_exact_publish_step': (
        '    if has_published && due - published >= 5000 {',
        '    if has_published && due - published > 5000 {',
    ),
    'swap_auto_codes': (
        '    if touched { return 4; } else { return 5; }',
        '    if touched { return 5; } else { return 4; }',
    ),
    'closed_after_time': (
        '    if closed { return 1; }',
        '    if closed && last + 120000 <= now { return 1; }',
    ),
}


def generate(seed, random_count):
    rng = random.Random(seed)
    cases = [('idle_ms',), ('publish_step_ms',)]
    flags = list(itertools.product(range(2), repeat=4))
    for last in (0, 1, 120_000, MAX_MS - IDLE - 1, MAX_MS - IDLE, MAX_MS - 1, MAX_MS):
        due = last + IDLE
        cases.append(('due_at', last))
        times = (0, 1, last - 1, last, due - 1, due, due + 1, MAX_MS)
        publications = (0, 1, due - 5_001, due - 5_000, due - 4_999, due - 1, due, due + 1, MAX_MS)
        times = sorted({now for now in times if 0 <= now <= MAX_MS})
        publications = sorted({value for value in publications if 0 <= value <= MAX_MS})
        for now in times:
            if now < due:
                cases.append(('rearm_after', last, now))
            for published in publications:
                cases.extend(('fire_step', current, closed, last, now, has, published, touched)
                             for current, closed, has, touched in flags)
        cases.extend(('input_verdict', has, published, last)
                     for has, published in itertools.product(range(2), publications))
    for _ in range(random_count):
        last = rng.randrange(MAX_MS + 1)
        due = last + IDLE
        now = min(MAX_MS, rng.choice((rng.randrange(MAX_MS + 1), due + rng.randrange(-2, 3))))
        published = min(MAX_MS, rng.choice((rng.randrange(MAX_MS + 1), due, due - 5_000 + rng.randrange(-2, 3))))
        current, closed, has, touched = rng.choice(flags)
        cases.extend([
            ('due_at', last),
            ('fire_step', current, closed, last, now, has, published, touched),
            ('input_verdict', has, published, last),
        ])
        if now < due:
            cases.append(('rearm_after', last, now))
    return cases


def words(case):
    return ' '.join(map(str, case))


def execute(*cmd):
    return subprocess.run(list(map(str, cmd)), capture_output=True, text=True, timeout=240, cwd=WORK)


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
            output = out / 'givebk.ll'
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
    harness.write_text((HERE / 'harness.rs').read_text().replace('@HAND@', str(HERE / 'hand/givebk.rs'))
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
        if columns[-1] != want:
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
    WORK.mkdir(exist_ok=True)
    os.environ['TMPDIR'] = str(WORK)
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
        print(f'Node judge: {len(cases)} results', flush=True)
        for entry, required in [('fire_step', set(range(6))), ('input_verdict', {0, 1})]:
            reached = {int(row) for case, row in zip(cases, expected) if case[0] == entry}
            if reached != required:
                raise RuntimeError(f'{entry} reached {sorted(reached)}, expected {sorted(required)}')
            print(f'{entry}: {", ".join(map(str, sorted(reached)))}', flush=True)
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
