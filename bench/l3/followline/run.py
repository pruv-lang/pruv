"""Compare followline against the pinned Lair oracle and run performance smoke cells."""
import argparse
import importlib.util
import json
import os
from pathlib import Path
import random
import re
import subprocess
import sys
from tempfile import TemporaryDirectory

sys.dont_write_bytecode = True
HERE = Path(__file__).resolve().parent
LAIR = Path('/Users/spica4345/Projects/lair')
COMMIT = '85998d42'
SOURCES = ('src/backend/delegation/followup.ts', 'src/backend/delegation-write.ts', 'src/shared/delegation-types.ts')
ROOT = HERE / 'root.pruv'
MANIFEST = HERE / 'pruv.json'
HAND = HERE / 'hand/followline.rs'
MUTANTS = (
    ('short_width', 'return 8;', 'return 7;'),
    ('unique_prefix', 'if found >= 0 { return -1; }', 'if found >= 0 { return found; }'),
    ('drop_followup_edges', 'if has_followup[i] {', 'if !has_followup[i] {'),
    ('ignore_walk_edge', '((has_followup[i] && string_eq(other, id))',
     '((!has_followup[i] && string_eq(other, id))'),
    ('ignore_cleanup', '|| kept_reap_failed(reap_failed, has_place)) { return 6; }',
     ') { return 6; }'),
    ('wrong_cap', 'if followup_count >= followup_limit()', 'if followup_count > followup_limit()'),
)

spec = importlib.util.spec_from_file_location('common', HERE.parent / 'supervisor/common.py')
common = importlib.util.module_from_spec(spec)
spec.loader.exec_module(common)


def command(args, timeout=120):
    p = subprocess.run([str(a) for a in args], capture_output=True, text=True,
                       encoding='utf-8', timeout=timeout)
    if p.returncode:
        raise RuntimeError(f'{args[0]} exit {p.returncode}\n{p.stdout}{p.stderr}')
    return p.stdout


def generate(seed, count):
    cases = []

    def add(records=(), **changes):
        defaults = dict(records=records, item=0 if records else -1, reference='', earlier=None,
                        mode=0, status=1, applying=False, cleared=False, superseded=False,
                        candidates=[], outcome=0, applied='', count=None, release='', process=0)
        cases.append(dict(defaults, **changes))

    def row(id, retry=None, followup=None, attempt=None):
        return [id, retry, followup, attempt]

    add()
    for prefix in ('abcdefgh', 'éééééééé', '한글한글한글한글', '🚀🚀🚀🚀', 'abcde🚀x',
                   '🚀🚀🚀x', '🚀🚀🚀xyz'):
        a, b = row(prefix + 'a'), row(prefix + 'b')
        add([a], reference=' \t' + prefix + '\r\n')
        add([a, b], reference=prefix, spec={'resolved': -1})
        add([a, b, row(prefix), row(prefix)], reference=prefix, earlier=prefix, spec={'resolved': 2, 'earlier': 2})
        add([a], reference=prefix + 'a')
    for space in ('\u00a0', '\ufeff', '\u3000', '\u2028'):
        add([row('abcdefghZ')], reference=space + 'abcdefgh' + space, specResolve=-1, lairResolve=0)
        add([row(space + 'alpha' + space)], reference=space + 'alpha' + space, specResolve=0, lairResolve=-1)
    add([row('')], reference=' \v\f', earlier='')
    add([row('a', followup='c'), row('b', followup='a'), row('c', followup='b')], spec={'latest': 2, 'flags': [True, True, True]})
    add([row('a'), row('a', followup='a'), row('b', followup='a')], spec={'latest': 2, 'flags': [True, True, False]})
    add([row('same', 'missing', attempt=0), row('other', 'missing', attempt=3), row('same', 'different')], spec={'latest': 1, 'flags': [True, False, True]})
    add([row('negative', 'missing', attempt=-1), row('zero', 'missing', attempt=0)], spec={'latest': 1, 'flags': [True, False]})
    add([row('first', '', attempt=-1), row('second', '', attempt=4)], item=1, earlier='first')
    add([row('a'), row('b', 'a', attempt=2), row('c', 'a', attempt=3)], item=1, earlier='a')
    add([row('a', followup='a')], mode=2, status=0, superseded=True, count=3)
    add([row('a'), row('b', followup='a')], status=0, applying=True, superseded=True)
    changed = ['candidate', False, True, 1, False, False, True]
    reap = ['reap', True, True, 2, False, False, False]
    for mode in range(5):
        for status in range(7):
            for process in range(4):
                for count_value in (None, -1, 0, 1, 2, 3):
                    add([row('id')], mode=mode, status=status, process=process, count=count_value,
                        cleared=process == 2, release=' ' if count_value == 1 else '')
    for outcome in range(3):
        for candidates in ([], [changed], [reap], [changed, reap, changed],
                           [['blocked', False, True, 1, True, False, True]],
                           [['file-error', False, True, 1, False, True, True]],
                           [['reaped', True, False, 1, False, False, True]]):
            for applied in ('missing', 'candidate', 'reap'):
                add([row('id')], mode=3, outcome=outcome, candidates=candidates, applied=applied)

    rng = random.Random(seed)
    ids = ('', 'a', 'b', 'c', 'abcdefgh', 'abcdefghx', 'éééééééé', '🚀🚀🚀🚀', '🚀🚀🚀🚀X')
    for _ in range(count):
        records = [row(rng.choice(ids), rng.choice((*ids, None, None, 'missing')),
                       rng.choice((*ids, None, None, 'missing')), rng.choice((None, -1, 0, 1, 2, 4)))
                   for _ in range(rng.randrange(13))]
        candidates = [[rng.choice(ids), rng.choice((False, True)), rng.choice((False, True)),
                       rng.randrange(7), rng.choice((False, True)), rng.choice((False, True)),
                       rng.choice((False, True))] for _ in range(rng.randrange(6))]
        add(records, item=rng.randrange(len(records)) if records else -1,
            reference=rng.choice(('', ' ', '\\t')) + rng.choice(ids),
            earlier=rng.choice((*ids, None, 'missing')), mode=rng.randrange(5),
            status=rng.randrange(7), process=rng.randrange(4), release=rng.choice(('', '', 'released')),
            count=rng.choice((None, -3, 0, 1, 2, 4)), applying=rng.choice((False, True)),
            cleared=rng.choice((False, True)), superseded=rng.choice((False, True)),
            candidates=candidates, outcome=rng.randrange(3), applied=rng.choice(ids))
    return cases


