"""Compare the font pagination and membership ports with pinned Lair decisions."""
import argparse
import json
import os
from pathlib import Path
import random
import shutil
import subprocess
import sys
import tempfile

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
ROOT = HERE / 'root.pruv'
MUTANTS = {
    'ignore_offset_flag': ('if is_int && offset > 0 {', 'if offset > 0 {'),
    'lower_limit_cap': ('if limit > 500 { return 500; }', 'if limit > 499 { return 499; }'),
    'next_at_end': ('shown >= total - start {', 'shown > total - start {'),
    'drop_ascii_fold': ('if 65 <= byte && byte <= 90 { return byte + 32; }',
                        'if 65 <= byte && byte <= 90 { return byte; }'),
    'exact_only': ('        if same_key(vec_get::<String>(installed, i), key, bounds.0, bounds.1) { return 1; }\n', ''),
}


def generate(seed, random_count):
    rng = random.Random(seed)
    max_safe = 2**53 - 1
    cases = [('page_start', raw) for raw in (None, 2.5, -1.5, -5, 0, 1, 99, max_safe, -max_safe)]
    cases += [('page_size', raw) for raw in (None, 42.5, -100, 0, 1, 2, 499, 500, 501, max_safe, -max_safe)]

    def page(start, size, total):
        shown = min(size, max(0, total - start))
        cases.append(('page_next', start, shown, total, size))

    def lookup(installed, key):
        cases.extend((entry, installed, key) for entry in ('font_has', 'absent'))

    for total in (0, 1, 2, 499, 500, 501, 1001):
        for start in (0, 1, max(0, total - 1), total, total + 1, max_safe):
            for size in (1, 100, 500):
                page(start, size, total)
    for name in ('', ' \t\v\r\n\f', ' AZ[]az ', ' A\0B ', ' A B ', ' Aé🙂Z ', '\x1fA\x1f'):
        cases.append(('font_key', name))
    for installed, key in [
        ([], ''), ([], 'Arial'), ([''], ' '), ([' \t'], ''), ([' Arial '], 'arial'),
        (['Other', ' arial\v'], 'ARIAL'), (['Arial'], 'Arial'), (['Arial'], 'Ari'),
        (['Arial'], 'Arial Bold'), (['A B'], 'AB'), (['A\0B'], 'a\0b'),
        (['Aé🙂Z'], ' aé🙂z '), (['A|B', 'C'], 'B|C'),
    ]:
        lookup(installed, key)
    for _ in range(random_count):
        total = rng.randrange(2001)
        page(rng.randrange(total + 501), rng.randrange(1, 501), total)
        name = ''.join(rng.choices('AZaz 09_\t\v\0é🙂', k=rng.randrange(20)))
        cases.append(('font_key', name))
        installed = ['Other', 'Nope', name]
        query = ' \t' + name.translate(str.maketrans('AZaz', 'azAZ')) + '\n'
        lookup(installed, rng.choice([query, 'Missing']))
    return cases


def words(case):
    entry, *args = case
    if entry in ('page_start', 'page_size'):
        raw, = args
        # Nonintegers carry an ignored integer payload.
        args = [raw if isinstance(raw, int) else int(raw or 0), int(isinstance(raw, int))]
    elif entry == 'page_next':
        args = args[:3]
    elif entry in ('font_has', 'absent'):
        installed, key = args
        args = [key, *installed]
    tokens = ['x' + arg.encode().hex() if isinstance(arg, str) else str(arg) for arg in args]
    return ' '.join([entry, *tokens])


def execute(*cmd):
    return subprocess.run(list(map(str, cmd)), capture_output=True, text=True, timeout=240, cwd=WORK, env={**os.environ, 'TMPDIR': str(WORK)})


def checked(*cmd):
    result = execute(*cmd)
    if result.returncode:
        raise RuntimeError(f'{cmd[0]} exited {result.returncode}\n{result.stdout}{result.stderr}')
    return result.stdout


def build(out, rustc, compiler=None, backend='rust', mutant=None, flags=()):
    out.mkdir(exist_ok=True)
    binding = out / 'binding.rs'
    link = []
    if compiler:
        root = ROOT
        manifest = HERE / 'pruv.json'
        if mutant:
            old, new = mutant
            source = ROOT.read_text()
            assert source.count(old) == 1
            root = out / ROOT.name
            root.write_text(source.replace(old, new))
            manifest = out / manifest.name
            manifest.write_bytes((HERE / manifest.name).read_bytes())
        output = binding
        opts = []
        if backend == 'llvm':
            output = out / 'fontpage.ll'
            opts = ['--rust-bindings', binding]
        compiled = execute(compiler, root, '--manifest', manifest, '--backend', backend,
                           '-o', output, *opts, *flags)
        if compiled.returncode:
            return None, compiled.stdout + compiled.stderr
        if backend == 'llvm':
            clang = os.environ.get('PRUV_CLANG') or shutil.which('clang') or 'clang'
            for source, opts in [(output, ['-Wno-override-module', '-x', 'ir']),
                                 (REPO / 'pruvc/runtime.c', ['-std=c11', '-DPRUV_RUST_ALLOCATOR'])]:
                obj = out / (source.stem + '.o')
                checked(clang, '-O2', *opts, '-c', source, '-o', obj)
                link.extend(['-C', 'link-arg=' + str(obj)])
    harness = out / 'main.rs'
    harness.write_text((HERE / 'harness.rs').read_text().replace('@HAND@', str(HERE / 'hand/fontpage.rs'))
                       .replace('@SOL@', str(binding)))
    runner = out / 'runner'
    cfg = ['--cfg', 'pruv'] if compiler else []
    if compiler and backend == 'llvm':
        cfg += ['--cfg', 'pruv_llvm']
    checked(rustc, '-O', '--edition', '2021', *cfg, harness, '-o', runner, *link)
    return runner, ''


