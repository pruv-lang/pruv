"""Compare the pinned Lair oracle with hand Rust and verified Pruv."""
import argparse
import importlib.util
from itertools import product
import json
import os
from pathlib import Path
import random
import shutil
import subprocess
import sys

sys.dont_write_bytecode = True
HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
ROOT = HERE / 'root.pruv'
LAIR = Path(os.environ.get('LAIR_REPO', str(Path.home() / 'Projects/lair')))
COMMIT = '8bd72631'
SOURCE = 'src/renderer/worktree-ui.ts'
MUTANTS = [
    ('refresh_at_boundary', 'lookup: !refreshing && age > 10000,',
     'lookup: !refreshing && age >= 10000,'),
    ('git_accepts_worktree', 'if missing || worktree {', 'if missing {'),
    ('name_only_slash', r"if byte == b'/' || byte == b'\\' {", "if byte == b'/' {"),
    ('empty_commit_fallback', 'return if has_commit { 1 } else { 2 };', 'return 2;'),
    ('sends_unlisted_base', 'send_base: base_nonempty && base_listed',
     'send_base: base_nonempty'),
]


def execute(cmd):
    result = subprocess.run([str(arg) for arg in cmd], capture_output=True,
                            encoding='utf-8', timeout=600)
    if result.returncode:
        raise RuntimeError(f'{cmd[0]} exited {result.returncode}\n{result.stdout}\n{result.stderr}')
    return result.stdout


def source_path(directory):
    if directory:
        return directory / SOURCE
    path = WORK / 'worktree-ui.ts'
    path.write_text(execute(['git', '-C', LAIR, 'show', f'{COMMIT}:{SOURCE}']), encoding='utf-8')
    return path


def generate(seed, count):
    flags = (False, True)
    ages = (-2**53, -1, 0, 9999, 10000, 10001, 2**53)
    strings = ('', 'main', 'topic', '\u00e9', 'e\u0301', ' ', '\t\n\0', 'abcdef0123456789')
    paths = ('', '/', '\\', '///', '\\\\', '/\\/', 'main', 'main/', '\\main', '\\//main/\\',
             'a//b\\\\c/', 'a/a//', '/\ud55c/\u00e9\\\U0001f980/', 'a\u2028b\n\0\\',
             'root/' + '\u00e9' * 4096 + '/\\')
    for host, candidate, root, project in product(flags, paths[:13], paths[:13], flags):
        yield 'root', host, candidate, root, project
    for is_root, here in product(flags, repeat=2):
        yield 'place', is_root, here
    for args in product(flags, flags, range(3), flags, flags, ages):
        yield 'known', *args
    for args in product(range(3), flags, flags, strings, strings):
        yield 'kind', *args
    for kind in range(4):
        yield 'git', kind
        yield 'plain', kind
    for name in paths:
        yield 'name', name
    for args in product(range(3), (None, *strings), (None, *strings)):
        yield 'branch', *args
    for args in product(range(3), range(4)):
        yield 'choose', *args
    for (known, loading), age in product(((False, False), (True, False), (True, True)), ages):
        yield 'stale', known, loading, age
        yield 'fresh', known, loading, age
    for args in product(strings, repeat=2):
        yield 'base', *args
    for args in product(flags, range(3), flags, flags):
        yield 'isolate', *args

    rng = random.Random(seed)
    for _ in range(count):
        path = ''.join(rng.choices(paths[:-1], k=rng.randrange(12)))
        name = ''.join(rng.choices(strings, k=rng.randrange(6)))
        yield 'name', path
        yield 'root', rng.choice(flags), path, rng.choice((path, path + '/')), rng.choice(flags)
        yield 'base', name, rng.choice((name, name + ' '))
        yield 'known', *rng.choices(flags, k=2), rng.randrange(3), *rng.choices(flags, k=2), rng.randrange(-20000, 40000)


def encode(value):
    if value is None:
        return '-'
    if isinstance(value, str):
        return 'x' + value.encode('utf-8').hex()
    return str(int(value))


def rust_runner(rustc, out, compiled=None, extra=()):
    out.mkdir(exist_ok=True)
    source = (HERE / 'harness.rs').read_text().replace('hand/wtchoice.rs', str(HERE / 'hand/wtchoice.rs'))
    flags = []
    if compiled:
        source = source.replace('@SOL@', str(compiled))
        flags += ['--cfg', 'pruv']
    main = out / 'main.rs'
    main.write_text(source, encoding='utf-8')
    exe = out / 'runner'
    execute([rustc, '-O', '--edition', '2021', '-C', 'target-cpu=native', *flags, main, '-o', exe, *extra])
    return exe


