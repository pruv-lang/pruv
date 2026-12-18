"""Compare the pinned Lair excerpt with hand Rust and both Pruv backends."""
import argparse
from collections import Counter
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
SOURCE = 'src/renderer/panels/update.ts'
MAX_SAFE_BOUND = 2**53
CHECKED = '1969-12-31T23:59:00.000Z'
MUTANTS = [
    ('ago_minute_boundary', 'if minutes < 60 { return Ago', 'if minutes <= 60 { return Ago'),
    ('result_no_log', 'if has_log { 2 } else { 0 }', 'if has_log { 0 } else { 0 }'),
    ('wait_skips_ready', 'phase == 3 || phase == 6 || phase == 8) {',
     'phase == 3 || phase == 8) {'),
    ('percent_rounds_up', 'return received * 100 / total;',
     'return (received * 100 + total - 1) / total;'),
    ('quote_drops_escape', '''out = string_push_str(move out, "'\\\\''");''',
     '''out = string_push_char(move out, '\\'');'''),
    ('basename_only_slash', r"if byte == b'/' || byte == b'\\' {", "if byte == b'/' {"),
]


def execute(cmd):
    p = subprocess.run([str(a) for a in cmd], text=True, encoding='utf-8', capture_output=True,
                       timeout=600)
    if p.returncode:
        raise RuntimeError(f'{cmd[0]} exited {p.returncode}\n{p.stdout}\n{p.stderr}')
    return p.stdout


def lair_excerpt(directory):
    raw = (directory / SOURCE).read_bytes().decode() if directory else execute(
        ['git', '-C', LAIR, 'show', f'{COMMIT}:{SOURCE}'])
    dest = WORK / 'update.ts'
    dest.write_bytes(''.join(raw.splitlines(keepends=True)[114:225]).encode())
    return dest


def generate(seed, count):
    for minutes in (-1441, -61, -1, 0, 1, 2, 58, 59, 60, 61, 119, 120, 1379, 1380,
                    1439, 1440, 1441, 2879, 2880, 144_000_000_000):
        yield 'A', minutes
    for outcome, reason, log, previous in product(range(5), (None, '', 'why'),
                                                    (None, '', 'log'), (None, '', 'old')):
        yield 'R', outcome, reason, log, previous
    for phase, waiting, startup, flags in product(range(9), range(3), range(3), range(512)):
        disabled, checked, saved, sandbox, url, version, apply, failed, restarting = [
            bool(flags & (1 << bit)) for bit in range(9)]
        yield ('L', phase, waiting, 'disabled' if disabled else '', startup,
               CHECKED if checked else '', '/tmp/한 file.deb' if saved else '', sandbox,
               'url' if url else '', 'v2' if version else '', None, 0, apply, failed, restarting)

    progress = list(product(range(110), range(1, 102)))
    progress += [(0, MAX_SAFE_BOUND), (MAX_SAFE_BOUND - 1, MAX_SAFE_BOUND),
                 (MAX_SAFE_BOUND, MAX_SAFE_BOUND), (MAX_SAFE_BOUND, 1)]
    for received, total in progress:
        yield 'P', received, total
        yield 'L', 4, 1, None, 0, None, None, False, None, None, total, received, False, False, False
    for total in (None, -2, 0):
        yield 'L', 4, 2, None, 0, None, None, False, None, None, total, -1, False, False, False
    strings = ['', "'", "''", "a'b'c", ' ', '\0', '\n', '/', '\\', 'dir/', 'dir\\',
               'a/b\\c', '\\a//b', 'é/🦀\\한', "한'🦀", 'e\u0301', 'a\u2028b']
    for value in strings:
        yield 'Q', value
        yield 'B', value
    rng = random.Random(seed)
    for _ in range(count):
        value = ''.join(rng.choices(strings, k=rng.randrange(20)))
        yield 'Q', value
        yield 'B', value
        yield 'A', rng.randrange(-2000, 200_000)
        received = rng.randrange(MAX_SAFE_BOUND + 1)
        total = rng.randrange(1, MAX_SAFE_BOUND + 1)
        yield 'P', received, total
        yield ('L', rng.randrange(9), rng.randrange(3), rng.choice((None, '', 'disabled')),
               rng.randrange(3), rng.choice((None, '', CHECKED)), value, bool(rng.randrange(2)),
               rng.choice((None, '', 'url')), rng.choice((None, '', 'v2')), total, received,
               *map(bool, rng.choices(range(2), k=3)))


def words(case):
    op, *args = case
    if op in ('Q', 'B'):
        return f'{op} x{args[0].encode().hex()}'
    return ' '.join([op, *(str(int(bool(v))) if isinstance(v, (bool, str)) or v is None
                           else str(v) for v in args)])


