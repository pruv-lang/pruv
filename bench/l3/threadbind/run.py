"""Compare threadbind with the pinned Lair oracle and run performance smoke cells."""

import argparse
import importlib.util
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys
from tempfile import TemporaryDirectory

sys.dont_write_bytecode = True
HERE = Path(__file__).resolve().parent
LAIR = Path('/Users/spica4345/Projects/lair')
COMMIT = '85998d42'
SOURCES = ('src/backend/engine-thread-binding.ts', 'src/backend/summary-plan.ts',
           'src/logic/records.ts')
ROOT = HERE / 'root.pruv'
HAND = HERE / 'hand/threadbind.rs'
MUTANTS = (
    ('fork_skips_oldest', 'while i > 0 && len(kept) < EXTERNAL_FORKS_LIMIT - 1',
     'while i > 1 && len(kept) < EXTERNAL_FORKS_LIMIT - 1'),
    ('bind_equal_id', 'if temporary || (has_before_id && string_eq(before_id, new_id)) {',
     'if temporary {'),
    ('compact_priority', 'if has_fork {\n    return 1;', 'if has_fork && !has_rewind {\n    return 1;'),
    ('usage_strict', 'if base == 2 && now[i] < prev[i] {', 'if base == 2 && now[i] <= prev[i] {'),
    ('last_app_exit', 'if has_execution[i] && !pending[i] && !app_exit[i] {',
     'if has_execution[i] && !pending[i] {'),
    ('plan_imported', 'summarizes_thread(from) && !imported && can_from {',
     'summarizes_thread(from) && can_from {'),
)


def command(args, timeout=120):
    proc = subprocess.run([str(arg) for arg in args], capture_output=True,
                          encoding='utf-8', timeout=timeout)
    if proc.returncode:
        raise RuntimeError(f'{args[0]} exit {proc.returncode}\n{proc.stdout}{proc.stderr}')
    return proc.stdout


def judge(work, args):
    copy = work / 'lair'
    for name in SOURCES:
        source = ((Path(args.lair_copy) / name).read_text(encoding='utf-8') if args.lair_copy
                  else command(['git', '-C', LAIR, 'show', f'{COMMIT}:{name}']))
        path = copy / name
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(source, encoding='utf-8')
    config = work / 'config.json'
    config.write_text(json.dumps(dict(seed=args.seed, count=args.random)), encoding='utf-8')
    output = command(['node', '--experimental-strip-types', HERE / 'judge.mjs', copy, config])
    rows = [line.split('\t', 2) for line in output.splitlines()]
    path = work / 'cases.txt'
    path.write_text(''.join(wire + '\n' for _, _, wire in rows), encoding='utf-8')
    print(f'Lair {COMMIT}: {len(rows)} rows, oracle assertions passed', flush=True)
    return rows, path


def rustc():
    return (os.environ.get('RUSTC') or shutil.which('rustc')
            or str(Path.home() / '.cargo/bin/rustc'))


def compiler(work):
    spec = importlib.util.spec_from_file_location('common', HERE.parent / 'supervisor/common.py')
    common = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(common)
    g2, _ = common.configure(work)
    g2.RUSTC = rustc()
    return g2


def build(dest, backend=None, g2=None, source=None):
    dest.mkdir()
    extra = []
    output = ''
    solution = 'use hand as sol;'
    if backend:
        root = dest / ROOT.name
        root.write_text(source, encoding='utf-8')
        manifest = dest / 'pruv.json'
        shutil.copyfile(HERE / manifest.name, manifest)
        compiled = g2.compile_pruv('rs', str(root), str(dest), backend,
                                   ['--manifest', str(manifest)])
        if compiled['rc']:
            return None, compiled['errors'] or compiled['stderr']
        solution = f'#[path = {json.dumps(compiled["rs"], ensure_ascii=False)}]\nmod sol;'
        if compiled['ll']:
            extra, error = g2.build_llvm_objects(compiled['ll'], 'threadbind', str(dest))
            if error:
                raise RuntimeError(error)
            output = ('impl Output for sol::pruv_owned::PruvOwned<i64> {'
                      ' fn values(&self) -> &[i64] { self.as_slice() } }')
    harness = (HERE / 'harness.rs').read_text(encoding='utf-8')
    main = dest / 'main.rs'
    main.write_text(harness.replace('"@HAND@"', json.dumps(str(HAND), ensure_ascii=False))
                    .replace('@SOLUTION@', solution).replace('@OUTIMPL@', output), encoding='utf-8')
    exe = dest / 'runner'
    command([rustc(), '-O', '--edition', '2021', main, '-o', exe, *extra])
    return exe, None


