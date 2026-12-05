"""Lair rules undo ports: Node oracle, rs/rust and rs/llvm cases, mutants and alternating perf."""
import argparse
import importlib.util
import itertools
import json
import random
from pathlib import Path
import shutil
import subprocess
import sys

sys.dont_write_bytecode = True
HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
spec = importlib.util.spec_from_file_location('supervisor_common', HERE.parent / 'supervisor/common.py')
common = importlib.util.module_from_spec(spec)
spec.loader.exec_module(common)


def flat(groups):
    values, ends = [], []
    for group in groups:
        values.extend(group)
        ends.append(len(values))
    return values, ends


def graph(seqs, kinds, codes, pairs, sources, links, after):
    assert len(set(seqs)) == len(seqs)
    return [seqs, kinds, codes, *flat(pairs), *flat(sources), links, after]


def gen_cases(seed, count):
    r = random.Random(seed)
    cases = []

    def add(piece, *a, **fields):
        cases.append(dict(p=piece, a=a, **fields))

    for piece, width in [('has_path_of', 3), ('judge_file', 10), ('restore_action', 5),
                         ('write_code', 2), ('s1_write_code', 2), ('staged_check', 7), ('s3_check', 3)]:
        for flags in itertools.product((False, True), repeat=width):
            add(piece, *flags)
    add('has_path_of', False, False, True, nullRef=True)
    for obj, has_rev in itertools.product((False, True), repeat=2):
        for rev in [-2**53 + 1, -1, 0, 1, 2**53 - 1]:
            add('before_revision', obj, has_rev, rev)
    for data in [[], [239], [239, 187], [239, 187, 191], [239, 187, 191, 0],
                 [238, 187, 191], [239, 186, 191], [239, 187, 190], [0, 239, 187, 191]]:
        add('has_bom', data)
    for action in ['', 'replace-link', 'Replace-link', 'replace-link ', 'replace-link\0', '되돌림']:
        add('is_replace_link', action)
    for has_after, undoing in itertools.product((False, True), repeat=2):
        for after in [-2**53 + 1, -2, -1, 0, 1, 2**53 - 2]:
            for revision in sorted({-1, 0, after - 1, after, after + 1, after + 2}):
                for before in [0, revision]:
                    add('judge_common', has_after, revision, after, undoing, before)
                for piece in ['already_saved', 'saved_after_throw']:
                    add(piece, has_after, revision, after)
    add('consent_targets', [], [], [], [], [])
    add('consent_targets', ['a'], ['a'], [True], [True], ['/one'])
    targets = ['b', 'a', 'a', 'a'] + ['a'] * 12
    paths = ['/same', '/same', '/same', 'rel'] + ['/p' + str(i) for i in range(12)]
    add('consent_targets', ['a'], targets, [True] * len(paths), [p.startswith('/') for p in paths], paths)

    def add_graph(g, stop=-1, failure=None):
        add('propagate', graph=g)
        add('undo_order', graph=g, halt=stop, fail=failure)

    add_graph(graph([], [], [], [], [], [], []))
    add_graph(graph([1], [0], [0], [[]], [[]], [True], [True]))
    edge = graph([3, 6, 1, 8, 10, 2, 4, 0], [0, 0, 0, 1, 1, 0, 0, 7],
                 [0, 0, 0, 0, 4, 3, 0, 0],
                 [[1], [6, 99, 1, 3, 1], [], [], [], [4], [], []],
                 [[], [], [], [2, 2, 99], [2, 4], [], [], []],
                 [False, True, True, False, False, False, True, False], [True] * 8)
    for stop, failed in itertools.product([-1, 0, 1, 2, 3], [None, 6, 1, 3]):
        add_graph(edge, stop, failed)
    # Pair traversal is one pass in item order. The last group must not retroactively revisit the first.
    chain = graph([1, 2, 3, 4], [0] * 4, [0, 0, 0, 3], [[2], [3], [4], []],
                  [[]] * 4, [False] * 4, [True] * 4)
    add('propagate', graph=chain, spec='forward_only')
    add('staged_check', True, True, True, False, True, True, True, badAtOutside=True)
    self_pair = graph([1], [0], [0], [[1]], [[]], [True], [True])
    add('undo_order', graph=self_pair, halt=-1, fail=None, spec='repeated_link')
    for _ in range(count):
        n = r.randrange(25)
        seqs = r.sample(range(-80, 81), n)
        kinds = r.choices([0, 1, -1, 2], [6, 3, 1, 1], k=n)
        codes = [r.choice([0, 0, 0, 1, 2, 3 if k == 0 else 4]) if k in (0, 1) else 0 for k in kinds]

        def refs(kind):
            return [r.choices(seqs + [999], k=r.randrange(5)) if k == kind else [] for k in kinds]

        links = r.choices([False, True], k=n)
        after = r.choices([False, True], k=n)
        add_graph(graph(seqs, kinds, codes, refs(0), refs(1), links, after),
                  r.choice([-1, -1, 0, 1, 2, 5]), r.choice(seqs + [None]))
        pool = ['/p' + str(i) for i in range(10)] + ['relative', '/한글', '']
        paths = r.choices(pool, k=n)
        add('consent_targets', r.choices(['a', 'b', '한글'], k=r.randrange(5)),
            r.choices(['a', 'b', '한글', ''], k=n), [bool(p) for p in paths],
            [p.startswith('/') for p in paths], paths)
        add('has_bom', [r.choice([239, 187, 191, r.randrange(256)]) for _ in range(r.randrange(8))])
    return cases


