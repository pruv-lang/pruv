"""Compare the pinned TypeScript, hand Rust, and both Pruv backends."""
import argparse
from collections import Counter
import importlib.util
import itertools
import json
import os
from pathlib import Path
import random
import shutil
import subprocess
import sys

sys.dont_write_bytecode = True
HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
ROOT = HERE / 'root.pruv'
LAIR = Path(os.environ.get('LAIR_REPO', str(Path.home() / 'Projects/lair')))
COMMIT = '8bd72631'
SOURCE = 'src/renderer/modals.ts'
MUTANTS = [
    ('radio_first_only', 'if checked[i] && !checked[prior] {', 'if false {'),
    ('radio_last_checked', 'if checked[i] && !checked[prior] {', 'if checked[i] {'),
    ('skip_bottom', 'while i > 0\n', 'while i > 1\n'),
    ('block_overlay_free', 'if id != top && !overlay_free[i] {', 'if id != top {'),
    ('mark_direction', 'return missing_from(want, marked);', 'return missing_from(marked, want);'),
    ('tab_single', 'if count == 0 {', 'if count <= 1 {'),
    ('release_precedence', 'if has_previous && below_contains_previous {', 'if has_previous {'),
    ('retry_budget', 'ensures result == 6 { return 6; }', 'ensures result == 6 { return 5; }'),
]

spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
common = importlib.util.module_from_spec(spec)
spec.loader.exec_module(common)


def execute(cmd):
    p = subprocess.run([str(a) for a in cmd], text=True, capture_output=True, timeout=600)
    if p.returncode:
        raise RuntimeError(f'{cmd[0]} exited {p.returncode}\n{p.stdout}\n{p.stderr}')
    return p.stdout


def lair_copy(directory):
    if directory:
        return directory
    source = execute(['git', '-C', LAIR, 'show', f'{COMMIT}:{SOURCE}'])
    dst = WORK / 'lair'
    path = dst / SOURCE
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(source)
    return dst


def generate(seed, count):
    cases = [
        ('radio_keep', [], []),
        ('radio_keep', [-1, -2], [0, 1]),
        ('radio_keep', [0, 0, 1, 0, 1, 0, -9, 3], [0, 0, 0, 1, 0, 1, 0, 1]),
        ('radio_keep', [0, 0, 0], [1, 1, 0]),
        ('want_children', [], [], 0),
        ('want_children', [-1, 0, 1, 2], [0, 0, 1, 0], 0),
        ('want_children', [8, 4], [1, 1], -1),
        ('top_in', []), ('top_in', [0, 0]), ('top_in', [1, 0]), ('top_in', [1, 1, 0]),
        ('focus_tries',),
    ]
    for want, marked in [([], []), ([3, 1], []), ([], [4, 2]), ([1, 2], [2, 1]), ([3, 2, 4], [5, 2, 1])]:
        cases.extend((op, want, marked) for op in ('block_unmark', 'block_mark'))
    bits = range(2)
    cases.extend(('is_top_modal', *flags) for flags in itertools.product(bits, repeat=4))
    cases.extend(('release_focus', *flags, n)
                 for flags in itertools.product(bits, repeat=5) for n in (0, 1, 3))
    cases.extend(('tab_wrap', shift, active, n)
                 for shift in bits for n in range(7) for active in range(-1, n))
    cases.extend(('focus_wait', active, tries) for active in bits for tries in (-2, 0, 1, 6))
    cases.extend(('frame_retry', has, body, n)
                 for has, body, n in itertools.product(bits, bits, (1, 2, 6)))
    r = random.Random(seed)
    for _ in range(count):
        n = r.randrange(37)
        ids = range(-80, 81)
        children = r.sample(ids, n)
        top = r.choice(children + [81])
        want = r.sample(ids, n)
        marked = r.sample(ids, r.randrange(37))
        cases.extend([
            ('radio_keep', r.choices(range(-3, 12), k=n), r.choices(bits, k=n)),
            ('top_in', r.choices(bits, k=n)),
            ('want_children', children, r.choices(bits, k=n), top),
            ('block_unmark', want, marked),
            ('block_mark', want, marked),
            ('tab_wrap', r.choice(bits), r.randrange(-1, n), n),
            ('release_focus', *r.choices(bits, k=5), n),
            ('focus_wait', r.choice(bits), r.randrange(-5, 10)),
            ('frame_retry', *r.choices(bits, k=2), r.randrange(1, 16)),
        ])
    return cases


def words(case):
    op, *args = case
    if op in {'radio_keep', 'want_children', 'block_unmark', 'block_mark'}:
        first, second, *tail = args
        args = [len(first), *first, *second, *tail]
    elif op == 'top_in':
        args = args[0]
    return ' '.join([op, *map(str, args)])


def rust_runner(rustc, out, compiled=None, extra=()):
    out.mkdir(exist_ok=True)
    source = (HERE / 'harness.rs').read_text().replace('@HAND@', str(HERE / 'hand/modalstack.rs'))
    flags = []
    if compiled:
        source = source.replace('@SOL@', str(compiled))
        flags += ['--cfg', 'pruv']
    main = out / 'main.rs'
    main.write_text(source)
    exe = out / 'runner'
    execute([rustc, '-O', '--edition', '2021', *flags, main, '-o', exe, *extra])
    return exe


