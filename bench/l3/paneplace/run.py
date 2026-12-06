"""LMAP-KX differential tests, mutation checks, and smoke measurements."""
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
PIN = '8bd72631'
SOURCE = 'src/renderer/pane-place.ts'
LAIR = Path('/Users/spica4345/Projects/lair')
spec = importlib.util.spec_from_file_location('common', HERE.parent / 'supervisor/common.py')
common = importlib.util.module_from_spec(spec)
spec.loader.exec_module(common)

MUTANTS = [
    ('first_skips_free', 'if flag == 1 || (flag == 2 && !quiet)', 'if flag == 1 && !quiet'),
    ('sets_terminal_match', 'if leaves[i] == 1', 'if leaves[i] == 0'),
    ('sets_zero_based', 'i64(i - start + 1));', 'i64(i - start));'),
    ('named_ignores_budget', 'return present && !terminal && showing_new && !focused && !typed && !budget;',
     'return present && !terminal && showing_new && !focused && !typed;'),
]
# The contract-bearing mutants also run against Node: remove only the mutated
# entry's proof claims, retaining type and range checking everywhere.
MUTANT_ENTRY = {
    'first_skips_free': 'first_empty',
    'sets_terminal_match': 'sets_showing',
    'sets_zero_based': 'sets_showing',
    'named_ignores_budget': 'named_available',
}
KNOWN = {}  # No output differences selected for this port.


def source_copy(path):
    if path is not None:
        return path.resolve()
    copy = WORK / 'lair'
    pinned = copy / SOURCE
    pinned.parent.mkdir(parents=True, exist_ok=True)
    pinned.write_bytes(subprocess.check_output(['git', '-C', str(LAIR), 'show', f'{PIN}:{SOURCE}']))
    return copy


def judged(args):
    p = subprocess.run(['node', HERE / 'judge.mjs', source_copy(args.lair_copy), str(args.seed),
                        str(args.random)], text=True, capture_output=True, timeout=120)
    if p.returncode:
        raise RuntimeError(p.stderr)
    rows = [json.loads(line) for line in p.stdout.splitlines()]
    if not rows:
        raise RuntimeError('Node judge returned no cases')
    return rows


def build(backend, tag, root=None):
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
                        'paneplace', ['--manifest', str(source / 'pruv.json')])


def compare(exe, rows, lanes=(0, 1)):
    payload = ''.join(row['input'] + '\n' for row in rows)
    p = subprocess.run([exe], input=payload, text=True, capture_output=True, check=True, timeout=120)
    answers = p.stdout.splitlines()
    if len(answers) != len(rows):
        raise RuntimeError(f'{len(answers)} answers for {len(rows)} cases')
    diffs = []
    for row, line in zip(rows, answers):
        hand, pruv = line.split('|')
        want = KNOWN[row['kd']](row) if 'kd' in row else row['want']
        for lane in lanes:
            got = (hand, pruv)[lane]
            if want != got:
                diffs.append((lane, row['input'], want, got))
    return diffs


def mutant_source(name, old, new):
    src = (HERE / 'root.pruv').read_text()
    if src.count(old) != 1:
        raise RuntimeError(f'mutation site not unique: {name}')
    src = src.replace(old, new)
    entry = MUTANT_ENTRY.get(name)
    if entry:
        start = src.index(f'pub fn {entry}(')
        end = src.index('\n}', start)
        part = src[start:end]
        part = re.sub(r'^ +(?:ensures|invariant forall|invariant set == 1 &&|invariant len\(ends\) == 1) .*\n', '', part, flags=re.M)
        src = src[:start] + part + src[end:]
    dst = WORK / ('source_' + name)
    dst.mkdir(exist_ok=True)
    (dst / 'root.pruv').write_text(src)
    (dst / 'pruv.json').write_text((HERE / 'pruv.json').read_text())
    return dst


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
    rows = judged(args) if args.only != 'perf' else None
    failed = False
    for backend in backends:
        if args.only in (None, 'cases', 'perf'):
            exe = build(backend, backend)
        if args.only in (None, 'cases'):
            diffs = compare(exe, rows, (0,) if backend == 'hand' else (0, 1))
            kd = sum('kd' in row for row in rows)
            print(f'{backend}: {len(rows)} cases / {len({r["piece"] for r in rows})} pieces, '
                  f'{len(diffs)} unexplained differences, {kd} known cases')
            for diff in diffs[:10]:
                print('DIFF', diff)
            failed |= bool(diffs)
        if args.only in (None, 'mutants'):
            for name, old, new in MUTANTS:
                source = mutant_source(name, old, new)
                mutant = build(backend, f'{backend}_{name}', source)
                diffs = compare(mutant, rows, (1,))
                print(f'{backend} {name}: {len(diffs)} differences')
                failed |= not diffs
        if args.only in (None, 'perf'):
            for cell, size, n in [('first_empty', 'M', sizes[0]), ('sets_showing', 'M', sizes[0]),
                                  ('sets_showing', 'L', sizes[1])]:
                cmd = [exe, 'perf', cell, str(n), str(args.rounds)]
                hand, pruv = map(int, subprocess.check_output(cmd, text=True, timeout=120).split())
                print(f'{backend} {cell} {size}: hand {hand} ns, Pruv {pruv} ns, {pruv/max(hand, 1):.3f}x (smoke only)')
    return int(failed)


if __name__ == '__main__':
    sys.exit(main())
