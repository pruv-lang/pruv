#!/usr/bin/env python3
"""Judge schedule-log index plans with pinned Lair source and both Pruv backends."""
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
REPO = HERE.parents[2]
ROOT = HERE / 'root.pruv'
MANIFEST = HERE / 'pruv.json'
HAND = HERE / 'hand/schedlog.rs'
LAIR = Path(os.environ.get('LAIR_REPO', str(Path.home() / 'Projects/lair')))
PIN = 'dc75b4738'
SOURCE = 'src/renderer/schedule-local-log.ts'
PERF_CELLS = [('merge_first', 50), ('merge_first', 500), ('visible_rows', 50), ('visible_rows', 500), ('group', 500)]
# (name, Pruv text, Pruv replacement, hand text, hand replacement)
MUTANTS = [
    ('first_overlap', 'from = i + 1;', 'if from == len(old) { from = i + 1; }',
     'from = i + 1;', 'if from == old.len() { from = i + 1; }'),
    ('tie_right_first', 'vec_get::<usize>(src, i)) >= row_at', 'vec_get::<usize>(src, i)) > row_at',
     'src[i]) >= row_at', 'src[i]) > row_at'),
    ('exclude_at_floor', 'Some(f) => at >= f,', 'Some(f) => at > f,',
     'Some(f) => at >= f,', 'Some(f) => at > f,'),
    ('group_local_command', '&& !string_eq(lead.action, "local-command");', ';',
     '&& lead.action != "local-command"', ''),
    ('group_across_run', 'if row < run_count {\n    return false;', 'if row < run_count {\n    return true;',
     'if row < run_count {\n        return false;', 'if row < run_count {\n        return true;'),
    ('ignore_label', '&& string_eq(lead.label, item.label) ', '',
     '&& lead.label == item.label ', ''),
    ('ignore_result', '&& same_outcome(lead.result, item.result)', '',
     '&& same_outcome(lead.result, item.result)', ''),
    ('lead_count_long', 'Fold::Lead(size)', 'Fold::Lead(size + 1)',
     'Fold::Lead(size)', 'Fold::Lead(size + 1)'),
]

def command(argv, **kwargs):
    return subprocess.run([str(x) for x in argv], text=True, encoding='utf-8',
                          capture_output=True, timeout=600, **kwargs)


def checked(argv, **kwargs):
    result = command(argv, **kwargs)
    if result.returncode:
        raise RuntimeError(result.stdout + result.stderr)
    return result.stdout


def max_rss(argv):
    """Peak resident set of one child, in KiB on Linux and bytes on macOS (compare within one machine)."""
    child = subprocess.Popen([str(x) for x in argv], stdout=subprocess.DEVNULL)
    _, status, usage = os.wait4(child.pid, 0)
    child.returncode = os.waitstatus_to_exitcode(status)
    if child.returncode:
        raise RuntimeError(f'{argv}: exit {child.returncode}')
    return usage.ru_maxrss


def prepare(args, work):
    pinned = args.lair_copy.resolve() if args.lair_copy else work / 'pinned'
    if not args.lair_copy:
        path = pinned / SOURCE
        path.parent.mkdir(parents=True)
        path.write_text(checked(['git', '-C', LAIR, 'show', f'{PIN}:{SOURCE}']), encoding='utf-8')
    print(checked(['node', HERE / 'judge.mjs', 'prepare', work, pinned, args.seed, args.random]).strip())
    return (work / 'cases.txt').read_text(encoding='utf-8')


def harness(path, rustc, solution=None, extra=(), hand=HAND):
    path.mkdir(parents=True, exist_ok=True)
    main = path / 'main.rs'
    source = (HERE / 'harness.rs').read_text()
    main.write_text(source.replace('"@SOL@"', json.dumps(str(solution or hand), ensure_ascii=False))
                    .replace('"@HAND@"', json.dumps(str(hand), ensure_ascii=False)))
    exe = path / 'runner'
    cfg = ['--cfg', 'hand_only'] if solution is None else []
    checked([rustc, '-O', '--edition', '2021', '-C', 'target-cpu=native', *cfg, main, '-o', exe, *extra])
    return exe


def compare(exe, work, inputs, mutant=False):
    output = exe.parent / 'answers.txt'
    output.write_text(checked([exe, 'cases'], input=inputs))
    judge = command(['node', HERE / 'judge.mjs', 'check', work, output])
    if judge.returncode == 0:
        print(judge.stdout.strip())
        return not mutant
    if mutant and judge.returncode == 1 and ' differences' in judge.stdout:
        print(judge.stdout.strip())
        return True
    raise RuntimeError(judge.stdout + judge.stderr)


def configure():
    spec = importlib.util.spec_from_file_location('l3_g2', REPO / 'bench/g2/run.py')
    g = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(g)
    compiler = Path(os.environ.get('PRUVC_RS', REPO / 'pruvc-rs/target/release/pruvc')).resolve()
    if not compiler.is_file():
        raise RuntimeError('Build pruvc-rs on the test PC or set PRUVC_RS to an existing binary')
    g.COMPILERS['rs'] = [str(compiler)]
    return g