def encode(value):
    if isinstance(value, str):
        return 'x' + value.encode().hex()
    if isinstance(value, list):
        return ' '.join([str(len(value)), *map(encode, value)])
    return str(int(value))


def harness_line(c):
    args = c['a']
    if 'graph' in c:
        seqs, kinds, codes, pairs, pe, sources, se, links, after = c['graph']
        if c['p'] == 'propagate':
            args = [seqs, kinds, codes, pairs, pe, sources, se, after]
        else:
            args = [seqs, kinds, pairs, pe, sources, se, links]
    return ' '.join([c['p'], *map(encode, args)])


def replay(c, units):
    """Drive the unit plan with the same fake outcomes as the real run in judge.mjs."""
    seqs, kinds, _, pairs, ends, _, _, links, _ = c['graph']
    handled, trace = set(), []
    undone = skipped = 0

    def mark(seq, code):
        nonlocal undone, skipped
        if code:
            skipped += 1
            trace.append(['skip', seq, code])
        else:
            undone += 1
            trace.append(['undone', seq])

    cursor = checks = 0
    while cursor < len(units):
        kind, link_count, count = units[cursor:cursor + 3]
        assert 1 <= count <= len(units) - cursor - 3 and 0 <= link_count <= count
        indices = units[cursor + 3:cursor + 3 + count]
        assert all(0 <= i < len(seqs) for i in indices)
        members = [seqs[i] for i in indices]
        cursor += 3 + count
        trace.append(['halt'])
        if checks == c['halt']:
            break
        checks += 1
        if kind == 0:
            assert link_count == 0 and kinds[indices[0]] == 1
            trace.append(['common', *members])
            mark(members[0], 1)
            for seq in members[1:]:
                trace.append(['file', seq])
                mark(seq, 1)
                handled.add(seq)
            continue
        assert kind in (1, 2) and all(kinds[i] == 0 for i in indices)
        head = max(members)
        if kind == 1:
            assert link_count == 0 and count == 1
        else:
            assert all(links[i] == (j < link_count) for j, i in enumerate(indices))
        trace.append(['pair' if kind == 2 else 'single', head])
        for j, seq in enumerate(members):
            trace.append(['file', seq])
            handled.add(seq)
            code = 3 if seq == c['fail'] else 0
            mark(seq, code)
            if code and j < link_count:
                # Lair closes the group in raw pair-list order.
                i = seqs.index(head)
                raw = [head, *pairs[ends[i - 1] if i else 0:ends[i]]]
                remaining = set(members[j + 1:]) - handled
                for rest in raw:
                    if rest in remaining:
                        remaining.remove(rest)
                        handled.add(rest)
                        mark(rest, code)
                assert not remaining
                break
    return dict(trace=trace, undone=undone, skipped=skipped)


def oracle(cases):
    result = subprocess.run(['node', HERE / 'judge.mjs'], input=json.dumps(cases),
                            check=True, capture_output=True, text=True, timeout=600)
    answers = [json.loads(line) for line in result.stdout.splitlines()]
    assert len(answers) == len(cases)
    for c, answer in zip(cases, answers):
        if 'spec' in c:
            assert answer == spec_judge(c['spec']), (c, answer)
    return answers


def spec_judge(name):
    if name == 'forward_only':
        return [0, 0, 3, 3]
    if name == 'repeated_link':
        return dict(trace=[['halt'], ['pair', 1], ['file', 1], ['undone', 1],
                           ['file', 1], ['undone', 1]], undone=2, skipped=0)
    raise ValueError(name)


