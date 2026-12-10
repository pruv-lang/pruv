"""Verify diffpieces, compare against pinned Lair, and run optional timing smoke cells."""
import argparse
import importlib.util
import json
import os
from pathlib import Path
import random
import subprocess
import sys
from tempfile import TemporaryDirectory

sys.dont_write_bytecode = True
HERE = Path(__file__).resolve().parent
ROOT = HERE / 'root.pruv'
LAIR = Path(os.environ.get('LAIR_REPO', str(Path.home() / 'Projects/lair')))
COMMIT = '85998d42'
SOURCE = 'src/renderer/md-changes/code-diff.ts'
MUTANTS = (
    ('fold_boundary', 'if hidden < gap_min_lines()', 'if hidden <= gap_min_lines()'),
    ('local_row', 'push_piece(move out, hunk, first, rows, 0)',
     'push_piece(move out, hunk, 0, rows, 0)'),
    ('empty_is_del', 'if i == end {\n        return 2;', 'if i == end && from < to {\n        return 2;'),
    ('del_is_mod', 'if j == end {\n        return 3;', 'if j == end {\n        return 1;'),
    ('skip_zero_label', 'if index >= 0 &&', 'if index > 0 &&'),
    ('last_label', 'if value > k {', 'if value >= 0 {'),
)


def load(name, path):
    spec = importlib.util.spec_from_file_location(name, path)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def command(args):
    p = subprocess.run([str(a) for a in args], capture_output=True, text=True,
                       encoding='utf-8', timeout=120)
    if p.returncode:
        raise RuntimeError(f'{args[0]} exit {p.returncode}\n{p.stdout}{p.stderr}')
    return p.stdout


def generate(seed, count):
    cases = []
    for context in (False, True):
        cases.append(('P', [], [], context))
        for n in range(1, 4):
            for i in range(n):
                for rows in (0, 3, 4, 6, 7, 9, 10, 20):
                    for hunk in (-9, -1, 0, 3):
                        hunks = list(range(n))
                        lengths = [2] * n
                        hunks[i] = hunk
                        lengths[i] = rows
                        cases.append(('P', hunks, lengths, context))
    for kinds in ([], [0], [1], [2], [3], [2, 2], [3, 3], [2, 3], [3, 2], [0, 2, 2, 3]):
        for start in range(len(kinds) + 1):
            for end in range(start, len(kinds) + 1):
                cases.append(('H', kinds, start, end))
    for ni, labels in (([], []), ([0], [0]), ([-1, 4, 0], [-1]),
                       ([1, 2, 0, 1, -1, 5], [9, 5, -1]), ([0, 1, 2], [])):
        for start in range(len(ni) + 1):
            for end in range(start, len(ni) + 1):
                cases.append(('C', ni, start, end, labels))
    rng = random.Random(seed)
    for _ in range(count):
        op = rng.choice('PHC')
        n = rng.randrange(25)
        if op == 'P':
            cases.append((op, [rng.randrange(-4, 5) for _ in range(n)],
                          [rng.randrange(26) for _ in range(n)], rng.choice([False, True])))
        else:
            start = rng.randrange(n + 1)
            end = rng.randrange(start, n + 1)
            if op == 'H':
                kind = rng.randrange(4)
                values = [rng.choice([kind, kind, kind, rng.randrange(4)]) for _ in range(n)]
                cases.append((op, values, start, end))
            else:
                labels = [rng.choice([-1, rng.randrange(100)]) for _ in range(rng.randrange(15))]
                ni = [rng.randrange(-2, len(labels) + 3) for _ in range(n)]
                cases.append((op, ni, start, end, labels))
    return cases


def judge(work, args):
    destination = work / 'lair' / SOURCE
    destination.parent.mkdir(parents=True)
    source = ((Path(args.lair_copy) / SOURCE).read_text(encoding='utf-8') if args.lair_copy
              else command(['git', '-C', LAIR, 'show', f'{COMMIT}:{SOURCE}']))
    destination.write_text(source, encoding='utf-8')
    cases = generate(args.seed, args.random)
    inputs = work / 'cases.json'
    inputs.write_text(json.dumps(cases), encoding='utf-8')
    output = command(['node', HERE / 'judge.mjs', work / 'lair', inputs])
    rows = [json.loads(line) for line in output.splitlines()]
    assert len(rows) == len(cases)
    path = work / 'cases.txt'
    path.write_text(''.join(wire + '\n' for _, wire in rows), encoding='utf-8')
    print(f'Lair {COMMIT}: exact source assertions passed', flush=True)
    return cases, [value for value, _ in rows], path


