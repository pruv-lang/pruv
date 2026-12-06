"""Compare the pinned TypeScript, hand Rust, and both Pruv backends."""
import argparse
from collections import Counter
import importlib.util
import json
import os
from pathlib import Path
import random
import shutil
import subprocess
import sys
import tempfile

sys.dont_write_bytecode = True
HERE = Path(__file__).resolve().parent
ROOT = HERE / 'root.pruv'
LAIR = Path('/Users/spica4345/Projects/lair')
COMMIT = '8bd72631'
SOURCES = ('src/renderer/schedule-panel.ts', 'src/shared/schedules.ts')
MUTANTS = [
    ('control_tab', 'byte < 32 && byte != 9', 'byte < 32'),
    ('utf16_count', 'if utf16 && byte >= 240', 'if false && byte >= 240'),
    ('reuse_until', ' && string_eq(saved_time, stop_time)', ''),
    ('strip_author', 'if authors && b[start] == 64', 'if false && b[start] == 64'),
]

spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
common = importlib.util.module_from_spec(spec)
spec.loader.exec_module(common)


def execute(cmd):
    p = subprocess.run([str(a) for a in cmd], text=True, capture_output=True, timeout=600)
    if p.returncode:
        raise RuntimeError(f'{cmd[0]} exited {p.returncode}\n{p.stderr or p.stdout[-2000:]}')
    return p.stdout


def lair_copy(directory):
    if directory:
        return directory.resolve()
    dst = WORK / 'lair'
    for path in SOURCES:
        target = dst / path
        target.parent.mkdir(parents=True, exist_ok=True)
        target.write_text(execute(['git', '-C', LAIR, 'show', f'{COMMIT}:{path}']))
    return dst


def generate(seed, count):
    task = ['n', '/', False, 5, 'D', 'T', 0, '60', True, '', 0, False, 'echo ok']
    ai = ['n', 'p', '/', 2, True, 0, 'label', 'D', 'T', 0, False, False, False, 0,
          'echo ok', True, True, 'main', True, '', '', '', False, 'D', 'T', '']
    space = '\t\n\v\f\r \u00a0\u1680' + ''.join(map(chr, range(0x2000, 0x200b)))
    space += '\u2028\u2029\u202f\u205f\u3000\ufeff'
    long_digits = '9' * 400
    leading_zeroes = '0' * 400
    text = ['', ' ', '한', '🦀', '@', '@@', 'a', '@a', '\u0085', '\u180e', '\u200b', '\x00', space]
    cases = [(op, value) for op in ('S', 'U') for value in
             ['', 'a', ',', '@, @a, a, @a, @', ',\ufeff한,한 ,🦀, \u200b,'] +
             [w + 'a' + w + ',a,' + w for w in space]]
    cases += [('C', chat, missing) for chat in ('', 'new', 'none', 'missing', 's:', 's:🦀', 'S:x', 'same')
              for missing in ('', ' ', 'id')]
    cases += [('T', kind, date, time, minute) for kind in range(5)
              for date in ('', ' ', 'D') for time in ('', ' ', 'T')
              for minute in (-2, -1, 0, 59, 60, 2**63 - 1)]

    def add(op, base, changes):
        row = base.copy()
        for i, value in changes:
            row[i] = value
        cases.append((op, *row))

    def vary(op, base, columns):
        add(op, base, [])
        for i, values in columns.items():
            for value in values:
                add(op, base, [(i, value)])

    controls = [chr(c) for c in range(32)] + [chr(c) for c in range(127, 161)] + ['\u2028', '\u2029']
    commands = ['', space, space + 'a' + space, 'x' * 1999, 'x' * 2000, 'x' * 2001,
                '🦀' * 1000, '🦀' * 1000 + 'x', '한' * 2000, '한' * 2001] + [
                    'a' + c + 'b' for c in controls]
    every = ['', '0', '1', '86400', '86401', leading_zeroes + '1', long_digits, '+1', '1.0', '１', '1\n2']
    timeout = ['', space, '0', '1', '3600', '3601', leading_zeroes + '3600', long_digits, '0x10']
    vary('K', task, {0: ['', space], 1: [''], 3: range(6), 7: every, 9: timeout,
                     10: [1, 2], 12: commands})
    for kind in range(6):
        add('K', task, [(3, kind), (4, ''), (5, ''), (6, -1), (7, 'bad')])
        add('K', task, [(2, True), (3, kind), (4, ''), (5, ''), (6, -1), (7, 'bad')])
    for changes in [[(10, 1), (11, True)], [(8, False), (9, 'bad')],
                    [(7, 'bad'), (9, 'bad'), (10, 1)], [(9, 'bad'), (10, 2)],
                    [(10, 2), (12, '')], [(12, 'x' * 2001 + '\x00')]]:
        add('K', task, changes)

    vary('A', ai, {0: ['', space], 1: ['', space], 2: [''], 3: range(6),
                    10: [True], 11: [True], 12: [True], 13: [1, 2], 14: commands,
                    19: [space, '0', '1', '999', '1000', leading_zeroes + '999', long_digits],
                    20: ['D'], 21: ['T'],
                    25: ['🦀' * 499, '🦀' * 500, '🦀' * 501, 'e\u0301' * 251]})
    for kind in range(6):
        for event in range(3):
            for labels in (',,,', 'a, a, b'):
                add('A', ai, [(3, kind), (5, event), (6, labels)])
        add('A', ai, [(3, kind), (13, 2), (19, 'bad')])
    for changes in [[(3, 5), (4, False), (5, 2), (6, ''), (10, True)],
                    [(10, True), (11, True), (13, 1)], [(11, True), (13, 2)],
                    [(12, True), (13, 2)], [(13, 2), (19, 'bad')],
                    [(14, ''), (16, False)], [(14, space)],
                    [(14, 'a\n' + 'x' * 2000)], [(19, 'bad'), (20, 'D'), (25, 'x' * 501)],
                    [(20, 'D'), (25, 'x' * 501)], [(20, 'D'), (21, 'T'), (22, True)],
                    [(20, 'D'), (21, 'T'), (22, True), (24, 'different')],
                    [(20, 'D'), (21, 'T'), (22, True), (23, 'different')]]:
        add('A', ai, changes)

    r = random.Random(seed)
    task_values = {0: text, 1: text, 2: [False, True], 3: range(6), 4: text, 5: text,
                   6: [-1, 0, 59, 60], 7: every, 8: [False, True], 9: timeout,
                   10: range(3), 11: [False, True], 12: commands}
    ai_values = {i: text if isinstance(v, str) else [False, True] if isinstance(v, bool)
                 else range(3) for i, v in enumerate(ai)}
    ai_values.update({3: range(6), 6: ['', ' , ', ' x, x, y'], 9: [-1, 0, 59, 60],
                      14: commands, 19: ['0', '1', '999', long_digits], 25: text + ['🦀' * 501]})
    for _ in range(count):
        items = ','.join(r.choices(text, k=r.randrange(30)))
        cases.extend([('S', items), ('U', items), ('C', r.choice(text + ['s:한', 'missing']), r.choice(text)),
                      ('T', r.randrange(5), r.choice(text), r.choice(text), r.randrange(-2, 62))])
        for op, base, choices in [('K', task, task_values), ('A', ai, ai_values)]:
            add(op, base, [(i, r.choice(choices[i])) for i in r.sample(list(choices), r.randrange(1, 6))])
    return cases


