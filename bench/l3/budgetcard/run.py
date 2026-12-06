"""Verify the budget card ports and compare them with pinned Lair decisions."""
import argparse
import itertools
import json
import os
from pathlib import Path
import random
import shutil
import subprocess
import sys

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
WORK = HERE / 'work'
ROOT = HERE / 'root.pruv'
MUTANTS = {
    'ignore_stopped': ('has_card && has_auto && !auto_stopped { return 3;', 'has_card && has_auto { return 3;'),
    'evict_first': ('if found == 0 { evict = 1; }', ''),
    'swap_card_menu': ('out = vec_push::<i64>(move out, 3);', 'out = vec_push::<i64>(move out, 4);'),
    'keep_last': ('return (last + 1) % n;', 'return last % n;'),
}


def generate(seed, random_count):
    bits = range(2)
    product = itertools.product
    rng = random.Random(seed)
    cases = [('size_at', i) for i in range(5)] + [('default_budget',), ('card_folds_max',)]
    for op, width in [('clear_needed', 2), ('redraw_code', 4),
                      ('menu_groups_plan', 4), ('menu_disabled', 2), ('clock_needed', 4)]:
        cases.extend((op, *flags) for flags in product(bits, repeat=width))
    for owner, has, pane, exists in product(['', 's', '한'], bits, ['', 's', '한'], bits):
        cases.append(('go_action', owner, has, pane, exists))
    for has, state, has_card, auto, stopped in product(bits, range(3), bits, bits, bits):
        flags = (has, state, has_card, auto, stopped)
        cases.append(('visible_parts', *flags))
        cases.extend(('render_gate', *pane, *flags) for pane in product(bits, repeat=3))
        if has or not has_card:
            for has_turn, equal in product(bits, repeat=2):
                cases.append(('detail_gate', has_card, has_turn, '예산', '예산' if equal else '', has, state, auto, stopped))
    cases.extend(('collapsed_of', *args) for args in product(range(-1, 2), bits, range(3), bits))
    cases.extend(('card_sections', *args) for args in product(bits, repeat=7))
    cases.extend(('go_next', *args) for args in product(bits, (-1, 0, 1, 5, 1000000), (0, 1, 2, 6)))
    cases.extend(('verify_state_code', status) for status in (-1, 0, 1, 2, 3, 1000000))
    for keys_count in (0, 1, 199, 200, 201):
        keys = [f'대화 {i}' for i in range(keys_count)]
        for key in dict.fromkeys(['', *keys[:2], *keys[-1:]]):
            for halted, detail, incomplete in product(bits, range(3), bits):
                cases.append(('toggle_card_plan', keys, [i % 2 for i in range(keys_count)], key, halted, detail, incomplete))
    for statuses in ([], [0], [1], [2], [0, 1, 0], [2, 2]):
        cases.append(('planned_count', statuses))
        cases.extend(('incomplete_of', *flags, unknown, statuses)
                     for flags in product(bits, repeat=2) for unknown in (-1, 0, 1))
    cases.extend([
        ('owner_pick', [], [], 'x'),
        ('owner_pick', ['', 'x'], ['empty-id', 's'], ''),
        ('owner_pick', ['x', 'x'], ['', 's'], 'x'),
        ('owner_pick', ['x', 'x'], ['first', 'second'], 'x'),
        ('owner_pick', ['', '한🙂'], ['s', '대화'], '한🙂'),
    ])
    zero = [0] * 5
    max_limits = [1000000] * 5
    for unit_set, limits, unit in product(bits, (zero, max_limits), (zero, max_limits)):
        cases.extend(('extended_limits', limits, unit_set, unit, n) for n in range(9))
        for reason in range(-1, 5):
            cases.append(('extend_items_plan', reason, limits, unit_set, unit))
            cases.extend(('bar_plan', halted, reason, stopped, busy, opened, blocked, limits, unit_set, unit)
                         for halted, stopped, busy, opened, blocked in product(bits, repeat=5))
    for _ in range(random_count):
        limits = rng.choices(range(1000001), k=5)
        unit = rng.choices(range(1000001), k=5)
        unit_set = rng.randrange(2)
        statuses = rng.choices(range(3), k=rng.randrange(45))
        texts = ['', 'a', 'a\0', '👋', '한 글', 'é', 'é']
        ids = rng.choices(texts, k=rng.randrange(45))
        sessions = rng.choices(texts, k=len(ids))
        keys = rng.sample(range(300), rng.randrange(203))
        keys = [f'대화 {i}' for i in keys]
        cases.extend([
            ('extended_limits', limits, unit_set, unit, rng.randrange(9)),
            ('extend_items_plan', rng.randrange(-1, 5), limits, unit_set, unit),
            ('bar_plan', rng.randrange(2), rng.randrange(-1, 5), rng.randrange(12),
             *rng.choices(bits, k=2), rng.randrange(12), limits, unit_set, unit),
            ('planned_count', statuses),
            ('incomplete_of', *rng.choices(bits, k=2), rng.randrange(-4, 5), statuses),
            ('owner_pick', ids, sessions, rng.choice(texts)),
            ('toggle_card_plan', keys, rng.choices(bits, k=len(keys)), rng.choice(keys + ['']),
             rng.randrange(2), rng.randrange(3), rng.randrange(2)),
            ('card_sections', rng.randrange(2), rng.randrange(8), rng.randrange(8), rng.randrange(2),
             rng.randrange(8), rng.randrange(8), rng.randrange(2)),
        ])
    return cases


