#!/usr/bin/env python3
"""Compare the pinned Lair oracle with hand Rust and both verified Pruv backends."""
import argparse
import json
import os
from pathlib import Path
import platform
import re
import shutil
import statistics
import subprocess
import sys
import tempfile

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
sys.path.insert(0, str(REPO / 'tests'))
import llvm_lto


MUTANTS = {
    'unlimited_first': (
        """    if has_open && open_unlimited {
        return (1, 0, 0, 0, 0, 0);
    }
    if size == 0 {
        return (0, 0, 0, 0, 0, 0);
    }""",
        """    if size == 0 {
        return (0, 0, 0, 0, 0, 0);
    }
    if has_open && open_unlimited {
        return (1, 0, 0, 0, 0, 0);
    }"""),
    'overwrite_existing': (
        '            next[key] = raised;\n            changed = true;\n        }',
        '            changed = true;\n        }\n        next[key] = raised;'),
    'raise_equal': ('if raised > next[key]', 'if raised >= next[key]'),
    'skip_checks': ('for key in 0..5', 'for key in 0..4'),
}
CELLS = {'empty': '0', 'unchanged': '1', 'detail': '2'}


def tool(name):
    return shutil.which(name) or str(Path.home() / '.cargo' / 'bin' / name)


def run(argv, payload=None, show_stderr=False):
    proc = subprocess.run([str(arg) for arg in argv], cwd=HERE, input=payload,
                          capture_output=True, text=True, encoding='utf-8', timeout=900)
    if proc.returncode:
        raise RuntimeError(f'{argv[0]} exited {proc.returncode}\n{proc.stdout}{proc.stderr}')
    if show_stderr:
        print(proc.stderr.strip(), flush=True)
    return proc.stdout


def build(source, directory, compiler, backend, verify=True):
    directory.mkdir()
    root = directory / 'root.pruv'
    root.write_text(source, encoding='utf-8')
    manifest = directory / 'pruv.json'
    shutil.copyfile(HERE / 'pruv.json', manifest)
    binding = directory / 'port.rs'
    artifact = directory / 'port.ll' if backend == 'llvm' else binding
    command = [compiler, root, '--manifest', manifest, '--backend', backend,
               '--proof-cache', directory.parent / 'proof', '--trust-callers', '-o', artifact]
    if not verify:
        command.append('--no-verify')
    if backend == 'llvm':
        command += ['--rust-bindings', binding]
    run(command)
    link = []
    if backend == 'llvm':
        clang = os.environ.get('PRUV_CLANG') or tool('clang')
        link, error = llvm_lto.host_objects(tool('rustc'), clang, artifact,
                                           REPO / 'pruvc' / 'runtime.c', directory, 'port')
        if error:
            raise RuntimeError(error)
    host = directory / 'main.rs'
    harness = (HERE / 'harness.rs').read_text(encoding='utf-8')
    hand = HERE / 'hand' / f'{HERE.name}.rs'
    host.write_text(harness.replace('@HAND@', str(hand)).replace('@PORT@', str(binding)),
                    encoding='utf-8')
    exe = directory / ('runner.exe' if os.name == 'nt' else 'runner')
    run([tool('rustc'), '--edition=2021', '-O', host, '-o', exe, *link])
    return exe


def input_text(cases):
    return ''.join(case['wire'] + '\n' for case in cases)


def mismatches(exe, lane, cases):
    actual = run([exe, lane], input_text(cases)).splitlines()
    if len(actual) != len(cases):
        raise RuntimeError(f'{lane}: {len(actual)} results for {len(cases)} cases')
    return [f'{case["name"]}: expected {case["expected"]}, got {value}'
            for case, value in zip(cases, actual) if value != case['expected']]


def measure(exe, lane, payload):
    mac = sys.platform == 'darwin'
    timer = ['/usr/bin/time', '-l'] if mac else ['/usr/bin/time', '-f', '%M']
    proc = subprocess.run([*timer, str(exe), f'time-{lane}'], input=payload,
                          capture_output=True, text=True, check=True, timeout=90)
    ns, allocations, peak = map(float, proc.stdout.split())
    rss = (int(re.search(r'(\d+)\s+maximum resident set size', proc.stderr)[1]) / 1024
           if mac else int(proc.stderr.strip()))
    return ns, allocations, peak, rss


