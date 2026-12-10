"""Verify and compare the pinned Lair oracle, hand Rust and Pruv."""
import argparse
import importlib.util
import json
import os
from pathlib import Path
import platform
import random
import shutil
import subprocess
import sys

sys.dont_write_bytecode = True
HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
SOURCE = 'src/renderer/panel-kit.ts'
COMMIT = '8bd72631'
MUTANTS = [
    ('invert_signature_change', 'old_sigs[found] != sigs[j]', 'old_sigs[found] == sigs[j]'),
    ('allow_disabled_action', 'wanted_act, true)', 'wanted_act, len(act_ids) == 1)'),
    ('skip_backward_search', 'i = start;\n    while i >= 0', 'i = start;\n    if n > 1 { i = -1; }\n    while i >= 0'),
]

spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
common = importlib.util.module_from_spec(spec)
spec.loader.exec_module(common)


def execute(cmd):
    proc = subprocess.run([str(x) for x in cmd], capture_output=True, text=True, timeout=600)
    if proc.returncode:
        raise RuntimeError(f'{cmd[0]} exited {proc.returncode}\n{proc.stdout}\n{proc.stderr}')
    if proc.stderr and cmd[0] == 'node':
        print(proc.stderr, file=sys.stderr, end='')
    return proc.stdout


def generate(seed, count):
    def row(key, sig='0', controls=(('open', False), ('more', False))):
        return [key, sig, controls]

    a, b, c, d = map(row, 'abcd')
    old = [a, b, c, d]
    cases = [
        [[], []], [[], old], [old, []], [old, old],
        [old, old[::-1]], [old, [b, c, d, a]], [old, [d, a, b, c]],
        [old, [a, row('b', '1'), c, d]], [old, [row('new'), d, a]],
        [[row(None), row('a', None), row('')], [row('a'), row('')]],
        [[a, row('a', '1'), b], [a, row('a', '2'), row('a', '1'), b]],
        [[], [a, a, row('a', '1')]], [[a], [a, a, a]], [[a], [row('a', '1'), a]],
        [[a], [row('a', '1', [('more', True), ('more', False), ('open', False)])]],
        [[a], [row('a', '1', [('more', True), ('open', False)])]],
        [[a], [row('a', '1', [('open', True)])]],
        [[a, b], [row('a', '1', []), b]],
        [[a, b, c, d], [a, row('new', '0', []), c]],
        [[a, b], [row('new', '0', []), c]],
        [[a, b], [row('new', '0', [])]],
        [[row('a', controls=[('a" b\\c', False), ('', False)])],
         [row('a', '1', [('open', False), ('a" b\\c', False)])]],
    ]
    fixtures = [[old, new, active, control, menu, 1]
                for old, new in cases
                for active in range(-1, len(old))
                for control in (-1, 0, 1)
                for menu in range(-1, len(old))]
    rng = random.Random(seed)

    def random_row(old):
        keys = ['a', 'b', 'c', 'd', 'e', 'f', 'g', '']
        sigs = ['0', '1', '2', '']
        return row(rng.choice(keys + ([None] if old else [])), rng.choice(sigs + ([None] if old else [])),
                   [(rng.choice(['open', 'more', 'act with space', '', None]), bool(rng.randrange(2)))
                    for _ in range(rng.randrange(6))])

    for _ in range(count):
        old = [random_row(True) for _ in range(rng.randrange(20))]
        new = [random_row(False) for _ in range(rng.randrange(20))]
        fixtures.append([old, new, rng.randrange(-1, len(old)), rng.randrange(-1, 6),
                         rng.randrange(-1, len(old)), rng.randrange(-1, 6)])
    return fixtures


def rust_runner(rustc, out, compiled=None, extra=()):
    out.mkdir(exist_ok=True)
    source = (HERE / 'harness.rs').read_text().replace('@HAND@', str(HERE / 'hand/rowsync.rs'))
    flags = []
    if compiled:
        source = source.replace('@SOL@', str(compiled))
        flags = ['--cfg', 'pruv']
    main = out / 'main.rs'
    main.write_text(source)
    exe = out / 'runner'
    execute([rustc, '-O', '--edition', '2021', *flags, main, '-o', exe, *extra])
    return exe