def build(g2, dest, backend=None, root=ROOT):
    dest.mkdir()
    solution = 'use hand as sol;'
    extra = []
    if backend:
        compiled = g2.compile_pruv('rs', str(root), str(dest), backend,
                                   ['--manifest', str(root.with_name('pruv.json'))])
        if compiled['rc']:
            return None, compiled['errors'] or compiled['stderr']
        solution = f'#[path = {json.dumps(compiled["rs"], ensure_ascii=False)}]\nmod sol;'
        if compiled['ll']:
            extra, error = g2.build_llvm_objects(compiled['ll'], 'diffpieces', str(dest))
            if error:
                raise RuntimeError(error)
    source = (HERE / 'harness.rs').read_text(encoding='utf-8')
    hand = json.dumps(str(HERE / 'hand/diffpieces.rs'), ensure_ascii=False)
    main = dest / 'main.rs'
    main.write_text(source.replace('"@HAND@"', hand).replace('@SOLUTION@', solution), encoding='utf-8')
    exe = dest / 'runner'
    command([g2.RUSTC, '-O', '--edition', '2021', main, '-o', exe, *extra])
    return exe, None


def compare(exe, judged, lane):
    cases, expected, path = judged
    output = command([exe, 'cases', path]).splitlines()
    if len(output) != len(cases):
        raise RuntimeError(f'{lane}: expected {len(cases)} answers, got {len(output)}')
    differences = 0
    for case, want, got in zip(cases, expected, output):
        if got != want:
            differences += 1
            if differences <= 3:
                print(f'{lane} {case}: expected {want!r}, got {got!r}')
    print(f'{lane}: {len(cases)} cases, {differences} differences', flush=True)
    return differences


def mutants(g2, work, judged):
    source = ROOT.read_text(encoding='utf-8')
    killed = 0
    for name, before, after in MUTANTS:
        assert source.count(before) == 1, name
        dest = work / name
        dest.mkdir()
        root = dest / ROOT.name
        root.write_text(source.replace(before, after), encoding='utf-8')
        (dest / 'pruv.json').write_bytes(ROOT.with_name('pruv.json').read_bytes())
        exe, error = build(g2, dest / 'build', 'rust', root)
        if error:
            dead = isinstance(error, list) and any(e.get('stage') in ('proof', 'verify') for e in error)
            print(f'{name}: {"killed by verifier" if dead else "build failed"} {error}', flush=True)
        else:
            dead = bool(compare(exe, judged, name))
            print(f'{name}: {"killed by cases" if dead else "SURVIVED"}', flush=True)
        killed += dead
    print(f'Mutants: {killed}/{len(MUTANTS)} killed')
    return killed != len(MUTANTS)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--lair-copy', help=f'folder holding {SOURCE} from {COMMIT}')
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument('--only', choices=('cases', 'mutants', 'hand'))
    mode.add_argument('--smoke', action='store_true')
    parser.add_argument('--seed', type=int, default=1)
    parser.add_argument('--random', type=int, default=4000)
    parser.add_argument('--rounds', type=int, default=3)
    args = parser.parse_args()
    if args.random < 0 or args.rounds < 1:
        parser.error('random must be non-negative and rounds must be positive')

    with TemporaryDirectory(prefix='.diffpieces-', dir=HERE) as directory:
        work = Path(directory)
        os.environ['TMPDIR'] = str(work)
        judged = None if args.smoke else judge(work, args)
        failed = False
        if not args.smoke and args.only != 'mutants':
            g2 = load('g2', HERE.parents[1] / 'g2/run.py')
            exe, _ = build(g2, work / 'hand')
            failed |= bool(compare(exe, judged, 'hand/Node'))
        if args.only == 'hand':
            return failed

        common = load('common', HERE.parent / 'supervisor/common.py')
        g2, _ = common.configure(work)
        rust_ok = False
        for _, backend in common.PAIRS:
            if args.only == 'mutants' and backend != 'rust':
                continue
            try:
                exe, error = build(g2, work / backend, backend)
                if error:
                    print(f'rs/{backend}: compile/verify failed: {error}')
                    failed = True
                    continue
                rust_ok |= backend == 'rust'
                if args.smoke:
                    print(f'rs/{backend}\n' + command([exe, 'smoke', args.rounds]), end='')
                elif args.only != 'mutants':
                    failed |= bool(compare(exe, judged, f'rs/{backend}'))
            except (RuntimeError, OSError, subprocess.TimeoutExpired) as e:
                print(f'rs/{backend}: {e}')
                failed = True

        if not args.smoke and args.only in (None, 'mutants'):
            if rust_ok:
                failed |= mutants(g2, work, judged)
            else:
                print('Mutants skipped: rs/rust baseline did not build')
        return failed


if __name__ == '__main__':
    try:
        sys.exit(main())
    except (RuntimeError, OSError, subprocess.TimeoutExpired) as e:
        sys.exit(str(e))
