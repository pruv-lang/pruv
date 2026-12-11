#!/usr/bin/env python3
"""Check speech frame counts against pinned Lair and time inspected release builds."""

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
sys.dont_write_bytecode = True
sys.path.insert(0, str(REPO / 'tests'))
import llvm_lto

GROUPS = ('short', 'long')
SAMPLES = ('ns/call', 'allocations', 'peak-bytes', 'max-rss-KiB')


def tool(name):
    return shutil.which(name) or str(Path.home() / '.cargo' / 'bin' / name)


def run(argv, payload=None, show_stderr=False):
    proc = subprocess.run([str(arg) for arg in argv], cwd=HERE, input=payload,
                          capture_output=True, text=True, encoding='utf-8', timeout=900)
    if proc.returncode:
        raise RuntimeError(f'{argv[0]} exited {proc.returncode}\n{proc.stdout}{proc.stderr}')
    if show_stderr and proc.stderr:
        print(proc.stderr.rstrip(), flush=True)
    return proc.stdout


def executable(directory):
    return directory / ('runner.exe' if os.name == 'nt' else 'runner')


def build(directory, compiler, backend):
    directory.mkdir()
    binding = directory / 'port.rs'
    artifact = directory / 'port.ll' if backend == 'llvm' else binding
    command = [compiler, HERE / 'root.pruv', '--manifest', HERE / 'pruv.json',
               '--backend', backend, '--proof-cache', directory.parent / 'proof', '-o', artifact]
    if backend == 'llvm':
        command += ['--rust-bindings', binding]
    run(command, show_stderr=True)
    link = []
    rustc = os.environ.get('RUSTC') or tool('rustc')
    if backend == 'llvm':
        clang = os.environ.get('PRUV_CLANG') or tool('clang')
        plan = llvm_lto.plan(rustc, clang)
        print(f'LLVM link: {plan.get("clang") or plan["reason"]}', flush=True)
        link, error = llvm_lto.host_objects(rustc, clang, artifact,
                                           REPO / 'pruvc' / 'runtime.c', directory, 'port')
        if error:
            raise RuntimeError(error)
    host = directory / 'main.rs'
    harness = (HERE / 'harness.rs').read_text(encoding='utf-8')
    hand = HERE / 'hand' / 'speechframes.rs'
    host.write_text(harness.replace('"@HAND@"', json.dumps(str(hand), ensure_ascii=False))
                    .replace('"@PORT@"', json.dumps(str(binding), ensure_ascii=False)),
                    encoding='utf-8')
    exe = executable(directory)
    run([rustc, '--edition=2021', '-O', host, '-o', exe, *link])
    return exe


def input_text(cases):
    return ''.join(case['wire'] + '\n' for case in cases)


def check(work, compiler, backends, cases):
    payload = input_text(cases)
    seeded = sum(case['name'].startswith('seeded-') for case in cases)
    for backend in backends:
        exe = build(work / backend, compiler, backend)
        for lane in ('hand', 'port'):
            actual = run([exe, lane], payload).splitlines()
            if len(actual) != len(cases):
                raise RuntimeError(f'{backend}/{lane}: {len(actual)} results for {len(cases)} cases')
            for case, value in zip(cases, actual):
                if value != case['expected']:
                    raise RuntimeError(
                        f'{backend}/{lane}/{case["name"]}: expected {case["expected"]}, got {value}')
            print(f'{backend}/{lane}: {len(cases) - seeded} fixed, {seeded} seeded, '
                  f'{len(cases)} compared, 0 excluded, 0 differences', flush=True)
    # Publish the exact checked inputs for independent timing after structure inspection.
    for group in GROUPS:
        selection = [case for case in cases if case.get('timing') == group]
        (work / f'{group}.tsv').write_text(input_text(selection), encoding='utf-8')


def measure(exe, mode, payload):
    mac = sys.platform == 'darwin'
    timer = ['/usr/bin/time', '-l'] if mac else ['/usr/bin/time', '-f', '%M']
    proc = subprocess.run([*timer, str(exe), mode], input=payload,
                          capture_output=True, text=True, check=True, timeout=90)
    ns, allocations, peak = proc.stdout.split()
    rss = (int(re.search(r'(\d+)\s+maximum resident set size', proc.stderr)[1]) / 1024
           if mac else int(proc.stderr.strip()))
    return float(ns), int(allocations), int(peak), rss


