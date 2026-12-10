"""Judge and time the hidden PTY wire port against the pinned Lair source."""
import argparse
import importlib.util
import json
import os
from pathlib import Path
import re
import subprocess
import sys
from tempfile import TemporaryDirectory

sys.dont_write_bytecode = True
HERE = Path(__file__).resolve().parent
LAIR = os.environ.get('LAIR', str(Path.home() / 'Projects/lair'))
COMMIT = '85998d42'
SOURCES = ('src/logic/hidden-pty-wire.ts', 'src/shared/terminal-protocol.ts')
ROOT = HERE / 'root.pruv'
MANIFEST = HERE / 'pruv.json'
HAND = HERE / 'hand/ptywire.rs'
MUTANTS = (
    ('reject_kill', 'if op == 1 { return 1; }', 'if op == 1 { return 0; }'),
    ('drop_astral_unit', 'if b >= 240 { units = units + 1; }', ''),
    ('wrong_row_cap', 'rows > 500 { return 0; }', 'rows > 501 { return 0; }'),
    ('keep_empty_reason', 'return has_reason && len(reason) > 0;', 'return has_reason;'),
)

spec = importlib.util.spec_from_file_location('common', HERE.parent / 'supervisor/common.py')
common = importlib.util.module_from_spec(spec)
spec.loader.exec_module(common)


def command(args, timeout=120):
    p = subprocess.run([str(a) for a in args], capture_output=True, text=True,
                       encoding='utf-8', timeout=timeout)
    if p.returncode:
        raise RuntimeError(f'{args[0]} exit {p.returncode}\n{p.stdout}{p.stderr}')
    return p.stdout


def judge(work, args):
    copy = work / 'lair'
    for path in SOURCES:
        source = ((Path(args.lair_copy) / path).read_text(encoding='utf-8') if args.lair_copy
                  else command(['git', '-C', LAIR, 'show', f'{COMMIT}:{path}']))
        destination = copy / path
        destination.parent.mkdir(parents=True, exist_ok=True)
        destination.write_text(source, encoding='utf-8')
    output = command(['node', HERE / 'judge.mjs', copy, args.seed, args.random])
    rows = [line.split('\t', 1) for line in output.splitlines()]
    assert len(rows) > args.random
    path = work / 'cases.txt'
    path.write_text(''.join(fields + '\n' for _, fields in rows), encoding='utf-8')
    print(f'Lair {COMMIT}: {len(rows)} cases, exact source assertions passed', flush=True)
    return [want for want, _ in rows], path


def build(g, dest, backend=None, root=ROOT, hand_path=HAND):
    dest.mkdir()
    extra = []
    solution = 'use hand as sol;'
    if backend:
        compiled = g.compile_pruv('rs', str(root), str(dest), backend,
                                  ['--manifest', str(root.with_name('pruv.json'))])
        if compiled['rc']:
            return None, compiled['errors'] or compiled['stderr']
        solution = f'#[path = {json.dumps(compiled["rs"], ensure_ascii=False)}]\nmod sol;'
        if compiled['ll']:
            extra, error = g.build_llvm_objects(compiled['ll'], 'ptywire', str(dest))
            if error:
                raise RuntimeError(error)
    harness = (HERE / 'harness.rs').read_text(encoding='utf-8')
    harness = (harness.replace('"@HAND@"', json.dumps(str(hand_path), ensure_ascii=False))
              .replace('@SOLUTION@', solution))
    main = dest / 'main.rs'
    main.write_text(harness, encoding='utf-8')
    exe = dest / 'runner'
    command([g.RUSTC, '-O', '--edition', '2021', main, '-o', exe, *extra])
    return exe, None


