"""Compare the pinned Lair Cloudflared decisions with hand Rust and Pruv."""
import argparse
import json
import os
from pathlib import Path
import shutil
import subprocess
import tempfile
import sys
from statistics import median

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
sys.dont_write_bytecode = True
sys.path.insert(0, str(REPO / 'tests'))
import llvm_lto

ROOT = HERE / 'root.pruv'
MANIFEST = HERE / 'pruv.json'

MUTANTS = {
    'swapped-extras': (
        '        candidates = vec_push::<String>(move candidates, join_path("/opt/homebrew/bin", "cloudflared", win32));\n'
        '        candidates = vec_push::<String>(move candidates, join_path("/usr/local/bin", "cloudflared", win32));',
        '        candidates = vec_push::<String>(move candidates, join_path("/usr/local/bin", "cloudflared", win32));\n'
        '        candidates = vec_push::<String>(move candidates, join_path("/opt/homebrew/bin", "cloudflared", win32));',
    ),
    'no-dedup': ('return deduplicate(move candidates);', 'return move candidates;'),
    'keep-empty-path-entry': ('            if start < i {', '            if start <= i {'),
    'cap-65535': ('let cap: usize = 65536;', 'let cap: usize = 65535;'),
    'swap-app-exe': (
        'if win32 { "tools\\\\cloudflared.exe" } else { "tools/cloudflared" }',
        'if win32 { "tools\\\\cloudflared" } else { "tools/cloudflared.exe" }',
    ),
    'wrong-win32-delimiter': ('let delimiter: u8 = if win32 { 59 } else { 58 };', 'let delimiter: u8 = 58;'),
    'pick-last': (
        '        if oks[i] == 1 { return i64(i) + 1; }',
        '''        if oks[i] == 1 {
            let mut last: usize = i;
            let mut j: usize = i + 1;
            while j < n
                invariant i <= last && last < j && j <= n
                invariant oks[last] == 1
                decreases n - j
            {
                if oks[j] == 1 { last = j; }
                j = j + 1;
            }
            return i64(last) + 1;
        }''',
    ),
}


def execute(work, *args):
    return subprocess.run(
        [str(arg) for arg in args], cwd=work, text=True, capture_output=True, timeout=240,
        env={**os.environ, 'TMPDIR': str(work)},
    )


def checked(work, *args):
    result = execute(work, *args)
    if result.returncode:
        raise RuntimeError(f'{args[0]} exited {result.returncode}\n{result.stdout}{result.stderr}')
    return result.stdout


def rust_compiler():
    installed = shutil.which('rustc')
    if installed:
        return installed
    stable = sorted((Path.home() / '.rustup/toolchains').glob('stable-*/bin/rustc'))
    return stable[0] if stable else Path.home() / '.cargo/bin/rustc'


def build(out, rustc, compiler=None, backend='rust', mutation=None, verify=True):
    out.mkdir(exist_ok=True)
    bindings = out / 'binding.rs'
    config = []
    link = []
    if compiler:
        root, manifest = ROOT, MANIFEST
        if mutation:
            old, new = mutation
            source = ROOT.read_text()
            if source.count(old) != 1:
                raise RuntimeError(f'Expected exactly one mutation site for {old!r}')
            root, manifest = out / ROOT.name, out / MANIFEST.name
            root.write_text(source.replace(old, new))
            shutil.copyfile(MANIFEST, manifest)
        options = [] if verify else ['--no-verify']
        output = bindings
        if backend == 'llvm':
            output = out / 'cfbinpick.ll'
            options += ['--rust-bindings', bindings]
        result = execute(
            out, compiler, root, '--manifest', manifest, '--backend', backend,
            '-o', output, '--proof-cache', out / 'proof', '--module-cache', out / 'module', *options,
        )
        if result.returncode:
            return None, result.stdout + result.stderr
        config = ['--cfg', 'pruv']
        if backend == 'llvm':
            config += ['--cfg', 'pruv_llvm']
            clang = os.environ.get('CLANG', 'clang')
            link, error = llvm_lto.host_objects(
                rustc, clang, output, REPO / 'pruvc/runtime.c', out, 'cfbinpick',
            )
            if error:
                raise RuntimeError(error)
    harness = out / 'main.rs'
    source = (HERE / 'harness.rs').read_text()
    harness.write_text(source.replace('@HAND@', str(HERE / 'hand/cfbinpick.rs'))
                       .replace('@SOL@', str(bindings)))
    runner = out / 'runner'
    checked(out, rustc, '-O', '--edition', '2021', *config, harness, '-o', runner, *link)
    return runner, ''


def prepare(work, copy):
    case_file = work / 'cases.txt'
    counts, *values = checked(work, 'node', HERE / 'judge.mjs', copy, case_file).splitlines()
    oracle = values
    cases = case_file.read_text().splitlines()
    if not oracle or len(oracle) != len(cases):
        raise RuntimeError(f'Node returned {len(oracle)} rows for {len(cases)} cases')
    print(f'Node judge: {len(cases)} cases, KD-1 through KD-3 assertions passed', flush=True)
    for entry, count in json.loads(counts).items():
        print(f'  {entry}: {count}', flush=True)
    return case_file, cases, oracle


