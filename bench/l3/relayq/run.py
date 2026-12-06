"""Compare the browser relay queue ports with pinned Lair decisions."""
import argparse
import itertools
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
    'reject_exact_limit': ('input_is_text && last_count + added <= max {',
                           'input_is_text && last_count + added < max {'),
    'count_every_byte': ('if is_lead(text[i]) { count = count + 1; }',
                         'count = count + 1;'),
    'omit_ellipsis': ('return string_push_str(move shown, "…");',
                      'return move shown;'),
    'reverse_mouse_phase': ('if kind == 1 && phase == 1 {', 'if kind == 1 && phase != 1 {'),
}


def generate(seed, random_count):
    rng = random.Random(seed)
    cases = [('remote_text_total_max',)]
    texts = [
        '', 'a', 'é', '한', '🙂', '𐐷', 'e\u0301', '👩\u200d💻', 'a\0b\n|…',
        'a' * 79, 'a' * 80, 'a' * 81,
        'a' * 78 + '🙂', 'a' * 79 + '🙂', 'a' * 79 + '🙂𐐷',
        'a' * 79 + 'e\u0301', '🙂' * 81,
        'aé🙂z' * 125_000,
    ]

    def text_cases(text, limits):
        cases.append(('code_points', text))
        for limit in sorted(set(limits)):
            cases.extend((('preview', text, limit), ('preview_cut', text, limit)))

    for text in texts:
        text_cases(text, (0, 1, 79, 80, 81, len(text), len(text) + 1))
    counts = [(0, 0), (0, 20_000), (19_998, 1), (19_999, 1), (19_999, 2),
              (20_000, 0), (20_000, 1), (20_001, 0)]
    for flags in itertools.product(range(2), repeat=4):
        cases.extend(('merge_verdict', *flags, count, added, 20_000) for count, added in counts)
        cases.extend(('merge_verdict', *flags, *triple) for triple in
                     [(0, 0, 0), (0, 1, 0), (10**12, 0, 10**12), (10**12, 1, 10**12)])
    cases.extend(('is_release', kind, phase) for kind, phase in itertools.product(range(3), repeat=2))

    alphabet = 'aabé한🙂𐐷\u0301\0…\n'
    for _ in range(random_count):
        text = ''.join(rng.choices(alphabet, k=rng.randrange(130)))
        text_cases(text, (rng.randrange(130),))
        flags = rng.choice([(1, 0, 1, 1), tuple(rng.choices(range(2), k=4))])
        max_points = rng.choice([20_000, rng.randrange(100_000)])
        added = len(text) if flags[-1] else 0
        count = max(0, max_points - added + rng.randrange(-2, 3))
        cases.append(('merge_verdict', *flags, count, added, max_points))
    return cases


def words(case):
    entry, *args = case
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
            shutil.copyfile(HERE / manifest.name, manifest)
        output = binding
        opts = []
        if backend == 'llvm':
            output = out / 'relayq.ll'
            opts = ['--rust-bindings', binding]
        compiled = execute(compiler, root, '--manifest', manifest, '--backend', backend,
                           '-o', output, *opts, *flags)
        if compiled.returncode:
            return None, compiled.stdout + compiled.stderr
        if backend == 'llvm':
            clang = os.environ.get('PRUV_CLANG') or shutil.which('clang') or 'clang'
            for source, opts in [(output, ['-Wno-override-module']),
                                 (REPO / 'pruvc/runtime.c', ['-std=c11', '-DPRUV_RUST_ALLOCATOR'])]:
                obj = out / (source.stem + '.o')
                checked(clang, '-O2', *opts, '-c', source, '-o', obj)
                link.extend(['-C', 'link-arg=' + str(obj)])
    harness = out / 'main.rs'
    harness.write_text((HERE / 'harness.rs').read_text().replace('@HAND@', str(HERE / 'hand/relayq.rs'))
                       .replace('@SOL@', str(binding)))
    runner = out / 'runner'
    cfg = ['--cfg', 'pruv'] if compiler else []
    if compiler and backend == 'llvm':
        cfg.extend(['--cfg', 'pruv_llvm'])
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
        for column in columns:
            if column != want:
                mismatches.append((i, cases[i][0], want[:80], column[:80]))
                break
    return mismatches


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--lair-copy', type=Path, default=HERE / '_lair')
    parser.add_argument('--only', choices=('cases', 'mutants', 'perf'))
    parser.add_argument('--backend', choices=('rs/rust', 'rs/llvm', 'rust', 'llvm', 'both'), default='both')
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