def compare(exe, judged, label, lanes):
    expected, path = judged
    rows = [line.split('\t') for line in command([exe, 'cases', path]).splitlines()]
    assert len(rows) == len(expected)
    differences = 0
    for i, (want, row) in enumerate(zip(expected, rows), 1):
        assert len(row) == 2
        for lane in lanes:
            if row[lane] != want:
                differences += 1
                if differences <= 3:
                    print(f'{label} case {i}, lane {lane}: expected {want}, got {row[lane]}')
    print(f'{label}: {len(rows)} cases, {differences} differences', flush=True)
    return differences


def mutants(g, work, judged):
    source = ROOT.read_text(encoding='utf-8')
    survivors = 0
    for name, original, replacement in MUTANTS:
        assert source.count(original) == 1, name
        dest = work / name
        dest.mkdir()
        root = dest / 'root.pruv'
        root.write_text(source.replace(original, replacement), encoding='utf-8')
        (dest / 'pruv.json').write_bytes(MANIFEST.read_bytes())
        exe, error = build(g, dest / 'build', 'rust', root)
        if error:
            verified_rejection = isinstance(error, list) and any(
                item.get('stage') in ('proof', 'verify') for item in error)
            print(f'{name}: {"killed by verifier" if verified_rejection else "build failed"} {error}')
            survivors += not verified_rejection
        else:
            detected = compare(exe, judged, name, (1,))
            print(f'{name}: {"killed by cases" if detected else "SURVIVED"}')
            survivors += not detected
    return survivors


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--lair-copy', help=f'folder holding the two pinned src files from {COMMIT}')
    parser.add_argument('--only', choices=('cases', 'hand', 'mutants', 'perf'))
    parser.add_argument('--smoke', action='store_const', const='perf', dest='only',
                        help='run only performance smoke cells')
    parser.add_argument('--seed', type=int, default=1)
    parser.add_argument('--random', type=int, default=4000)
    parser.add_argument('--rounds', type=int, default=3)
    args = parser.parse_args()
    if args.rounds < 1 or args.random < 0:
        parser.error('rounds must be positive and random must be non-negative')

    names = r'^(?:pub )?fn (\w+)'
    assert re.findall(names, ROOT.read_text(), re.M) == re.findall(names, HAND.read_text(), re.M)
    with TemporaryDirectory(prefix='.ptywire-', dir=HERE) as directory:
        work = Path(directory)
        if args.only == 'hand':
            spec = importlib.util.spec_from_file_location('g2', HERE.parents[1] / 'g2/run.py')
            g = importlib.util.module_from_spec(spec)
            spec.loader.exec_module(g)
            os.environ['TMPDIR'] = str(work)
        else:
            g, _ = common.configure(work)
        judged = judge(work, args) if args.only != 'perf' else None
        failed = False
        if args.only in (None, 'hand', 'cases'):
            hand, _ = build(g, work / 'hand')
            failed |= bool(compare(hand, judged, 'hand/Node', (0,)))
        if args.only == 'hand':
            return failed

        rust_baseline = False
        for _, backend in common.PAIRS:
            if args.only == 'mutants' and backend != 'rust':
                continue
            try:
                exe, error = build(g, work / backend, backend)
                if error:
                    print(f'rs/{backend}: compile/verify failed: {error}')
                    failed = True
                    continue
                rust_baseline |= backend == 'rust'
                if args.only in (None, 'cases'):
                    failed |= bool(compare(exe, judged, f'rs/{backend}', (0, 1)))
                if args.only in (None, 'perf'):
                    print(f'rs/{backend}\n' + command([exe, 'perf', args.rounds]), end='')
            except (RuntimeError, OSError, subprocess.TimeoutExpired) as e:
                print(f'rs/{backend}: {e}')
                failed = True
        if args.only in (None, 'mutants'):
            if rust_baseline:
                failed |= bool(mutants(g, work, judged))
            else:
                print('Pruv mutants skipped: rs/rust baseline did not build')
        return failed


if __name__ == '__main__':
    try:
        sys.exit(main())
    except (RuntimeError, OSError, subprocess.TimeoutExpired) as e:
        sys.exit(str(e))
