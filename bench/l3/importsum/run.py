"""Compare importsum against the pinned Lair oracle and run performance smoke cells."""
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
SOURCES = ('src/logic/import-summary.ts', 'src/logic/records.ts', 'src/shared/contracts.ts')
ROOT = HERE / 'root.pruv'
MANIFEST = HERE / 'pruv.json'
HAND = HERE / 'hand/importsum.rs'
ENGINES = ('codex', 'claude', 'agy', 'grok', 'opencode', 'kiro', 'qwen', 'gemini', 'copilot', 'cursor')
ACCOUNTS = (None, '', 'home', 'work', '계정', 'é', 'e\u0301', 'a:b', '🚀')
SOURCES_TEXT = ('', 'home', 'work', '계정', '🚀', ':', 'x:', 'x:home', 'x:a:b',
                '한:계정', 'x:🚀', 'x:e\u0301', 'x::home', 'a:b:home')
TEXTS = (None, '', ' \t\r\n', '\u00a0\ufeff', '\u200b', ' 요약 ', '🚀')
MUTANTS = (
    ('source_separator', 'if source[i] == 58 {', 'if source[i] == 59 {'),
    ('default_account', 'return "home";', 'return "";'),
    ('discarded_summary', 'if has_summary[i] && !discarded[i] {', 'if has_summary[i] {'),
    ('first_slot_only', 'while i < len(thread_slots)',
     'while i < len(thread_slots) && i == 0'),
    ('ignore_account_presence', 'conf_engine[i] == engine && conf_has_account[i] == has_account',
     'conf_engine[i] == engine'),
    ('ignore_text', 'rows.status[i] == 1 && rows.has_text[i] {', 'rows.status[i] == 1 {'),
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

    def add(p, **changes):
        cases.append(dict({'p': p, 'external': True, 'turns': [False, True], 'from': 0,
                           'to': 1, 'source': 'x:home', 'account': None,
                           'slots': [], 'records': [], 'missing': False}, **changes))

    for source in SOURCES_TEXT:
        for account in ACCOUNTS:
            for external, turns, engine in ((False, [True], 1), (True, [], 1),
                                            (True, [0, 'imported'], 1), (True, [True], 0)):
                add('I', **{'from': engine}, external=external, turns=turns, source=source, account=account)

    for p in 'RSC':
        add(p, missing=True)
        add(p)
        for account in ACCOUNTS:
            slot = 'claude:' + account if account else 'claude'
            for status in range(3):
                for has, discarded in ((False, False), (True, True), (True, False)):
                    for text in TEXTS:
                        first = [True, False, 1, '요약', [[1, account]]]
                        last = [has, discarded, status, text, [[0, account], [1, 'other'], [1, account]]]
                        add(p, account=account, records=[first, last])
            for candidate in ACCOUNTS:
                add(p, account=account, records=[[True, False, 1, '요약', [[1, candidate]]]])
            if p == 'S':
                for value in (None, False, 0, '', 'bound', {}):
                    add(p, account=account, slots=[[slot, value]], records=[[True, False, 1, '요약', []]])
                for keys in (['other', slot], [slot + '!'], ['x' + slot[1:]]):
                    add(p, account=account, slots=[[key, True] for key in keys],
                        records=[[True, False, 1, '요약', []]])
                add(p, account=account, **{'from': 1}, source='x:' + (account if account is not None else 'home'))
        add(p, records=[[False, False, 1, '요약', []], [True, True, 1, '요약', [[1, None]]]])
        add(p, records=[[True, False, 1, '요약', []], [True, False, 1, '요약', [[1, None]]],
                        [True, False, 1, '요약', []]])

    rng = random.Random(seed)
    for _ in range(count):
        p = rng.choice('IRSC')
        account = rng.choice(ACCOUNTS)
        target = rng.randrange(len(ENGINES))
        engine = rng.choice((target, rng.randrange(len(ENGINES))))
        records = []
        for _ in range(rng.randrange(12)):
            confirmations = [[rng.choice((target, rng.randrange(len(ENGINES)))),
                              rng.choice((account, rng.choice(ACCOUNTS)))]
                             for _ in range(rng.randrange(5))]
            records.append([rng.random() < .8, rng.random() < .25, rng.randrange(3),
                            rng.choice(TEXTS), confirmations])
        slot = ENGINES[target] + (':' + account if account else '')
        slots = [[slot, rng.choice((False, '', 'bound', {}))]] if rng.random() < .4 else []
        add(p, account=account, to=target, external=rng.random() < .9,
            turns=rng.choice(([], [False], [True], [0, 'imported'])), records=records, slots=slots,
            **{'from': engine}, source=rng.choice(SOURCES_TEXT + ('x:' + (account or ''),)))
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


def build(g, dest, backend=None, root=ROOT):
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
            extra, error = g.build_llvm_objects(compiled['ll'], 'importsum', str(dest))
            if error:
                raise RuntimeError(error)
            outimpl = 'impl Codes for sol::pruv_owned::PruvOwned<i64> { fn codes(&self) -> &[i64] { self.as_slice() } }'
    harness = (HERE / 'harness.rs').read_text(encoding='utf-8')
    harness = (harness.replace('"@HAND@"', json.dumps(str(HAND), ensure_ascii=False))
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
    with TemporaryDirectory(prefix='.importsum-', dir=HERE) as directory:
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
                print('mutants skipped: rs/rust baseline did not build')
        return failed


if __name__ == '__main__':
    try:
        sys.exit(main())
    except (RuntimeError, OSError, subprocess.TimeoutExpired) as e:
        sys.exit(str(e))
