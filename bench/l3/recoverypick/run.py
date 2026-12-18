"""Compare the pinned Lair excerpt with hand Rust and both Pruv backends."""
import argparse
from collections import Counter
import importlib.util
from itertools import product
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
SOURCE = 'src/renderer/recovery-view.ts'
MUTANTS = [
    ('stored_limit_not_ready', 'state == 1 || state == 5 { return 2;', 'state == 1 { return 2;'),
    ('filter_ignores_current', 'if mode != 2 || !string_eq', 'if mode != 2 || string_eq'),
    ('all_blocked', 'return 2; }\n                found', 'return 1; }\n                found'),
    ('repaint_stale', 'if times[i] > now { out =', 'if times[i] >= now { out ='),
    ('timer_no_slack', 'return wait + 1;', 'return wait;'),
    ('copied_can_continue', '&& !copied && !temporary && !run_as && !running;', '&& !temporary && !run_as && !running;'),
]


def execute(cmd):
    p = subprocess.run([str(a) for a in cmd], text=True, encoding='utf-8', capture_output=True,
                       timeout=600)
    if p.returncode:
        raise RuntimeError(f'{cmd[0]} exited {p.returncode}\n{p.stdout}\n{p.stderr}')
    return p.stdout


def lair_excerpt(directory):
    raw = (directory / SOURCE).read_bytes().decode() if directory else execute(
        ['git', '-C', LAIR, 'show', f'{COMMIT}:{SOURCE}'])
    dest = WORK / 'recovery-view.ts'
    lines = raw.splitlines(keepends=True)
    dest.write_bytes(''.join(lines[32:117] + lines[179:264]).encode())
    return dest


def generate(seed, count):
    bits = (False, True)
    bound = 2**53
    limit = 2**31 - 1
    ids = ('', 'a', '한🦀', 'é', 'e\u0301', 'a b', '\0')
    yield 'max',
    for state, limited, blocks in product(range(7), bits, bits):
        yield 'state', limited, blocks, state
        yield 'unusable', blocks, state
        yield 'keys', [state], [limited], [blocks], [limited]
        yield 'keys', [state], [limited], [blocks], [not limited]
    for kind in range(4):
        yield 'metered', kind
    for names, current in product(([], list(ids), ['a', '', 'a', '한🦀']), (*ids, 'missing')):
        for mode in range(3):
            yield 'accounts', names, mode, current
        for limited in bits:
            yield 'reset', limited, names, current
    for metered, blocks, state in product(bits, bits, range(7)):
        yield 'verdict', [0], [metered], [state], [blocks]
    yield 'verdict', [], [False], [1], [False]
    yield 'verdict', [1, 2, 3], [False, True, False, False], [1, 1, 4, 1], [False]*4
    yield 'verdict', [2, 3, 1], [False, True, False, False], [1, 1, 4, 1], [False]*4
    yield 'running', []
    for pair in product(range(7), repeat=2):
        yield 'running', list(pair)
    for a, b, c in product(bits, repeat=3):
        yield 'recovery', a, b, c
    for auto, has, kind in product(bits, bits, range(5)):
        yield 'bubble', auto, has, kind
    for now in (0, 1, limit, bound - 1, bound):
        yield 'timer', [], now, False, 0
        yield 'timer', [], now, True, now
        for at in {max(0, min(bound, now + delta)) for delta in (-1, 0, 1, limit-2, limit-1, limit, bound)}:
            for armed, match in product(bits, bits):
                yield 'timer', [at], now, armed, at if match else (at + 1) % bound
    yield 'repaint', [], 0, [], []
    yield 'repaint', [0, 1, 1, 2], 1, [True, True, False, True], [0, 1, 9, 3]
    yield 'repaint', list(range(180, -1, -1)), 1, [True]*5, [2, 3, 4, 63, 64]
    yield 'repaint', list(range(100, 200)), 0, [True]*80, list(range(80, 0, -1))
    yield 'repaint', [bound, bound-1], bound-1, [True, False], [bound, bound]

    def card(flags, kind, status, verdict):
        last, pending, end, error, copied, temp, run_as, running, limit, blocked, now, cancel, account = flags
        return ('card', last, pending, kind, end, status, error, copied, temp, run_as,
                running, limit, verdict, blocked, now, cancel, account)

    for i, flags in enumerate(product(bits, repeat=13)):
        yield card(flags, i % 5, 4, i % 3)
    for kind, status, verdict, busy_flags in product(range(5), range(7), range(3), product(bits, repeat=4)):
        yield card((True, True, True, False, False, False, False, False, True, *busy_flags),
                   kind, status, verdict)

    rng = random.Random(seed)
    for _ in range(count):
        names = rng.choices(ids, k=rng.randrange(16))
        current = rng.choice((*ids, 'missing'))
        yield 'accounts', names, rng.randrange(3), current
        yield 'reset', rng.choice(bits), names, current
        size = rng.randrange(1, 24)
        flags = lambda: rng.choices(bits, k=size)
        states, metered, blocks = rng.choices(range(7), k=size), flags(), flags()
        yield 'keys', states, metered, flags(), blocks
        keep = rng.sample(range(size), rng.randrange(size + 1))
        yield 'verdict', keep, metered, states, blocks
        yield 'running', rng.choices(range(7), k=rng.randrange(20))
        now = rng.choice((0, rng.randrange(bound), bound - 100))
        times = [max(0, now + rng.randrange(-100, 100)) for _ in range(rng.randrange(180))]
        next_at = [max(0, now + rng.randrange(-30, 100)) for _ in range(size)]
        yield 'repaint', times, now, blocks, next_at
        yield 'timer', sorted(times), now, rng.choice(bits), rng.choice(times or [now])
        yield card(rng.choices(bits, k=13), rng.randrange(5), rng.randrange(7), rng.randrange(3))


