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
PIN = '078253dbb'
SOURCES = ['src/backend/approval-shapes.ts', 'src/logic/elicitation.ts']
EXPECTED = '74ddd68a20a52d5a489de0060b70dbaf958afb6973d2c253ef258f7ada9934cb'
COUNT = 2764
LANES = ('hand', 'rust', 'llvm')


def run(*cmd, cwd=HERE, **kwargs):
    return subprocess.run(cmd, check=True, cwd=cwd, **kwargs)


def resources(cost):
    if hasattr(os, 'uname') and os.uname().sysname == 'Darwin':
        status = subprocess.check_output(['memory_pressure'], text=True).splitlines()[-1]
        free = int(status.split()[-1].rstrip('%'))
        print(status, os.getloadavg(), flush=True)
        run('sysctl', 'vm.swapusage')
        if free < 30 + cost:
            raise RuntimeError('Insufficient free memory for this step')


def oracle(lair):
    with tempfile.TemporaryDirectory(dir='/tmp', prefix='shadowappr1_', suffix='_lair') as stage:
        print('archive', stage, flush=True)
        with subprocess.Popen(['git', '-C', lair, 'archive', PIN, *SOURCES], stdout=subprocess.PIPE) as git:
            run('tar', '-x', '-C', stage, stdin=git.stdout)
            if git.wait():
                raise RuntimeError('Lair archive failed')
        resources(10)
        run('node', 'oracle.mjs', stage, env=dict(os.environ, TZ='UTC'))


def build(compiler):
    rust = [shutil.which('rustc') or Path.home()/'.cargo/bin/rustc', '--edition=2021', '-O', '-Awarnings']
    clang = os.getenv('CLANG') or next((p for p in ('/opt/homebrew/opt/llvm@22/bin/clang',
                                                   '/usr/bin/clang-22') if Path(p).exists()), 'clang')
    resources(10)
    run(*rust, '--cfg', 'hand', 'harness.rs', '-o', 'work/hand')
    resources(10)
    run(compiler, 'root.pruv', '--manifest', 'pruv.json', '--proof-cache', 'work/proofs',
        '--emit', 'rs', '-o', 'work/generated.rs', '--also-llvm', 'work/native.ll', 'work/native.rs')
    resources(10)
    run(*rust, '--cfg', 'generated', 'harness.rs', '-o', 'work/rust')
    resources(10)
    run(clang, '-O2', '-Wno-override-module', '-c', 'work/native.ll', '-o', 'work/native.o')
    resources(4)
    run(clang, '-O2', '-std=c11', '-DPRUV_RUST_ALLOCATOR', '-c', ROOT / 'pruvc/runtime.c', '-o', 'work/rt.o')
    resources(10)
    run(*rust, '--cfg', 'native', 'harness.rs', '-C', 'link-arg=work/native.o',
        '-C', 'link-arg=work/rt.o', '-o', 'work/llvm')


# One-based fixture numbers. Each exception pins both results and the TS
# aggregate above pins the complete, unmodified oracle output.
COERCED = [*range(2172, 2177), *range(2376, 2381), *range(2580, 2585), *range(2755, 2761)]
THROWS = [2562, 2563, 2564, *range(2566, 2570), 2654, 2655, 2656, *range(2658, 2662), 2754, 2762]
KNOWN = {**dict.fromkeys(COERCED, (b'E 1', b'E 0')),
         **dict.fromkeys(THROWS, (b'E TypeError', b'E 0')),
         2764: (b'M 0', b'M 1')}


def matching(rows):
    return [r for i, r in enumerate(rows, 1) if i not in KNOWN]


def digest(rows):
    return hashlib.sha256(b'\n'.join(rows) + b'\n').hexdigest()


def judge():
    expected = (WORK / 'oracle').read_bytes()
    rows = expected.splitlines()
    if len(rows) != COUNT or hashlib.sha256(expected).hexdigest() != EXPECTED:
        raise RuntimeError(f'Oracle changed: {len(rows)} cases, {hashlib.sha256(expected).hexdigest()}')
    common = matching(rows)
    print('TS exact', len(common), digest(common))
    for group in (b'P', b'Q', b'A', b'M', b'S', b'E'):
        subset = [r for r in common if r.startswith(group + b' ')]
        print(group.decode(), len(subset), digest(subset))
    for lane in LANES:
        resources(4)
        with (WORK / 'inputs').open('rb') as inputs:
            actual = run(WORK / lane, stdin=inputs, stdout=subprocess.PIPE).stdout.splitlines()
        if len(actual) != COUNT:
            raise RuntimeError(f'{lane}: {len(actual)} cases')
        for i, (a, b) in enumerate(zip(rows, actual), 1):
            if i in KNOWN:
                if (a, b) != KNOWN[i]:
                    raise RuntimeError(f'{lane} case {i}: changed known difference {a!r}, {b!r}')
            elif hashlib.sha256(a).digest() != hashlib.sha256(b).digest():
                raise RuntimeError(f'{lane} case {i}: expected {a[:400]!r}, got {b[:400]!r}')
        print(lane, 'exact', len(common), digest(matching(actual)), 'known', len(KNOWN),
              'all', COUNT, digest(actual), flush=True)


def smoke():
    resources(4)
    print('smoke, loaded')
    for lane in LANES[1:]:
        pairs = []
        for i in range(10):
            times = {}
            for tag in (('hand', lane) if i % 2 == 0 else (lane, 'hand')):
                with (WORK / 'smoke').open('rb') as inputs:
                    times[tag] = list(map(int, run(WORK / tag, 'smoke', stdin=inputs, stdout=subprocess.PIPE).stdout.split()))
            pairs.append((times['hand'], times[lane]))
        for k, name in enumerate(('valid_questions', 'valid_answers', 'same_answers', 'parse_schema', 'valid_elicitation')):
            hand = statistics.median(h[k] for h, _ in pairs) / 2000
            pruv = statistics.median(p[k] for _, p in pairs) / 2000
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
