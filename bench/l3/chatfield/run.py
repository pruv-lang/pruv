"""Verify and compare the chat field port against pinned Lair source."""
import argparse
import importlib.util
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys

sys.dont_write_bytecode = True
HERE = Path(__file__).resolve().parent
ROOT = HERE / 'root.pruv'
HAND = HERE / 'hand/chatfield.rs'
MANIFEST = HERE / 'pruv.json'
SOURCE = 'src/renderer/chat-ref-field.ts'
PIN = '8bd72631'
LAIR = Path(os.environ.get('LAIR_REPO', str(Path.home() / 'Projects/lair')))
MUTANTS = {
    'skip-first-gap': ('if !set_contains::<i64>(set, n) { return n; }',
                       'if !set_contains::<i64>(set, n) { return n + 1; }'),
    'move-touching-end': ('if end <= a {', 'if end < a {'),
    'ignore-high-surrogate': ('{ high = 1; }', '{ high = 0; }'),
    'ignore-low-surrogate': ('{ low = 1; }', '{ low = 0; }'),
}


def command(args, *, check=True, input=None):
    return subprocess.run([str(arg) for arg in args], text=True, input=input,
                          capture_output=True, check=check, timeout=600)


def structure():
    declarations = re.compile(r'^(?:pub )?fn (\w+)', re.M)
    patterns = {'if': r'\bif\b', 'while': r'\bwhile\b'}
    patterns.update({
        'new_string': (r'String::new\(', r'\bstring_new\('),
        'new_vector': (r'Vec::new\(', r'\bvec_new::<i64>\('),
        'new_set': (r'HashSet::new\(', r'\bset_new::<i64>\('),
        'append_string': (r'\.push_str\(', r'\bstring_push_str\('),
        'append_vector': (r'\.push\(', r'\bvec_push::<i64>\('),
        'insert_set': (r'\.insert\(', r'\bset_insert::<i64>\('),
    })
    def shapes(path, lane):
        source = re.sub(r'//[^\n]*', '', path.read_text())
        parts = declarations.split(source)[1:]
        return [
            (name, tuple(len(re.findall(p if isinstance(p, str) else p[lane], body))
                         for p in patterns.values()))
            for name, body in zip(parts[::2], parts[1::2])
        ]
    hand, pruv = shapes(HAND, 0), shapes(ROOT, 1)
    if hand != pruv:
        diff = [(h, p) for h, p in zip(hand, pruv) if h != p]
        raise RuntimeError(f'structure differs in {list(patterns)}: {diff}, functions {len(hand)}/{len(pruv)}')
    copied = (HERE.parents[1] / 'l0/chat_ref.pruv').read_text()
    helpers = ROOT.read_text().split('pub fn same_spans', 1)[0].split('\n', 1)[1].strip()
    assert helpers in copied, 'space and next must match bench/l0/chat_ref.pruv'
    print(f'structure: {len(hand)} functions, 0 differences in order, branches, loops, allocation and insertion sites')


def prepare(args, work):
    if args.lair_copy:
        source = args.lair_copy.resolve()
    else:
        source = work / 'pinned'
        dst = source / SOURCE
        dst.parent.mkdir(parents=True, exist_ok=True)
        dst.write_text(command(['git', '-C', LAIR, 'show', f'{PIN}:{SOURCE}']).stdout)
    print(command(['node', HERE / 'judge.mjs', source, work, 'prepare',
                   f'{args.seed}:{args.random}']).stdout.strip(), flush=True)


def configure(work):
    spec = importlib.util.spec_from_file_location('l3_common', HERE.parent / 'supervisor/common.py')
    common = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(common)
    return common.configure(work)[0]


def harness(path, generated=None, extra=(), rustc=None, llvm=False):
    path.mkdir(parents=True, exist_ok=True)
    main = path / 'main.rs'
    main.write_text((HERE / 'harness.rs').read_text().replace('@HAND@', str(HAND))
                    .replace('@SOL@', str(generated or HAND)))
    executable = path / 'runner'
    rustc = rustc or shutil.which('rustc') or Path.home() / '.cargo/bin/rustc'
    flags = ['--cfg', 'hand_only'] if generated is None else []
    if llvm:
        flags.extend(['--cfg', 'llvm'])
    command([rustc, '-O', '--edition', '2021', main, '-o', executable, *flags, *extra])
    return executable