def words(case):
    def word(value):
        if isinstance(value, list):
            return ','.join(map(word, value)) or '-'
        if isinstance(value, str):
            return 'x' + value.encode().hex()
        return str(int(value))
    return ' '.join([case[0], *map(word, case[1:])])


def rust_runner(rustc, out, compiled=None, extra=()):
    out.mkdir(exist_ok=True)
    source = (HERE / 'harness.rs').read_text().replace('@HAND@', str(HERE / 'hand/recoverypick.rs'))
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
    out.mkdir(exist_ok=True)
    built = g.compile_pruv('rs', str(root), str(out), backend,
                           ['--manifest', str(root.with_name('pruv.json'))])
    if built['rc']:
        return None, built['errors'] or built['stderr']
    extra = []
    if built['ll']:
        extra, error = g.build_llvm_objects(built['ll'], 'recoverypick', str(out))
        if error:
            raise RuntimeError(error)
        extra += ['--cfg', 'pruv_llvm']
    return rust_runner(g.RUSTC, out, built['rs'], extra), None


def check(exe, cases, expected, pruv=False):
    got = execute([exe, 'cases', WORK / 'cases.txt']).splitlines()
    if len(got) != len(expected):
        raise RuntimeError(f'Expected {len(expected)} results, received {len(got)}')
    differences = []
    for case, line, want in zip(cases, got, expected):
        columns = line.split('|')
        if len(columns) != 1 + pruv:
            raise RuntimeError(f'Unexpected result format: {line!r}')
        if columns[int(pruv)] != want:
            differences.append((case, want, columns[int(pruv)]))
    return differences


def mutants(g, backend, cases, expected):
    source = ROOT.read_text()
    killed = 0
    for name, old, new in MUTANTS:
        if source.count(old) != 1:
            raise RuntimeError(f'Expected one edit site for {name}')
        out = WORK / backend / ('mut_' + name)
        out.mkdir(exist_ok=True)
        root = out / 'root.pruv'
        root.write_text(source.replace(old, new))
        shutil.copyfile(HERE / 'pruv.json', out / 'pruv.json')
        exe, error = build(g, backend, out, root)
        if error:
            rejected = isinstance(error, list) and all(
                e.get('stage') == 'verify' and e.get('code') not in ('verify_unknown', 'verify_resource_limit', 'verify_timeout') for e in error)
            killed += rejected
            print(f'rs/{backend} {name}: ' +
                  ('verifier killed' if rejected else f'build failed: {error}'), flush=True)
        else:
            diffs = check(exe, cases, expected, pruv=True)
            killed += bool(diffs)
            print(f'rs/{backend} {name}: {len(diffs)} differences'
                  + ('' if diffs else ' (SURVIVED)'), flush=True)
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
        cases = list(generate(args.seed, args.random))
        (WORK / 'cases.json').write_text(json.dumps(cases))
        (WORK / 'cases.txt').write_text(''.join(words(c) + '\n' for c in cases))
        expected = json.loads(execute(['node', HERE / 'judge.mjs', lair_excerpt(args.lair_copy),
                                       WORK / 'cases.json']))
        assert len(expected) == len(cases)
        print(f'{len(cases)} cases {dict(Counter(c[0] for c in cases))}', flush=True)
        if args.only != 'mutants':
            rustc = shutil.which('rustc') or Path.home() / '.cargo/bin/rustc'
            diffs = check(rust_runner(rustc, WORK / 'hand'), cases, expected)
            print(f'hand: {len(diffs)} unexplained differences; {diffs[:3]}', flush=True)
            failed |= bool(diffs)
    if args.hand_only:
        return int(failed)
    spec = importlib.util.spec_from_file_location('common', HERE.parent / 'supervisor/common.py')
    common = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(common)
    try:
        g, _ = common.configure(WORK)
    except RuntimeError as exc:
        print(exc, file=sys.stderr)
        return 1
    for _, backend in common.PAIRS:
        try:
            exe, error = build(g, backend, WORK / backend)
            if error:
                raise RuntimeError(error)
            if args.only in (None, 'cases'):
                diffs = check(exe, cases, expected, pruv=True)
                print(f'rs/{backend}: {len(cases)} cases, {len(diffs)} unexplained differences, '
                      f'{diffs[:3]}', flush=True)
                failed |= bool(diffs)
            if args.only in (None, 'mutants'):
                failed |= not mutants(g, backend, cases, expected)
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
