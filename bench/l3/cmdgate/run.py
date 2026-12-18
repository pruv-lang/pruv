"""Compare the pinned Lair command gates and engine labels with hand Rust and both Pruv backends."""
import argparse
from collections import Counter
import importlib.util
import json
import os
from pathlib import Path
import random
import re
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
SOURCES = ('src/shared/commands.ts', 'src/shared/contracts.ts', 'src/logic/engines.ts',
           'src/renderer/command-handlers.ts', 'src/renderer/engine-label.ts')
MUTANTS = [
    ('web_gate', [('if web && !command_web(i)', 'if !web && !command_web(i)')]),
    # its contract is dropped too: with it the solver gives up on one return path, so only the judge decides
    ('board_gate', [('  ensures (!web && (i == 104 || i == 105 || i == 106)) ==> !result\n', ''),
                    ('if !web && (i == 104 || i == 105 || i == 106)', 'if !web && (i == 105 || i == 106)')]),
    ('guest_gate', [('if remote && command_guest_hidden(i)', 'if !remote && command_guest_hidden(i)')]),
    ('main_gate', [('if command_runs(i) == Runs::Main', 'if command_runs(i) == Runs::Screen')]),
    ('other_menu', [('menu_command_ids(other_mode);', 'menu_command_ids(mode);')]),
    ('short_walk', [('while i < command_count()', 'while i < command_count() - 1')]),
    ('workspace_group', [(' || group == Group::Project', '')]),
    ('workspace_list', [('i == 113 || i == 122 || i == 123;', 'i == 113 || i == 123;')]),
    ('none_label', [('return Some(EngineName::Empty);', 'return None;')]),
    ('busy_wait', [('job.phase == Phase::Waiting);', 'job.phase == Phase::Checking);')]),
    ('pane_set_not_web', [('return web[i];', 'return web[i] && !(i >= 82 && i <= 90);')]),
    ('pane_sets_menu_dropped', [('82, 83, 84, 85, 86, 87, 88, 89, 90', '-1, -1, -1, -1, -1, -1, -1, -1, -1')]),
    ('login_ignores_remote', [('return LoginLabel::Remote;', 'return LoginLabel::Local;')]),
    ('checking_is_waiting', [('job.phase == Phase::Waiting);',
                              '(job.phase == Phase::Waiting || job.phase == Phase::Checking));')]),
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


INHERITED = ('toString', '__proto__', 'constructor', 'hasOwnProperty', 'valueOf', 'isPrototypeOf',
             'propertyIsEnumerable', 'toLocaleString', '__defineGetter__', '__lookupGetter__',
             '__defineSetter__', '__lookupSetter__')
ENGINES = ['codex', 'claude', 'agy', 'grok', 'opencode', 'kiro', 'qwen', 'gemini', 'copilot', 'cursor']
PHASES = ['receiving', 'installing', 'checking', 'waiting']


def near(s, r):
    """one byte off: each position changed, dropped; one added at each end and inside; case flips; spacing"""
    out = []
    for i in range(len(s)):
        out.append(s[:i] + chr(ord(s[i]) ^ 1) + s[i + 1:])
        out.append(s[:i] + s[i + 1:])
    out += [s + 'x', 'x' + s, s + ' ', ' ' + s, s + '\0', s.upper(), s[:1].upper() + s[1:], s + '\u00e9', s[:-1] + '\u00e9']
    out += [s[:k] for k in range(1, len(s))]                  # prefix-only
    i = r.randrange(len(s) + 1)
    out.append(s[:i] + r.choice('-.az19') + s[i:])
    return out


def command_ids(lair):
    """The ids in table order, read from the pinned table itself."""
    text = (lair / 'src/shared/commands.ts').read_text()
    return re.findall(r"^  \{ id: '([^']+)'", text, re.M)


def generate(seed, count, ids):
    r = random.Random(seed)
    combos = [(w, m) for w in (False, True) for m in (False, True)]
    cases = [('T', i) for i in range(len(ids))]
    cases += [('U', i, w, m) for i in range(len(ids)) for w, m in combos]
    cases += [('W', i) for i in range(len(ids))]
    cases += [('M', False), ('M', True)] + [('A', w, m) for w, m in combos]
    lookups = list(ids) + ['tool-ask-auto', 'tool-ask-ask']
    for name in ids:
        lookups += [name.upper(), name.capitalize(), name + ' ', ' ' + name, name[:-1], name + 's']
    for name in ('settings', 'pane-set-1', 'close-tab'):
        lookups += near(name, r)
    cases += [('I', name) for name in dict.fromkeys(lookups)]
    known = ENGINES + ['none', 'lair']
    names = known + list(INHERITED) + ['', ' ', '\u00e9', '\ud55c\uae00', '\U0001f600', '\0', 'length', 'prototype']
    names.extend(n for name in known for n in near(name, r))
    alphabet = 'abcdefghijklmnopqrstuvwxyz-._ AZ09\u00e9\U0001f600\0'
    names.extend(''.join(r.choice(alphabet) for _ in range(r.randrange(31))) for _ in range(count))
    cases += [(op, name) for name in dict.fromkeys(names) for op in ('E', 'O')]
    cases += [('B', None, None)] + [('B', u, p) for u in (False, True) for p in PHASES]
    cases += [('L', alias, remote) for alias in ('', 'a', ' ') for remote in (False, True)]
    # Fixed cases (LMAPWXWY-T1): odd characters around a command id and an engine id, and empty text.
    before = len(cases)
    odd = [chr(c) for c in range(32)] + ['"', '\\', '\u2028', '\u2029', '\ufeff']
    for c in odd:
        for value in (c, c + 'settings', 'settings' + c):
            cases.append(('I', value))
        for value in (c, c + 'codex', 'codex' + c):
            cases += [('E', value), ('O', value)]
        cases += [('L', c, False), ('L', c, True)]
    cases += [('I', ''), ('E', ''), ('O', ''), ('L', '', False), ('L', '', True)]
    return cases, len(cases) - before


def words(case):
    op, *args = case
    if op == 'B':
        return 'B - -' if args[0] is None else f'B {int(args[0])} {args[1]}'
    return ' '.join([op, *('x' + v.encode().hex() if isinstance(v, str) else str(int(v)) for v in args)])


def rust_runner(rustc, out, compiled=None, extra=()):
    out.mkdir(exist_ok=True)
    source = (HERE / 'harness.rs').read_text().replace('@HAND@', str(HERE / 'hand/cmdgate.rs'))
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


def structure():
    """Both sources must declare the same functions in the same order."""
    pattern = re.compile(r'^(?:pub )?fn (\w+)', re.M)
    pruv, hand = (pattern.findall(path.read_text()) for path in (ROOT, HERE / 'hand/cmdgate.rs'))
    if pruv != hand:
        raise SystemExit(f'structure mismatch: Pruv {pruv}; hand {hand}')
    print(f'structure: {len(pruv)} functions in the same order', flush=True)


def main():
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument('--only', choices=['cases', 'mutants', 'perf'])
    ap.add_argument('--lair-copy', type=Path, help=f'Folder containing the pinned source tree at {COMMIT}')
    ap.add_argument('--rounds', type=int, default=15)
    ap.add_argument('--repeats', type=int, default=5, help='alternating hand / Pruv processes per back end')
    ap.add_argument('--random', type=int, default=400)
    ap.add_argument('--seed', type=int, default=1)
    ap.add_argument('--hand-only', action='store_true', help='Only compare hand Rust to Node')
    args = ap.parse_args()
    if args.rounds < 1 or args.random < 0:
        ap.error('Use positive rounds and nonnegative random count')
    if args.hand_only and args.only not in (None, 'cases'):
        ap.error('--hand-only supports cases')
    structure()
    os.environ['TMPDIR'] = str(WORK)
    local = WORK / 'target/release/pruvc'
    if local.exists():
        os.environ.setdefault('PRUVC_RS', str(local))
    failed = False
    if args.only != 'perf':
        lair = lair_copy(args.lair_copy)
        cases, fixed = generate(args.seed, args.random, command_ids(lair))
        (WORK / 'cases.txt').write_text(''.join(words(c) + '\n' for c in cases))
        expected = execute(['node', HERE / 'judge.mjs', lair, WORK / 'cases.txt']).splitlines()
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
