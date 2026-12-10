"""Compare the pinned Lair oracle, hand Rust and both Pruv backends."""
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
SOURCE = 'src/remote/phone-events.ts'
COMMIT = '8bd72631'
MUTANTS = [
    ('header_wrong_offset', 'move changes, len(base_keys) + j)', 'move changes, j)'),
    ('turns_repatch_equal', 'if at < 0 || text_differs(vec_get::<String>(new_texts, i), base_texts, at)',
     'if at < 0 || text_differs(vec_get::<String>(new_texts, i), base_texts, at) || len(base_texts) != 0'),
    ('patch_keep_reply_field', 'if !string_eq(key, "reply") && !string_eq(key, "activity")',
     'if !string_eq(key, "activity")'),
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
    body = ['turns', 'olderTurnIds', 'draft', 'queue', 'rev']
    names = ['', 'name', 'delegations', 'reply', 'activity', '상태', '0', '17']
    id_pool = ['', 'a', 'b', 'c', '😀', '한\x00글']
    replies = ['', 'é', '한', '😀', 'e\u0301', '\x00\t\n', 'abc', 'abx']
    payloads = [None, False, 0, '', '한 글', [1, 2], {'x': 1, 'y': 2}, {'y': 2, 'x': 1}]
    fixtures = [['header_key', key] for key in body + names + ['Turns', 'rev ']]
    for n in (0, 1, 9, 10, 11, 12, 21):
        ids = ['x'] * n
        if n >= 3:
            ids[1] = ids[-1] = 'hit'
        for width in (0, 1, 9, 10, 11, 20, 24):
            # The anchor must be empty when the base has no turns.
            for first in ([''] if not width else ['', 'hit', 'absent']):
                fixtures.append(['window_start', ids, first, width])
    fixtures.extend([
        ['header_changes', [], []],
        ['header_changes', [['name', 'old'], ['turns', 0], ['상태']], [['new', None], ['turns', 1]]],
        ['header_changes', [['name'], ['queue', 0]], [['name', None], ['queue', 1], ['absent']]],
        ['header_changes', [['delegations', [1, 2]]], [['delegations', [2, 1]]]],
        ['turns_plan', [], []],
        ['turns_plan', [], [['a', 1], ['a', 2], ['', 0]]],
        ['turns_plan', [['a', 1], ['a', 2]], [['a', 2], ['a', 1]]],
        ['turns_plan', [['a', 1], ['b', 2]], []],
        ['turns_plan', [['a', 1], ['b', 2]], [['b', 2], ['a', 1]]],
        ['turn_patch_plan', [], [], [], []],
        ['turn_patch_plan', [], [], [], None],
        ['turn_patch_plan', [], [], None, [['a', 1]]],
        ['turn_patch_plan', [['reply', 'a'], ['a']], [['reply', 'ab'], ['a', None]], [], []],
        ['turn_patch_plan', [['x']], [], [], []],
        ['turn_patch_plan', [], [['x', 1]], [['a', 1]], []],
        ['turn_patch_plan', [], [], [['a', 1], ['a', 2]], [['a', 2], ['a', 1]]],
        ['turn_patch_plan', [], [], [['a', 1], ['b', 2]], [['b', 2], ['a', 1]]],
        ['turn_patch_plan', [], [], [['a', 1]], [['a', 1], ['b', 2]]],
    ])
    fixtures.extend(['reply_delta', old, next] for old in replies for next in replies + [old + '😀'])
    for mask in range(128):
        value = lambda bit: None if mask & bit else ''
        fixtures.append(['changed_parts', value(1), '', value(4), '', value(8), '',
                         value(16), '', 2 if mask & 2 else 0, 3 if mask & 32 else 0, bool(mask & 64)])

    rng = random.Random(seed)

    def fields(pool):
        return [[key] if rng.randrange(4) == 0 else [key, rng.choice(payloads)]
                for key in rng.sample(pool, rng.randrange(len(pool) + 1))]

    def items():
        return [[rng.choice(id_pool), rng.choice(payloads)] for _ in range(rng.randrange(10))]

    for _ in range(count):
        ids = rng.choices(id_pool, k=rng.randrange(22))
        width = rng.randrange(25)
        old = ''.join(rng.choices(replies, k=rng.randrange(6)))
        new = rng.choice([old, old + rng.choice(replies), old[:-1], rng.choice(replies)])
        fixtures.extend([
            ['window_start', ids, rng.choice(id_pool) if width else '', width],
            ['header_changes', fields(body + names), fields(body + names)],
            ['turns_plan', items(), items()],
            ['turn_patch_plan', fields(names[:4] + names[5:]), fields(names[:4] + names[5:]), items(), items()],
            ['reply_delta', old, new],
        ])
    return fixtures


def rust_runner(rustc, out, compiled=None, extra=()):
    out.mkdir(exist_ok=True)
    source = (HERE / 'harness.rs').read_text().replace('@HAND@', str(HERE / 'hand/phonepatch.rs'))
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
        result = json.loads(execute(['node', '--disable-warning=ExperimentalWarning', HERE / 'judge.mjs',
                                     lair, cases, exe]))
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
                print(f'rs/{backend} (smoke, {platform.system()})\n{execute([exe, "perf", args.rounds])}',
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