def words(case):
    entry, *args = case
    # Limit records are five bare integers. Variable lists carry a length.
    limit_fields = {'extended_limits': {0, 2}, 'extend_items_plan': {1, 3}, 'bar_plan': {6, 8}}

    def scalar(value):
        return 'x' + value.encode().hex() if isinstance(value, str) else str(value)

    tokens = [entry]
    for pos, arg in enumerate(args):
        if isinstance(arg, list):
            if pos not in limit_fields.get(entry, {}):
                tokens.append(str(len(arg)))
            tokens.extend(map(scalar, arg))
        else:
            tokens.append(scalar(arg))
    return ' '.join(tokens)


def execute(*cmd):
    return subprocess.run(list(map(str, cmd)), capture_output=True, text=True, timeout=240, cwd=WORK)


def checked(*cmd):
    result = execute(*cmd)
    if result.returncode:
        raise RuntimeError(f'{cmd[0]} exited {result.returncode}\n{result.stdout}{result.stderr}')
    return result.stdout


def build(out, rustc, compiler=None, backend='rust', mutant=None, flags=()):
    out.mkdir(exist_ok=True)
    binding = out / 'binding.rs'
    link = []
    if compiler:
        root = ROOT
        manifest = HERE / 'pruv.json'
        if mutant:
            old, new = mutant
            source = ROOT.read_text()
            assert source.count(old) == 1
            root = out / ROOT.name
            root.write_text(source.replace(old, new))
            manifest = out / manifest.name
            shutil.copyfile(HERE / manifest.name, manifest)
        output = binding
        opts = []
        if backend == 'llvm':
            output = out / 'budgetcard.ll'
            opts = ['--rust-bindings', binding]
        compiled = execute(compiler, root, '--manifest', manifest, '--backend', backend,
                           '-o', output, *opts, *flags)
        if compiled.returncode:
            return None, compiled.stdout + compiled.stderr
        if backend == 'llvm':
            clang = os.environ.get('PRUV_CLANG') or shutil.which('clang') or 'clang'
            for source, opts in [(output, ['-Wno-override-module']),
                                 (REPO / 'pruvc/runtime.c', ['-std=c11', '-DPRUV_RUST_ALLOCATOR'])]:
                obj = out / (source.stem + '.o')
                checked(clang, '-O2', *opts, '-c', source, '-o', obj)
                link.extend(['-C', 'link-arg=' + str(obj)])
    harness = out / 'main.rs'
    harness.write_text((HERE / 'harness.rs').read_text().replace('@HAND@', str(HERE / 'hand/budgetcard.rs'))
                       .replace('@SOL@', str(binding)))
    runner = out / 'runner'
    checked(rustc, '-O', '--edition', '2021', *(['--cfg', 'pruv'] if compiler else []), harness, '-o', runner, *link)
    return runner, ''


