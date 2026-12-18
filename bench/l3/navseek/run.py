"""Compare the pinned Lair TypeScript oracle with hand Rust and both Pruv backends."""
import argparse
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
SOURCE = 'src/renderer/session-history.ts'
MUTANTS = (
    ('drop_replaying', 'if replaying || string_eq(from, to) {', 'if string_eq(from, to) {'),
    ('duplicate_boundary', 'now - last_at < duplicate_ms();', 'now - last_at <= duplicate_ms();'),
    ('back_skips_zero', 'if flags[i] { return base + i64(i); }', 'if i > 0 && flags[i] { return base + i64(i); }'),
    ('forward_offset', 'return base + i64(i) + 1;', 'return base + i64(i);'),
    ('ungroup_wants', 'if viable_flags[next] && string_eq', 'if false && viable_flags[next] && string_eq'),
    ('forget_blocked', 'waiting[kept] = slot;', 'waiting[kept] = -1;'),
    ("drop_to_ids",
     "        if set_insert::<ref str>(inout seen, vec_get::<String>(to, i64(i))) {\n"
     "            out = vec_push::<i64>(move out, 2 * i64(i) + 1);\n"
     "        }\n", ""),
)

spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
common = importlib.util.module_from_spec(spec)
spec.loader.exec_module(common)


def execute(cmd):
    result = subprocess.run([str(arg) for arg in cmd], text=True, capture_output=True, timeout=180)
    if result.returncode:
        raise RuntimeError(f'{cmd[0]} exited {result.returncode}\n{result.stdout}{result.stderr}')
    return result.stdout


def lair_copy(directory):
    if directory is not None:
        return directory.resolve()
    source = execute(['git', '-C', LAIR, 'show', f'{COMMIT}:{SOURCE}'])
    destination = WORK / 'pinned-lair' / SOURCE
    destination.parent.mkdir(parents=True, exist_ok=True)
    destination.write_text(source)
    return WORK / 'pinned-lair'


def entry(pane, before, after, set_id='set'):
    return dict(paneId=pane, **{'from': before, 'to': after}, setId=set_id)