def build(gate, backend, out, root):
    out.mkdir(exist_ok=True)
    built = gate.compile_pruv('rs', str(root), str(out), backend,
                              ['--manifest', str(root.with_name('pruv.json'))])
    if built['rc']:
        return None, built['errors'] or built['stderr']
    extra = []
    if built['ll']:
        extra, error = gate.build_llvm_objects(built['ll'], out.name, str(out))
        if error:
            raise RuntimeError(error)
    return rust_runner(gate.RUSTC, out, built['rs'], extra), None


def main():
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument('--lair-copy', type=Path, help=f'Folder containing {SOURCE} at {COMMIT}')
    ap.add_argument('--only', choices=['cases', 'mutants', 'perf'])
    ap.add_argument('--rounds', type=int, default=7)
    ap.add_argument('--seed', type=int, default=1)
    ap.add_argument('--random', type=int, default=1000)
    args = ap.parse_args()
    if args.rounds < 1 or args.random < 0:
        ap.error('Use positive rounds and a nonnegative random count')
    WORK.mkdir(exist_ok=True)
    os.environ['TMPDIR'] = str(WORK)
    lair = args.lair_copy
    if args.only != 'perf':
        if lair is None:
            lair = WORK / 'lair'
            dst = lair / SOURCE
            dst.parent.mkdir(parents=True, exist_ok=True)
            dst.write_text(execute(['git', '-C', os.environ.get('LAIR_REPO', str(Path.home() / 'Projects/lair')), 'show', f'{COMMIT}:{SOURCE}']))
        cases = WORK / 'cases.json'
        cases.write_text(json.dumps(generate(args.seed, args.random)))

    def judge(exe, label):
        result = json.loads(execute(['node', '--disable-warning=ExperimentalWarning', HERE / 'judge.mjs', lair, cases, exe]))
        kind = 'unexplained ' if label == 'hand' or label.startswith('rs/') else ''
        print(f"{label}: {result['cases']} cases, {result['differences']} {kind}differences", flush=True)
        return result['differences']

    gate, _ = common.configure(WORK)
    failed = False
    if args.only in (None, 'cases'):
        failed = bool(judge(rust_runner(gate.RUSTC, WORK / 'hand'), 'hand'))
    root = HERE / 'root.pruv'
    for _, backend in common.PAIRS:
        if args.only == 'mutants' and backend != 'rust':
            continue
        try:
            exe, error = build(gate, backend, WORK / backend, root)
            if error:
                raise RuntimeError(error)
            if args.only in (None, 'cases'):
                failed |= bool(judge(exe, f'rs/{backend}'))
            if args.only in (None, 'perf'):
                location = 'PC Linux' if platform.system() == 'Linux' else platform.system() + ' fallback'
                print(f'rs/{backend} (smoke, {location})\n{execute([exe, "perf", args.rounds])}',
                      end='', flush=True)
            if backend == 'rust' and args.only in (None, 'mutants'):
                source = root.read_text()
                killed = 0
                for name, before, after in MUTANTS:
                    if source.count(before) != 1:
                        raise RuntimeError(f'Expected one edit site for {name}')
                    out = WORK / f'mut_{name}'
                    out.mkdir(exist_ok=True)
                    variant = out / root.name
                    variant.write_text(source.replace(before, after))
                    shutil.copyfile(HERE / 'pruv.json', out / 'pruv.json')
                    exe, error = build(gate, backend, out, variant)
                    if error:
                        print(f'{name}: build failed {error}', flush=True)
                        continue
                    killed += bool(judge(exe, name))
                print(f'rs/rust mutants killed: {killed}/{len(MUTANTS)}', flush=True)
                failed |= killed != len(MUTANTS)
        except RuntimeError as exc:
            print(f'rs/{backend}: {exc}', file=sys.stderr, flush=True)
            failed = True
    return int(failed)


if __name__ == '__main__':
    sys.exit(main())
