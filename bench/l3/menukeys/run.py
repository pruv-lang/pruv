"""Compare menu decisions against pinned Lair, then run mutants and perf smoke."""
import argparse
import importlib.util
from itertools import product
import os
from pathlib import Path
import random
import re
import statistics
import subprocess
import sys

sys.dont_write_bytecode = True
HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
ROOT = HERE / 'root.pruv'
HAND = HERE / 'hand/menukeys.rs'
MANIFEST = HERE / 'pruv.json'
SOURCE = Path('src/renderer/context-menu.ts')
COMMIT = '8bd72631'
BACKENDS = ('rust', 'llvm')
MUTANTS = [
    ('reopen_inclusive', 'return same_anchor && elapsed < 600;', 'return same_anchor && elapsed <= 600;'),
    ('disabled_runs', 'if disabled { return 1; }', 'if disabled { return 3; }'),
    ('selection_fallback_lost', 'return !has_button && has_extra && has_text && touches && (has_menu || fallback);', 'return !has_button && has_extra && has_text && touches && has_menu;'),
    ('escape_loses_owner', 'if facts.in_sub && facts.has_sub_owner { return KeyAct', 'if key == 7 && facts.in_sub && facts.has_sub_owner { return KeyAct'),
    ('touch_inclusive', 'let from_touch: bool = kind == 1 || (kind == 0 && since_touch < 800);', 'let from_touch: bool = kind == 1 || (kind == 0 && since_touch <= 800);'),
    ('drop_later_groups', 'if sizes[i] > 0 { out = vec_push::<i64>(move out, i64(i)); }', 'if sizes[i] > 0 && len(out) == 0 { out = vec_push::<i64>(move out, i64(i)); }'),
]


def run(command, **kwargs):
    return subprocess.run(command, text=True, capture_output=True, check=True, timeout=120, **kwargs).stdout


def row(op, *values):
    return ' '.join(map(str, (op, *values)))


def gen_cases(seed, count):
    rng = random.Random(seed)
    cases = []
    bits = lambda n: tuple(rng.randrange(2) for _ in range(n))
    for op, n in (('A', 4), ('S', 6), ('F', 5), ('O', 7)):
        cases.extend(row(op, *values) for values in product(range(2), repeat=n))
    for same, elapsed in product(range(2), (-1, 0, 599, 600, 601, 10**12)):
        cases.append(row('R', same, elapsed))
    for op in ('G', 'Y'):
        cases.extend(row(op, *values) for values in
                     [(0,), (1, 0), (1, 3), (0, 0, -1, 0), (0, 1, 0, 2, -1, 3)])
    for flags in product(range(2), repeat=10):
        _, _, _, _, _, _, in_sub, has_current, _, _ = flags
        if in_sub and not has_current:
            continue
        for n, index in [(0, -1), (1, -1), (3, -1)] + ([(1, 0), (3, 0), (3, 1), (3, 2)] if has_current else []):
            cases.extend(row('K', key, index, n, *flags) for key in range(14))
    for base in [
        (0, 0, 0, 0, 1, 1, 0),  # terminal skip exception
        (0, 0, 0, 0, 0, 0, 1),  # duplicate key open
        (0, 0, 0, 0, 0, 0, 0),  # touch fallback
        (1, 1, 1, 1, 1, 0, 1),  # in-menu precedence
        (0, 1, 0, 0, 0, 0, 0),  # default prevented
        (0, 0, 1, 1, 0, 0, 0),  # web Shift
        (0, 0, 0, 0, 1, 0, 0),  # skipped nonterminal
    ]:
        inside, prevented, web, shift, skip, terminal, state = base
        for menu, opened, kind, touch, lp, pending, opens in product(
                (399, 400), (399, 400), range(3), (799, 800), range(2), range(2), range(2)):
            cases.append(row('C', inside, prevented, web, shift, skip, menu, terminal, state,
                             opened, kind, touch, lp, pending, opens))
    def type_row(index, key, labels):
        return row('T', index, *(text.encode().hex() or '-' for text in (key, *labels)))

    labels = ['', 'x', 'Xy', 'İstanbul', 'i', 'Kelvin', '😀', '\0', '한']
    for key, index in product(('x', 'İ', 'K', 'i', '\0', '한', 'z'), range(-1, len(labels))):
        cases.append(type_row(index, key, labels))
    cases.extend([type_row(-1, 'x', []), type_row(0, 'x', ['X']),
                  type_row(-1, 'z', ['x'] * 1019 + ['Z'] + ['x'] * 4)])

    for _ in range(count):
        sizes = [rng.randrange(-2, 5) for _ in range(rng.randrange(25))]
        cases.extend(row(op, 0, *sizes) for op in ('G', 'Y'))
        cases.append(row('R', *bits(1), rng.randrange(-1000, 1500)))
        flags = list(bits(10))
        flags[6] &= flags[7]
        n = rng.randrange(30)
        index = rng.randrange(-1, n) if flags[7] else -1
        cases.append(row('K', rng.randrange(14), index, n, *flags))
        sample = rng.choices(labels, k=rng.randrange(25))
        cases.append(type_row(rng.randrange(-1, len(sample)), rng.choice('xİKi한z'), sample))
        cases.append(row('C', *bits(5), rng.randrange(-2, 801), *bits(2), rng.randrange(-2, 801),
                         rng.randrange(3), rng.randrange(-2, 1001), *bits(3)))
    return cases


