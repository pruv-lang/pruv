"""Compare the pinned TypeScript, hand Rust, and both Pruv backends."""
import argparse
from collections import Counter
import importlib.util
import json
import os
from pathlib import Path
import random
import shutil
import statistics
import subprocess
import sys
import tempfile

sys.dont_write_bytecode = True
HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
sys.path.insert(0, str(REPO / 'tests'))
import llvm_lto  # noqa: E402
ROOT = HERE / 'root.pruv'
LAIR = Path(os.environ.get('LAIR_REPO', str(Path.home() / 'Projects/lair')))
COMMIT = 'dc75b4738'
SOURCES = ('src/renderer/schedule-panel.ts', 'src/shared/schedules.ts')
MUTANTS = [
    ('control_tab', [('byte < 32 && byte != 9', 'byte < 32')]),
    ('utf16_count', [('if utf16 && byte >= 240', 'if false && byte >= 240')]),
    ('reuse_until', [(' && string_eq(draft.saved_time, draft.stop_time)', '')]),
    ('strip_author', [('if authors && b[start] == 64', 'if false && b[start] == 64')]),
    ('tier_needs_account', [('if !any && unset {', 'if unset {')]),
    ('once_skips_precheck', [('if !draft.check_locked && !github {', 'if !draft.check_locked && !github && !once {')]),
    ('any_before_stop', [
        ('    if any && same { return Err(DraftError::EngineAnySameChat); }\n', ''),
        ('    let mut max_runs: Option<i64> = None;\n',
         '    let early: bool = match chat { ChatPick::New => false, ChatPick::Nothing => false, _ => true };\n'
         '    if any && early { return Err(DraftError::EngineAnySameChat); }\n'
         '    let mut max_runs: Option<i64> = None;\n'),
    ]),
    ('saved_account_ignored', [('    if draft.saved_fixed_account { return AccountOut::Saved; }\n', '')]),
    ('fallback_clear_unsaved', [('if draft.saved_fallback { FallbackOut::Clear } else { FallbackOut::Omit }',
                                 'FallbackOut::Clear')]),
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


TASK = ['n', '/', False, 5, 'D', 'T', 0, '60', True, '', 0, False, 'echo ok']
AI = ['n', 'p', '/', 2, True, 0, 'label', 'D', 'T', 0, False, 0, 1, False, 0, 'echo ok', True, True,
      'main', True, '', '', '', False, 'D', 'T', '', 'new', '', 0, 0, False, 0]
# AI columns by name.
NAME, PROMPT, PROJECT, KIND, GIT, EVENT, LABELS, DATE, TIME, MINUTE, PROBLEM, TIER, ACCOUNT, LOCKED, STATE, \
    PRECHECK, ATTACH, EDITING, BRANCH, DRAFTS, MAX, STOP_DATE, STOP_TIME, SAVED_UNTIL, SAVED_DATE, SAVED_TIME, \
    WHEN, CHAT, MISSING, FALLBACK, SAVED_ACCOUNT, SAVED_ANY, SAVED_FALLBACK = range(33)
CHATS = [('new', ''), ('none', ''), ('missing', 'id'), ('missing', ''), ('s:x', ''), ('same', ''), ('s:', '')]


def row(op, base, changes):
    values = base.copy()
    for i, value in changes:
        values[i] = value
    # The saved-schedule facts only exist while a saved schedule is edited.
    if op == 'A' and (values[SAVED_ACCOUNT] or values[SAVED_ANY] or values[SAVED_FALLBACK]):
        values[EDITING] = True
    return (op, *values)


def generate(seed, count):
    space = '\t\n\v\f\r   ' + ''.join(map(chr, range(0x2000, 0x200b)))
    space += '    　﻿'
    long_digits = '9' * 400
    leading_zeroes = '0' * 400
    text = ['', ' ', '한', '🦀', '@', '@@', 'a', '@a', '\u0085', '᠎', '​', '\x00', space]
    cases = [(op, value) for op in ('S', 'U') for value in
             ['', 'a', ',', '@, @a, a, @a, @', ',﻿한,한 ,🦀, ​,'] +
             [w + 'a' + w + ',a,' + w for w in space]]
    cases += [('C', chat, missing) for chat in ('', 'new', 'none', 'missing', 's:', 's:🦀', 'S:x', 'same')
              for missing in ('', ' ', 'id')]
    cases += [('T', kind, date, time, minute) for kind in range(5)
              for date in ('', ' ', 'D') for time in ('', ' ', 'T')
              for minute in (-2, None, -1, 0, 59, 60, 2**63 - 1)]

    def add(op, base, changes):
        cases.append(row(op, base, changes))

    def vary(op, base, columns):
        add(op, base, [])
        for i, values in columns.items():
            for value in values:
                add(op, base, [(i, value)])

    controls = [chr(c) for c in range(32)] + [chr(c) for c in range(127, 161)] + [' ', ' ']
    commands = ['', space, space + 'a' + space, 'x' * 1999, 'x' * 2000, 'x' * 2001,
                '🦀' * 1000, '🦀' * 1000 + 'x', '한' * 2000, '한' * 2001] + [
                    'a' + c + 'b' for c in controls]
    every = ['', '0', '1', '86400', '86401', leading_zeroes + '1', long_digits, '+1', '1.0', '１', '1\n2']
    timeout = ['', space, '0', '1', '3600', '3601', leading_zeroes + '3600', long_digits, '0x10']
    vary('K', TASK, {0: ['', space], 1: [''], 3: range(6), 7: every, 9: timeout,
                     10: [1, 2], 12: commands})
    for kind in range(6):
        add('K', TASK, [(3, kind), (4, ''), (5, ''), (6, None), (7, 'bad')])
        add('K', TASK, [(2, True), (3, kind), (4, ''), (5, ''), (6, None), (7, 'bad')])
    for changes in [[(10, 1), (11, True)], [(8, False), (9, 'bad')],
                    [(7, 'bad'), (9, 'bad'), (10, 1)], [(9, 'bad'), (10, 2)],
                    [(10, 2), (12, '')], [(12, 'x' * 2001 + '\x00')]]:
        add('K', TASK, changes)

    vary('A', AI, {NAME: ['', space], PROMPT: ['', space], PROJECT: [''], KIND: range(6), PROBLEM: [True],
                   ACCOUNT: [0, 2, 3], LOCKED: [True], STATE: [1, 2], PRECHECK: commands,
                   MAX: [space, '0', '1', '999', '1000', leading_zeroes + '999', long_digits],
                   STOP_DATE: ['D'], STOP_TIME: ['T'],
                   WHEN: ['🦀' * 499, '🦀' * 500, '🦀' * 501, 'é' * 251]})
    for kind in range(6):
        for event in range(3):
            for labels in (',,,', 'a, a, b'):
                add('A', AI, [(KIND, kind), (EVENT, event), (LABELS, labels)])
        add('A', AI, [(KIND, kind), (STATE, 2), (MAX, 'bad')])
    for changes in [[(KIND, 5), (GIT, False), (EVENT, 2), (LABELS, ''), (PROBLEM, True)],
                    [(PROBLEM, True), (ACCOUNT, 0), (STATE, 1)], [(ACCOUNT, 0), (STATE, 2)],
                    [(LOCKED, True), (STATE, 2)], [(STATE, 2), (MAX, 'bad')],
                    [(PRECHECK, ''), (EDITING, False)], [(PRECHECK, space)],
                    [(PRECHECK, 'a\n' + 'x' * 2000)], [(MAX, 'bad'), (STOP_DATE, 'D'), (WHEN, 'x' * 501)],
                    [(STOP_DATE, 'D'), (WHEN, 'x' * 501)], [(STOP_DATE, 'D'), (STOP_TIME, 'T'), (SAVED_UNTIL, True)],
                    [(STOP_DATE, 'D'), (STOP_TIME, 'T'), (SAVED_UNTIL, True), (SAVED_TIME, 'different')],
                    [(STOP_DATE, 'D'), (STOP_TIME, 'T'), (SAVED_UNTIL, True), (SAVED_DATE, 'different')]]:
        add('A', AI, changes)

    # Every tier x account x chat x saved schedule x fallback.
    saved = [[], [(SAVED_ACCOUNT, 1)], [(SAVED_ACCOUNT, 2)], [(SAVED_ANY, True)], [(SAVED_FALLBACK, 1)]]
    for tier in range(4):
        for account in range(4):
            for chat, missing in CHATS:
                for facts in saved:
                    for fallback in range(3):
                        add('A', AI, [(TIER, tier), (ACCOUNT, account), (CHAT, chat), (MISSING, missing),
                                      (FALLBACK, fallback), *facts])
    # A one-time schedule now carries the precheck.
    for precheck in ['echo ok', '', ' ', 'a\rb', 'a\nb', 'x' * 2000, 'x' * 2001, '🦀' * 1000, '🦀' * 1000 + 'x']:
        for editing in (False, True):
            for state in range(3):
                for locked in (False, True):
                    add('A', AI, [(KIND, 0), (PRECHECK, precheck), (EDITING, editing), (STATE, state),
                                  (LOCKED, locked)])
    # A tier with a same chat comes after every earlier error.
    for early in [[(NAME, '')], [(PROMPT, '')], [(PROJECT, '')], [(TIME, '')], [(PROBLEM, True)],
                  [(STATE, 1)], [(MAX, 'bad')], [(STOP_DATE, 'D')], [(WHEN, 'x' * 501)], []]:
        add('A', AI, [(TIER, 1), (CHAT, 'same'), *early])

    # Fixed cases (LMAPWXWY-T1): odd characters in every text field, empty lists.
    before = len(cases)
    odd = [chr(c) for c in range(32)] + ['"', '\\', ' ', ' ', '﻿']
    for c in odd:
        for value in (c, c + 'a', 'a' + c, 'a' + c + 'b'):
            add('A', AI, [(NAME, value)])
            add('A', AI, [(PROMPT, value)])
            add('A', AI, [(PRECHECK, value)])
            add('A', AI, [(WHEN, value)])
            add('A', AI, [(KIND, 5), (EVENT, 2), (LABELS, value)])
            add('K', TASK, [(0, value)])
            add('K', TASK, [(12, value)])
            cases.append(('S', value + ',' + value))
            cases.append(('U', '@' + value + ',' + value))
    for value in ('', ',', ',,,', '@', '@,@', ' @ , @ '):
        cases.extend([('S', value), ('U', value)])
        add('A', AI, [(KIND, 5), (EVENT, 2), (LABELS, value)])
    fixed = len(cases) - before

    r = random.Random(seed)
    task_values = {0: text, 1: text, 2: [False, True], 3: range(6), 4: text, 5: text,
                   6: [None, 0, 59, 60], 7: every, 8: [False, True], 9: timeout,
                   10: range(3), 11: [False, True], 12: commands}
    ai_values = {i: text if isinstance(v, str) else [False, True] if isinstance(v, bool)
                 else range(3) for i, v in enumerate(AI)}
    ai_values.update({KIND: range(6), LABELS: ['', ' , ', ' x, x, y'], MINUTE: [None, 0, 59, 60],
                      TIER: range(4), ACCOUNT: range(4), PRECHECK: commands, MAX: ['0', '1', '999', long_digits],
                      WHEN: text + ['🦀' * 501], CHAT: [c for c, _ in CHATS] + text, MISSING: ['', 'id'],
                      SAVED_ACCOUNT: range(4)})
    for _ in range(count):
        items = ','.join(r.choices(text, k=r.randrange(30)))
        cases.extend([('S', items), ('U', items), ('C', r.choice(text + ['s:한', 'missing']), r.choice(text)),
                      ('T', r.randrange(5), r.choice(text), r.choice(text), r.randrange(-2, 62))])
        for op, base, choices in [('K', TASK, task_values), ('A', AI, ai_values)]:
            add(op, base, [(i, r.choice(choices[i])) for i in r.sample(list(choices), r.randrange(1, 6))])
    return cases, fixed


def words(case):
    op, *args = case
    return ' '.join([op, *('x' + v.encode().hex() if isinstance(v, str) else '-' if v is None else str(int(v))
                           for v in args)])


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
        clang = os.environ.get('PRUV_CLANG') or shutil.which('clang') or 'clang'
        extra = llvm_lto.bench_link_args(clang, built['ll'], REPO / 'pruvc/runtime.c', 'gen', rustc=g.RUSTC)
    return rust_runner(g.RUSTC, out, built['rs'], extra), None


def measure(exe, lane, rounds):
    """One lane in its own process: ({cell: (ns, allocs, peak heap)}, max RSS in bytes)."""
    child = ('import resource,subprocess,sys; c=subprocess.run(sys.argv[1:]); '
             'print(resource.getrusage(resource.RUSAGE_CHILDREN).ru_maxrss, file=sys.stderr); sys.exit(c.returncode)')
    done = subprocess.run([sys.executable, '-c', child, str(exe), 'perf', lane, str(rounds)],
                          capture_output=True, text=True, timeout=600, check=True)
    cells = {}
    for line in done.stdout.splitlines():
        _, cell, ns, allocs, peak = line.split()
        cells[cell] = (int(ns), int(allocs), int(peak))
    rss = int(done.stderr.split()[-1]) * (1 if sys.platform == 'darwin' else 1024)
    return cells, rss


def perf(exe, backend, rounds, repeats):
    runs = {'hand': [], 'pruv': []}
    for k in range(repeats):
        for lane in (('hand', 'pruv') if k % 2 == 0 else ('pruv', 'hand')):
            runs[lane].append(measure(exe, lane, rounds))
    for cell in runs['hand'][0][0]:
        hand, pruv = (statistics.median(cells[cell][0] for cells, _ in runs[lane]) for lane in ('hand', 'pruv'))
        ratios = [p[0][cell][0] / h[0][cell][0] for h, p in zip(runs['hand'], runs['pruv'])]
        memory = [runs[lane][0][0][cell][1:] for lane in ('hand', 'pruv')]
        print(f'smoke only | rs/{backend} {cell} median ns: hand {hand:g}, Pruv {pruv:g}, ratio {pruv / hand:.3f} '
              f'(per run {min(ratios):.3f}-{max(ratios):.3f}); allocs, peak heap hand {memory[0]}, Pruv {memory[1]}')
    rss = [statistics.median(r for _, r in runs[lane]) for lane in ('hand', 'pruv')]
    print(f'smoke only | rs/{backend} max RSS hand {rss[0]:.0f}, Pruv {rss[1]:.0f}, ratio {rss[1] / rss[0]:.3f}')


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
    ap.add_argument('--rounds', type=int, default=15)
    ap.add_argument('--repeats', type=int, default=5, help='alternating hand / Pruv processes per back end')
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
        cases, fixed = generate(args.seed, args.random)
        (WORK / 'cases.json').write_text(json.dumps(cases))
        (WORK / 'cases.txt').write_text(''.join(words(c) + '\n' for c in cases))
        expected = execute(['node', HERE / 'judge.mjs', lair_copy(args.lair_copy),
                            WORK / 'cases.json']).splitlines()
        if len(expected) != len(cases):
            raise RuntimeError(f'Expected {len(cases)} judge results, received {len(expected)}')
        rustc = shutil.which('rustc') or Path.home() / '.cargo/bin/rustc'
        exe = rust_runner(rustc, WORK / 'hand')
        diffs = check(exe, expected)
        print(f'hand: {len(cases)} cases ({fixed} fixed odd-text cases) {dict(Counter(c[0] for c in cases))}, {len(diffs)} differences {diffs[:5]}', flush=True)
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
                perf(exe, backend, args.rounds, args.repeats)
            if backend == 'rust' and args.only in (None, 'mutants'):
                source = ROOT.read_text()
                for name, edits in MUTANTS:
                    changed = source
                    for old, new in edits:
                        if changed.count(old) != 1:
                            raise RuntimeError(f'Expected one edit site for {name}')
                        changed = changed.replace(old, new)
                    out = WORK / f'mut_{name}'
                    root = variant(out, changed)
                    exe, error = build(g, backend, out, root)
                    if error:
                        killed = isinstance(error, list) and all(
                            e.get('stage') == 'verify' and e.get('code') not in ('verify_unknown', 'verify_resource_limit', 'verify_timeout') for e in error)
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
