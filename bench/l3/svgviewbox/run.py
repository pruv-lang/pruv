#!/usr/bin/env python3
"""Judge the SVG viewBox port against the pinned Lair and hand Rust implementations."""

import argparse
import hashlib
import os
from pathlib import Path
import platform
import shutil
import subprocess
import sys
import tempfile

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
SEED = 0x6F2C9A31


def run(command, *, checked=True, stdin=None, stdout=subprocess.PIPE):
    result = subprocess.run(
        [str(part) for part in command], cwd=HERE, stdin=stdin, stdout=stdout,
        stderr=subprocess.PIPE, text=True, encoding='utf-8', timeout=300,
    )
    if checked and result.returncode:
        raise RuntimeError(f'{command[0]} exited {result.returncode}\n{result.stdout or ""}{result.stderr}')
    return result


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def prepare(args, work):
    if args.lair_copy is None:
        mode = 'git'
        root = os.environ.get('LAIR_REPO', str(Path.home() / 'Projects/lair'))
    else:
        mode = 'copy'
        root = args.lair_copy
    print(run([args.node, HERE / 'judge.mjs', 'prepare', mode, root, args.seed, args.generated, work]).stdout,
          end='', flush=True)


def compile_harness(rustc, out, *, binding=None, link=(), raster_only=False):
    harness = (HERE / 'harness.rs').read_text(encoding='utf-8')
    harness = harness.replace('@HAND@', str(HERE / 'hand.rs'))
    cfg = ['--cfg', 'raster_only'] if raster_only else []
    if binding is None:
        cfg += ['--cfg', 'hand_only']
    else:
        harness = harness.replace('@PORT@', str(binding))
    entry = out / 'main.rs'
    entry.write_text(harness, encoding='utf-8')
    executable = out / 'runner'
    run([rustc, '--edition=2021', '-O', *cfg, entry, '-o', executable, *link])
    return executable


def compile_port(backend, source, out, tools, *, raster_only=False):
    compiler, rustc, clang, llvm_lto = tools
    out.mkdir()
    root = out / 'root.pruv'
    root.write_text(source, encoding='utf-8')
    manifest = out / 'pruv.json'
    shutil.copyfile(HERE / 'pruv.json', manifest)
    binding = out / 'port.rs'
    artifact = out / 'code.ll' if backend == 'llvm' else binding
    command = [compiler, root, '--manifest', manifest, '--backend', backend,
               '--proof-cache', out.parent / 'proof', '--module-cache', out.parent / 'modules',
               '-o', artifact]
    if backend == 'llvm':
        command += ['--rust-bindings', binding]
    result = run(command, checked=False)
    if result.returncode:
        return None, result.stdout + result.stderr

    markers = ('raster_side', 'view_box', '.floor()', 'llvm.floor', 'copysign',
               '.sqrt()', 'llvm.sqrt', 'fmul ', 'fdiv ', 'fsub ', 'fcmp ')
    for path in dict.fromkeys((binding, artifact)):
        print(f'{out.name} {path.name} SHA-256 {digest(path)}', flush=True)
        for text in path.read_text(encoding='utf-8').splitlines():
            if any(marker in text for marker in markers):
                print(f'  {text.strip()}', flush=True)

    link = []
    if backend == 'llvm':
        link = llvm_lto.bench_link_args(clang, artifact, REPO / 'pruvc/runtime.c', rustc=rustc)
    return compile_harness(rustc, out, binding=binding, link=link, raster_only=raster_only), ''


def compare(node, work, executable, lane, *, raster_only=False):
    prefix = 'raster-' if raster_only else ''
    actual = executable.parent / 'actual.bin'
    with (work / f'{prefix}cases.bin').open('rb') as inputs, actual.open('wb') as results:
        run([executable, lane], stdin=inputs, stdout=results)
    check = run([node, HERE / 'judge.mjs', 'compare', work / f'{prefix}expected.json', actual])
    print(f'{executable.parent.name} {lane}: {check.stdout.strip()}', flush=True)


def verify(args, work):
    sys.dont_write_bytecode = True
    sys.path.insert(0, str(REPO / 'tests'))
    import llvm_lto

    compiler = Path(os.environ.get('PRUVC_RS', REPO / 'pruvc-rs/target/release/pruvc')).expanduser().resolve()
    if not compiler.is_file():
        raise RuntimeError('release pruvc missing; set PRUVC_RS to its path')
    rustc = os.environ.get('RUSTC') or shutil.which('rustc') or str(Path.home() / '.cargo/bin/rustc')
    clang = os.environ.get('PRUV_CLANG') or shutil.which('clang') or 'clang'
    tools = compiler, rustc, clang, llvm_lto
    print(f'{platform.platform()}; {run([rustc, "--version"]).stdout.strip()}; '
          f'checkout {run(["git", "rev-parse", "HEAD"]).stdout.strip()}; '
          f'pruvc SHA-256 {digest(compiler)}', flush=True)
    print(f'Pruv SHA-256 {digest(HERE / "root.pruv")}; hand SHA-256 {digest(HERE / "hand.rs")}', flush=True)
    backends = args.backends or ['rust', 'llvm']
    if 'llvm' in backends:
        plan = llvm_lto.plan(rustc, clang)
        link_mode = plan['reason'] if 'reason' in plan else f'ThinLTO (LLVM {plan["major"]})'
        print(f'LLVM link: {link_mode}', flush=True)

    hand = work / 'hand'
    hand.mkdir()
    compare(args.node, work, compile_harness(rustc, hand), 'hand')
    source = (HERE / 'root.pruv').read_text(encoding='utf-8')
    raster = 'pub fn raster_side' + source.split('\npub fn raster_side', 1)[1].split('\npub fn view_box', 1)[0]
    incomplete = False
    for backend in backends:
        executable, diagnostics = compile_port(backend, source, work / backend, tools)
        if executable is not None:
            compare(args.node, work, executable, 'port')
            continue
        incomplete = True
        print(f'{backend} full port rejected:\n{diagnostics}', end='', flush=True)
        if 'const_type' not in diagnostics:
            continue
        executable, diagnostics = compile_port(
            backend, raster, work / f'{backend}-raster-only', tools, raster_only=True,
        )
        if executable is not None:
            compare(args.node, work, executable, 'port', raster_only=True)
        else:
            print(f'{backend} isolated raster_side rejected:\n{diagnostics}', end='', flush=True)
    return 2 if incomplete else 0


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--lair-copy', type=Path, help='directory containing both full pinned blobs at their source paths')
    parser.add_argument('--oracle-only', action='store_true', help='check pins, fixed fixtures and JS mutant kills')
    parser.add_argument('--seed', type=lambda value: int(value, 0), default=SEED)
    parser.add_argument('--generated', type=int, default=20_000, help='seeded cases per entry')
    parser.add_argument('--backend', dest='backends', action='append', choices=('rust', 'llvm'))
    args = parser.parse_args()
    args.node = os.environ.get('NODE', 'node')
    with tempfile.TemporaryDirectory(prefix='ahp_svgviewbox_', dir='/tmp') as directory:
        work = Path(directory)
        print(f'temporary directory (removed on exit): {work}', flush=True)
        # Keep the compiler, linker and Python helper scratch within the same directory.
        os.environ['TMPDIR'] = directory
        tempfile.tempdir = directory
        prepare(args, work)
        return 0 if args.oracle_only else verify(args, work)


if __name__ == '__main__':
    sys.exit(main())
