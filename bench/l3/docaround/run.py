"""Build and judge the docaround port against Lair dc75b4738. LAIR_REPO names the Lair checkout (default ~/Projects/lair)."""
import argparse
import hashlib
import importlib.util
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys
import tempfile

sys.dont_write_bytecode = True
HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
sys.path.insert(0, str(REPO / 'tests'))
import llvm_lto  # noqa: E402

LAIR_COMMIT = 'dc75b4738'
LAIR = Path(os.environ.get('LAIR_REPO', Path.home() / 'Projects/lair'))
SOURCE = 'src/documents/preview.ts'
# The judged lines: (first, last, sha256 of the lines joined by '\n').
RANGE = (101, 220, 'edad7befeaaaf01d36c79b9425aa0c668dd123f3806e129e612fff83c9360bd0')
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
    'window-past-end': ('if total_lines == 0 || state.from > total_lines {',
                        'if total_lines == 0 || state.from > total_lines + 1 {'),
    'target-start-past': ('Some(t) => { if !past { target_start = t; } }', 'Some(t) => { target_start = t; }'),
    'end-offset-target': ('if s.newlines == s.to { s.end_offset', 'if s.newlines == s.target { s.end_offset'),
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
        destination.write_text(command(['git', '-C', LAIR, 'show', f'{LAIR_COMMIT}:{SOURCE}']).stdout,
                               encoding='utf-8')
    first, last, digest = RANGE
    lines = (tree / SOURCE).read_text(encoding='utf-8').split('\n')[first - 1:last]
    assert hashlib.sha256('\n'.join(lines).encode()).hexdigest() == digest, f'{SOURCE} {first}-{last}'
    print(f'source: {len(lines)} lines of {SOURCE} match {LAIR_COMMIT} (number, hash)', flush=True)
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
        extra, error = llvm_lto.host_objects(str(compiler.RUSTC), os.environ.get('PRUV_CLANG') or compiler.CLANG,
                                             compiled['ll'], REPO / 'pruvc/runtime.c', str(folder), 'docaround')
        if error:
            raise RuntimeError(error)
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


def check_structure():
    """root.pruv against the hand: the same fns and the same types (with member names) in file order, and per fn the
    same count of loops."""
    hand = re.sub(r'//[^\n]*', '', HAND.read_text())
    root = re.sub(r'(?m)^\s*//[^\n]*', '', ROOT.read_text())

    def fns(src):
        return re.findall(r'^(?:pub )?fn (\w+)', src, re.M)

    def types(src):
        out = []
        for kind, name, body in re.findall(r'^(?:pub )?(struct|enum) (\w+) \{(.*?)\}', src, re.M | re.S):
            members = [m.strip() for m in body.split(',') if m.strip()]
            out.append((kind, name, tuple(re.sub(r'^pub ', '', m).replace(' ', '') for m in members)))
        return out

    def loops(src, name):
        start = re.search(rf'^(?:pub )?fn {name}\b', src, re.M).start()
        following = re.search(r'^(?:pub )?fn ', src[start + 1:], re.M)
        body = src[start:start + 1 + following.start()] if following else src[start:]
        return len(re.findall(r'\bwhile ', body))

    diffs = 0
    hf, rf = fns(hand), fns(root)
    if hf != rf:
        diffs += 1
        print(f'fns differ: hand {hf}\n  root {rf}')
    ht, rt = types(hand), types(root)
    if ht != rt:
        diffs += 1
        print(f'types differ: hand {ht}\n  root {rt}')
    for name in hf:
        if name in rf and loops(hand, name) != loops(root, name):
            diffs += 1
            print(f'  {name}: loop count differs')
    print(f'structure diff vs hand: {diffs} ({len(hf)} fns, {len(ht)} types)', flush=True)
    return not diffs


def memory(exe, cell, lane):
    """allocations, peak heap growth and the max RSS (KB) of one cell of one lane in its own process"""
    process = subprocess.Popen([str(exe), 'mem', cell, lane], stdout=subprocess.PIPE, text=True)
    out = process.stdout.read().split()
    _, status, usage = os.wait4(process.pid, 0)
    process.returncode = os.waitstatus_to_exitcode(status)
    if process.returncode:
        raise RuntimeError(f'mem {cell} {lane} failed')
    rss = usage.ru_maxrss // 1024 if sys.platform == 'darwin' else usage.ru_maxrss
    return int(out[0]), int(out[1]), rss


def perf(exe, backend, rounds):
    for line in command([exe, 'perf', rounds]).stdout.splitlines():
        cell, hand, pruv = line.split()
        h, p = memory(exe, cell, 'hand'), memory(exe, cell, 'pruv')
        print(f'rs/{backend} smoke {cell:<5} ns pruv {pruv} hand {hand} ratio {float(pruv) / float(hand):.3f} '
              f'allocs {p[0]}/{h[0]} peak heap {p[1]}/{h[1]} max RSS KB {p[2]}/{h[2]}', flush=True)


def run(args, work):
    os.environ['TMPDIR'] = str(work)
    good = check_structure()
    if args.only != 'perf':
        prepare(args, work)
    if args.hand_only or args.only != 'perf':
        rustc = shutil.which('rustc') or Path.home() / '.cargo/bin/rustc'
        hand = harness(work / 'hand', rustc)
        if args.only != 'perf' and not compare(hand, work, 'hand'):
            return 1
        if args.hand_only:
            return int(not good)
    compiler = configure(work)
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
                perf(exe, backend, args.rounds)
        except (RuntimeError, OSError, subprocess.SubprocessError) as error:
            print(f'rs/{backend}: {getattr(error, "stderr", None) or error}', file=sys.stderr, flush=True)
            good = False
    return int(not good)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--only', choices=['cases', 'mutants', 'perf'])
    parser.add_argument('--lair-copy', type=Path, help=f'tree containing {SOURCE} at {LAIR_COMMIT}')
    parser.add_argument('--hand-only', action='store_true')
    parser.add_argument('--rounds', type=int, default=7)
    args = parser.parse_args()
    if args.rounds <= 0:
        parser.error('--rounds must be positive')
    if args.hand_only and args.only in ('mutants', 'perf'):
        parser.error('--only mutants and --only perf need the Pruv lanes')
    with tempfile.TemporaryDirectory(prefix='.run-', dir=HERE) as work:
        return run(args, Path(work))


if __name__ == '__main__':
    try:
        sys.exit(main())
    except (RuntimeError, OSError, subprocess.SubprocessError) as error:
        sys.exit(getattr(error, 'stderr', None) or str(error))
