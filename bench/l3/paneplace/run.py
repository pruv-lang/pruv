"""paneplace: differential tests against the pinned Lair source, mutation checks and smoke measurements."""
import argparse
import importlib.util
import json
import os
import re
import shutil
from pathlib import Path
import subprocess
import sys

sys.dont_write_bytecode = True
HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
LAIR_COMMIT = 'dc75b4738'
LAIR = Path(os.environ.get('LAIR_REPO', str(Path.home() / 'Projects/lair')))
# judge.mjs holds the line ranges of these files and their sha256.
SOURCES = ['src/renderer/pane-place.ts', 'src/logic/pane-layout-tree.ts', 'src/shared/session-run.ts']
spec = importlib.util.spec_from_file_location('common', HERE.parent / 'supervisor/common.py')
common = importlib.util.module_from_spec(spec)
spec.loader.exec_module(common)

PROTECT = '!(protect_draft && (p.typed || p.budget))'
MUTANTS = [
    ('first_skips_free', '!(quiet && (p.focused || p.typed))', '!(p.focused || p.typed)'),
    ('sets_terminal_match', 'if vec_get::<bool>(leaves, i) {', 'if !vec_get::<bool>(leaves, i) {'),
    ('sets_zero_based', 'pane: i - start + 1 }', 'pane: i - start }'),
    ('named_ignores_budget', '!p.focused && !p.typed && !p.budget;', '!p.focused && !p.typed;'),
    ('protect_draft_ignored', ' && ' + PROTECT, ''),
    ('budget_ignored', PROTECT, '!(protect_draft && p.typed)'),
    ('typed_only_when_quiet', PROTECT, '!(protect_draft && ((quiet && p.typed) || p.budget))'),
    ('cap_greater', 'pane_count >= max_leaves()', 'pane_count > max_leaves()'),
    ('cap_without_drop', 'if drop_grow && pane_count >= max_leaves()', 'if pane_count >= max_leaves()'),
    ('drop_no_layout_focused', 'if !has_layout { return DropStep::Kept; }', 'if !has_layout { return DropStep::Focused; }'),
    ('shown_chat_only', 'if l.chat || l.terminal { return true; }', 'if l.chat { return true; }'),
    ('setting_used_in_drop', 'if drop_grow { EmptyPaneOpen::Grow } else { setting }', 'setting'),
]


def source_copy(path):
    if path is not None:
        return path.resolve()
    copy = WORK / 'lair'
    for source in SOURCES:
        pinned = copy / source
        pinned.parent.mkdir(parents=True, exist_ok=True)
        pinned.write_bytes(subprocess.check_output(['git', '-C', str(LAIR), 'show', f'{LAIR_COMMIT}:{source}']))
    return copy


def judged(args):
    p = subprocess.run(['node', HERE / 'judge.mjs', source_copy(args.lair_copy), str(args.seed),
                        str(args.random)], text=True, capture_output=True, timeout=600)
    if p.returncode:
        raise RuntimeError(p.stderr[-3000:])
    print('\n'.join(l for l in p.stderr.splitlines() if l.startswith('source:')))
    rows = [json.loads(line) for line in p.stdout.splitlines()]
    if not rows:
        raise RuntimeError('Node judge returned no cases')
    count = {g: sum(r['group'] == g for r in rows) for g in ('boundary', 'fixed', 'random')}
    print(f'cases: {count["boundary"]} boundary + {count["fixed"]} fixed + {count["random"]} random '
          f'(seed {args.seed}) = {len(rows)}')
    return rows


def check_structure():
    """the fn names of root.pruv and the hand, in file order"""
    pat = re.compile(r'^(?:pub )?fn (\w+)', re.M)
    port = pat.findall((HERE / 'root.pruv').read_text())
    hand = pat.findall((HERE / 'hand/paneplace.rs').read_text())
    print(f'structure: {len(port)} fns in root.pruv, {len(hand)} in hand, '
          + ('same names in the same order' if port == hand else f'DIFFER {port} != {hand}'))
    return port != hand


def build(backend, tag, root=None, flags=()):
    out = WORK / tag
    source = HERE if root is None else root
    harness = (HERE / 'harness.rs').read_text().replace('@HAND@', str(HERE / 'hand/paneplace.rs'))
    if backend == 'hand':
        out.mkdir(exist_ok=True)
        generated = out / 'main.rs'
        generated.write_text(harness)
        exe = out / 'runner'
        rustc = os.environ.get('RUSTC') or shutil.which('rustc') or str(Path.home() / '.cargo/bin/rustc')
        subprocess.run([rustc, '--cfg', 'hand_only', '-O', '--edition', '2021', generated, '-o', exe],
                       check=True)
        return exe
    compiler, run = common.configure(WORK)
    return common.build(compiler, run, 'rs', backend, source / 'root.pruv', out, harness,
                        'paneplace', ['--manifest', str(source / 'pruv.json'), *flags])