def rust_runner(rustc, out, compiled=None, extra=()):
    out.mkdir(exist_ok=True)
    source = (HERE / 'harness.rs').read_text().replace('@HAND@', str(HERE / 'hand/updateline.rs'))
    flags = []
    if compiled:
        source = source.replace('@SOL@', str(compiled))
        flags += ['--cfg', 'pruv']
    main = out / 'main.rs'
    main.write_text(source)
    exe = out / 'runner'
    execute([rustc, '-O', '--edition', '2021', *flags, main, '-o', exe, *extra])
    return exe


def build(g, backend, out, root=ROOT):
    out.mkdir(exist_ok=True)
    built = g.compile_pruv('rs', str(root), str(out), backend,
                           ['--manifest', str(root.with_name('pruv.json'))])
    if built['rc']:
        return None, built['errors'] or built['stderr']
    extra = []
    if built['ll']:
        extra, error = g.build_llvm_objects(built['ll'], 'updateline', str(out))
        if error:
            raise RuntimeError(error)
        extra += ['--cfg', 'pruv_llvm']
    return rust_runner(g.RUSTC, out, built['rs'], extra), None


def check(exe, cases, expected, pruv=False):
    got = execute([exe, 'cases', WORK / 'cases.txt']).splitlines()
    if len(got) != len(expected):
        raise RuntimeError(f'Expected {len(expected)} results, received {len(got)}')
    differences = []
    for case, line, (want, _) in zip(cases, got, expected):
        columns = line.split('|')
        if len(columns) != 1 + pruv:
            raise RuntimeError(f'Unexpected result format: {line!r}')
        if columns[int(pruv)] != want:
            differences.append((case, want, columns[int(pruv)]))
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
            rejected = isinstance(error, list) and all(
                e.get('stage') == 'verify' and e.get('code') not in ('verify_unknown', 'verify_resource_limit', 'verify_timeout') for e in error)
            killed += rejected
            print(f'rs/{backend} {name}: ' +
                  ('verifier killed' if rejected else f'build failed: {error}'), flush=True)
        else:
            diffs = check(exe, cases, expected, pruv=True)
            killed += bool(diffs)
            print(f'rs/{backend} {name}: {len(diffs)} differences'
                  + ('' if diffs else ' (SURVIVED)'), flush=True)
    print(f'rs/{backend}: {killed}/{len(MUTANTS)} mutants killed', flush=True)
    return killed == len(MUTANTS)


def main():
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument('--only', choices=['cases', 'mutants', 'perf'])
    ap.add_argument('--lair-copy', type=Path)
    ap.add_argument('--rounds', type=int, default=5)
    ap.add_argument('--seed', type=int, default=1)
    ap.add_argument('--random', type=int, default=1000)
    ap.add_argument('--hand-only', action='store_true')
    args = ap.parse_args()
    if args.rounds < 1 or args.random < 0:
        ap.error('Use positive rounds and nonnegative random count')
    if args.hand_only and args.only not in (None, 'cases'):
        ap.error('--hand-only supports cases')
    WORK.mkdir(exist_ok=True)
    os.environ['TMPDIR'] = str(WORK)
    local = WORK / 'target/release/pruvc'
    if local.is_file():
        os.environ.setdefault('PRUVC_RS', str(local))
    failed = False
    if args.only != 'perf':
        cases = list(generate(args.seed, args.random))
        (WORK / 'cases.json').write_text(json.dumps(cases))
        (WORK / 'cases.txt').write_text(''.join(words(c) + '\n' for c in cases))
        expected = json.loads(execute(['node', HERE / 'judge.mjs', lair_excerpt(args.lair_copy),
                                       WORK / 'cases.json']))
        assert len(expected) == len(cases)
        kd = sum(known for _, known in expected)
        print(f'{len(cases)} cases {dict(Counter(c[0] for c in cases))}, KD-1: {kd}', flush=True)
        if args.only != 'mutants':
            rustc = shutil.which('rustc') or Path.home() / '.cargo/bin/rustc'
            diffs = check(rust_runner(rustc, WORK / 'hand'), cases, expected)
            print(f'hand: {len(diffs)} unexplained differences; {diffs[:3]}', flush=True)
            failed |= bool(diffs)
    if args.hand_only:
        return int(failed)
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
                diffs = check(exe, cases, expected, pruv=True)
                print(f'rs/{backend}: {len(cases)} cases, {len(diffs)} unexplained differences, '
                      f'KD-1: {kd}; {diffs[:3]}', flush=True)
                failed |= bool(diffs)
            if args.only in (None, 'mutants'):
                failed |= not mutants(g, backend, cases, expected)
            if args.only in (None, 'perf'):
                if sys.platform == 'darwin':
                    print(f'rs/{backend}: performance smoke skipped on macOS', flush=True)
                else:
                    print(f'rs/{backend} perf\n{execute([exe, "perf", args.rounds])}', end='', flush=True)
        except (RuntimeError, subprocess.TimeoutExpired) as exc:
            failed = True
            print(f'rs/{backend}: {exc}', file=sys.stderr, flush=True)
    return int(failed)


if __name__ == '__main__':
    sys.exit(main())