def differences(runner, expected, cases, pruv=False):
    rows = checked(runner, 'cases', WORK / 'cases.txt').splitlines()
    if len(rows) != len(expected):
        raise RuntimeError(f'Runner returned {len(rows)} rows, expected {len(expected)}')
    mismatches = []
    for i, (row, want) in enumerate(zip(rows, expected)):
        columns = row.split('|')
        if len(columns) != 1 + pruv:
            raise RuntimeError(f'Invalid output at case {i}: {row}')
        if columns[-1] != want:
            mismatches.append((i, cases[i][0], want, columns[-1]))
    return mismatches


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--lair-copy', type=Path, default=HERE / '_lair')
    parser.add_argument('--only', choices=('cases', 'mutants', 'perf'))
    parser.add_argument('--backend', choices=('rust', 'llvm', 'both'), default='both')
    parser.add_argument('--hand-only', action='store_true')
    parser.add_argument('--random', type=int, default=1000)
    parser.add_argument('--seed', type=int, default=1)
    parser.add_argument('--rounds', type=int, default=5)
    parser.add_argument('--pruvc', type=Path, default=os.environ.get('PRUVC_RS', REPO / 'pruvc-rs/target/release/pruvc'))
    args = parser.parse_args()
    if args.random < 0 or args.rounds < 1 or (args.hand_only and args.only not in (None, 'cases')):
        parser.error('Use nonnegative random count, positive rounds, and hand-only for cases')
    WORK.mkdir(exist_ok=True)
    os.environ['TMPDIR'] = str(WORK)
    rustc = shutil.which('rustc') or Path.home() / '.cargo/bin/rustc'
    failed = False
    if args.only != 'perf':
        cases = generate(args.seed, args.random)
        (WORK / 'cases.json').write_text(json.dumps(cases))
        (WORK / 'cases.txt').write_text(''.join(words(case) + '\n' for case in cases))
        oracle = execute('node', HERE / 'judge.mjs', args.lair_copy.resolve(), WORK / 'cases.json')
        if oracle.returncode:
            raise RuntimeError(oracle.stderr)
        expected = oracle.stdout.splitlines()
        if len(expected) != len(cases):
            raise RuntimeError(f'Judge returned {len(expected)} rows for {len(cases)} cases')
        print(f'Node judge: {len(cases)} results across {len({case[0] for case in cases})} entries', flush=True)
        if 'known differences:' in oracle.stderr:
            print(next(line for line in oracle.stderr.splitlines() if 'known differences:' in line), flush=True)
        runner, _ = build(WORK / 'hand', rustc)
        bad = differences(runner, expected, cases)
        print(f'hand: {len(bad)} unexplained differences {bad[:5]}', flush=True)
        failed = bool(bad)
    if args.hand_only:
        return int(failed)
    backends = ('rust', 'llvm') if args.backend == 'both' else (args.backend,)
    for backend in backends:
        try:
            compiler = args.pruvc.resolve()
            runner, error = build(WORK / backend, rustc, compiler, backend)
            if error:
                raise RuntimeError(error)
            if args.only in (None, 'cases'):
                bad = differences(runner, expected, cases, pruv=True)
                print(f'rs/{backend}: {len(cases)} cases, {len(bad)} unexplained differences {bad[:5]}', flush=True)
                failed |= bool(bad)
            if args.only in (None, 'perf'):
                print(f'rs/{backend} perf\n{checked(runner, "perf", args.rounds)}', end='', flush=True)
            if backend == backends[0] and args.only in (None, 'mutants'):
                for name, mutation in MUTANTS.items():
                    dest = WORK / f'mut_{name}_{backend}'
                    mutant, error = build(dest, rustc, compiler, backend, mutation)
                    diagnostics = [json.loads(line) for line in error.splitlines() if line.startswith('{')]
                    if diagnostics and all(row.get('stage') == 'verify' for row in diagnostics):
                        if any(row.get('code') != 'verify_unknown' for row in diagnostics):
                            print(f'{name}: killed by verifier', flush=True)
                            continue
                        mutant, error = build(dest, rustc, compiler, backend, mutation, ('--no-verify',))
                    if error:
                        raise RuntimeError(f'{name}: {error}')
                    bad = differences(mutant, expected, cases, pruv=True)
                    print(f'{name}: {"killed by judge" if bad else "SURVIVED"} ({len(bad)} differences)', flush=True)
                    failed |= not bad
        except (RuntimeError, OSError, subprocess.TimeoutExpired) as error:
            print(f'rs/{backend}: {error}', file=sys.stderr, flush=True)
            failed = True
    return int(failed)


if __name__ == '__main__':
    sys.exit(main())