def compare(exe, judged, label, lane):
    cases, path = judged
    rows = command([exe, 'cases', path]).splitlines()
    if len(rows) != len(cases):
        raise RuntimeError(f'{label}: expected {len(cases)} rows, received {len(rows)}')
    differences = 0
    for (tag, expected, wire), row in zip(cases, rows):
        hand, generated = row.split('\t')
        got = (hand, generated)[lane]
        if got != expected:
            differences += 1
            if differences <= 3:
                print(f'{label} {tag}: expected {expected}, got {got}; input {wire}')
    print(f'{label}: {len(rows)} rows, {differences} differences', flush=True)
    return differences


def mutants(g2, work, judged, source):
    killed_count = 0
    for name, original, replacement in MUTANTS:
        if source.count(original) != 1:
            raise RuntimeError(f'{name}: mutation target is missing or ambiguous')
        exe, error = build(work / name, 'rust', g2, source.replace(original, replacement))
        if error:
            killed = isinstance(error, list) and all(
                item.get('stage') in ('proof', 'verify') for item in error
            ) and any('counterexample' in item for item in error)
            print(f'{name}: {"killed by verifier" if killed else "build failed"} {error}', flush=True)
        else:
            killed = bool(compare(exe, judged, name, 1))
            print(f'{name}: {"killed by cases" if killed else "SURVIVED"}', flush=True)
        killed_count += killed
    print(f'{killed_count}/{len(MUTANTS)} mutants killed', flush=True)
    return killed_count != len(MUTANTS)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--lair-copy', help=f'folder holding src/ from {COMMIT}')
    parser.add_argument('--only', choices=('hand', 'cases', 'mutants', 'perf'))
    parser.add_argument('--smoke', action='store_const', const='perf', dest='only',
                        help='run only performance smoke cells')
    parser.add_argument('--seed', type=int, default=1)
    parser.add_argument('--random', type=int, default=4000)
    parser.add_argument('--rounds', type=int, default=3)
    args = parser.parse_args()
    if args.rounds < 1 or args.random < 0 or not 0 <= args.seed < 2**32:
        parser.error('rounds must be positive, random must be non-negative and seed must fit u32')

    source = ROOT.read_text(encoding='utf-8')
    names = r'^(?:pub )?fn (\w+)'
    if re.findall(names, source, re.M) != re.findall(names, HAND.read_text(), re.M):
        raise RuntimeError('Pruv and hand Rust function lists differ')

    with TemporaryDirectory(prefix='.threadbind-', dir=HERE) as directory:
        work = Path(directory)
        os.environ['TMPDIR'] = str(work)
        judged = judge(work, args) if args.only != 'perf' else None
        failed = False
        if args.only in (None, 'hand', 'cases'):
            hand, _ = build(work / 'hand')
            failed = bool(compare(hand, judged, 'hand/Node', 0))
        if args.only == 'hand':
            return failed

        g2 = compiler(work)
        rust_baseline = False
        backends = ('rust',) if args.only == 'mutants' else ('rust', 'llvm')
        for backend in backends:
            try:
                exe, error = build(work / backend, backend, g2, source)
                if error:
                    raise RuntimeError(f'compile/verify failed: {error}')
                rust_baseline |= backend == 'rust'
                if args.only in (None, 'cases'):
                    failed |= bool(compare(exe, judged, f'rs/{backend}/Node', 1))
                if args.only in (None, 'perf'):
                    print(f'rs/{backend}\n' + command([exe, 'perf', args.rounds]), end='', flush=True)
            except (RuntimeError, OSError, subprocess.TimeoutExpired) as error:
                print(f'rs/{backend}: {error}', flush=True)
                failed = True
        if args.only in (None, 'mutants'):
            if rust_baseline:
                failed |= mutants(g2, work, judged, source)
            else:
                print('Pruv mutants skipped: rs/rust baseline did not build', flush=True)
        return failed


if __name__ == '__main__':
    try:
        sys.exit(main())
    except (RuntimeError, OSError, subprocess.TimeoutExpired) as error:
        sys.exit(str(error))
