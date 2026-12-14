"""Compare each synthetic decision with Lair's pinned TypeScript."""
import argparse
import hashlib
import os
import re
from pathlib import Path
import shutil
import statistics
import subprocess
import tempfile

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
WORK = HERE / 'work'
PIN = '83dad069e'
SOURCES = ['src/backend/migrate/memory-split.ts', 'src/shared/common-memory.ts', 'src/shared/requests/migrate.ts']
EXPECTED = 'd9678500045968daa0974a5ed31869bdac04b0848b50ce49efe0860e7548bdcf'
COUNT = 3658
LANES = ('hand', 'rust', 'llvm')


def run(*cmd, cwd=HERE, **kwargs):
    return subprocess.run(cmd, check=True, cwd=cwd, **kwargs)


def resources(cost):
    if hasattr(os, 'uname') and os.uname().sysname == 'Darwin':
        status = subprocess.check_output(['memory_pressure'], text=True).splitlines()[-1]
        free = int(status.split()[-1].rstrip('%'))
        print(status, os.getloadavg(), flush=True)
        run('sysctl', 'vm.swapusage')
        if cost >= 10:
            busy = subprocess.run(['pgrep', '-fl', 'cargo |rustc'], text=True, stdout=subprocess.PIPE)
            jobs = [Path(parts[1]).name for parts in map(str.split, busy.stdout.splitlines())
                    if len(parts) > 1]
            if 'cargo' in jobs:
                raise RuntimeError('Cargo build in progress')
            # Single-file rustc invocations only. Leave extra headroom
            # for other test drivers linking their own small binaries.
            cost += 6 * jobs.count('rustc')
        if free < 30 + cost:
            raise RuntimeError('Insufficient free memory for this step')


def oracle(lair):
    with tempfile.TemporaryDirectory(dir='/tmp' if os.name == 'posix' else WORK,
                                     prefix='shadowmemsplit1_', suffix='_lair') as stage:
        print('archive', stage, flush=True)
        with subprocess.Popen(['git', '-C', lair, 'archive', PIN, *SOURCES], stdout=subprocess.PIPE) as git:
            run('tar', '-x', '-C', stage, stdin=git.stdout)
            if git.wait():
                raise RuntimeError('Lair archive failed')
        resources(8)
        run('node', 'oracle.mjs', stage, env=dict(os.environ, TZ='UTC'))


def build(compiler):
    rust = [shutil.which('rustc') or Path.home()/'.cargo/bin/rustc', '--edition=2021', '-O', '-Awarnings']
    clang = os.getenv('CLANG') or next((p for p in ('/opt/homebrew/opt/llvm@22/bin/clang',
                                                   '/usr/bin/clang-22') if Path(p).exists()), 'clang')
    resources(8)
    run(compiler, 'root.pruv', '--manifest', 'pruv.json', '--proof-cache', 'work/proofs',
        '--emit', 'rs', '-o', 'work/generated.rs', '--also-llvm', 'work/native.ll', 'work/native.rs')
    resources(10)
    run(*rust, '--cfg', 'hand', 'harness.rs', '-o', 'work/hand')
    resources(10)
    run(*rust, '--cfg', 'generated', 'harness.rs', '-o', 'work/rust')
    resources(10)
    run(clang, '-O2', '-Wno-override-module', '-c', 'work/native.ll', '-o', 'work/native.o')
    resources(4)
    run(clang, '-O2', '-std=c11', '-DPRUV_RUST_ALLOCATOR', '-c', ROOT / 'pruvc/runtime.c', '-o', 'work/rt.o')
    resources(10)
    run(*rust, '--cfg', 'native', 'harness.rs', '-C', 'link-arg=work/native.o',
        '-C', 'link-arg=work/rt.o', '-o', 'work/llvm')


