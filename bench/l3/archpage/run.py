#!/usr/bin/env python3
"""Compare the archive page ports with Lair, check mutants, or time the two backends."""
import argparse
import importlib.util
import itertools
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile

sys.dont_write_bytecode = True
HERE = Path(__file__).resolve().parent
LAIR = Path('/Users/spica4345/Projects/lair')
COMMIT = '0441a2dc'
ARCHIVE = Path('src/backend/migrate/archive-db.ts')
OUTIMPL = 'impl Ints for sol::pruv_owned::PruvOwned<i64> { fn ints(&self) -> &[i64] { self.as_slice() } }'
MUTANTS = [
    ('page_more_at_equal', 'if next < total {', 'if next <= total {'),
    ('cut_ignore_newline', 'if bytes[k - 1] == 10 {', 'if bytes[k - 1] == 11 {'),
    ('cut_skip_utf8_backoff', 'if b < 128 || b > 191 {', 'if b < 192 || b > 255 {'),
    ('plan_short_resumed_piece', 'rest = len - pos;',
     'rest = len - pos; if i > 0 && pos > 0 { rest = rest - 1; }'),
    ('plan_cut_forget_from', 'next_from = pos + taken;', 'next_from = taken;'),
    ('counts_drop_value', 'val = vals[i];', 'val = 0;'),
]


class CompileError(RuntimeError):
    pass


def build(g, backend, src, out):
    out.mkdir()
    manifest = src.with_name('pruv.json')
    flags = ['--manifest', str(manifest)]
    built = g.compile_pruv('rs', str(src), str(out), backend, flags, wall=120)
    if built['rc']:
        if built['errors']:
            raise CompileError(json.dumps(built['errors']))
        raise RuntimeError(built['stderr'])
    extra = []
    if built['ll']:
        extra, err = g.build_llvm_objects(built['ll'], 'archpage', str(out))
        if err:
            raise RuntimeError(err)
    harness = out / 'main.rs'
    harness.write_text((HERE / 'harness.rs').read_text()
                       .replace('@SOL@', built['rs'])
                       .replace('@HAND@', str(HERE / 'hand/archpage.rs'))
                       .replace('@OUTIMPL@', OUTIMPL if built['ll'] else ''))
    exe = out / 'runner'
    result = subprocess.run([g.RUSTC, '-O', '--edition', '2021', str(harness), '-o', str(exe), *extra],
                            capture_output=True, text=True, timeout=120)
    if result.returncode:
        raise RuntimeError(result.stderr)
    return exe


def prepare_cases(args, work):
    if args.lair_copy:
        source = args.lair_copy.resolve() / ARCHIVE
    else:
        source = work / ARCHIVE.name
        with source.open('wb') as out:
            subprocess.run(['git', '-C', str(LAIR), 'show', f'{COMMIT}:{ARCHIVE}'],
                           stdout=out, check=True, timeout=15)
    subprocess.run(['node', str(HERE / 'judge.mjs'), str(source), str(work), str(args.seed)],
                   check=True, timeout=120)


def compare(exe, work, lanes):
    differences = dict.fromkeys(lanes, 0)
    examples = []
    got_path = exe.parent / 'got.txt'
    with (work / 'cases.txt').open('rb') as inputs, got_path.open('wb') as got:
        subprocess.run([str(exe), 'cases'], stdin=inputs, stdout=got, check=True, timeout=120)
    count = 0
    with (work / 'expected.txt').open() as expected, got_path.open() as got, (work / 'cases.txt').open() as inputs:
        for index, (want, output, case) in enumerate(itertools.zip_longest(expected, got, inputs), 1):
            if None in (want, output, case):
                raise RuntimeError(f'Line count mismatch at case {index}')
            count += 1
            hand, pruv = output.rstrip('\n').split('|')
            for lane, value in [('hand', hand), ('pruv', pruv)]:
                if lane in lanes and value != want.rstrip('\n'):
                    differences[lane] += 1
                    if len(examples) < 4:
                        examples.append(f'{lane} case {index} ({case[:120].strip()}): '
                                        f'wanted {want[:100]!r}, got {value[:100]!r}')
    return count, differences, examples


def run_judge(g, work):
    failed = False
    for backend in ('rust', 'llvm'):
        try:
            exe = build(g, backend, HERE / 'root.pruv', work / backend)
            count, diffs, examples = compare(exe, work, ('hand', 'pruv'))
            print(f'rs/{backend}: {count} cases, unexplained differences {diffs}', flush=True)
            for example in examples:
                print(example)
            failed |= any(diffs.values())
        except (RuntimeError, subprocess.SubprocessError) as exc:
            print(f'rs/{backend}: {exc}', file=sys.stderr, flush=True)
            failed = True
    return int(failed)


def run_mutants(g, work):
    source = (HERE / 'root.pruv').read_text()
    failed = False
    for name, old, new in MUTANTS:
        assert source.count(old) == 1, name
        folder = work / name
        folder.mkdir()
        root = folder / 'root.pruv'
        root.write_text(source.replace(old, new))
        root.with_name('pruv.json').write_text((HERE / 'pruv.json').read_text())
        try:
            exe = build(g, 'rust', root, folder / 'out')
        except CompileError as exc:
            print(f'{name}: rejected ({exc})', flush=True)
            continue
        _, diff, _ = compare(exe, work, ('pruv',))
        print(f'{name}: detected ({diff["pruv"]} cases)' if diff['pruv'] else f'{name}: SURVIVED', flush=True)
        failed |= diff['pruv'] == 0
    return int(failed)


def run_perf(g, work, rounds, sizes):
    for backend in ('rust', 'llvm'):
        exe = build(g, backend, HERE / 'root.pruv', work / backend)
        result = subprocess.run([str(exe), 'perf', str(rounds), *map(str, sizes)],
                                capture_output=True, text=True, timeout=1800)
        if result.returncode:
            raise RuntimeError(f'rs/{backend}: perf exited {result.returncode}\n{result.stderr}')
        print(f'rs/{backend} median nanoseconds over {rounds} rounds')
        print(result.stdout, end='', flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--only', choices=['judge', 'mutants', 'perf'], default='judge')
    parser.add_argument('--seed', type=int, default=1)
    parser.add_argument('--lair-copy', type=Path, help=f'checkout holding {ARCHIVE} from {COMMIT}')
    parser.add_argument('--sizes', default='10000,100000,1000000',
                        help='message count, cut calls per round, page tail calls per round')
    parser.add_argument('--rounds', type=int, default=9)
    args = parser.parse_args()
    sizes = [int(n) for n in args.sizes.split(',')]
    if len(sizes) != 3 or min(sizes) <= 0 or args.rounds <= 0:
        parser.error('three positive sizes and a positive round count are required')
    spec = importlib.util.spec_from_file_location('archpage_common', HERE.parent / 'supervisor/common.py')
    common = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(common)
    with tempfile.TemporaryDirectory(prefix='.archpage-', dir=HERE) as temp:
        work = Path(temp)
        g, _ = common.configure(work)
        g.RUSTC = os.environ.get('RUSTC', g.RUSTC)
        if args.only == 'perf':
            run_perf(g, work, args.rounds, sizes)
            return 0
        prepare_cases(args, work)
        if args.only == 'mutants':
            return run_mutants(g, work)
        return run_judge(g, work)


if __name__ == '__main__':
    try:
        sys.exit(main())
    except (OSError, RuntimeError, subprocess.SubprocessError) as exc:
        sys.exit(str(exc))
