#!/usr/bin/env python3
"""Compare sidebar chip fit and check any compiler exclusions."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import platform
import shutil
import subprocess
import sys
import tempfile

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
sys.path.insert(0, str(REPO / 'tests'))
import llvm_lto


def tool(name):
    return shutil.which(name) or str(Path.home() / '.cargo' / 'bin' / name)


def execute(argv, payload=None):
    return subprocess.run([str(arg) for arg in argv], cwd=HERE, input=payload,
                          capture_output=True, text=True, encoding='utf-8', timeout=900)


def require_pass(result):
    if result.returncode:
        raise RuntimeError(f'{result.args[0]} exited {result.returncode}\n{result.stdout}{result.stderr}')
    return result.stdout


def f64_const_gap(result):
    if result.returncode != 1:
        return False
    for line in (result.stdout + '\n' + result.stderr).splitlines():
        try:
            diagnostic = json.loads(line)
        except json.JSONDecodeError:
            continue
        if (diagnostic.get('stage') == 'type' and diagnostic.get('code') == 'const_type'
                and "found 'f64'" in diagnostic.get('message', '')):
            return True
    return False


def build(dirpath, compiler, backend):
    dirpath.mkdir()
    binding = dirpath / 'port.rs'
    output = dirpath / 'port.ll' if backend == 'llvm' else binding
    options = ['--backend', backend, '-o', output]
    if backend == 'llvm':
        options += ['--rust-bindings', binding]
    proc = execute([compiler, HERE / 'root.pruv', '--manifest', HERE / 'pruv.json',
                    '--proof-cache', dirpath / 'proof', *options])
    if f64_const_gap(proc):
        repro = execute([compiler, HERE / 'repro_f64_const.pruv', *options])
        if not f64_const_gap(repro):
            raise RuntimeError(f'{backend}: the minimal reproducer did not match the full port\n'
                               f'{repro.stdout}{repro.stderr}')
        print(f'{backend}/full: {proc.stdout.strip()}{proc.stderr.strip()}', flush=True)
        print(f'{backend}/repro: {repro.stdout.strip()}{repro.stderr.strip()}', flush=True)
        return None
    require_pass(proc)
    link = []
    if backend == 'llvm':
        clang = os.environ.get('PRUV_CLANG') or tool('clang')
        link, error = llvm_lto.host_objects(tool('rustc'), clang, output, REPO / 'pruvc/runtime.c',
                                           dirpath, 'port')
        if error:
            raise RuntimeError(error)
    return build_host(dirpath, binding, link)


def build_host(directory, binding=None, link=()):
    source = (HERE / 'harness.rs').read_text(encoding='utf-8')
    source = source.replace('@HAND@', (HERE / 'hand/sidebarfit.rs').as_posix())
    cfg = []
    if binding:
        source = source.replace('@PORT@', binding.as_posix())
        cfg = ['--cfg', 'port_lane']
    host = directory / 'main.rs'
    host.write_text(source, encoding='utf-8')
    exe = directory / ('runner.exe' if os.name == 'nt' else 'runner')
    require_pass(execute([tool('rustc'), '--edition=2021', '-O', *cfg, host, '-o', exe, *link]))
    return exe


def compare(exe, mode, label, cases):
    payload = ''.join(case['wire'] + '\n' for case in cases)
    actual = require_pass(execute([exe, mode], payload)).splitlines()
    if len(actual) != len(cases):
        raise RuntimeError(f'{label}: {len(actual)} results for {len(cases)} cases')
    errors = [f'{case["name"]}: expected {case["expected"]}, got {value}'
              for case, value in zip(cases, actual) if value != case['expected']]
    if errors:
        raise RuntimeError(f'{label}: {len(errors)} differences\n' + '\n'.join(errors[:5]))
    print(f'{label}: {len(cases)} compared, 0 excluded, 0 differences', flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--lair-copy', type=Path, help='checkout with the exact pinned source bytes')
    parser.add_argument('--seed', type=int, default=294236)
    parser.add_argument('--random', type=int, default=20_000)
    args = parser.parse_args()
    if args.random < 0:
        parser.error('need a nonnegative case count')

    copy = str(args.lair_copy.resolve()) if args.lair_copy else ''
    node = os.environ.get('NODE') or tool('node')
    oracle = execute([node, '--disable-warning=ExperimentalWarning', HERE / 'judge.mjs',
                      copy, args.seed, args.random])
    fixture_json = require_pass(oracle)
    cases = json.loads(fixture_json)
    print(oracle.stderr.rstrip(), flush=True)
    print(f'fixture SHA-256: {hashlib.sha256(fixture_json.encode()).hexdigest()}', flush=True)

    compiler = os.environ.get('PRUVC_RS')
    if compiler:
        compiler = Path(compiler).resolve()
    else:
        rust_dir = REPO / 'pruvc-rs'
        require_pass(execute([tool('cargo'), 'build', '--release', '--manifest-path',
                              rust_dir / 'Cargo.toml', '--bin', 'pruvc']))
        compiler = rust_dir / 'target/release' / ('pruvc.exe' if os.name == 'nt' else 'pruvc')
    print(f'machine: {platform.node()} {platform.system()} {platform.machine()}; compiler: {compiler}', flush=True)

    with tempfile.TemporaryDirectory(prefix='sidebarfit_') as temporary:
        work = Path(temporary)
        print(f'temporary build: {work}', flush=True)
        compare(build_host(work), 'hand', 'hand', cases)
        for backend in ('rust', 'llvm'):
            exe = build(work / backend, compiler, backend)
            if exe is None:
                print(f'{backend}/port: 0 compared, {len(cases)} excluded by LMAP-AFU-G1', flush=True)
            else:
                compare(exe, 'port', backend + '/port', cases)


if __name__ == '__main__':
    main()