def bench(work, backends, rounds):
    for backend in backends:
        exe = executable(work / backend)
        for group in GROUPS:
            payload = (work / f'{group}.tsv').read_text(encoding='utf-8')
            print(f'timing {backend}/{group}: {len(payload.splitlines())} decoded cases', flush=True)
            samples = {'hand': [], 'port': []}
            for repeat in range(rounds):
                order = ('hand', 'port') if repeat % 2 == 0 else ('port', 'hand')
                for lane in order:
                    samples[lane].append(measure(exe, f'time-{lane}-{group}', payload))
            print(f'samples {backend}/{group}: {json.dumps(samples)}', flush=True)
            for metric, hand, port in zip(SAMPLES, zip(*samples['hand']), zip(*samples['port'])):
                h, p = statistics.median(hand), statistics.median(port)
                ratio = f'{p / h:.6f}x' if h else ('equal-zero' if not p else 'infinite')
                print(f'perf {backend}/{group} {metric}: hand {h:.6f}, port {p:.6f}, ratio {ratio}',
                      flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    sources = parser.add_mutually_exclusive_group()
    sources.add_argument('--lair', type=Path, help='Lair Git repository containing the pinned commit')
    sources.add_argument('--lair-copy', type=Path, help='source root with the exact pinned file bytes')
    parser.add_argument('--seed', type=lambda s: int(s, 0), default=0x240AF001)
    parser.add_argument('--random', type=int, default=20_000)
    parser.add_argument('--backend', action='append', choices=('rust', 'llvm'))
    parser.add_argument('--emit-dir', type=Path,
                        help='retain checked runners, generated sources and timing corpora here')
    parser.add_argument('--bench', type=int, metavar='ROUNDS',
                        help='time a retained, structurally inspected build on a quiet machine')
    args = parser.parse_args()
    backends = tuple(dict.fromkeys(args.backend or ('rust', 'llvm')))
    print(f'machine: {platform.node()} {platform.system()} {platform.release()} {platform.machine()}',
          flush=True)
    if args.bench is not None:
        if args.bench < 5 or not args.emit_dir or sys.platform not in ('linux', 'darwin'):
            parser.error('timing needs --emit-dir, at least five rounds and Linux or macOS')
        if args.lair or args.lair_copy:
            parser.error('timing reuses the checked build and corpus in --emit-dir')
        bench(args.emit_dir.resolve(), backends, args.bench)
        return

    source = args.lair_copy or args.lair
    if not source:
        parser.error('supply --lair or --lair-copy for the pinned oracle')
    if args.random < 0 or not 0 < args.seed <= 0xffffffff:
        parser.error('case count must be nonnegative and seed a nonzero unsigned 32-bit integer')
    mode = 'copy' if args.lair_copy else 'git'
    node = os.environ.get('NODE') or tool('node')
    cases = json.loads(run([node, HERE / 'judge.mjs', mode, source.resolve(), args.seed, args.random],
                           show_stderr=True))
    if 'PRUVC_RS' in os.environ:
        compiler = Path(os.environ['PRUVC_RS']).resolve()
    else:
        rust_dir = REPO / 'pruvc-rs'
        compiler = rust_dir / 'target' / 'release' / ('pruvc.exe' if os.name == 'nt' else 'pruvc')
        run([tool('cargo'), 'build', '--release', '--manifest-path',
             rust_dir / 'Cargo.toml', '--bin', 'pruvc', '--bin', 'pruvc-ir-tool'])
    print(f'compiler: {compiler}; proofs enabled', flush=True)
    if args.emit_dir is not None:
        work = args.emit_dir.resolve()
        work.mkdir(parents=True, exist_ok=True)
        if any(work.iterdir()):
            parser.error('--emit-dir must be empty for a fresh check')
        print(f'artifacts: {work}', flush=True)
        check(work, compiler, backends, cases)
    else:
        with tempfile.TemporaryDirectory(prefix='lmapafw_') as tmp:
            work = Path(tmp)
            print(f'temporary artifacts: {work}', flush=True)
            check(work, compiler, backends, cases)


if __name__ == '__main__':
    main()
