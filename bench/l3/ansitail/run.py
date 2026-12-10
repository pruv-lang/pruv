"""Verify and judge the ANSI tail port against Lair dc75b4738."""
import argparse
import importlib.util
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys

sys.dont_write_bytecode = True
sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', '..', '..', 'tests'))
import llvm_lto  # noqa: E402
HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
WORK = HERE / 'work'
ROOT = HERE / 'root.pruv'
HAND = HERE / 'hand/ansitail.rs'
MANIFEST = HERE / 'pruv.json'
LAIR = Path(os.environ.get('LAIR_REPO', str(Path.home() / 'Projects/lair')))
PIN = 'dc75b4738'
SOURCE = 'src/backend/engine-install.ts'
MUTANTS = {
    'drop-check-decoration': ('cp == 9989', 'cp == 9990'),
    'ignore-tab-indent': ('b == 32 || b == 9', 'b == 32 || b == 11'),
    'miscount-astral': ('if end - start == 4 { units = 2; }',
                        'if end - start == 3 { units = 2; }'),
    'raw-limit': ('fn raw_policy_max() -> usize { return 8000; }',
                  'fn raw_policy_max() -> usize { return 7999; }'),
    'display-limit': ('fn display_utf16_max() -> usize { return 8000; }',
                      'fn display_utf16_max() -> usize { return 7999; }'),
    'one-fewer-line': ('if left == 1 { return string_from(subview(text, start, end)); }',
                       'if left <= 2 { return string_from(subview(text, start, end)); }'),
    'skip-initial-lf': ('let fresh: AnsState = AnsState { mode: Mode::Plain, skip_lf: false };',
                        'let fresh: AnsState = AnsState { mode: Mode::Plain, skip_lf: true };'),
    'st-returns-to-string': ('if code && c == 92 { return to(Mode::Plain, skip); }',
                             'if code && c == 92 { return to(Mode::CtrlString, skip); }'),
    'skip-lf-kept': ('u.code == 10 { return to(Mode::Plain, false); }', 'u.code == 10 { return to(Mode::Plain, true); }'),
    'c2a0-is-c1': ('if s[i + 1] < 160 {',
                   'if s[i + 1] == 160 { return Unit { kind: UnitKind::Code, code: 159 }; }\n    if s[i + 1] < 160 {'),
    'lf-is-newline': ('if u.kind == UnitKind::Code && u.code == 13 {',
                      'if u.kind == UnitKind::Code && (u.code == 13 || u.code == 10) {'),
    'lines-count-trailing-lf': ('while end > 0 && text[end - 1] == 10 &&', 'while false && end > 0 && text[end - 1] == 10 &&'),
}


def command(cmd, *, input=None, check=True):
    return subprocess.run([str(value) for value in cmd], input=input, capture_output=True,
                          text=True, encoding='utf-8', check=check, timeout=600)


def structure():
    pattern = re.compile(r'^(?:pub )?fn (\w+)', re.M)
    hand, pruv = (pattern.findall(path.read_text()) for path in (HAND, ROOT))
    if hand != pruv:
        raise RuntimeError(f'Function order differs: {hand} != {pruv}')
    print(f'structure: {len(hand)} functions in identical order, diff 0', flush=True)


def prepare(args):
    src = Path(args.lair_copy).resolve() if args.lair_copy else WORK / 'pinned'
    if not args.lair_copy:
        path = src / SOURCE
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(command(['git', '-C', LAIR, 'show', f'{PIN}:{SOURCE}']).stdout)
    result = command(['node', HERE / 'judge.mjs', src, WORK, 'prepare', args.seed, args.random])
    print(result.stdout.strip(), flush=True)


def configure():
    if 'PRUVC_RS' not in os.environ:
        local = WORK / 'target/release/pruvc'
        existing = REPO / 'pruvc-rs/target/release/pruvc'
        if not local.exists() and existing.exists():
            local = existing
        if not local.exists():
            cargo = shutil.which('cargo') or Path.home() / '.cargo/bin/cargo'
            subprocess.run([str(cargo), 'build', '--offline', '--release', '--manifest-path',
                            str(REPO / 'pruvc-rs/Cargo.toml')],
                           env=dict(os.environ, CARGO_TARGET_DIR=str(WORK / 'target')), check=True)
        os.environ['PRUVC_RS'] = str(local)
    spec = importlib.util.spec_from_file_location('l3_common', HERE.parent / 'supervisor/common.py')
    common = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(common)
    return common.configure(WORK)[0]


def harness(path, solution, rustc, extra=(), hand_only=False):
    path.mkdir(parents=True, exist_ok=True)
    main = path / 'main.rs'
    main.write_text((HERE / 'harness.rs').read_text()
                    .replace('@HAND@', str(HAND)).replace('@SOL@', str(solution)))
    exe = path / 'runner'
    flags = ['--cfg', 'hand_only'] if hand_only else []
    command([rustc, '-O', '--edition', '2021', main, '-o', exe, *extra, *flags])
    return exe


def build(compiler, backend, path, root=ROOT, manifest=MANIFEST):
    path.mkdir(parents=True, exist_ok=True)
    result = compiler.compile_pruv('rs', str(root), str(path), backend, ['--manifest', str(manifest)])
    if result['rc']:
        raise RuntimeError(result['errors'] or result['stderr'])
    extra = []
    if result['ll']:
        clang = os.environ.get('PRUV_CLANG') or shutil.which('clang') or 'clang'
        extra = llvm_lto.bench_link_args(clang, result['ll'], REPO / 'pruvc/runtime.c', 'ansitail', compiler.RUSTC)
        extra = [*extra, '--cfg', 'pruv_llvm']
    return harness(path, result['rs'], compiler.RUSTC, extra)