def compare(exe, rows, lanes=(0, 1)):
    payload = ''.join(row['input'] + '\n' for row in rows)
    p = subprocess.run([exe], input=payload, text=True, capture_output=True, timeout=600)
    answers = p.stdout.splitlines()
    if p.returncode or len(answers) != len(rows):
        row = rows[min(len(answers), len(rows) - 1)]
        return [('crash', row['input'], row['want'], p.stderr[-300:])]
    diffs = []
    for row, line in zip(rows, answers):
        got = line.split('|')
        for lane in lanes:
            if row['want'] != got[lane]:
                diffs.append((lane, row['input'], row['want'], got[lane]))
    return diffs


def mutant_source(name, old, new):
    src = (HERE / 'root.pruv').read_text()
    if src.count(old) != 1:
        raise RuntimeError(f'mutation site not unique: {name} ({src.count(old)})')
    dst = WORK / ('source_' + name)
    dst.mkdir(exist_ok=True)
    (dst / 'root.pruv').write_text(src.replace(old, new))
    (dst / 'pruv.json').write_text((HERE / 'pruv.json').read_text())
    return dst


def run_mutant(backend, rows, name, old, new):
    """a mutant counts as killed when the verifier rejects it or the cases see it"""
    source = mutant_source(name, old, new)
    rejected = False
    try:
        build(backend, f'{backend}_{name}', source)
    except RuntimeError as exc:
        if 'compile/verify failed' not in str(exc):
            raise
        rejected = True
    mutant = build(backend, f'{backend}_{name}', source, ['--no-verify'])
    diffs = compare(mutant, rows, (1,))
    print(f'{backend} {name}: verifier {"rejects" if rejected else "accepts"}, '
          f'unverified build gives {len(diffs)} differences', flush=True)
    return not rejected and not diffs


def memory(exe, lane, cell, n):
    """one lane alone: (peak heap bytes, max RSS as wait4 reports it)"""
    p = subprocess.Popen([str(exe), 'mem', lane, cell, str(n)], stdout=subprocess.PIPE, text=True)
    out = p.stdout.read()
    _, status, usage = os.wait4(p.pid, 0)
    p.returncode = os.waitstatus_to_exitcode(status)
    if p.returncode:
        raise RuntimeError(f'mem {lane} {cell}: exit {p.returncode}')
    return int(out.split()[0]), usage.ru_maxrss


def run_perf(exe, backend, args, sizes):
    for cell, size, n in [('first_empty', 'M', sizes[0]), ('sets_showing', 'M', sizes[0]),
                          ('sets_showing', 'L', sizes[1])]:
        cmd = [str(exe), 'perf', cell, str(n), str(args.rounds)]
        hand, port, hand_allocs, port_allocs = map(int, subprocess.check_output(cmd, text=True, timeout=600).split())
        h, q = memory(exe, 'hand', cell, n), memory(exe, 'pruv', cell, n)
        print(f'{backend} {cell} {size} n={n} (smoke only): time {port}/{hand} ns = {port / max(hand, 1):.3f}x, '
              f'allocs {port_allocs}/{hand_allocs}, peak heap {q[0]}/{h[0]} = {q[0] / max(h[0], 1):.3f}x, '
              f'max RSS {q[1]}/{h[1]} = {q[1] / max(h[1], 1):.3f}x', flush=True)


def main():
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument('--lair-copy', type=Path)
    ap.add_argument('--only', choices=['cases', 'mutants', 'perf'])
    ap.add_argument('--backend', choices=['rust', 'llvm', 'hand'])
    ap.add_argument('--seed', type=int, default=1)
    ap.add_argument('--random', type=int, default=3000)
    ap.add_argument('--rounds', type=int, default=9)
    ap.add_argument('--sizes', default='10000,1000000')
    args = ap.parse_args()
    sizes = [int(n) for n in args.sizes.split(',')]
    if len(sizes) != 2 or any(n < 8 or n > 10000000 or n % 8 for n in sizes):
        ap.error('--sizes must contain two multiples of 8 in [8, 10000000]')
    if args.rounds < 1 or args.random < 0:
        ap.error('expected positive --rounds and nonnegative --random')
    if args.backend == 'hand' and args.only != 'cases':
        ap.error('use --backend hand with --only cases')
    WORK.mkdir(exist_ok=True)
    os.environ['TMPDIR'] = str(WORK)
    backends = [args.backend] if args.backend else ['rust', 'llvm']
    failed = check_structure()
    rows = judged(args) if args.only != 'perf' else None
    for backend in backends:
        if args.only in (None, 'cases', 'perf'):
            exe = build(backend, backend)
        if args.only in (None, 'cases'):
            diffs = compare(exe, rows, (0,) if backend == 'hand' else (0, 1))
            print(f'{backend}: {len(rows)} cases / {len({r["piece"] for r in rows})} pieces, '
                  f'{len(diffs)} differences')
            for diff in diffs[:10]:
                print('DIFF', diff)
            failed |= bool(diffs)
        if args.only in (None, 'mutants'):
            for mutant in MUTANTS:
                failed |= run_mutant(backend, rows, *mutant)
        if args.only in (None, 'perf'):
            run_perf(exe, backend, args, sizes)
    return int(failed)


if __name__ == '__main__':
    sys.exit(main())
