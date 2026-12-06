"""Compare the Git metadata ports with pinned Lair decisions."""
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
    'exclusive_size_limit': ('regular && size <= 4096 {', 'regular && size < 4096 {'),
    'late_detached_threshold': ('if n < 40 {', 'if n < 41 {'),
    'wrong_gitdir_prefix': ('eq_range(t, 0, "gitdir:", 0, 7)', 'eq_range(t, 0, "GITDIR:", 0, 7)'),
    'never_strip_suffix': ('eq_range(t, hi - 4, ".git", 0, 4)', 'eq_range(t, hi - 4, ".GIT", 0, 4)'),
    'posix_only_separator': ('return b == 47 || (win == 1 && b == 92);', 'return b == 47;'),
}


def generate(seed, random_count):
    rng = random.Random(seed)
    cases = []

    def add(entry, *args, kd=None):
        cases.append((entry, args, kd))

    def head(text):
        add('head_branch', text)
        add('head_kind', text)

    def linked(text):
        add('linked_gitdir', text)
        add('has_linked_gitdir', text)

    def repo(text, win):
        for field in ('root', 'name', 'key'):
            add('repo_' + field, text, win)

    for is_file in range(2):
        for text in ('', 'x', ' \tref: café\r\nignored', '\v\f \r\nnext', '\nlast', '한' * 1365):
            for size in (0, 4095, 4096, 4097):
                add('has_first_line', is_file, size)
                add('first_line', text, is_file, size)
    for size in (4095, 4096, 4097):
        add('first_line', 'x' * size, 1, size)
    for text in ('', 'ref:', 'ref:x', 'ref: refs/heads/', 'ref:refs/heads/feature/한🙂',
                 'ref:\trefs/tags/v1', 'ref: refs/heads/ internal', 'REF: refs/heads/x',
                 'a' * 39, 'A' * 40, '0aF' * 14, 'c' * 64, 'f' * 40 + 'g', '０' * 40,
                 'deadbeef', 'ref: refs/heads/a\0b'):
        head(text)
    for text in ('', 'gitdir:', 'gitdir:x', 'gitdir:\t../worktree', 'gitdir: /already/absolute',
                 'gitdir:\r/a', 'gitdir: a\rb', 'gitdir: a\u2028b', 'gitdir: a\u2029b',
                 'gitdir: ./한🙂', 'Gitdir: x', 'gitdir : x'):
        linked(text)
    for kind in range(4):
        for has_link in range(2):
            add('verdict', kind, has_link)
    for text in ('/', '/.git', '/Repo/.git', '/a/b.git', '/a/.git.git', '/a/B.GIT',
                 '/a\\b/.git', '/a\\b.git', '/한/🙂.git', '/a/My Repo.git'):
        repo(text, 0)
    for text in ('C:\\', 'C:\\.git', 'C:\\Repo\\.git', 'C:/Repo/.git', 'C:/Repo\\.git',
                 'C:\\Repo\\n.git.git', 'C:\\Repo\\B.GIT', '\\\\host\\share\\',
                 '\\\\host\\share\\.git', '\\\\host\\share\\Repo\\.git', '//host/share/.git',
                 '\\\\host\\.git\\', 'C:\\Repo\\한🙂.git'):
        repo(text, 1)
    add('first_line', '\u00a0x\ufeff\r\nignore', 1, 16, kd='KD-1')
    add('head_branch', 'ref:\u2003refs/heads/main', kd='KD-1')
    add('linked_gitdir', 'gitdir:\u00a0./x', kd='KD-2')
    add('linked_gitdir', 'gitdir:\u2028./x', kd='KD-2')
    add('has_linked_gitdir', 'gitdir:\u2028./x', kd='KD-2')
    add('repo_key', 'C:\\É\\İΣ', 1, kd='KD-3')
    for _ in range(random_count):
        word = ''.join(rng.choices('abCD012é한🙂', k=rng.randrange(1, 28)))
        raw = rng.choice(['', ' \t', '\r\n']) + word + rng.choice(['', '\r\nmore', '\t '])
        add('first_line', raw, rng.randrange(2), rng.choice([len(raw.encode()), 4096, 4097]))
        head(rng.choice([f'ref: refs/heads/{word}', f'ref: refs/tags/{word}',
                         ''.join(rng.choices('09aAbBfF', k=rng.randrange(36, 45))),
                         'f' * rng.randrange(35, 45) + word]))
        linked(rng.choice([f'gitdir: ./{word}', f'gitdir:\t/{word}', f'gitdir: {word}\ra', word]))
        # Keep Unicode case conversion differences in the explicit KD-3 fixtures.
        win = rng.randrange(2)
        sep = rng.choice(['/','\\']) if win else '/'
        repo(('C:' if win else '') + sep + 'Repo' + sep + word + rng.choice(['', '.git', '.git.git', sep + '.git']), win)
    return cases


def words(case):
    entry, args, _ = case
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
            output = out / 'gitinfo.ll'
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
    output_impl = ''
    if compiler and backend == 'llvm':
        output_impl = '''impl Bytes for sol::pruv_owned::PruvOwned<u8> {
    fn output_bytes(&self) -> &[u8] {
        self.as_slice()
    }
}'''
    harness = out / 'main.rs'
    harness.write_text((HERE / 'harness.rs').read_text().replace('@HAND@', str(HERE / 'hand/gitinfo.rs'))
                       .replace('@SOL@', str(binding)).replace('@OUTIMPL@', output_impl))
    runner = out / 'runner'
    checked(rustc, '-O', '--edition', '2021', *(['--cfg', 'pruv'] if compiler else []), harness, '-o', runner, *link)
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
    parser.add_argument('--backend', choices=('rs/rust', 'rust', 'rs/llvm', 'llvm', 'both'), default='both')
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