def compare(exe, lanes):
    output = exe.parent / 'answers.txt'
    output.write_text(command([exe, 'cases'], input=(WORK / 'cases.txt').read_text()).stdout)
    ok = True
    for lane in lanes:
        verdict = command(['node', HERE / 'judge.mjs', '-', WORK, 'check', output, lane], check=False)
        if not verdict.stdout or verdict.stderr:
            raise RuntimeError(verdict.stderr or 'Missing judge verdict')
        print(('hand' if lane == 0 else 'Pruv') + ': ' + verdict.stdout.strip(), flush=True)
        ok &= verdict.returncode == 0
    return ok


def mutants(compiler, backend, path):
    source = ROOT.read_text()
    killed = 0
    for name, (old, new) in MUTANTS.items():
        assert source.count(old) == 1, name
        folder = path / name
        folder.mkdir(parents=True, exist_ok=True)
        root, manifest = folder / 'root.pruv', folder / 'pruv.json'
        root.write_text(source.replace(old, new))
        shutil.copyfile(MANIFEST, manifest)
        exe = build(compiler, backend, folder, root, manifest)
        dead = not compare(exe, [1])
        killed += dead
        print(f'rs/{backend} {name}: {"killed by judge" if dead else "SURVIVED"}', flush=True)
    print(f'rs/{backend}: {killed}/{len(MUTANTS)} mutants killed', flush=True)
    return killed == len(MUTANTS)


def perf_run(exe, cell, lane, calls):
    """one lane in its own process: its JSON line plus the process max RSS in MiB"""
    with open(WORK / 'perf.out', 'w+') as out:
        process = subprocess.Popen([str(exe), 'perf', cell, lane, str(calls)], stdout=out, stderr=subprocess.STDOUT)
        _, status, usage = os.wait4(process.pid, 0)
        process.returncode = status
        out.seek(0)
        text = out.read()
    if status:
        raise RuntimeError(text[-500:])
    got = json.loads(text)
    got['rss_mib'] = usage.ru_maxrss / (1 << 20 if sys.platform == 'darwin' else 1 << 10)
    return got


def perf(exe, backend, cells, rounds):
    head = command(['git', '-C', REPO, 'rev-parse', '--short', 'HEAD'], check=False).stdout.strip()
    print(f'rs/{backend} perf smoke on {sys.platform}, tree {head or "?"}, load {os.getloadavg()[0]:.1f}, '
          f'{rounds} alternating processes of 3 passes, ratio = Pruv / hand', flush=True)
    for cell in cells.split(','):
        name, calls = cell.split(':')
        if rounds <= 0 or int(calls) <= 0:
            raise ValueError('Rounds and repetitions must be positive')
        got = {'hand': [], 'pruv': []}
        for k in range(rounds):
            for lane in (('hand', 'pruv') if k % 2 == 0 else ('pruv', 'hand')):
                got[lane].append(perf_run(exe, name, lane, calls))
        median = lambda lane, key: sorted(j[key] for j in got[lane])[rounds // 2]
        parts = []
        for key in ('median_ns', 'allocs', 'peak_heap', 'rss_mib'):
            h, s = median('hand', key), median('pruv', key)
            parts.append(f'{key} {s:.1f}/{h:.1f}' + (f' = {s / h:.3f}x' if h else ''))
        check = '' if got['hand'][0]['check'] == got['pruv'][0]['check'] else '  CHECK MISMATCH'
        print(f'  {name:<18} ' + '; '.join(parts) + check, flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--only', choices=['structure', 'cases', 'mutants', 'perf'])
    parser.add_argument('--lair-copy', help='directory holding pinned src/backend/engine-install.ts')
    parser.add_argument('--seed', type=int, default=1)
    parser.add_argument('--random', type=int, default=500)
    parser.add_argument('--rounds', type=int, default=7)
    parser.add_argument('--cells', default='sanitize_display:200,trim_utf16_tail:1000,last_lines:1000,term_state:20',
                        help='comma-separated name:repetitions')
    args = parser.parse_args()
    structure()
    if args.only == 'structure':
        return 0
    WORK.mkdir(exist_ok=True)
    os.environ['TMPDIR'] = str(WORK)
    run_cases = args.only in (None, 'cases', 'mutants')
    if run_cases:
        prepare(args)
        rustc = shutil.which('rustc') or Path.home() / '.cargo/bin/rustc'
        if not compare(harness(WORK / 'hand', HAND, rustc, hand_only=True), [0]):
            return 1
    compiler = configure()
    ok = True
    for backend in ('rust', 'llvm'):
        path = WORK / backend
        try:
            exe = build(compiler, backend, path)
            print(f'rs/{backend}: verified and built', flush=True)
            if run_cases and not compare(exe, [0, 1]):
                ok = False
                continue
            if args.only in (None, 'mutants'):
                ok &= mutants(compiler, backend, path / 'mutants')
            if args.only in (None, 'perf'):
                perf(exe, backend, args.cells, args.rounds)
        except (RuntimeError, subprocess.SubprocessError) as exc:
            print(f'rs/{backend}: {getattr(exc, "stderr", None) or exc}', file=sys.stderr, flush=True)
            ok = False
    return int(not ok)


if __name__ == '__main__':
    try:
        sys.exit(main())
    except subprocess.CalledProcessError as exc:
        sys.exit(exc.stderr or str(exc))