def judged_cases(args):
    source = WORK / 'context-menu.ts'
    if args.lair_copy:
        source.write_bytes((args.lair_copy / SOURCE).read_bytes())
    else:
        repo = os.environ.get('LAIR_REPO', str(Path.home() / 'Projects/lair'))
        source.write_text(run(['git', '-C', repo, 'show', f'{COMMIT}:{SOURCE}']), encoding='utf-8')
    fixtures = gen_cases(args.seed, args.random)
    raw = WORK / 'fixtures.txt'
    raw.write_text('\n'.join(fixtures) + '\n', encoding='utf-8')
    output = run(['node', HERE / 'judge.mjs', source, raw]).splitlines()
    assert len(output) == len(fixtures)
    cases, want = map(list, zip(*(line.split('|', 1) for line in output)))
    (WORK / 'cases.txt').write_text('\n'.join(cases) + '\n', encoding='utf-8')
    print(f'judge: {len(cases)} cases against pinned Lair {COMMIT}', flush=True)
    return cases, want


def build(g, backend, tag, root=ROOT):
    out = WORK / tag
    out.mkdir(exist_ok=True)
    extra = []
    cfg = ['--cfg', 'hand_only']
    generated = out / 'unused.rs'
    if backend:
        cfg = []
        manifest = MANIFEST if root == ROOT else root.with_name('pruv.json')
        built = g.compile_pruv('rs', str(root), str(out), backend, ['--manifest', str(manifest)], wall=45)
        if built['rc']:
            return None, built['errors'] or built['stderr']
        generated = Path(built['rs'])
        if built['ll']:
            cfg = ['--cfg', 'llvm']
            extra, error = g.build_llvm_objects(built['ll'], 'menukeys', str(out))
            if error:
                raise RuntimeError(error)
    harness = out / 'main.rs'
    harness.write_text((HERE / 'harness.rs').read_text(encoding='utf-8')
                       .replace('@HAND@', HAND.as_posix()).replace('@SOL@', generated.as_posix()), encoding='utf-8')
    exe = out / 'runner'
    rustc = g.RUSTC if g else os.environ.get('RUSTC', str(Path.home() / '.cargo/bin/rustc'))
    run([rustc, '-O', '--edition', '2021', *cfg, harness, '-o', exe, *extra])
    return exe, None


def differences(exe, cases, want, lanes):
    out = run([exe, 'cases', WORK / 'cases.txt']).splitlines()
    assert len(out) == len(cases), (len(out), len(cases))
    diffs = []
    for case, expected, line in zip(cases, want, out):
        results = line.split('|')
        assert len(results) == (1 if lanes == ('hand',) else 2)
        for lane in lanes:
            actual = results[0 if lane == 'hand' else 1]
            if actual != expected:
                diffs.append((lane, case[:200], expected[:160], actual[:160]))
    return diffs


