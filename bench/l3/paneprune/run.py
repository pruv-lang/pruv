"""Compare paneprune against the pinned Lair oracle and run performance smoke cells."""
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
SOURCE = Path('src/logic/pane-set-prune.ts')
ROOT = HERE / 'root.pruv'
HAND = HERE / 'hand/paneprune.rs'
MUTANTS = (
    ('terminal_fallback', 'if terminal_id_is_str { return 1; }',
     'if terminal_id_is_str { return 1; }\n        if session_is_str { return 2; }'),
    ('ignore_nonobjects', 'if is_object[i] && pane_session_code', 'if pane_session_code'),
    ('flip_sibling', 'if s == x {', 'if s != x {'),
    ('lose_parent', 'replace(inout parent[s], g)', 'replace(inout parent[s], -1)'),
    ('keep_removed_focus', 'replace(inout out[2], leaf[first])', 'replace(inout out[2], p)'),
)


def load(path, name):
    spec = importlib.util.spec_from_file_location(name, path)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def command(args, timeout=120):
    proc = subprocess.run([str(arg) for arg in args], capture_output=True,
                          encoding='utf-8', timeout=timeout)
    if proc.returncode:
        raise RuntimeError(f'{args[0]} exit {proc.returncode}\n{proc.stdout}{proc.stderr}')
    return proc.stdout


def judge(work, args):
    source = ((Path(args.lair_copy) / SOURCE).read_text(encoding='utf-8') if args.lair_copy
              else command(['git', '-C', LAIR, 'show', f'{COMMIT}:{SOURCE}']))
    oracle = work / SOURCE
    oracle.parent.mkdir(parents=True)
    oracle.write_text(source, encoding='utf-8')
    config = work / 'config.json'
    config.write_text(json.dumps(dict(seed=args.seed, count=args.random)), encoding='utf-8')
    rows = [line.split('\t', 2) for line in command(['node', HERE / 'judge.mjs', oracle, config]).splitlines()]
    path = work / 'cases.txt'
    path.write_text(''.join(wire + '\n' for _, _, wire in rows), encoding='utf-8')
    print(f'Lair {COMMIT}: {len(rows)} cases, oracle assertions passed', flush=True)
    return rows, path


def rustc():
    configured = os.environ.get('RUSTC') or shutil.which('rustc')
    if configured:
        return configured
    cargo_rustc = Path.home() / '.cargo/bin/rustc'
    return str(cargo_rustc) if cargo_rustc.exists() else 'rustc'


def build(dest, backend=None, g2=None, root=ROOT):
    dest.mkdir()
    extra = []
    output = ''
    solution = 'use hand as sol;'
    if backend:
        compiled = g2.compile_pruv('rs', str(root), str(dest), backend,
                                   ['--manifest', str(root.with_name('pruv.json'))])
        if compiled['rc']:
            return None, compiled['errors'] or compiled['stderr']
        solution = f'#[path = {json.dumps(compiled["rs"], ensure_ascii=False)}]\nmod sol;'
        if compiled['ll']:
            extra, error = g2.build_llvm_objects(compiled['ll'], 'paneprune', str(dest))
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


def compare(exe, judged, label, lanes):
    cases, path = judged
    rows = command([exe, 'cases', path]).splitlines()
    if len(rows) != len(cases):
        raise RuntimeError(f'{label}: expected {len(cases)} rows, received {len(rows)}')
    differences = 0
    for (name, expected, wire), row in zip(cases, rows):
        outputs = row.split('\t')
        for lane in lanes:
            got = outputs[lane]
            if got != expected:
                differences += 1
                if differences <= 3:
                    print(f'{label} {"hand" if lane == 0 else "Pruv"} {name}: expected {expected}, got {got}; input {wire}')
    print(f'{label}: {len(cases)} cases, {differences} differences', flush=True)
    return differences


def mutants(g2, work, judged):
    source = ROOT.read_text(encoding='utf-8')
    survivors = 0
    for name, original, replacement in MUTANTS:
        if source.count(original) != 1:
            raise RuntimeError(f'{name}: mutation target is missing or ambiguous')
        dest = work / name
        dest.mkdir()
        root = dest / 'root.pruv'
        root.write_text(source.replace(original, replacement), encoding='utf-8')
        (dest / 'pruv.json').write_bytes(ROOT.with_name('pruv.json').read_bytes())
        exe, error = build(dest / 'build', 'rust', g2, root)
        if error:
            killed = isinstance(error, list) and any(item.get('stage') in ('proof', 'verify') for item in error)
            print(f'{name}: {"killed by verifier" if killed else "build failed"} {error}')
        else:
            killed = bool(compare(exe, judged, name, (1,)))
            print(f'{name}: {"killed by cases" if killed else "SURVIVED"}')
        survivors += not killed
    return survivors


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--lair-copy', help=f'folder holding {SOURCE} from {COMMIT}')
    parser.add_argument('--only', choices=('hand', 'cases', 'mutants', 'perf'))
    parser.add_argument('--smoke', action='store_const', const='perf', dest='only',
                        help='run only performance smoke cells')
    parser.add_argument('--seed', type=int, default=1)
    parser.add_argument('--random', type=int, default=4000)
    parser.add_argument('--rounds', type=int, default=3)
    args = parser.parse_args()
    if args.rounds < 1 or args.random < 0 or not 0 <= args.seed < 2**32:
        parser.error('rounds must be positive, random must be non-negative and seed must fit u32')
    names = r'^(?:pub )?fn (\w+)'
    if re.findall(names, ROOT.read_text(), re.M) != re.findall(names, HAND.read_text(), re.M):
        raise RuntimeError('Pruv and hand Rust function lists differ')

    with TemporaryDirectory(prefix='.paneprune-', dir=HERE) as directory:
        work = Path(directory)
        os.environ['TMPDIR'] = str(work)
        judged = judge(work, args) if args.only != 'perf' else None
        failed = False
        if args.only in (None, 'hand', 'cases'):
            hand, _ = build(work / 'hand')
            failed = bool(compare(hand, judged, 'hand/Node', (0,)))
        if args.only == 'hand':
            return failed

        common = load(HERE.parent / 'supervisor/common.py', 'common')
        g2, _ = common.configure(work)
        g2.RUSTC = rustc()
        rust_baseline = False
        for _, backend in common.PAIRS:
            if args.only == 'mutants' and backend != 'rust':
                continue
            try:
                exe, error = build(work / backend, backend, g2)
                if error:
                    print(f'rs/{backend}: compile/verify failed: {error}')
                    failed = True
                    continue
                rust_baseline |= backend == 'rust'
                if args.only in (None, 'cases'):
                    failed |= bool(compare(exe, judged, f'rs/{backend}', (0, 1)))
                if args.only in (None, 'perf'):
                    print(f'rs/{backend}\n' + command([exe, 'perf', args.rounds]), end='')
            except (RuntimeError, OSError, subprocess.TimeoutExpired) as error:
                print(f'rs/{backend}: {error}')
                failed = True
        if args.only in (None, 'mutants'):
            if rust_baseline:
                failed |= bool(mutants(g2, work, judged))
            else:
                print('Pruv mutants skipped: rs/rust baseline did not build')
        return failed


if __name__ == '__main__':
    try:
        sys.exit(main())
    except (RuntimeError, OSError, subprocess.TimeoutExpired) as error:
        sys.exit(str(error))