def judge(work, args):
    copy = work / 'lair'
    for path in SOURCES:
        source = ((Path(args.lair_copy) / path).read_text(encoding='utf-8') if args.lair_copy
                  else command(['git', '-C', LAIR, 'show', f'{COMMIT}:{path}']))
        destination = copy / path
        destination.parent.mkdir(parents=True, exist_ok=True)
        destination.write_text(source, encoding='utf-8')
    cases = generate(args.seed, args.random)
    inputs = work / 'cases.json'
    inputs.write_text(json.dumps(cases), encoding='utf-8')
    rows = [line.split('\t', 1) for line in command(['node', HERE / 'judge.mjs', copy, inputs]).splitlines()]
    assert len(rows) == len(cases)
    path = work / 'cases.txt'
    path.write_text(''.join(wire + '\n' for _, wire in rows), encoding='utf-8')
    print(f'Lair {COMMIT}: {len(cases)} cases, exact source assertions passed')
    return cases, [want for want, _ in rows], path


def build(g, dest, backend=None, root=ROOT, hand_path=HAND):
    dest.mkdir()
    extra = []
    outimpl = ''
    solution = 'use hand as sol;'
    if backend:
        compiled = g.compile_pruv('rs', str(root), str(dest), backend,
                                  ['--manifest', str(root.with_name('pruv.json'))])
        if compiled['rc']:
            return None, compiled['errors'] or compiled['stderr']
        solution = f'#[path = {json.dumps(compiled["rs"], ensure_ascii=False)}]\nmod sol;'
        if compiled['ll']:
            extra, error = g.build_llvm_objects(compiled['ll'], 'followline', str(dest))
            if error:
                raise RuntimeError(error)
            outimpl = 'impl<T: Copy> Output<T> for sol::pruv_owned::PruvOwned<T> { fn values(&self) -> &[T] { self.as_slice() } }'
    harness = (HERE / 'harness.rs').read_text(encoding='utf-8')
    harness = (harness.replace('"@HAND@"', json.dumps(str(hand_path), ensure_ascii=False))
              .replace('@SOLUTION@', solution).replace('@OUTIMPL@', outimpl))
    main = dest / 'main.rs'
    main.write_text(harness, encoding='utf-8')
    exe = dest / 'runner'
    command([g.RUSTC, '-O', '--edition', '2021', main, '-o', exe, *extra])
    return exe, None