def build(g, backend, path, root=ROOT, manifest=MANIFEST):
    path.mkdir(parents=True, exist_ok=True)
    compiled = g.compile_pruv('rs', str(root), str(path), backend, ['--manifest', str(manifest)])
    if compiled['rc']:
        return None, compiled['errors'] or compiled['stderr']
    extra = []
    if compiled['ll']:
        extra, error = g.build_llvm_objects(compiled['ll'], 'chatfield', str(path))
        if error:
            raise RuntimeError(error)
    return harness(path, compiled['rs'], extra, g.RUSTC, llvm=bool(compiled['ll'])), None


def compare(executable, work, lanes, *, mutant=False):
    output = executable.parent / 'answers.txt'
    output.write_text(command([executable, 'cases'], input=(work / 'cases.txt').read_text()).stdout)
    ok = True
    for lane in lanes:
        judge = command(['node', HERE / 'judge.mjs', '-', work, 'check', output, lane], check=False)
        if judge.returncode and 'differences' not in judge.stdout:
            raise RuntimeError(judge.stderr or 'judge failed without a comparison')
        print(f'{"hand" if lane == 0 else "Pruv"}: {judge.stdout.strip()}')
        if judge.returncode and not mutant:
            print(judge.stderr.strip(), file=sys.stderr)
        ok &= judge.returncode == 0
    return ok


def mutants(g, backend, path, work):
    source = ROOT.read_text()
    killed = 0
    for name, (old, new) in MUTANTS.items():
        assert source.count(old) == 1, name
        folder = path / name
        folder.mkdir(parents=True, exist_ok=True)
        root, manifest = folder / 'root.pruv', folder / 'pruv.json'
        root.write_text(source.replace(old, new))
        shutil.copyfile(MANIFEST, manifest)
        executable, error = build(g, backend, folder, root, manifest)
        rejected = isinstance(error, list) and all(e.get('stage') == 'verify' for e in error)
        if error and not rejected:
            raise RuntimeError(f'{name}: unexpected compiler failure: {error}')
        dead = rejected or not compare(executable, work, [1], mutant=True)
        killed += dead
        print(f'rs/{backend} {name}: ' + ('verifier' if rejected else 'cases' if dead else 'SURVIVED'))
    print(f'rs/{backend}: {killed}/{len(MUTANTS)} mutants killed')
    return killed == len(MUTANTS)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--only', choices=['structure', 'cases', 'mutants', 'perf'])
    parser.add_argument('--backend', choices=['rust', 'llvm', 'both'], default='both')
    parser.add_argument('--hand-only', action='store_true', help='run only the hand differential cases')
    parser.add_argument('--lair-copy', type=Path, help='directory containing the pinned src/ tree')
    parser.add_argument('--seed', type=int, default=1)
    parser.add_argument('--random', type=int, default=1000)
    parser.add_argument('--rounds', type=int, default=5)
    args = parser.parse_args()
    if args.random < 0 or args.rounds < 1:
        parser.error('random must be nonnegative and rounds must be positive')
    if args.hand_only and args.only != 'cases':
        parser.error('--hand-only requires --only cases')
    structure()
    if args.only == 'structure':
        return 0
    work = HERE / '.scratch'
    work.mkdir(exist_ok=True)
    os.environ['TMPDIR'] = str(work)
    cases = args.only in (None, 'cases', 'mutants')
    if cases:
        prepare(args, work)
        if not compare(harness(work / 'hand'), work, [0]):
            return 1
    if args.hand_only:
        return 0
    g = configure(work)
    ok = True
    for backend in ('rust', 'llvm') if args.backend == 'both' else (args.backend,):
        path = work / backend
        try:
            executable, error = build(g, backend, path)
            if error:
                raise RuntimeError(str(error))
            print(f'rs/{backend}: verified and built', flush=True)
            if cases and not compare(executable, work, [0, 1]):
                ok = False
                continue
            if args.only in (None, 'mutants'):
                ok &= mutants(g, backend, path / 'mutants', work)
            if args.only in (None, 'perf'):
                for cell in ('pick-M', 'shift-L', 'compare-L', 'visible-M'):
                    result = command([executable, 'perf', cell, args.rounds], check=False)
                    print(result.stdout.strip() if not result.returncode else
                          f'{cell} smoke failed: {result.stderr.strip()}')
        except (RuntimeError, subprocess.SubprocessError) as exc:
            print(f'rs/{backend}: {getattr(exc, "stderr", None) or exc}', file=sys.stderr)
            ok = False
    return int(not ok)


if __name__ == '__main__':
    try:
        sys.exit(main())
    except subprocess.CalledProcessError as exc:
        sys.exit(exc.stderr or str(exc))