def build(g, backend, out, root=ROOT):
    out.mkdir(exist_ok=True)
    built = g.compile_pruv('rs', str(root), str(out), backend,
                           ['--manifest', str(root.with_name('pruv.json'))])
    if built['rc']:
        return None, built['errors'] or built['stderr'] or f'compiler exit {built["rc"]}'
    extra = []
    if built['ll']:
        extra, error = g.llvm_lto.host_objects(
            g.RUSTC, g.CLANG, built['ll'], Path(g.ROOT) / "pruvc/runtime.c", str(out), 'wtchoice', native=True)
        if error:
            raise RuntimeError(error)
    return rust_runner(g.RUSTC, out, built['rs'], extra), None


def check(exe, cases, expected, pruv=False):
    got = execute([exe, 'cases', WORK / 'cases.txt']).splitlines()
    if len(got) != len(expected):
        raise RuntimeError(f'Expected {len(expected)} results, received {len(got)}')
    differences = []
    for case, line, want in zip(cases, got, expected):
        columns = line.split('|')
        if len(columns) != 1 + pruv:
            raise RuntimeError(f'Unexpected result format: {line!r}')
        if columns[int(pruv)] != want:
            differences.append((case, want, columns[int(pruv)]))
        if pruv and columns[0] != want:
            raise RuntimeError(f'Unexpected hand result in paired runner: {case!r}')
    return differences


def mutants(g, backend, cases, expected):
    source = ROOT.read_text()
    killed = 0
    for name, old, new in MUTANTS:
        if source.count(old) != 1:
            raise RuntimeError(f'Expected one edit site for {name}')
        out = WORK / backend / ('mut_' + name)
        out.mkdir(exist_ok=True)
        root = out / 'root.pruv'
        root.write_text(source.replace(old, new))
        shutil.copyfile(HERE / 'pruv.json', out / 'pruv.json')
        exe, error = build(g, backend, out, root)
        if error:
            rejected = isinstance(error, list) and bool(error) and all(
                e.get('stage') == 'verify' and e.get('code') not in ('verify_unknown', 'verify_resource_limit', 'verify_timeout') for e in error)
            killed += rejected
            print(f'rs/{backend} {name}: ' +
                  ('verifier killed' if rejected else f'build failed: {error}'), flush=True)
        else:
            differences = check(exe, cases, expected, pruv=True)
            killed += bool(differences)
            detail = f'judge killed ({len(differences)} differences)' if differences else 'SURVIVED'
            print(f'rs/{backend} {name}: {detail}', flush=True)
    print(f'rs/{backend}: {killed}/{len(MUTANTS)} mutants killed', flush=True)
    return killed == len(MUTANTS)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--only', choices=['cases', 'mutants', 'perf'])
    parser.add_argument('--lair-copy', type=Path)
    parser.add_argument('--rounds', type=int, default=5)
    parser.add_argument('--seed', type=int, default=1)
    parser.add_argument('--random', type=int, default=1000)
    args = parser.parse_args()
    if args.rounds < 1 or args.random < 0:
        parser.error('Use positive rounds and a nonnegative random count')

    WORK.mkdir(exist_ok=True)
    os.environ['TMPDIR'] = str(WORK)
    failed = False
    if args.only != 'perf':
        cases = list(generate(args.seed, args.random))
        (WORK / 'cases.json').write_text(json.dumps(cases))
        (WORK / 'cases.txt').write_text(''.join(
            op + ' ' + ' '.join(map(encode, values)) + '\n' for op, *values in cases))
        expected = json.loads(execute(['node', HERE / 'judge.mjs', source_path(args.lair_copy),
                                       WORK / 'cases.json']))
        if len(expected) != len(cases):
            raise RuntimeError('Judge returned the wrong number of results')
        if args.only != 'mutants':
            rustc = shutil.which('rustc') or Path.home() / '.cargo/bin/rustc'
            differences = check(rust_runner(rustc, WORK / 'hand'), cases, expected)
            print(f'hand: {len(cases)} cases, {len(differences)} unexplained differences; {differences[:3]}',
                  flush=True)
            failed |= bool(differences)

    spec = importlib.util.spec_from_file_location('common', HERE.parent / 'supervisor/common.py')
    common = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(common)
    g, _ = common.configure(WORK)
    for _, backend in common.PAIRS:
        try:
            exe, error = build(g, backend, WORK / backend)
            if error:
                raise RuntimeError(error)
            if args.only in (None, 'cases'):
                differences = check(exe, cases, expected, pruv=True)
                print(f'rs/{backend}: {len(cases)} cases, {len(differences)} unexplained differences; '
                      f'{differences[:3]}', flush=True)
                failed |= bool(differences)
            if args.only in (None, 'mutants'):
                failed |= not mutants(g, backend, cases, expected)
            if args.only in (None, 'perf'):
                machine = 'PC Linux' if sys.platform == 'linux' else sys.platform
                print(f'rs/{backend} smoke, {machine}\n{execute([exe, "perf", args.rounds])}',
                      end='', flush=True)
        except (RuntimeError, subprocess.TimeoutExpired) as exc:
            failed = True
            print(f'rs/{backend}: {exc}', file=sys.stderr, flush=True)
    return int(failed)


if __name__ == '__main__':
    sys.exit(main())