def compare(exe, judged, label, lanes):
    cases, expected, path = judged
    rows = [line.split('\t') for line in command([exe, 'cases', path]).splitlines()]
    assert len(rows) == len(cases)
    differences = 0
    for case, want, row in zip(cases, expected, rows):
        assert len(row) == 2
        for lane in lanes:
            if row[lane] != want:
                differences += 1
                if differences <= 3:
                    print(f'{label} {"hand" if lane == 0 else "Pruv"} {case}: expected {want}, got {row[lane]}')
    print(f'{label}: {len(cases)} cases, {differences} differences')
    return differences


def mutants(g, work, judged):
    source = ROOT.read_text(encoding='utf-8')
    survivors = 0
    for name, original, replacement in MUTANTS:
        assert source.count(original) == 1, name
        dest = work / name
        dest.mkdir()
        root = dest / 'root.pruv'
        root.write_text(source.replace(original, replacement), encoding='utf-8')
        (dest / 'pruv.json').write_bytes(MANIFEST.read_bytes())
        exe, error = build(g, dest / 'build', 'rust', root)
        if error:
            verified_rejection = isinstance(error, list) and any(
                item.get('stage') in ('proof', 'verify') for item in error)
            print(f'{name}: {"killed by verifier" if verified_rejection else "build failed"} {error}')
            survivors += not verified_rejection
        else:
            detected = compare(exe, judged, name, (1,))
            print(f'{name}: {"killed by cases" if detected else "SURVIVED"}')
            survivors += not detected
    return survivors


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--lair-copy', help=f'folder holding the three pinned src files from {COMMIT}')
    parser.add_argument('--only', choices=('cases', 'hand', 'mutants', 'perf'))
    parser.add_argument('--smoke', action='store_const', const='perf', dest='only',
                        help='run only performance smoke cells')
    parser.add_argument('--seed', type=int, default=1)
    parser.add_argument('--random', type=int, default=4000)
    parser.add_argument('--rounds', type=int, default=3)
    args = parser.parse_args()
    if args.rounds < 1 or args.random < 0:
        parser.error('rounds must be positive and random must be non-negative')

    names = r'^(?:pub )?fn (\w+)'
    assert re.findall(names, ROOT.read_text(), re.M) == re.findall(names, HAND.read_text(), re.M)
    with TemporaryDirectory(prefix='.followline-', dir=HERE) as directory:
        work = Path(directory)
        if args.only == 'hand':
            spec = importlib.util.spec_from_file_location('g2', HERE.parents[1] / 'g2/run.py')
            g = importlib.util.module_from_spec(spec)
            spec.loader.exec_module(g)
            os.environ['TMPDIR'] = str(work)
        else:
            g, _ = common.configure(work)
        judged = judge(work, args) if args.only != 'perf' else None
        failed = False
        if args.only in (None, 'hand', 'cases'):
            hand, _ = build(g, work / 'hand')
            failed |= bool(compare(hand, judged, 'hand/Node', (0,)))
        if args.only == 'hand':
            return failed

        rust_baseline = False
        for _, backend in common.PAIRS:
            if args.only == 'mutants' and backend != 'rust':
                continue
            try:
                exe, error = build(g, work / backend, backend)
                if error:
                    print(f'rs/{backend}: compile/verify failed: {error}')
                    failed = True
                    continue
                rust_baseline |= backend == 'rust'
                if args.only in (None, 'cases'):
                    failed |= bool(compare(exe, judged, f'rs/{backend}', (0, 1)))
                if args.only in (None, 'perf'):
                    print(f'rs/{backend}\n' + command([exe, 'perf', args.rounds]), end='')
            except (RuntimeError, OSError, subprocess.TimeoutExpired) as e:
                print(f'rs/{backend}: {e}')
                failed = True
        if args.only in (None, 'mutants'):
            if rust_baseline:
                failed |= bool(mutants(g, work, judged))
            else:
                print('Pruv mutants skipped: rs/rust baseline did not build')
        return failed


if __name__ == '__main__':
    try:
        sys.exit(main())
    except (RuntimeError, OSError, subprocess.TimeoutExpired) as e:
        sys.exit(str(e))