def bench(exe, backend, cases, rounds):
    for cell, tag in CELLS.items():
        payload = input_text([case for case in cases if case['expected'].split()[0] == tag][:256])
        samples = {'hand': [], 'port': []}
        for repeat in range(rounds):
            for lane in ('hand', 'port') if repeat % 2 == 0 else ('port', 'hand'):
                samples[lane].append(measure(exe, lane, payload))
        for metric, hand, port in zip(('ns/call', 'allocs/call', 'peak-bytes', 'max-rss-KiB'),
                                      zip(*samples['hand']), zip(*samples['port'])):
            h = statistics.median(hand)
            p = statistics.median(port)
            ratio = f'{p / h:.6f}x' if h else ('equal-zero' if not p else 'infinite')
            print(f'perf {backend}/{cell} {metric}: hand {h:.6f}, port {p:.6f}, ratio {ratio}',
                  flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--lair-copy', type=Path, help='checkout with the exact pinned source bytes')
    parser.add_argument('--seed', type=int, default=83632531)
    parser.add_argument('--random', type=int, default=20_000)
    parser.add_argument('--backend', action='append', choices=('rust', 'llvm'))
    parser.add_argument('--profile', choices=('fast-release', 'release'), default='release')
    parser.add_argument('--bench', type=int, default=0, metavar='ROUNDS')
    parser.add_argument('--no-mutants', action='store_true')
    args = parser.parse_args()
    if args.random < 0 or (args.bench != 0 and args.bench < 5):
        parser.error('need a nonnegative case count and zero or at least five timing rounds')
    if args.bench and (args.profile != 'release' or os.name == 'nt'):
        parser.error('timing requires a quiet Unix machine and the release profile')
    node = os.environ.get('NODE') or tool('node')
    copy = str(args.lair_copy.resolve()) if args.lair_copy else ''
    cases = json.loads(run([node, '--disable-warning=ExperimentalWarning', HERE / 'judge.mjs',
                            copy, args.seed, args.random], show_stderr=True))
    compiler = os.environ.get('PRUVC_RS')
    if compiler:
        compiler = Path(compiler).resolve()
    else:
        rust_dir = REPO / 'pruvc-rs'
        run([tool('cargo'), 'build', '--profile', args.profile, '--manifest-path',
             rust_dir / 'Cargo.toml', '--bin', 'pruvc'])
        compiler = rust_dir / 'target' / args.profile / ('pruvc.exe' if os.name == 'nt' else 'pruvc')
    print(f'machine: {platform.node()} {platform.system()} {platform.machine()}; compiler: {compiler}', flush=True)
    source = (HERE / 'root.pruv').read_text(encoding='utf-8')
    with tempfile.TemporaryDirectory(prefix=f'aeyz_{HERE.name}_', dir='/tmp' if os.name != 'nt' else None) as tmp:
        work = Path(tmp)
        for backend in dict.fromkeys(args.backend or ('rust', 'llvm')):
            exe = build(source, work / backend, compiler, backend)
            for lane in ('hand', 'port'):
                diffs = mismatches(exe, lane, cases)
                if diffs:
                    raise RuntimeError(f'{backend}/{lane}: {len(diffs)} differences\n' + '\n'.join(diffs[:5]))
                print(f'{backend}/{lane}: {len(cases)} compared, 0 excluded, 0 differences', flush=True)
            if not args.no_mutants:
                for name, (old, new) in MUTANTS.items():
                    if source.count(old) != 1:
                        raise RuntimeError(f'non-unique mutation site: {name}')
                    mutant = build(source.replace(old, new), work / f'{backend}-{name}',
                                   compiler, backend, verify=False)
                    diffs = mismatches(mutant, 'port', cases)
                    if not diffs:
                        raise RuntimeError(f'{backend}: surviving mutant {name}')
                    print(f'{backend}/{name}: killed ({len(diffs)} cases; {diffs[0]})', flush=True)
            if args.bench:
                bench(exe, backend, cases, args.bench)


if __name__ == '__main__':
    main()