def compare(exe, cases, expected, lanes=(0, 1)):
    payload = ''.join(harness_line(c) + '\n' for c in cases)
    result = subprocess.run([exe, 'cases'], input=payload, check=True, capture_output=True, text=True, timeout=600)
    lines = result.stdout.splitlines()
    assert len(lines) == len(expected), (len(lines), len(expected))
    differences = []
    for c, want, line in zip(cases, expected, lines):
        halves = line.split('|')
        assert len(halves) == 2
        for lane in lanes:
            got = json.loads(halves[lane])
            if c['p'] == 'undo_order':
                try:
                    got = replay(c, got)
                except (ValueError, IndexError, AssertionError) as error:
                    got = dict(invalid_plan=got, error=str(error))
            if got != want:
                differences.append((('hand', 'pruv')[lane], c, want, got))
    return differences


MUTANTS = [
    ('empty_target_falls_back', 'return !target_ref_empty;', 'return !target_ref_empty || has_record_path;'),
    ('bom_wrong_tail', 'bytes[2] == 191;', 'bytes[2] == 190;'),
    ('s3_throw_conflict', 'if decode_failed { return 1; }', 'if decode_failed { return 3; }'),
    ('consent_limit_seven', '&& len(out) < 8', '&& len(out) < 7'),
    ('skip_link_duplicates', 'if link[k] {', 'if link[k] && !handled[k] {'),
]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--only', choices=['cases', 'mutants', 'perf'])
    parser.add_argument('--seed', type=int, default=1)
    parser.add_argument('--random', type=int, default=3000)
    parser.add_argument('--rounds', type=int, default=9)
    parser.add_argument('--sizes', default='10000,1000000', help='L and M perf sizes')
    args = parser.parse_args()
    if args.random < 0 or args.rounds < 1:
        parser.error('--random must be nonnegative and --rounds positive')

    WORK.mkdir(exist_ok=True)
    g, run = common.configure(WORK)
    harness = (HERE / 'harness.rs').read_text().replace('@HAND@', str(HERE / 'hand/rulesundo.rs'))
    cases = expected = None
    if args.only in (None, 'cases', 'mutants'):
        cases = gen_cases(args.seed, args.random)
        expected = oracle(cases)
    failed = False

    def build(backend, root, tag, performance=False):
        flags = ['--manifest', str(root.with_name('pruv.json'))]
        if performance:
            flags.append('--trust-callers')
        return common.build(g, run, 'rs', backend, root, WORK / tag, harness, 'rulesundo',
                            flags)

    root = HERE / 'root.pruv'
    for _, backend in common.PAIRS:
        if args.only == 'mutants':
            break
        label = f'rs/{backend}'
        try:
            if args.only in (None, 'cases'):
                exe = build(backend, root, backend)
                diffs = compare(exe, cases, expected)
                print(f'{label}: {len(cases)} cases, {len(diffs)} unexplained differences', flush=True)
                for diff in diffs[:6]:
                    print('  DIFF', diff, flush=True)
                failed |= bool(diffs)
            if args.only in (None, 'perf'):
                exe = build(backend, root, backend + '_perf', performance=True)
                sizes = args.sizes.split(',')
                assert len(sizes) == 2 and all(int(n) > 0 for n in sizes)
                print(label + '\n' + run([exe, 'perf', args.rounds, *sizes]), end='', flush=True)
        except (RuntimeError, subprocess.SubprocessError) as error:
            print(f'{label}: {error}', file=sys.stderr, flush=True)
            failed = True

    if args.only in (None, 'mutants'):
        # Require a healthy baseline before counting a verification rejection as a kill.
        baseline = build('rust', root, 'mutant_baseline')
        diffs = compare(baseline, cases, expected)
        if diffs:
            print('mutant baseline differs:', diffs[:6], flush=True)
            return 1
        source = root.read_text()
        for name, old, new in MUTANTS:
            assert source.count(old) == 1, name
            dest = WORK / ('mutant_' + name)
            dest.mkdir(exist_ok=True)
            shutil.copyfile(HERE / 'pruv.json', dest / 'pruv.json')
            mutant = dest / 'root.pruv'
            mutant.write_text(source.replace(old, new))
            result = g.compile_pruv('rs', str(mutant), str(dest), 'rust',
                                    ('--manifest', str(dest / 'pruv.json')))
            if result['rc']:
                errors = result['errors']
                if errors and all(e.get('stage') == 'verify' for e in errors):
                    print(f"{name}: killed by verification ({errors[0]['code']})", flush=True)
                    continue
                print(f'{name}: build blocked: {errors or result["stderr"]}', flush=True)
                failed = True
                continue
            exe = build('rust', mutant, name)
            diffs = compare(exe, cases, expected, lanes=(1,))
            print(f'{name}: killed by Node oracle ({len(diffs)} cases)' if diffs else f'{name}: SURVIVED',
                  flush=True)
            failed |= not diffs
    return int(failed)


if __name__ == '__main__':
    try:
        sys.exit(main())
    except subprocess.CalledProcessError as error:
        sys.exit(error.stderr or str(error))
