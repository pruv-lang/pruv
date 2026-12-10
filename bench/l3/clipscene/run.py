#!/usr/bin/env python3
"""Check clipscene against the pinned Lair TypeScript and run a timing smoke test."""
import argparse
import importlib.util
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile

sys.dont_write_bytecode = True
HERE = Path(__file__).resolve().parent
ROOT = HERE / 'root.pruv'
MANIFEST = HERE / 'pruv.json'
HAND = HERE / 'hand/clipscene.rs'
JUDGE = HERE / 'judge.mjs'
LAIR = os.environ.get('LAIR_REPO', str(Path.home() / 'Projects/lair'))
PIN = '8bd72631'
SOURCES = ('src/renderer/clip-recorder.ts', 'src/shared/board-video.ts')
MUTANTS = {
    'cell_diff_exclusive': ('diff >= cell_diff() || diff <= -cell_diff()',
                            'diff > cell_diff() || diff < -cell_diff()'),
    'gray_red_weight': ('return (i64(r) * 77', 'return (i64(r) * 76'),
    'trim_latest_pair': ('next_gap < gap', 'next_gap <= gap'),
    'trim_drop_second_on_tie': ('score[second] < score[first]', 'score[second] <= score[first]'),
    'slice_wrap_to_first': ('if ms >= d { return scene_slices() - 1; }',
                            'if ms >= d { return 0; }'),
    'poster_latest_maximum': ('score[i] > score[best]) { best = i; }',
                              'score[i] >= score[best]) { best = i; }'),
}


def command(args, **kwargs):
    return subprocess.run([str(a) for a in args], text=True, timeout=120, **kwargs)


def prepare(args, work):
    source = args.lair_copy
    if source is None:
        source = work / 'lair'
        for name in SOURCES:
            path = source / name
            path.parent.mkdir(parents=True, exist_ok=True)
            pinned = command(['git', '-C', LAIR, 'show', f'{PIN}:{name}'],
                             capture_output=True, check=True)
            path.write_text(pinned.stdout, encoding='utf-8')
    command(['node', JUDGE, 'prepare', work, source, args.seed, args.random], check=True)


def configure(work):
    spec = importlib.util.spec_from_file_location('l3_common', HERE.parent / 'supervisor/common.py')
    common = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(common)
    compiler, _ = common.configure(work)
    compiler.RUSTC = os.environ.get('RUSTC', compiler.RUSTC)
    return compiler


def harness(path, rustc, solution=None, extra=(), llvm=False):
    path.mkdir(parents=True, exist_ok=True)
    main = path / 'main.rs'
    main.write_text((HERE / 'harness.rs').read_text()
                    .replace('@HAND@', json.dumps(str(HAND))[1:-1])
                    .replace('@SOL@', json.dumps(str(solution or HAND))[1:-1]))
    executable = path / 'runner'
    flags = ['--cfg', 'hand_only'] if solution is None else []
    if llvm:
        flags.extend(['--cfg', 'llvm_backend'])
    command([rustc, '-O', '--edition', '2021', main, '-o', executable, *flags, *extra], check=True)
    return executable


def build(compiler, path, backend, root=ROOT, manifest=MANIFEST):
    path.mkdir(parents=True, exist_ok=True)
    result = compiler.compile_pruv(
        'rs', str(root), str(path), backend,
        ['--manifest', str(manifest), '--proof-cache', str(path / 'proof'),
         '--module-cache', str(path / 'modules')], wall=90)
    if result['rc']:
        return None, result['errors'] or result['stderr']
    extra = []
    if result['ll']:
        extra, error = compiler.build_llvm_objects(result['ll'], 'clipscene', str(path))
        if error:
            raise RuntimeError(error)
    return harness(path, compiler.RUSTC, result['rs'], extra, llvm=backend == 'llvm'), None


def compare(executable, lane, work):
    output = executable.parent / (lane + '.txt')
    with (work / 'cases.txt').open() as inputs, output.open('w') as answers:
        command([executable, 'cases', lane], stdin=inputs, stdout=answers, check=True)
    print(f'{lane}: ', end='', flush=True)
    judged = command(['node', JUDGE, 'check', work, output])
    if judged.returncode not in (0, 2):
        judged.check_returncode()
    return judged.returncode == 0


def mutants(compiler, backend, work):
    source = ROOT.read_text()
    killed = 0
    for name, (old, new) in MUTANTS.items():
        assert source.count(old) == 1, name
        path = work / backend / 'mutants' / name
        path.mkdir(parents=True)
        root, manifest = path / ROOT.name, path / MANIFEST.name
        root.write_text(source.replace(old, new))
        shutil.copyfile(MANIFEST, manifest)
        executable, errors = build(compiler, path, backend, root, manifest)
        if errors:
            if not isinstance(errors, list) or not all(e.get('stage') == 'verify' for e in errors):
                raise RuntimeError(f'{name}: {errors}')
            outcome = 'verifier'
        else:
            outcome = 'cases' if not compare(executable, 'pruv', work) else 'SURVIVED'
        print(f'{name}: {outcome}', flush=True)
        killed += outcome != 'SURVIVED'
    print(f'rs/{backend}: {killed}/{len(MUTANTS)} mutants killed', flush=True)
    return killed == len(MUTANTS)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--lair-copy', type=Path)
    parser.add_argument('--only', choices=['hand', 'cases', 'mutants', 'perf'])
    parser.add_argument('--seed', type=int, default=1)
    parser.add_argument('--random', type=int, default=500)
    parser.add_argument('--rounds', type=int, default=3)
    args = parser.parse_args()
    if args.random < 0 or args.rounds < 1:
        parser.error('--random must be nonnegative and --rounds positive')

    with tempfile.TemporaryDirectory(prefix='.clipscene-', dir=HERE) as folder:
        work = Path(folder)
        os.environ['TMPDIR'] = folder
        if args.only != 'perf':
            prepare(args, work)
            rustc = os.environ.get('RUSTC') or shutil.which('rustc') or Path.home() / '.cargo/bin/rustc'
            if not compare(harness(work / 'hand', rustc), 'hand', work):
                return 1
            if args.only == 'hand':
                return 0
        compiler = configure(work)
        ok = True
        for backend in ('rust', 'llvm'):
            try:
                executable, errors = build(compiler, work / backend, backend)
                if errors:
                    raise RuntimeError(errors)
                print(f'rs/{backend}: verified and built', flush=True)
                if args.only != 'perf':
                    if not compare(executable, 'hand', work) or not compare(executable, 'pruv', work):
                        ok = False
                        continue
                if args.only in (None, 'mutants'):
                    ok &= mutants(compiler, backend, work)
                if args.only in (None, 'perf'):
                    command([executable, 'perf', args.rounds], check=True)
            except (RuntimeError, subprocess.SubprocessError) as exc:
                print(f'rs/{backend}: {exc}', file=sys.stderr)
                ok = False
    return int(not ok)


if __name__ == '__main__':
    try:
        sys.exit(main())
    except (OSError, RuntimeError, subprocess.SubprocessError) as exc:
        sys.exit(str(exc))