def differences(runner, expected, cases, pruv=False):
    rows = checked(runner, 'cases', WORK / 'cases.txt').splitlines()
    if len(rows) != len(expected):
        raise RuntimeError(f'Runner returned {len(rows)} rows, expected {len(expected)}')
    mismatches = []
    for i, (row, want) in enumerate(zip(rows, expected)):
        columns = row.split('|')
        if len(columns) != 1 + pruv:
            raise RuntimeError(f'Invalid output at case {i}: {row}')
        if any(column != want for column in columns):
            mismatches.append((i, cases[i][0], want, columns[-1]))
    return mismatches


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--lair-copy', type=Path, default=HERE / '_lair')
    parser.add_argument('--only', choices=('cases', 'mutants', 'perf'))
    parser.add_argument('--backend', choices=('rust', 'llvm', 'rs/rust', 'rs/llvm', 'both'), default='both')
    parser.add_argument('--hand-only', action='store_true')
    parser.add_argument('--random', type=int, default=1000)
    parser.add_argument('--seed', type=int, default=1)
    parser.add_argument('--rounds', type=int, default=5)
    parser.add_argument('--pruvc', type=Path, default=os.environ.get('PRUVC_RS', REPO / 'pruvc-rs/target/release/pruvc'))
    args = parser.parse_args()
    if args.random < 0 or args.rounds < 1 or (args.hand_only and args.only not in (None, 'cases')):
        parser.error('Use nonnegative random count, positive rounds, and hand-only for cases')
    args.lair_copy = args.lair_copy.resolve()
    with tempfile.TemporaryDirectory(prefix='work-', dir=HERE) as directory:
        global WORK
        WORK = Path(directory)
        return run(args)


def run(args):
    rustc = shutil.which('rustc') or Path.home() / '.cargo/bin/rustc'
    failed = False
    if args.only != 'perf':
        cases = generate(args.seed, args.random)
        (WORK / 'cases.json').write_text(json.dumps(cases))
        (WORK / 'cases.txt').write_text(''.join(words(case) + '\n' for case in cases))
        oracle = execute('node', HERE / 'judge.mjs', args.lair_copy.resolve(), WORK / 'cases.json')
        if oracle.returncode:
            raise RuntimeError(oracle.stderr)
        expected = oracle.stdout.splitlines()
        if len(expected) != len(cases):
            raise RuntimeError(f'Judge returned {len(expected)} rows for {len(cases)} cases')
        print(f'Node judge: {len(cases)} results across {len({case[0] for case in cases})} entries', flush=True)
        print(oracle.stderr, end='', flush=True)
        runner, _ = build(WORK / 'hand', rustc)
        bad = differences(runner, expected, cases)
        print(f'hand: {len(bad)} unexplained differences {bad[:5]}', flush=True)
        failed = bool(bad)
    if args.hand_only:
        return int(failed)
    backends = ('rust', 'llvm') if args.backend == 'both' else (args.backend.removeprefix('rs/'),)
    for backend in backends:
        try:
            compiler = args.pruvc.resolve()
            runner, error = build(WORK / backend, rustc, compiler, backend)
            if error:
                raise RuntimeError(error)
            if args.only in (None, 'cases'):
                bad = differences(runner, expected, cases, pruv=True)
                print(f'rs/{backend}: {len(cases)} cases, {len(bad)} unexplained differences {bad[:5]}', flush=True)
                failed |= bool(bad)
            if args.only in (None, 'perf'):
                print(f'rs/{backend} perf\n{checked(runner, "perf", args.rounds)}', end='', flush=True)
            if backend == backends[0] and args.only in (None, 'mutants'):
                for name, mutation in MUTANTS.items():
                    dest = WORK / f'mut_{name}_{backend}'
                    mutant, error = build(dest, rustc, compiler, backend, mutation)
                    diagnostics = [json.loads(line) for line in error.splitlines() if line.startswith('{')]
                    if diagnostics and all(row.get('stage') == 'verify' for row in diagnostics):
                        if any(row.get('code') != 'verify_unknown' for row in diagnostics):
                            print(f'{name}: killed by verifier', flush=True)
                            continue
                        mutant, error = build(dest, rustc, compiler, backend, mutation, ('--no-verify',))
                    if error:
                        raise RuntimeError(f'{name}: {error}')
                    bad = differences(mutant, expected, cases, pruv=True)
                    print(f'{name}: {"killed by judge" if bad else "SURVIVED"} ({len(bad)} differences)', flush=True)
                    failed |= not bad
        except (RuntimeError, OSError, subprocess.TimeoutExpired) as error:
            print(f'rs/{backend}: {error}', file=sys.stderr, flush=True)
            failed = True
    return int(failed)


if __name__ == '__main__':
    sys.exit(main())