def generate(seed, count):
    cases = [('limits',), ('integer_clock',)]
    for base, n, replay, same in itertools.product((0, 37, 1 << 40), (0, 1, 49, 50), (0, 1), (0, 1)):
        for offset in sorted({0, n // 2, n}):
            cases.append(('record', '', '' if same else '새', replay, n, base, base + offset))
    for last_dir, last_origin, direction, origin in itertools.product((-1, 0, 1), (-1, 0, 1), (0, 1), (0, 1)):
        for last_at, now in ((1000, 1149), (1000, 1150), (1000, 1151), (1000, 999),
                             (0, 0), (1 << 53, 1 << 53), ((1 << 53) - 149, 1 << 53),
                             ((1 << 53) - 150, 1 << 53)):
            cases.append(('duplicate', last_dir, last_origin, last_at, direction, origin, now))

    def world(entries, cursor, target, panes, dead=(), elsewhere=(), base=13, close_on_apply=()):
        return ('world', base, base + cursor, base + target, entries, 'set', panes, dead, elsewhere, close_on_apply)

    panes = [('a', 1, 'home'), ('b', 1, 'taken'), ('c', 0, 'other')]
    a = entry('a', 'old', 'taken')
    b = entry('b', 'taken', 'free')
    cases.extend([
        world([], 0, -50, []),
        world([], 0, 50, []),
        world([a, b], 0, 4, panes),  # b releases a's candidate, then a retries.
        world([a, b], 0, 2, panes, elsewhere=['free']),  # No progress.
        world([a, b], 1, 1, panes),
        world([b, a], 0, 2, panes, close_on_apply=[('b', 'a')]),
        world([a, b], 2, -3, panes),
        world([entry('a', 'old', 'free'), b, a], 0, 3, panes),  # Last candidate blocked.
        world([a, b, entry('a', 'old', 'final')], 0, 3, panes),  # Group by first viable pane.
        world([entry('a', 'old', 'taken', 'other'), b, entry('a', 'old', 'final')], 0, 3, panes),
        world([entry('c', 'old', 'new'), entry('missing', 'new', 'old'), a], 3, 0, panes, dead=['old']),
        world([entry('a', 'same', 'same')] * 50, 50, -1, panes, base=1 << 40),
        world([entry('a', 'same', 'same')] * 50, 0, 51, panes, dead=['same']),
    ])
    rng = random.Random(seed)
    pane_ids = ['p0', 'p1', 'p2', 'p3', 'p4', 'p5']
    sessions = [''] + [f's{i}' for i in range(10)] + ['새']
    for _ in range(count):
        n = rng.choice([0, 1, 49, 50, rng.randrange(51), rng.randrange(51)])
        base = rng.choice([0, 1 << 40, rng.randrange(1, 100)])
        offset = rng.randrange(n + 1)
        panes = [(p, int(rng.random() < 0.85), rng.choice(sessions)) for p in pane_ids if rng.random() < 0.85]
        entries = [entry(rng.choice(pane_ids), *rng.choices(sessions, k=2),
                         rng.choice(['set'] * 4 + ['old'])) for _ in range(n)]
        cases.append(world(entries, offset, rng.choice([-3, offset, n + 2, rng.randrange(n + 1)]),
                           panes, rng.sample(sessions, rng.randrange(4)),
                           rng.sample(sessions, rng.randrange(4)), base))
        cases.append(('record', *rng.choices(sessions, k=2), rng.randrange(2), n, base, base + offset))
    return cases


def words(case):
    op, *args = case
    if op == 'record':
        args = ['s' + args[0], 's' + args[1], *args[2:]]
    elif op == 'integer_clock':
        args = [0, 0, 0, 0, 1, 150]
    elif op == 'world':
        base, cursor, target, entries, set_id, panes, dead, elsewhere, close_on_apply = args
        occupancy = {p: (chat, session) for p, chat, session in panes}
        args = [base, cursor, target, 's' + set_id, len(panes)]
        for pane, chat, session in panes:
            args.extend(['s' + pane, chat, 's' + session])
        args.extend([len(elsewhere), *('s' + session for session in elsewhere)])
        args.append(len(close_on_apply))
        for trigger, closed in close_on_apply:
            args.extend(['s' + trigger, 's' + closed])
        args.append(len(entries))
        for ent in entries:
            pane = ent['paneId']
            args.extend('s' + ent[field] for field in ('paneId', 'from', 'to', 'setId'))
            args.extend([int(pane in occupancy), occupancy.get(pane, (0, ''))[0]])
            for session in (ent['from'], ent['to']):
                shown = session in elsewhere or any(
                    other != pane and current == session for other, (_, current) in occupancy.items()
                )
                args.extend([int(session not in dead), int(shown)])
    return ' '.join([op, *map(str, args)])


def rust_runner(rustc, out, compiled=None, extra=()):
    out.mkdir(exist_ok=True)
    source = (HERE / 'harness.rs').read_text().replace('@HAND@', str(HERE / 'hand/navseek.rs'))
    flags = []
    if compiled:
        source = source.replace('@SOL@', str(compiled))
        flags.extend(['--cfg', 'pruv'])
    main = out / 'main.rs'
    main.write_text(source)
    exe = out / 'runner'
    execute([rustc, '-O', '--edition', '2021', *flags, main, '-o', exe, *extra])
    return exe


def build(compiler, backend, out, root=ROOT, flags=()):
    out.mkdir(exist_ok=True)
    built = compiler.compile_pruv(
        'rs', str(root), str(out), backend,
        ['--manifest', str(root.with_name('pruv.json')), '--proof-cache', str(WORK / 'proof'),
         '--module-cache', str(WORK / 'modules'), *flags], wall=120,
    )
    if built['rc']:
        return None, built['errors'] or built['stderr']
    extra = []
    if built['ll']:
        extra, error = compiler.build_llvm_objects(built['ll'], out.name, str(out))
        if error:
            raise RuntimeError(error)
    return rust_runner(compiler.RUSTC, out, built['rs'], extra), None


def check(exe, expected, lane):
    got = execute([exe, 'cases', WORK / 'cases.txt']).splitlines()
    if len(got) != len(expected):
        raise RuntimeError(f'Expected {len(expected)} results, got {len(got)}')
    diffs = []
    for i, (line, want) in enumerate(zip(got, expected)):
        columns = line.split('|')
        if len(columns) <= lane:
            raise RuntimeError(f'Missing lane {lane} in {line!r}')
        if columns[lane] != want:
            diffs.append((i, want, columns[lane]))
    return diffs


def test_mutants(compiler, backend, expected):
    source = ROOT.read_text()
    failed = False
    for name, old, new in MUTANTS:
        if source.count(old) != 1:
            raise RuntimeError(f'Expected one edit site for {name}')
        out = WORK / backend / name
        out.mkdir(exist_ok=True)
        root = out / 'root.pruv'
        root.write_text(source.replace(old, new))
        shutil.copyfile(HERE / 'pruv.json', out / 'pruv.json')
        exe, error = build(compiler, backend, out, root)
        if isinstance(error, list) and all(item.get('stage') == 'verify' for item in error):
            definite = [item['code'] for item in error if item.get('code') not in ('verify_unknown', 'verify_resource_limit', 'verify_timeout')]
            if definite:
                print(f'{name}: killed by verifier ({", ".join(definite)})', flush=True)
                continue
            exe, error = build(compiler, backend, out, root, ['--no-verify'])
        if error:
            print(f'{name}: build failed {error}', flush=True)
            failed = True
            continue
        diffs = check(exe, expected, 1)
        print(f'{name}: {"killed by judge" if diffs else "SURVIVED"} ({len(diffs)} differences)', flush=True)
        failed |= not diffs
    return failed


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--only', choices=['cases', 'mutants', 'perf'])
    parser.add_argument('--lair-copy', type=Path, help=f'folder containing {SOURCE} at {COMMIT}')
    parser.add_argument('--rounds', type=int, default=3)
    parser.add_argument('--random', type=int, default=1000)
    parser.add_argument('--seed', type=int, default=1)
    parser.add_argument('--hand-only', action='store_true')
    args = parser.parse_args()
    if args.rounds < 1 or args.random < 0:
        parser.error('rounds must be positive and random count nonnegative')
    if args.hand_only and args.only not in (None, 'cases'):
        parser.error('--hand-only supports cases only')
    WORK.mkdir(exist_ok=True)
    os.environ['TMPDIR'] = str(WORK)
    rustc = os.environ.get('RUSTC') or shutil.which('rustc') or str(Path.home() / '.cargo/bin/rustc')
    failed = False
    if args.only != 'perf':
        cases = generate(args.seed, args.random)
        (WORK / 'cases.json').write_text(json.dumps(cases))
        (WORK / 'cases.txt').write_text(''.join(words(case) + '\n' for case in cases))
        expected = execute(['node', HERE / 'judge.mjs', lair_copy(args.lair_copy), WORK / 'cases.json']).splitlines()
        if len(expected) != len(cases):
            raise RuntimeError(f'Expected {len(cases)} oracle results, got {len(expected)}')
        if args.only != 'mutants':
            diffs = check(rust_runner(rustc, WORK / 'hand'), expected, 0)
            print(f'hand: {len(cases)} cases, {len(diffs)} differences {diffs[:3]}', flush=True)
            failed |= bool(diffs)
    if args.hand_only:
        return int(failed)

    compiler, _ = common.configure(WORK)
    compiler.RUSTC = rustc
    for _, backend in common.PAIRS:
        if args.only == 'mutants' and backend != 'rust':
            continue
        try:
            exe, error = build(compiler, backend, WORK / backend)
            if error:
                raise RuntimeError(error)
            print(f'rs/{backend}: verified and compiled', flush=True)
            if args.only in (None, 'cases'):
                diffs = check(exe, expected, 1)
                print(f'rs/{backend}: {len(expected)} cases, {len(diffs)} differences {diffs[:3]}', flush=True)
                failed |= bool(diffs)
            if args.only in (None, 'perf'):
                print(f'rs/{backend} perf\n{execute([exe, "perf", args.rounds])}', end='', flush=True)
            if backend == 'rust' and args.only in (None, 'mutants'):
                failed |= test_mutants(compiler, backend, expected)
        except (RuntimeError, OSError, subprocess.TimeoutExpired) as exc:
            print(f'rs/{backend}: {exc}', file=sys.stderr, flush=True)
            failed = True
    return int(failed)


if __name__ == '__main__':
    sys.exit(main())