def compare(work, label, runner, data):
    case_file, cases, oracle = data
    rows = checked(work, runner, 'cases', case_file).splitlines()
    if len(rows) != len(oracle):
        raise RuntimeError(f'{label}: runner returned {len(rows)} rows, expected {len(oracle)}')
    differences = [(case, expected, actual) for case, expected, actual in zip(cases, oracle, rows)
                   if expected != actual]
    print(f'{label}: {len(cases)} cases, {len(differences)} unexplained differences', flush=True)
    for case, expected, actual in differences[:5]:
        print(f'  {case[:200]}: expected={expected[:160]}, port={actual[:160]}', flush=True)
    return len(differences)


def test_mutants(work, rustc, compiler, backend, data):
    survived = False
    for name, mutation in MUTANTS.items():
        dest = work / f'{backend}-{name}'
        runner, error = build(dest, rustc, compiler, backend, mutation)
        if runner is None:
            diagnostics = [json.loads(line) for line in error.splitlines() if line.startswith('{')]
            if not diagnostics or any(item.get('stage') != 'verify' for item in diagnostics):
                raise RuntimeError(f'{name}:\n{error}')
            if any(item.get('code') not in ('verify_unknown', 'verify_resource_limit', 'verify_timeout') for item in diagnostics):
                print(f'{name}: killed by verifier', flush=True)
                continue
            runner, error = build(dest, rustc, compiler, backend, mutation, verify=False)
            if runner is None:
                raise RuntimeError(f'{name}:\n{error}')
        killed = bool(compare(work, name, runner, data))
        print(f'{name}: {"killed by judge" if killed else "SURVIVED"}', flush=True)
        survived |= not killed
    return survived


def perf_sample(work, runner, rounds, cell, implementation):
    with tempfile.TemporaryFile(mode='w+t', dir=work) as output:
        with subprocess.Popen(
            [str(runner), 'perf', str(rounds), cell, implementation],
            cwd=work, env={**os.environ, 'TMPDIR': str(work)}, stdout=output,
        ) as child:
            _, status, usage = os.wait4(child.pid, 0)
            child.returncode = os.waitstatus_to_exitcode(status)
            if child.returncode:
                raise RuntimeError(f'{cell} {implementation} exited {child.returncode}')
        output.seek(0)
        label, measured_impl, time, checksum = output.read().strip().rsplit(' ', 3)
    assert (label, measured_impl) == (cell, implementation)
    rss = usage.ru_maxrss / 1024 if sys.platform == 'darwin' else usage.ru_maxrss
    return float(time), rss, int(checksum)


def perf(work, runner, backend, rounds):
    print('| Cell | Backend | Hand ns | Pruv ns | Time ratio | Hand RSS KiB | Pruv RSS KiB | RSS ratio |')
    print('| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: |')
    for cell in checked(work, runner, 'cells').splitlines():
        samples = {'hand': [], 'pruv': []}
        for pair in range(3):
            order = ('hand', 'pruv') if pair % 2 == 0 else ('pruv', 'hand')
            for implementation in order:
                samples[implementation].append(perf_sample(work, runner, rounds, cell, implementation))
        assert len({sample[2] for group in samples.values() for sample in group}) == 1, cell
        hand_time, pruv_time = (median(row[0] for row in samples[imp]) for imp in samples)
        hand_rss, pruv_rss = (max(row[1] for row in samples[imp]) for imp in samples)
        print(f'| {cell} | {backend} | {hand_time:.3f} | {pruv_time:.3f} | '
              f'{pruv_time / hand_time:.3f}x | {hand_rss:.0f} | {pruv_rss:.0f} | '
              f'{pruv_rss / hand_rss:.3f}x |', flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--lair-copy', type=Path, default=HERE / '_lair')
    parser.add_argument('--hand-only', action='store_true')
    parser.add_argument('--only', choices=('cases', 'mutants', 'perf'))
    parser.add_argument('--backend', choices=('rust', 'llvm', 'both'), default='both')
    parser.add_argument('--rounds', type=int, default=5)
    parser.add_argument('--pruvc', type=Path,
                        default=os.environ.get('PRUVC_RS', REPO / 'pruvc-rs/target/release/pruvc'))
    args = parser.parse_args()
    if args.rounds < 1 or (args.hand_only and args.only not in (None, 'cases')):
        parser.error('Use positive rounds and hand-only for cases')
    rustc = rust_compiler()
    with tempfile.TemporaryDirectory(prefix='work-', dir=HERE) as directory:
        work = Path(directory)
        os.environ['TMPDIR'] = str(work)
        tempfile.tempdir = str(work)
        failed = False
        if args.only != 'perf':
            data = prepare(work, args.lair_copy.resolve())
            runner, _ = build(work / 'hand', rustc)
            failed = bool(compare(work, 'hand', runner, data))
        if args.hand_only:
            return int(failed)
        backends = ('rust', 'llvm') if args.backend == 'both' else (args.backend,)
        for backend in backends:
            try:
                runner, error = build(work / backend, rustc, args.pruvc.resolve(), backend)
                if runner is None:
                    raise RuntimeError(error)
                if args.only in (None, 'cases'):
                    failed |= bool(compare(work, backend, runner, data))
                if args.only in (None, 'mutants'):
                    failed |= test_mutants(work, rustc, args.pruvc.resolve(), backend, data)
                if args.only in (None, 'perf'):
                    perf(work, runner, backend, args.rounds)
            except (RuntimeError, OSError, subprocess.TimeoutExpired) as error:
                print(f'{backend}: {error}', flush=True)
                failed = True
        return int(failed)


if __name__ == '__main__':
    raise SystemExit(main())