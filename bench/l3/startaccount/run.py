"""Compare each synthetic decision with Lair's pinned TypeScript."""
import argparse
import hashlib
import os
from pathlib import Path
import shutil
import statistics
import subprocess
import tempfile

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
WORK = HERE / 'work'
PIN = 'ff223ee4fb69f08cdcf6bf298693d1c75b23b4b7'
SOURCES = ['src/backend/start-account.ts', 'src/backend/test-limits.ts',
           'src/shared/contracts.ts', 'src/shared/engine-model.ts',
           'src/shared/i18n/core.ts', 'src/shared/i18n/wire-engine.ts', 'src/shared/i18n/wire.ts',
           'src/logic/limit-now.ts', 'src/logic/limit-scope.ts', 'src/logic/listed-model.ts',
           'src/logic/start-pick.ts']
EXPECTED = 'ef478d50db0c77aabad5673d3ac1a3a53387d44ead8f4ab4b524936aed69ab41'
COUNT = 3768
LANES = ('hand', 'rust', 'llvm')


def run(*cmd, cwd=HERE, **kwargs):
    return subprocess.run(cmd, check=True, cwd=cwd, **kwargs)


def resources(cost):
    if os.uname().sysname == 'Darwin':
        status = subprocess.check_output(['memory_pressure'], text=True).splitlines()[-1]
        free = int(status.split()[-1].rstrip('%'))
        print(status, os.getloadavg(), flush=True)
        run('sysctl', 'vm.swapusage')
        if free < 30 + cost:
            raise RuntimeError('Insufficient free memory for this step')


def oracle(lair):
    with tempfile.TemporaryDirectory(dir='/tmp', prefix='shadowstart1_', suffix='_lair') as stage:
        print('archive', stage, flush=True)
        with subprocess.Popen(['git', '-C', lair, 'archive', PIN, *SOURCES], stdout=subprocess.PIPE) as git:
            run('tar', '-x', '-C', stage, stdin=git.stdout)
            if git.wait():
                raise RuntimeError('Lair archive failed')
        resources(5)
        run('node', 'oracle.mjs', stage)


def build(compiler):
    rust = [shutil.which('rustc') or Path.home()/'.cargo/bin/rustc', '--edition=2021', '-O', '-Awarnings']
    clang = os.getenv('CLANG') or next((p for p in ('/opt/homebrew/opt/llvm@22/bin/clang',
                                                   '/usr/bin/clang-22') if Path(p).exists()), 'clang')
    for src, name in [('root.pruv', 'root.pruv'), ('pruv.json', 'pruv.json'),
                      ('../lib/isotime.pruv', 'isotime.pruv'), ('../startpick/root.pruv', 'picker.pruv'),
                      ('../startpick/hand/startpick.rs', 'picker.rs')]:
        shutil.copyfile(HERE / src, WORK / name)
    run('patch', '-f', '-F', '0', '-p0', '-i', HERE / 'picker.patch', cwd=WORK)
    resources(6)
    run(*rust, '--cfg', 'hand', 'harness.rs', '-o', 'work/hand')
    resources(6)
    run(compiler, 'root.pruv', '--manifest', 'pruv.json', '--proof-cache', 'proofs',
        '--emit', 'rs', '-o', 'generated.rs', '--also-llvm', 'native.ll', 'native.rs', cwd=WORK)
    resources(6)
    run(*rust, '--cfg', 'generated', 'harness.rs', '-o', 'work/rust')
    resources(6)
    run(clang, '-O2', '-Wno-override-module', '-c', 'work/native.ll', '-o', 'work/native.o')
    run(clang, '-O2', '-std=c11', '-DPRUV_RUST_ALLOCATOR', '-c', ROOT / 'pruvc/runtime.c', '-o', 'work/rt.o')
    resources(6)
    run(*rust, '--cfg', 'native', 'harness.rs', '-C', 'link-arg=work/native.o',
        '-C', 'link-arg=work/rt.o', '-o', 'work/llvm')


def judge():
    expected = (WORK / 'oracle').read_bytes()
    rows = expected.splitlines()
    if len(rows) != COUNT or hashlib.sha256(expected).hexdigest() != EXPECTED:
        raise RuntimeError(f'Oracle changed: {len(rows)} cases, {hashlib.sha256(expected).hexdigest()}')
    for lane in LANES:
        resources(4)
        with (WORK / 'inputs').open('rb') as inputs:
            result = run(WORK / lane, stdin=inputs, stdout=subprocess.PIPE).stdout
        actual = result.splitlines()
        if len(actual) != COUNT:
            raise RuntimeError(f'{lane}: {len(actual)} cases')
        for i, (a, b) in enumerate(zip(rows, actual)):
            if hashlib.sha256(a).digest() != hashlib.sha256(b).digest():
                raise RuntimeError(f'{lane} case {i}: expected {a[:400]!r}, got {b[:400]!r}')
        print(lane, COUNT, hashlib.sha256(result).hexdigest(), flush=True)


def smoke():
    resources(4)
    for lane in LANES[1:]:
        pairs = []
        for i in range(10):
            times = {}
            for tag in (('hand', lane) if i % 2 == 0 else (lane, 'hand')):
                with (WORK / 'inputs').open('rb') as inputs:
                    times[tag] = list(map(int, run(WORK / tag, 'smoke', stdin=inputs, stdout=subprocess.PIPE).stdout.split()))
            pairs.append((times['hand'], times[lane]))
        for k, name in enumerate(('receipt', 'wire')):
            hand = statistics.median(h[k] for h, _ in pairs) / 160000
            pruv = statistics.median(p[k] for _, p in pairs) / 160000
            ratio = statistics.median(p[k] / h[k] for h, p in pairs)
            print(f'{name} {lane}: hand {hand:.2f} ns, Pruv {pruv:.2f} ns, paired median {ratio:.3f}x')


if __name__ == '__main__':
    parser = argparse.ArgumentParser()
    parser.add_argument('--lair', type=Path, default=os.getenv('LAIR_REPO', Path.home()/'Projects/lair'))
    parser.add_argument('--pruvc', type=Path, default=os.getenv('PRUVC', ROOT/'pruvc-rs/target/release/pruvc'))
    parser.add_argument('--smoke', action='store_true')
    args = parser.parse_args()
    WORK.mkdir(exist_ok=True)
    oracle(args.lair.resolve())
    build(args.pruvc.resolve())
    judge()
    if args.smoke:
        smoke()