def compile_root(g, backend, out, root, flags):
    out.mkdir(exist_ok=True)
    return g.compile_pruv('rs', str(root), str(out), backend,
                          ['--manifest', str(root.with_name('pruv.json')), *flags])


def variant(out, source):
    out.mkdir(exist_ok=True)
    root = out / 'root.pruv'
    root.write_text(source)
    shutil.copyfile(HERE / 'pruv.json', out / 'pruv.json')
    return root


def build(g, backend, out, root=ROOT, flags=()):
    built = compile_root(g, backend, out, root, flags)
    if built['rc']:
        return None, built['errors'] or built['stderr']
    extra = []
    if built.get('ll'):
        extra, error = g.build_llvm_objects(built['ll'], out.name, str(out))
        if error:
            raise RuntimeError(error)
    return rust_runner(g.RUSTC, out, built['rs'], extra), None


def check(exe, expected, pruv=False, mutant=False):
    got = execute([exe, 'cases', WORK / 'cases.txt']).splitlines()
    if len(got) != len(expected):
        raise RuntimeError(f'Expected {len(expected)} results, received {len(got)}')
    diffs = []
    for i, (line, want) in enumerate(zip(got, expected)):
        columns = line.split('|')
        if len(columns) != 1 + pruv:
            raise RuntimeError(f'Unexpected result format: {line!r}')
        if not mutant and columns[0] != want:
            diffs.append((i, 'hand', want, columns[0]))
        if pruv and columns[1] != want:
            diffs.append((i, 'pruv', want, columns[1]))
    return diffs


def main():
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument('--only', choices=['cases', 'mutants', 'perf'])
    ap.add_argument('--lair-copy', type=Path, help=f'Folder containing {SOURCE} at {COMMIT}')
    ap.add_argument('--rounds', type=int, default=5)
    ap.add_argument('--random', type=int, default=1000)
    ap.add_argument('--seed', type=int, default=1)
    ap.add_argument('--hand-only', action='store_true', help='Only compare hand Rust to Node')
    args = ap.parse_args()
    if args.rounds < 1 or args.random < 0:
        ap.error('Use positive rounds and nonnegative random count')
    if args.hand_only and args.only not in (None, 'cases'):
        ap.error('--hand-only supports cases')
    WORK.mkdir(exist_ok=True)
    os.environ['TMPDIR'] = str(WORK)
    local = WORK / 'target/release/pruvc'
    if local.exists():
        os.environ.setdefault('PRUVC_RS', str(local))
    failed = False
    if args.only != 'perf':
        cases = generate(args.seed, args.random)
        (WORK / 'cases.json').write_text(json.dumps(cases))
        (WORK / 'cases.txt').write_text(''.join(words(c) + '\n' for c in cases))
        expected = execute(['node', HERE / 'judge.mjs', lair_copy(args.lair_copy),
                            WORK / 'cases.json']).splitlines()
        if len(expected) != len(cases):
            raise RuntimeError(f'Expected {len(cases)} judge results, received {len(expected)}')
        rustc = Path.home() / '.cargo/bin/rustc'
        exe = rust_runner(rustc, WORK / 'hand')
        diffs = check(exe, expected)
        print(f'hand: {len(cases)} cases {dict(Counter(c[0] for c in cases))}, {len(diffs)} differences {diffs[:5]}', flush=True)
        failed |= bool(diffs)
    if args.hand_only:
        return int(failed)
    g, _ = common.configure(WORK)
    for _, backend in common.PAIRS:
        if args.only == 'mutants' and backend != 'rust':
            continue
        try:
            exe, error = build(g, backend, WORK / backend)
            if error:
                raise RuntimeError(error)
            if args.only in (None, 'cases'):
                diffs = check(exe, expected, pruv=True)
                print(f'rs/{backend}: {len(cases)} Pruv cases, '
                      f'{len(diffs)} unexplained differences; {diffs[:5]}')
                failed |= bool(diffs)
            if args.only in (None, 'perf'):
                print(f'rs/{backend} perf\n{execute([exe, "perf", args.rounds])}', end='')
            if backend == 'rust' and args.only in (None, 'mutants'):
                source = ROOT.read_text()
                for name, old, new in MUTANTS:
                    if source.count(old) != 1:
                        raise RuntimeError(f'Expected one edit site for {name}')
                    out = WORK / f'mut_{name}'
                    root = variant(out, source.replace(old, new))
                    exe, error = build(g, backend, out, root)
                    if isinstance(error, list) and all(e.get('stage') == 'verify' for e in error):
                        if any(e.get('code') not in ('verify_unknown', 'verify_resource_limit', 'verify_timeout') for e in error):
                            print(f'{name}: killed by verifier {error}', flush=True)
                            continue
                        # Inconclusive verification is not a kill. Judge this mutant at runtime.
                        print(f'{name}: verifier inconclusive {error}', flush=True)
                        exe, error = build(g, backend, out, root, ['--no-verify'])
                    if error:
                        print(f'{name}: build failed {error}', flush=True)
                        failed = True
                        continue
                    diffs = check(exe, expected, pruv=True, mutant=True)
                    killed = bool(diffs)
                    print(f'{name}: {"killed by judge" if killed else "SURVIVED"} ({len(diffs)} differences)',
                          flush=True)
                    failed |= not killed
        except RuntimeError as exc:
            failed = True
            print(f'rs/{backend}: {exc}', file=sys.stderr, flush=True)
    return int(failed)


if __name__ == '__main__':
    sys.exit(main())