def words(case):
    op, *args = case
    return ' '.join([op, *('x' + v.encode().hex() if isinstance(v, str) else str(int(v)) for v in args)])


def rust_runner(rustc, out, compiled=None, extra=()):
    out.mkdir(exist_ok=True)
    source = (HERE / 'harness.rs').read_text().replace('@HAND@', str(HERE / 'hand/scheduledraft.rs'))
    flags = []
    if compiled:
        source = source.replace('@SOL@', str(compiled))
        flags += ['--cfg', 'pruv']
    main = out / 'main.rs'
    main.write_text(source)
    exe = out / 'runner'
    execute([rustc, '-O', '--edition', '2021', *flags, main, '-o', exe, *extra])
    return exe


def compile_root(g, backend, out, root):
    out.mkdir(exist_ok=True)
    return g.compile_pruv('rs', str(root), str(out), backend,
                          ['--manifest', str(root.with_name('pruv.json'))])


def variant(out, source):
    out.mkdir(exist_ok=True)
    root = out / 'root.pruv'
    root.write_text(source)
    shutil.copyfile(HERE / 'pruv.json', out / 'pruv.json')
    return root


def build(g, backend, out, root=ROOT):
    built = compile_root(g, backend, out, root)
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
    ap.add_argument('--lair-copy', type=Path, help=f'Folder containing the pinned source tree at {COMMIT}')
    ap.add_argument('--rounds', type=int, default=5)
    ap.add_argument('--random', type=int, default=1000)
    ap.add_argument('--seed', type=int, default=1)
    ap.add_argument('--hand-only', action='store_true', help='Only compare hand Rust to Node')
    args = ap.parse_args()
    if args.rounds < 1 or args.random < 0:
        ap.error('Use positive rounds and nonnegative random count')
    if args.hand_only and args.only not in (None, 'cases'):
        ap.error('--hand-only supports cases')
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
        rustc = shutil.which('rustc') or Path.home() / '.cargo/bin/rustc'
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
                    if error:
                        killed = isinstance(error, list) and all(
                            e.get('stage') == 'verify' and e.get('code') != 'verify_unknown' for e in error)
                        print(f'{name}: {"killed by verifier" if killed else "build failed"} {error}')
                    else:
                        diffs = check(exe, expected, pruv=True, mutant=True)
                        killed = bool(diffs)
                        print(f'{name}: {"killed by judge" if killed else "SURVIVED"} ({len(diffs)} differences)')
                    failed |= not killed
        except RuntimeError as exc:
            failed = True
            print(f'rs/{backend}: {exc}', file=sys.stderr, flush=True)
    return int(failed)


if __name__ == '__main__':
    with tempfile.TemporaryDirectory(prefix='run-', dir=HERE) as temporary:
        WORK = Path(temporary)
        status = main()
    sys.exit(status)