def shape(path):
    source = re.sub(r'(?m)^\s*//[^\n]*', '', (HERE / path).read_text(encoding='utf8'))
    types = {}
    for kind, name, body in re.findall(r'(struct|enum) (\w+)\s*\{([^}]*)\}', source):
        types[name] = kind, re.sub(r'\bpub\b|\s', '', body).rstrip(',')
    functions = {}
    for name, args, ret, body in re.findall(
            r'^(?:pub )?fn (\w+)\(([^)]*)\)([^{}]*?)\{(.*?)^\}', source, re.M | re.S):
        args = re.sub(r'&\[(\w+)\]', r'Vec<\1>', args.replace('&str', 'str'))
        args = re.sub(r'(\w+): &mut ', r'inout \1: ', args)
        args = re.sub(r'\bmut\b', '', args)
        args = tuple(re.sub(r'\w+:\s*', '', a.strip()) for a in args.split(',') if a.strip())
        ret = re.split(r'!|requires|ensures|from\(', ret)[0].replace('ref str', '&str')
        ret = re.sub(r'\s', '', ret) or '->()'
        patterns = [
            r'\bfor\b', r'\bwhile\b', r'(?:text|current|out)\.push\(|string_push_char\(',
            r'(?:items|nodes|list)\.push\(|vec_push::', r'with_capacity\(',
            r'\.to_owned\(|\.clone\(|string_from\(', r'\.push_str\(', r'\.to_lowercase\(',
            r'Hash(?:Map|Set)::new\(|(?:map|set)_new::', r'\.insert\(|(?:map|set)_insert::',
            r'Vec::new\(|vec_new::', r'String::new\(|string_new\(', r'\.sort_by_key\(|vec_sort_by_key::',
            r'\.(?:clear|truncate)\(|string_truncate\(',
        ]
        functions[name] = args, ret, tuple(len(re.findall(p, body)) for p in patterns)
    return types, functions


def structure():
    hand, pruv = shape('hand.rs'), shape('root.pruv')
    for a, b in zip(hand, pruv):
        for name in a.keys() | b.keys():
            if a.get(name) != b.get(name):
                raise RuntimeError(f'Structure: {name}: {a.get(name)} vs {b.get(name)}')
    if (len(hand[0]), len(hand[1])) != (8, 41):
        raise RuntimeError('Incomplete structure review')
    print(f'{len(hand[0])} types, {len(hand[1])} functions, structure counters match')


def judge():
    expected = (WORK / 'oracle').read_bytes()
    rows = expected.splitlines()
    if len(rows) != COUNT or hashlib.sha256(expected).hexdigest() != EXPECTED:
        raise RuntimeError(f'Oracle changed: {len(rows)} cases, {hashlib.sha256(expected).hexdigest()}')
    print('TS', COUNT, EXPECTED)
    for lane in LANES:
        resources(4)
        with (WORK / 'inputs').open('rb') as inputs:
            result = run(WORK / lane, stdin=inputs, stdout=subprocess.PIPE).stdout
        actual = result.splitlines()
        if len(actual) != COUNT:
            raise RuntimeError(f'{lane}: {len(actual)} cases')
        for i, (a, b) in enumerate(zip(rows, actual), 1):
            if hashlib.sha256(a).digest() != hashlib.sha256(b).digest():
                j = next((k for k, (x, y) in enumerate(zip(a, b)) if x != y), min(len(a), len(b)))
                start = max(0, j - 48)
                raise RuntimeError(f'{lane} case {i} byte {j}: expected {a[start:j+80]!r}, got {b[start:j+80]!r}')
        if result != expected:
            raise RuntimeError(f'{lane}: output stream differs')
        print(lane, COUNT, hashlib.sha256(result).hexdigest(), flush=True)


def smoke():
    resources(4)
    print('smoke, loaded')
    with (WORK / 'inputs').open('rb') as f:
        data = [line for line in f if not line.startswith(b'- ')]
    if [line.split(b' ', 1)[0] for line in data] != [b'list', b'fence', b'json']:
        raise RuntimeError('Unexpected smoke fixtures')
    payload = b''.join(data)
    for lane in LANES[1:]:
        pairs = []
        for i in range(10):
            times = {}
            for tag in (('hand', lane) if i % 2 == 0 else (lane, 'hand')):
                times[tag] = list(map(int, run(WORK / tag, 'smoke', input=payload, stdout=subprocess.PIPE).stdout.split()))
            pairs.append((times['hand'], times[lane]))
        for j, name in enumerate(('list', 'fence', 'json')):
            ratio = statistics.median(p[j] / h[j] for h, p in pairs)
            flag = ' >=1.5x' if ratio >= 1.5 else ''
            print(f'{name} {lane}: paired median {ratio:.3f}x{flag}')


if __name__ == '__main__':
    parser = argparse.ArgumentParser()
    parser.add_argument('--lair', type=Path, default=os.getenv('LAIR_REPO', Path.home()/'Projects/lair'))
    parser.add_argument('--pruvc', type=Path, default=os.getenv('PRUVC', ROOT/'pruvc-rs/target/release/pruvc'))
    parser.add_argument('--smoke', action='store_true')
    args = parser.parse_args()
    WORK.mkdir(exist_ok=True)
    structure()
    oracle(args.lair.resolve())
    build(args.pruvc.resolve())
    judge()
    if args.smoke:
        smoke()
