"""Build and judge the docaround port against Lair 8bd72631."""
import argparse
import importlib.util
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile

sys.dont_write_bytecode = True
HERE = Path(__file__).resolve().parent
LAIR = Path(os.environ.get('LAIR_REPO', str(Path.home() / 'Projects/lair')))
PIN = '8bd72631'
SOURCE = 'src/documents/preview.ts'
ROOT = HERE / 'root.pruv'
MANIFEST = HERE / 'pruv.json'
HAND = HERE / 'hand/docaround.rs'
MUTANTS = {
    'default-budget': ('{ return 262144; }', '{ return 262145; }'),
    'trailing-lf': ('if state.last != 10 { total_lines', 'if state.last != 11 { total_lines'),
    'skip-small-rebalance': ('else if after_need < after_budget {',
                             'else if after_need + 2 < after_budget {'),
    'before-edge': ('if edge == 10 { return 0; }', 'if edge == 11 { return 0; }'),
    'four-byte-lead': ('if b >= 240 { need = 4; }', 'if b >= 241 { need = 4; }'),
}


def command(args, *, input=None, check=True):
    return subprocess.run([str(arg) for arg in args], input=input, check=check,
                          text=True, encoding='utf-8', capture_output=True, timeout=600)


def prepare(args, work):
    if args.lair_copy:
        tree = args.lair_copy.resolve()
    else:
        tree = work / 'pinned'
        destination = tree / SOURCE
        destination.parent.mkdir(parents=True)
        destination.write_text(command(['git', '-C', LAIR, 'show', f'{PIN}:{SOURCE}']).stdout,
                               encoding='utf-8')
    print(command(['node', '--no-warnings', HERE / 'judge.mjs', 'prepare', work, tree]).stdout.strip(),
          flush=True)


def configure(work):
    spec = importlib.util.spec_from_file_location('l3_common', HERE.parent / 'supervisor/common.py')
    common = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(common)
    return common.configure(work)[0]


def harness(folder, rustc, solution=None, extra=()):
    folder.mkdir(parents=True, exist_ok=True)
    main = folder / 'main.rs'
    main.write_text((HERE / 'harness.rs').read_text().replace('@HAND@', str(HAND))
                    .replace('@SOL@', str(solution)))
    exe = folder / 'runner'
    flags = ('--cfg', 'hand_only') if solution is None else ()
    command([rustc, '-O', '--edition', '2021', main, '-o', exe, *extra, *flags])
    return exe


def compile_source(compiler, backend, folder, root=ROOT, manifest=MANIFEST):
    folder.mkdir(parents=True, exist_ok=True)
    return compiler.compile_pruv('rs', str(root), str(folder), backend,
                                 ['--manifest', str(manifest)])


def build(compiler, folder, compiled):
    extra = []
    if compiled['ll']:
        extra, error = compiler.build_llvm_objects(compiled['ll'], 'docaround', str(folder))
        if error:
            raise RuntimeError(error)
        extra = [*extra, '--cfg', 'pruv_llvm']
    return harness(folder, compiler.RUSTC, compiled['rs'], extra)


def compare(exe, work, lane):
    payload = (work / 'cases.txt').read_text()
    output = exe.parent / (lane + '.jsonl')
    output.write_text(command([exe, 'cases', lane], input=payload).stdout)
    verdict = command(['node', '--no-warnings', HERE / 'judge.mjs', 'check', work, output],
                      check=False)
    if verdict.stderr or not verdict.stdout:
        raise RuntimeError(verdict.stderr or 'Missing judge verdict')
    print(f'{lane}: {verdict.stdout.strip()}', flush=True)
    return verdict.returncode == 0


def mutants(compiler, backend, work, folder):
    source = ROOT.read_text()
    killed = 0
    for name, (old, new) in MUTANTS.items():
        assert source.count(old) == 1, name
        path = folder / name
        path.mkdir(parents=True)
        root, manifest = path / ROOT.name, path / MANIFEST.name
        root.write_text(source.replace(old, new))
        shutil.copyfile(MANIFEST, manifest)
        compiled = compile_source(compiler, backend, path, root, manifest)
        if compiled['rc']:
            diagnostics = compiled['errors']
            if not diagnostics or any(d.get('stage') != 'verify' for d in diagnostics):
                raise RuntimeError(f"{name}: unexpected compiler failure: {diagnostics or compiled['stderr']}")
            killed += 1
            print(f"rs/{backend} {name}: killed by verifier ({diagnostics[0]['code']}, line {diagnostics[0]['line']})",
                  flush=True)
            continue
        dead = not compare(build(compiler, path, compiled), work, 'pruv')
        killed += dead
        print(f'rs/{backend} {name}: {"killed by judge" if dead else "SURVIVED"}', flush=True)
    print(f'rs/{backend}: {killed}/{len(MUTANTS)} mutants killed', flush=True)
    return killed == len(MUTANTS)


def run(args, work):
    os.environ['TMPDIR'] = str(work)
    if args.only != 'perf':
        prepare(args, work)
    if args.hand_only or args.only != 'perf':
        rustc = shutil.which('rustc') or Path.home() / '.cargo/bin/rustc'
        hand = harness(work / 'hand', rustc)
        if args.only != 'perf' and not compare(hand, work, 'hand'):
            return 1
        if args.hand_only:
            if args.only in (None, 'perf'):
                print(command([hand, 'perf', args.rounds]).stdout.strip(), flush=True)
            return 0
    compiler = configure(work)
    good = True
    for backend in ('rust', 'llvm'):
        folder = work / backend
        try:
            compiled = compile_source(compiler, backend, folder)
            if compiled['rc']:
                raise RuntimeError(compiled['errors'] or compiled['stderr'])
            print(f'rs/{backend}: verified', flush=True)
            exe = build(compiler, folder, compiled)
            print(f'rs/{backend}: built', flush=True)
            if args.only != 'perf':
                if not compare(exe, work, 'pruv'):
                    good = False
                    continue
            if args.only in (None, 'mutants'):
                good &= mutants(compiler, backend, work, folder / 'mutants')
            if args.only in (None, 'perf'):
                print(command([exe, 'perf', args.rounds]).stdout.strip(), flush=True)
        except (RuntimeError, OSError, subprocess.SubprocessError) as error:
            print(f'rs/{backend}: {getattr(error, "stderr", None) or error}', file=sys.stderr, flush=True)
            good = False
    return int(not good)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--only', choices=['cases', 'mutants', 'perf'])
    parser.add_argument('--lair-copy', type=Path, help=f'tree containing {SOURCE} at {PIN}')
    parser.add_argument('--hand-only', action='store_true')
    parser.add_argument('--rounds', type=int, default=7)
    args = parser.parse_args()
    if args.rounds <= 0:
        parser.error('--rounds must be positive')
    if args.hand_only and args.only == 'mutants':
        parser.error('--only mutants needs the Pruv lanes')
    with tempfile.TemporaryDirectory(prefix='.run-', dir=HERE) as work:
        return run(args, Path(work))


if __name__ == '__main__':
    try:
        sys.exit(main())
    except (RuntimeError, OSError, subprocess.SubprocessError) as error:
        sys.exit(getattr(error, 'stderr', None) or str(error))
