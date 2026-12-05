"""Compare pane moves against Lair 8bd72631."""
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
REPO = HERE.parents[2]
LAIR = Path(os.environ.get('LAIR_REPO', str(Path.home() / 'Projects/lair')))
COMMIT = '8bd72631'
SOURCES = ('src/renderer/pane-tree.ts', 'src/renderer/pane-move.ts')
ROOT = HERE / 'root.pruv'
HAND = HERE / 'hand/panemove.rs'
MUTANTS = (
    ('reverse_order', 'if edge == 1 || edge == 3 {', 'if edge == 2 || edge == 4 {'),
    ('wrong_axis', 'let split_dir: i64 = direction(edge);', 'let split_dir: i64 = 1;'),
    ('wrong_ratio', '1, split_dir, 500000,', '1, split_dir, 400000,'),
    ('tie_picks_top', 'in_band(y, short) && y < distance', 'in_band(y, short) && y <= distance'),
    ('no_box_rejects', 'if !has_box { return true; }', 'if !has_box { return false; }'),
)


def process(args, timeout=120):
    return subprocess.run(list(map(str, args)), capture_output=True, text=True, timeout=timeout)


def command(args, timeout=120):
    result = process(args, timeout)
    if result.returncode:
        raise RuntimeError(f'{args[0]} exit {result.returncode}\n{result.stdout}{result.stderr}')
    return result.stdout


def judge(work, args):
    copy = work / 'lair'
    for source in SOURCES:
        contents = ((args.lair_copy / source).read_text(encoding='utf-8') if args.lair_copy else
                    command(['git', '-C', LAIR, 'show', f'{COMMIT}:{source}']))
        dst = copy / source
        dst.parent.mkdir(parents=True, exist_ok=True)
        dst.write_text(contents, encoding='utf-8')
    config = work / 'config.json'
    config.write_text(json.dumps(dict(seed=args.seed, count=args.random)), encoding='utf-8')
    proc = process(['node', HERE / 'judge.mjs', copy, config])
    if proc.returncode:
        raise RuntimeError(f'Node oracle exit {proc.returncode}\n{proc.stderr}')
    for line in proc.stderr.splitlines():
        if line.startswith('KD-'):
            print(line, flush=True)
    rows = [line.split('\t', 2) for line in proc.stdout.splitlines()]
    cases = work / 'cases.txt'
    cases.write_text(''.join(wire + '\n' for _, _, wire in rows), encoding='utf-8')
    print(f'Lair {COMMIT}: {len(rows)} cases, source assertions passed', flush=True)
    return rows, cases


def toolchain():
    spec = importlib.util.spec_from_file_location('g2', REPO / 'bench/g2/run.py')
    g2 = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(g2)
    g2.RUSTC = os.environ.get('RUSTC', g2.RUSTC)
    g2.COMPILERS['rs'] = [os.environ.get('PRUVC_RS', g2.PRUVC_RS)]
    return g2


def build(dest, g2, backend=None, root=ROOT):
    dest.mkdir()
    source = HAND
    extra = []
    if backend:
        source = dest / 'generated.rs'
        args = [*g2.COMPILERS['rs'], root, '--manifest', root.with_name('pruv.json')]
        if backend == 'llvm':
            llvm = dest / 'generated.ll'
            args += ['--backend', 'llvm', '--rust-bindings', source, '-o', llvm]
        else:
            args += ['-o', source]
        result = process(args)
        if result.returncode:
            return None, result
        if backend == 'llvm':
            extra, error = g2.build_llvm_objects(str(llvm), 'panemove', str(dest))
            if error:
                raise RuntimeError(error)
    llvm_owned = backend == 'llvm'
    harness = (HERE / 'harness.rs').read_text(encoding='utf-8')
    harness = harness.replace('@SOLUTION@', f'#[path = {json.dumps(str(source), ensure_ascii=False)}]\nmod sol;')
    harness = harness.replace('@COLUMN@', 'sol::pruv_owned::PruvOwned<i64>' if llvm_owned else 'Vec<i64>')
    harness = harness.replace('@CONVERT@', 'Column::from_slice(&values)' if llvm_owned else 'values')
    main = dest / 'main.rs'
    main.write_text(harness, encoding='utf-8')
    exe = dest / 'runner'
    command([g2.RUSTC, '-O', '--edition', '2021', main, '-o', exe, *extra])
    return exe, None