def build(g, backend, path, root=ROOT, manifest=MANIFEST):
    path.mkdir(parents=True, exist_ok=True)
    result = g.compile_pruv('rs', str(root), str(path), backend, ['--manifest', str(manifest)])
    if result['rc']:
        return None, result['errors'] or result['stderr']
    extra = []
    if result['ll']:
        extra, error = g.llvm_lto.host_objects(
            g.RUSTC, g.CLANG, result['ll'], Path(g.ROOT) / "pruvc/runtime.c", str(path), 'schedlog', native=True)
        if error:
            raise RuntimeError(error)
    return harness(path, g.RUSTC, result['rs'], extra), None


def mutation(source, before, after):
    if source.count(before) != 1:
        raise RuntimeError(f'Mutation site must be unique: {before}')
    return source.replace(before, after)


def mutants(work, base, inputs, rustc, backend=None, g=None):
    ok = True
    for name, pruv_old, pruv_new, hand_old, hand_new in MUTANTS:
        path = base / name
        path.mkdir(parents=True)
        if backend is None:
            hand = path / 'mutant.rs'
            hand.write_text(mutation(HAND.read_text(), hand_old, hand_new))
            exe = harness(path, rustc, hand=hand)
        else:
            root = path / 'root.pruv'
            manifest = path / 'pruv.json'
            root.write_text(mutation(ROOT.read_text(), pruv_old, pruv_new))
            shutil.copyfile(MANIFEST, manifest)
            exe, error = build(g, backend, path, root, manifest)
            if error:
                if isinstance(error, list) and all(e.get('stage') == 'verify'
                                                    and e.get('code') not in ('verify_unknown', 'verify_resource_limit', 'verify_timeout') for e in error):
                    print(f'{name}: killed by verifier')
                    continue
                raise RuntimeError(f'{name}: {error}')
        killed = compare(exe, work, inputs, mutant=True)
        print(f'{name}: ' + ('killed by cases' if killed else 'SURVIVED'))
        ok &= killed
    return ok


def run(args, work):
    os.environ['TMPDIR'] = str(work)
    rustc = shutil.which('rustc') or Path.home() / '.cargo/bin/rustc'
    cases = args.only != 'perf'
    mutate = args.only in (None, 'mutants')
    perf = args.only in (None, 'perf')
    ok = True
    if cases:
        inputs = prepare(args, work)
        print('Standalone hand Rust')
        compare(harness(work / 'hand', rustc), work, inputs)
        if args.hand_only and mutate:
            ok &= mutants(work, work / 'hand-mutants', inputs, rustc)
    if args.hand_only:
        return ok
    g = configure()
    for backend in ('rust', 'llvm') if args.backend == 'both' else (args.backend,):
        path = work / backend
        try:
            exe, error = build(g, backend, path)
            if error:
                raise RuntimeError(str(error))
            print(f'rs/{backend}: verified and built')
            if cases:
                compare(exe, work, inputs)
            if mutate:
                ok &= mutants(work, path / 'mutants', inputs, rustc, backend, g)
            if perf:
                for cell, n in PERF_CELLS:
                    print(f'rs/{backend} ' + checked([exe, 'perf', cell, n, args.rounds, args.calls]).strip())
                    rss = [max_rss([exe, 'mem', lane, cell, n, args.calls]) for lane in ('hand', 'pruv')]
                    print(f'rs/{backend} {cell} {n}: max RSS hand {rss[0]}, Pruv {rss[1]}, {rss[1] / rss[0]:.3f}x')
        except (RuntimeError, subprocess.TimeoutExpired) as exc:
            print(f'rs/{backend}: {exc}', file=sys.stderr)
            ok = False
    return ok


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--only', choices=['cases', 'mutants', 'perf'])
    parser.add_argument('--backend', choices=['both', 'rust', 'llvm'], default='both')
    parser.add_argument('--hand-only', action='store_true')
    parser.add_argument('--lair-copy', type=Path, help='directory containing the pinned src/ file')
    parser.add_argument('--seed', type=int, default=1)
    parser.add_argument('--random', type=int, default=500)
    parser.add_argument('--rounds', type=int, default=7)
    parser.add_argument('--calls', type=int, default=500)
    args = parser.parse_args()
    if args.random < 0 or args.rounds < 1 or args.calls < 1 or (args.hand_only and args.only == 'perf'):
        parser.error('invalid trial counts or performance lane')
    try:
        with tempfile.TemporaryDirectory(prefix='.run-', dir=HERE) as work:
            return int(not run(args, Path(work)))
    except (OSError, RuntimeError, subprocess.TimeoutExpired) as exc:
        print(exc, file=sys.stderr)
        return 1


if __name__ == '__main__':
    sys.exit(main())
