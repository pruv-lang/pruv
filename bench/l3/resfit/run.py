"""Judge resfit against pinned Lair and the exact integer spec, then run mutants and perf smoke."""
import argparse
import importlib.util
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
HAND = HERE / 'hand/resfit.rs'
MANIFEST = HERE / 'pruv.json'
SOURCE = Path('src/renderer/resources-format.ts')
COMMIT = '8bd72631'
MAX = 2**53 - 1
BACKENDS = ('rust', 'llvm')
MUTANTS = [
    ('warn_above_70', 'percent >= warn_percent()', 'percent > warn_percent()'),
    ('round_down', '200 * gpu + size', '200 * gpu'),
    ('wrong_duplicate_separator', 'key, "#");', 'key, "@");'),
]


def run(command, **kwargs):
    return subprocess.run(command, text=True, capture_output=True, check=True, timeout=120, **kwargs).stdout


def keys(rows):
    words = [str(len(rows))]
    for kind, *fields in rows:
        words.extend([str(kind), *(s.encode('utf-8').hex() or '-' for s in fields)])
    return 'K ' + ' '.join(words)


def gen_cases(seed, count):
    rng = random.Random(seed)
    cases = [f'L {has} {p}' for has in (0, 1) for p in
             (-2**63, -10, 0, 69, 70, 89, 90, 91, 100, MAX, 2**63 - 1)]
    fits = [(0, 0), (1, 0), (1, 1), (2, 1), (0, 100), (29, 200),
            (1, 200), (1, 201), (199, 200), (MAX, MAX), (MAX - 1, MAX), (0, MAX)]
    # Cases adjacent to each half boundary, including near the safe-integer limit.
    for size in (199, 200, 201, MAX - 1, MAX):
        for half in range(1, 200, 2):
            gpu = half * size // 200
            fits.extend((g, size) for g in (gpu - 1, gpu, gpu + 1) if 0 <= g <= MAX)
    cases.extend(f'F {hg} {gpu} {hs} {size}' for hg in (0, 1) for hs in (0, 1)
                 for gpu, size in fits)

    mixed = [(0, '', '', '', '', 'unused'), (1, 's', 'd', '', '', ''),
             (2, '', '', 'ollama', 'http://local', '模型🧪'), (3, '', '', '', '', ''),
             (4, '', '', '', '', 'x'), (-7, '', '', '', '', 'x#1')]
    cases.extend([keys([]), keys(mixed), keys(mixed + [mixed[4], mixed[4]]), keys(mixed * 12),
                  keys([(1, 'a:b', 'c', '', '', ''), (1, 'a', 'b:c', '', '', '')])])
    pool = ['', 'a', 'x', 'x#1', ':', 'é', '장면', '😀', '\x00', 'line\nend']
    for _ in range(count):
        cases.append(f'L {rng.randrange(2)} {rng.choice([rng.randint(-150, 150), rng.randint(-MAX, MAX)])}')
        size = rng.choice([rng.randint(0, 300), rng.randint(0, MAX)])
        gpu = rng.choice([rng.randint(0, size), size, rng.randint(0, MAX)])
        cases.append(f'F {rng.randrange(2)} {gpu} {rng.randrange(2)} {size}')
        rows = [(rng.choice([0, 1, 2, 3, 4, -7, 42]), *rng.choices(pool, k=5))
                for _ in range(rng.randrange(25))]
        cases.append(keys(rows))
    return cases


def judged_cases(args):
    source = WORK / 'resources-format.ts'
    if args.lair_copy:
        source.write_bytes((args.lair_copy / SOURCE).read_bytes())
    else:
        repo = os.environ.get('LAIR_REPO', str(Path.home() / 'Projects/lair'))
        source.write_text(run(['git', '-C', repo, 'show', f'{COMMIT}:{SOURCE}']), encoding='utf-8')
    cases = gen_cases(args.seed, args.random)
    path = WORK / 'cases.txt'
    path.write_text('\n'.join(cases) + '\n', encoding='utf-8')
    output = run(['node', HERE / 'judge.mjs', source, path]).splitlines()
    assert len(output) == len(cases)
    columns = [line.split('|') for line in output]
    known = sum(ts != exact for ts, exact in columns)
    print(f'judge: {len(cases)} cases, {known} binary64 rounding differences; pinned Lair lines match {COMMIT}')
    return cases, [exact for _, exact in columns]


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
            extra, error = g.build_llvm_objects(built['ll'], 'resfit', str(out))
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
    assert pattern.findall(ROOT.read_text()) == pattern.findall(HAND.read_text())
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
                for cell in ('M', 'L', 'tiny'):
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
    sys.exit(main())