def compare(exe, judged, label):
    expected, cases = judged
    outputs = command([exe, 'cases', cases]).splitlines()
    if len(outputs) != len(expected):
        raise RuntimeError(f'{label}: expected {len(expected)} rows, received {len(outputs)}')
    differences = 0
    for (name, want, wire), got in zip(expected, outputs):
        if want != got:
            differences += 1
            if differences <= 3:
                print(f'{label} {name}: expected {want}, got {got}; input {wire}')
    print(f'{label}: {len(expected)} cases, {differences} differences, runner exit 0', flush=True)
    return differences


def mutants(g2, work, judged):
    source = ROOT.read_text()
    survivors = 0
    for name, needle, replacement in MUTANTS:
        if source.count(needle) != 1:
            raise RuntimeError(f'{name}: mutation target missing or ambiguous')
        dest = work / name
        dest.mkdir()
        root = dest / 'root.pruv'
        root.write_text(source.replace(needle, replacement))
        (dest / 'pruv.json').write_bytes(ROOT.with_name('pruv.json').read_bytes())
        exe, error = build(dest / 'build', g2, 'rust', root)
        if error:
            killed = any(json.loads(line).get('stage') == 'verify'
                         for line in error.stdout.splitlines() if line.startswith('{'))
            print(f'{name}: {"killed by verifier" if killed else "build failed"}\n{error.stdout}{error.stderr}', end='')
        else:
            killed = bool(compare(exe, judged, name))
            print(f'{name}: {"killed by cases" if killed else "SURVIVED"}')
        survivors += not killed
    return survivors


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--lair-copy', type=Path, help='pinned checkout or copy with src/renderer/pane-{tree,move}.ts')
    parser.add_argument('--only', choices=('hand', 'cases', 'mutants', 'perf'), default='cases')
    parser.add_argument('--smoke', action='store_const', const='perf', dest='only')
    parser.add_argument('--seed', type=int, default=1)
    parser.add_argument('--random', type=int, default=4000)
    parser.add_argument('--rounds', type=int, default=3)
    args = parser.parse_args()
    if args.random < 0 or args.rounds < 1 or not 0 <= args.seed < 2**32:
        parser.error('random must be nonnegative, rounds must be positive and seed must fit u32')
    functions = r'^(?:pub )?fn (\w+)'
    if re.findall(functions, ROOT.read_text(), re.M) != re.findall(functions, HAND.read_text(), re.M):
        raise RuntimeError('hand and Pruv function lists differ')

    with TemporaryDirectory(prefix='.panemove-', dir=HERE) as directory:
        work = Path(directory)
        os.environ['TMPDIR'] = str(work)
        g2 = toolchain()
        judged = judge(work, args) if args.only != 'perf' else None
        if args.only == 'mutants':
            return bool(mutants(g2, work, judged))
        hand, _ = build(work / 'hand', g2)
        failed = bool(compare(hand, judged, 'hand/Node')) if judged else False
        if args.only == 'hand':
            return failed
        for backend in ('rust', 'llvm'):
            label = f'rs/{backend}'
            try:
                exe, error = build(work / backend, g2, backend)
                if error:
                    print(f'{label}: compiler exit {error.returncode}\n{error.stdout}{error.stderr}', end='')
                    failed = True
                elif judged:
                    failed |= bool(compare(exe, judged, label))
                else:
                    for round_no in range(args.rounds):
                        lanes = [('hand', hand), (label, exe)]
                        if round_no % 2:
                            lanes.reverse()
                        for lane, runner in lanes:
                            print(f'{lane} smoke round {round_no + 1}\n' + command([runner, 'perf']), end='')
            except (RuntimeError, OSError, subprocess.TimeoutExpired) as error:
                print(f'{label}: {error}', file=sys.stderr)
                failed = True
        return failed


if __name__ == '__main__':
    try:
        sys.exit(main())
    except (RuntimeError, OSError, subprocess.TimeoutExpired) as error:
        sys.exit(str(error))