def mutants(g, backend, cases, want):
    failed = False
    source = ROOT.read_text(encoding='utf-8')
    for name, old, new in MUTANTS:
        assert source.count(old) == 1, name
        directory = WORK / f'mut_{backend}_{name}'
        directory.mkdir(exist_ok=True)
        root = directory / ROOT.name
        root.write_text(source.replace(old, new), encoding='utf-8')
        (directory / MANIFEST.name).write_bytes(MANIFEST.read_bytes())
        exe, error = build(g, backend, directory.name, root)
        if error:
            proved = isinstance(error, list) and any(e.get('stage') == 'verify' for e in error)
            status = 'rejected by verifier' if proved else f'build failed: {error}'
            failed |= not proved
        else:
            diffs = differences(exe, cases, want, ('pruv',))
            status = f'detected ({len(diffs)} cases)' if diffs else 'SURVIVED'
            failed |= not diffs
        print(f'rs/{backend} mutant {name}: {status}')
    return failed


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--only', choices=('hand', 'cases', 'mutants', 'perf'))
    parser.add_argument('--lair-copy', type=Path, help=f'directory containing {SOURCE} at {COMMIT}')
    parser.add_argument('--seed', type=int, default=1)
    parser.add_argument('--random', type=int, default=1000)
    parser.add_argument('--rounds', type=int, default=4)
    args = parser.parse_args()
    if args.rounds < 1 or args.random < 0:
        parser.error('--rounds must be positive and --random must be nonnegative')
    pattern = re.compile(r'^(?:pub )?fn (\w+)', re.M)
    names = pattern.findall(ROOT.read_text())
    assert len(names) == 10 and names == pattern.findall(HAND.read_text())
    WORK.mkdir(exist_ok=True)
    os.environ['TMPDIR'] = str(WORK)
    if args.only != 'perf':
        cases, want = judged_cases(args)
    if args.only == 'hand':
        exe, _ = build(None, None, 'hand')
        diffs = differences(exe, cases, want, ('hand',))
        print(f'hand: {len(diffs)} unexplained differences', *diffs[:8], sep='\n')
        return bool(diffs)

    common = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
    module = importlib.util.module_from_spec(common)
    common.loader.exec_module(module)
    g, _ = module.configure(WORK)
    failed = False
    for backend in BACKENDS:
        try:
            exe, error = build(g, backend, f'rs_{backend}')
            if error:
                raise RuntimeError(error)
            if args.only in (None, 'cases'):
                diffs = differences(exe, cases, want, ('hand', 'pruv'))
                print(f'rs/{backend}: {len(cases)} cases, {len(diffs)} unexplained differences',
                      *diffs[:8], sep='\n')
                failed |= bool(diffs)
            if args.only in (None, 'mutants'):
                failed |= mutants(g, backend, cases, want)
            if args.only in (None, 'perf'):
                for cell in ('tiny', 'M'):
                    samples = run([exe, 'perf', str(args.rounds), cell]).splitlines()
                    hand_ns, pruv_ns = map(statistics.median, zip(*(map(float, s.split()) for s in samples)))
                    print(f'rs/{backend} smoke {cell}: {hand_ns:.1f} hand, {pruv_ns:.1f} Pruv ns/call '
                          f'({pruv_ns / hand_ns:.2f}x)')
        except subprocess.CalledProcessError as error:
            print(f'rs/{backend}: {error.stderr}', file=sys.stderr)
            failed = True
        except (RuntimeError, subprocess.TimeoutExpired) as error:
            print(f'rs/{backend}: {error}', file=sys.stderr)
            failed = True
    return failed


if __name__ == '__main__':
    try:
        sys.exit(main())
    except subprocess.CalledProcessError as error:
        print(error.stderr, file=sys.stderr)
        sys.exit(1)
