"""Compare the pinned Lair oracle with hand Rust and both Pruv backends."""
import argparse
from collections import Counter
import importlib.util
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys

sys.dont_write_bytecode = True
HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
ROOT = HERE / 'root.pruv'
LAIR = Path('/Users/spica4345/Projects/lair')
COMMIT = '8bd72631'
SOURCE = 'src/backend/store-migrate.ts'
MUTANTS = [
    ('step_499', 'from = from + 500;', 'from = from + 499;'),
    ('step_501', 'from = from + 500;', 'from = from + 501;'),
    ('first_row_wins', 'let _old: i64 = replace(inout out[slot], i);',
     'let _old: i64 = vec_get::<i64>(out, slot);'),
    ('undo_drops_json_null', 'return code >= kind_object();',
     'return code >= kind_object() && code != kind_json_null();'),
    ('detail_keeps_array', 'if code == kind_object() { 1 }',
     'if code == kind_object() || code == kind_array() { 1 }'),
    ('origin_keeps_empty_tool', 'if tool_is_string && tool_nonempty { 1 }',
     'if tool_is_string { 1 }'),
]


def execute(cmd):
    p = subprocess.run([str(a) for a in cmd], text=True, encoding='utf-8',
                       capture_output=True, timeout=600)
    if p.returncode:
        raise RuntimeError(f'{cmd[0]} exited {p.returncode}\n{p.stdout}\n{p.stderr}')
    return p.stdout


def lair_source(directory):
    if directory:
        return directory / SOURCE
    dest = WORK / 'store-migrate.ts'
    dest.write_text(execute(['git', '-C', LAIR, 'show', f'{COMMIT}:{SOURCE}']))
    return dest


def rust_runner(rustc, out, compiled=None, extra=()):
    out.mkdir(parents=True, exist_ok=True)
    source = (HERE / 'harness.rs').read_text().replace('@HAND@', str(HERE / 'hand/ledgerrow.rs'))
    flags = []
    if compiled:
        source = source.replace('@SOL@', str(compiled))
        flags += ['--cfg', 'pruv']
    main = out / 'main.rs'
    main.write_text(source)
    exe = out / 'runner'
    execute([rustc, '-O', '--edition', '2021', *flags, main, '-o', exe, *extra])
    return exe


def build(g, backend, out, root=ROOT):
    out.mkdir(parents=True, exist_ok=True)
    built = g.compile_pruv('rs', str(root), str(out), backend,
                           ['--manifest', str(root.with_name('pruv.json'))])
    if built['rc']:
        return None, built['errors'] or built['stderr']
    extra = []
    if built['ll']:
        extra, error = g.build_llvm_objects(built['ll'], 'ledgerrow', str(out))
        if error:
            raise RuntimeError(error)
        extra += ['--cfg', 'pruv_llvm']
    return rust_runner(g.RUSTC, out, built['rs'], extra), None


def check(exe, cases, pruv=False):
    got = execute([exe, 'cases', WORK / 'cases.txt']).splitlines()
    if len(got) != len(cases):
        raise RuntimeError(f'Expected {len(cases)} results, received {len(got)}')
    differences = []
    for (case, expected), line in zip(cases, got):
        columns = line.split('|')
        if len(columns) != 1 + pruv:
            raise RuntimeError(f'Unexpected result format: {line!r}')
        for lane, value in enumerate(columns):
            if value != expected:
                differences.append((lane, case[:120], expected[:120], value[:120]))
    return differences


def mutants(g, backend, cases):
    source = ROOT.read_text()
    killed = 0
    for name, old, new in MUTANTS:
        if source.count(old) != 1:
            raise RuntimeError(f'Expected one edit site for {name}')
        out = WORK / backend / ('mut_' + name)
        out.mkdir(parents=True, exist_ok=True)
        root = out / 'root.pruv'
        root.write_text(source.replace(old, new))
        shutil.copyfile(HERE / 'pruv.json', out / 'pruv.json')
        exe, error = build(g, backend, out, root)
        if error:
            rejected = isinstance(error, list) and bool(error) and all(
                e.get('stage') == 'verify' and e.get('code') != 'verify_unknown' for e in error)
            killed += rejected
            status = 'verifier killed' if rejected else f'build failed: {error}'
        else:
            diffs = check(exe, cases, pruv=True)
            detected = any(lane == 1 for lane, *_ in diffs) and all(lane == 1 for lane, *_ in diffs)
            killed += detected
            status = f'{len(diffs)} differences' if detected else f'not killed: {diffs[:1]}'
        print(f'rs/{backend} {name}: {status}', flush=True)
    print(f'rs/{backend}: {killed}/{len(MUTANTS)} mutants killed', flush=True)
    return killed == len(MUTANTS)


def main():
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument('--only', choices=['cases', 'mutants', 'perf'])
    ap.add_argument('--lair-copy', type=Path)
    ap.add_argument('--rounds', type=int, default=5)
    ap.add_argument('--seed', type=int, default=1)
    ap.add_argument('--random', type=int, default=1000)
    ap.add_argument('--hand-only', action='store_true')
    args = ap.parse_args()
    if args.rounds < 1 or args.random < 0:
        ap.error('Use positive rounds and nonnegative random count')
    if args.hand_only and args.only not in (None, 'cases'):
        ap.error('--hand-only supports cases')
    WORK.mkdir(exist_ok=True)
    os.environ['TMPDIR'] = str(WORK)
    local = WORK / 'target/release/pruvc'
    if local.is_file():
        os.environ.setdefault('PRUVC_RS', str(local))
    failed = False
    if args.only != 'perf':
        cases = json.loads(execute(['node', HERE / 'judge.mjs', lair_source(args.lair_copy),
                                    HERE / 'lair-lines.ts', args.seed, args.random]))
        (WORK / 'cases.txt').write_text(''.join(line + '\n' for line, _ in cases))
        print(f'{len(cases)} cases {dict(Counter(line[0] for line, _ in cases))}', flush=True)
        if args.only != 'mutants':
            rustc = shutil.which('rustc') or Path.home() / '.cargo/bin/rustc'
            diffs = check(rust_runner(rustc, WORK / 'hand'), cases)
            print(f'hand: {len(diffs)} unexplained differences', flush=True)
            if diffs:
                print(diffs[:3], flush=True)
            failed |= bool(diffs)
    if args.hand_only:
        return int(failed)
    spec = importlib.util.spec_from_file_location('common', HERE.parent / 'supervisor/common.py')
    common = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(common)
    g, _ = common.configure(WORK)
    for _, backend in common.PAIRS:
        try:
            exe, error = build(g, backend, WORK / backend)
            if error:
                raise RuntimeError(error)
            if args.only in (None, 'cases'):
                diffs = check(exe, cases, pruv=True)
                print(f'rs/{backend}: {len(cases)} cases, {len(diffs)} unexplained differences', flush=True)
                if diffs:
                    print(diffs[:3], flush=True)
                failed |= bool(diffs)
            if args.only in (None, 'mutants'):
                failed |= not mutants(g, backend, cases)
            if args.only in (None, 'perf'):
                if sys.platform == 'darwin':
                    print(f'rs/{backend}: performance smoke skipped on macOS', flush=True)
                else:
                    print(f'rs/{backend} perf\n{execute([exe, "perf", args.rounds])}', end='', flush=True)
        except (RuntimeError, subprocess.TimeoutExpired) as exc:
            failed = True
            print(f'rs/{backend}: {exc}', file=sys.stderr, flush=True)
    return int(failed)


if __name__ == '__main__':
    sys.exit(main())
