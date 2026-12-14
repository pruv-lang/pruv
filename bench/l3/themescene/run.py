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
SOURCES = ['src/logic/theme-scene.ts', 'src/shared/theme-catalog.ts', 'src/shared/conversation-color.ts']
EXPECTED = 'fb863e04c5f5b5a6ee766c62c6965590a6b4c7715edec60b87fdff419a6783ff'
COUNT = 6625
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
            # This driver only links small, standalone files, never a Cargo job.
            # Allow 3 GiB for an existing Cargo link plus 1 GiB per rustc.
            cost += 18 * jobs.count('cargo') + 6 * jobs.count('rustc')
        if free < 30 + cost:
            raise RuntimeError('Insufficient free memory for this step')


def oracle(lair):
    with tempfile.TemporaryDirectory(dir=WORK, prefix='shadowscene1_', suffix='_lair') as stage:
        print('archive', stage, flush=True)
        with subprocess.Popen(['git', '-C', lair, 'archive', PIN, *SOURCES], stdout=subprocess.PIPE) as git:
            run('tar', '-x', '-C', stage, stdin=git.stdout)
            if git.wait():
                raise RuntimeError('Lair archive failed')
        resources(8)
        run('node', 'oracle.mjs', stage, env=dict(os.environ, TZ='UTC'))


def build(compiler):
    resources(8)
    run(compiler, 'root.pruv', '--manifest', 'pruv.json', '--proof-cache', 'work/proofs',
        '--emit', 'rs', '-o', 'work/generated.rs', '--also-llvm', 'work/native.ll', 'work/native.rs')
    compile_harness()


def compile_harness():
    rust = [shutil.which('rustc') or Path.home()/'.cargo/bin/rustc', '--edition=2021', '-O', '-Awarnings']
    clang = os.getenv('CLANG') or next((p for p in ('/opt/homebrew/opt/llvm@22/bin/clang',
                                                   '/usr/bin/clang-22') if Path(p).exists()), 'clang')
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
    # Compare source signatures, data layouts and operation counts before timing.
    source = re.sub(r'(?m)^\s*//[^\n]*', '', (HERE / path).read_text(encoding='utf8'))
    source = source.replace('Vec<u8>', '[u8]').replace('&mut self', 'inout self')
    types = {}
    for kind, name, body in re.findall(r'(struct|enum) (\w+)\s*\{([^}]*)\}', source):
        if kind == 'enum':
            body = re.sub(r'\w+:\s*', '', body)
        types[name] = kind, re.sub(r'\bpub\b|\s', '', body).rstrip(',')
    functions = {}
    for _, name, args, ret, body in re.findall(
            r'^([ ]*)(?:pub )?fn (\w+)\(([^)]*)\)([^{}]*?)\{(.*?)^\1\}', source, re.M | re.S):
        if path.endswith('.pruv'):
            args = re.sub(r': Vec<(\w+)>', r': &[\1]', args).replace(': [u8]', ': &[u8]').replace(': str', ': &str')
        args = re.sub(r'(\w+): &mut ', r'inout \1: ', args)
        if path.endswith('.rs'):
            args = re.sub(r'(?<!inout )\b(\w+): String\b', r'take \1: String', args)
        args = re.sub(r'\bmut\b|\s', '', args).rstrip(',')
        ret = re.split(r'!|requires|ensures|from\(', ret)[0].replace('ref str', '&str')
        ret = re.sub(r'\s', '', ret) or '->()'
        # The four-byte arr_push emits a single extend_from_slice.
        patterns = [
            r'\b(?:for|while)\b', r'\.push\(', r'with_capacity(?:::<\w+>)?\(|arr_reserve\(',
            r'\.to_owned\(|\.clone\(|string_from\(', r'\.push_str\(', r'\.to_lowercase\(',
            r'HashSet::new\(|set_new::', r'\.insert\(|set_insert::',
            r'\.to_vec\(|\bcopy\(', r'write!\(|string_push_int\(',
            r'\.extend_from_slice\(|arr_append\(|arr_push\(',
            r'std::mem::take\(|replace\(inout', r'Vec::new\(|vec_new::|String::new\(|string_new\(',
        ]
        # mem::take and replace(..., empty) both leave an empty owner without allocating.
        body = re.sub(r'replace\(inout (\w+\.\w+), (?:vec_new::<\w+>|string_new)\(\)\)', r'std::mem::take(\1)', body)
        functions[name] = args, ret, tuple(len(re.findall(p, body)) for p in patterns)
    return types, functions


def structure():
    hand, pruv = shape('hand.rs'), shape('root.pruv')
    for a, b in zip(hand, pruv):
        for name in a.keys() | b.keys():
            if a.get(name) != b.get(name):
                raise RuntimeError(f'Structure: {name}: {a.get(name)} vs {b.get(name)}')
    if (len(hand[0]), len(hand[1])) != (9, 26):
        raise RuntimeError('Incomplete structure review')
    print(f'{len(hand[0])} types, {len(hand[1])} functions, structure counters match')


def digests(stream):
    total = hashlib.sha256()
    rows = []
    for i in range(COUNT):
        size = stream.read(4)
        if len(size) != 4:
            raise RuntimeError(f'Missing row {i+1}')
        n = int.from_bytes(size, 'big')
        data = stream.read(n)
        if len(data) != n:
            raise RuntimeError(f'Truncated row {i+1}')
        rows.append(hashlib.sha256(data).digest())
        total.update(size)
        total.update(data)
    if stream.read(1):
        raise RuntimeError('Extra output')
    return rows, total.hexdigest()


def judge():
    with (WORK / 'oracle').open('rb') as f:
        expected, digest = digests(f)
    if digest != EXPECTED:
        raise RuntimeError(f'Oracle changed: {digest}')
    print('TS', COUNT, digest)
    for lane in LANES:
        resources(5)
        with (WORK / 'inputs').open('rb') as inputs, tempfile.TemporaryFile(dir=WORK) as output:
            run(WORK / lane, stdin=inputs, stdout=output)
            output.seek(0)
            rows, digest = digests(output)
        for i, (a, b) in enumerate(zip(expected, rows), 1):
            if a != b:
                raise RuntimeError(f'{lane} case {i}: expected {a.hex()}, got {b.hex()}')
        if digest != EXPECTED:
            raise RuntimeError(f'{lane}: output stream differs')
        print(lane, COUNT, digest, flush=True)


def smoke():
    resources(4)
    print('smoke, loaded')
    with (WORK / 'inputs').open('rb') as f:
        data = [line for line in f if not line.startswith(b'- ')]
    if [line.split(b' ', 1)[0] for line in data] != [b'path', b'claims', b'read', b'encode', b'decode']:
        raise RuntimeError('Unexpected smoke fixtures')
    payload = b''.join(data)
    for lane in LANES[1:]:
        pairs = []
        for i in range(10):
            times = {}
            for tag in (('hand', lane) if i % 2 == 0 else (lane, 'hand')):
                times[tag] = list(map(int, run(WORK / tag, 'smoke', input=payload, stdout=subprocess.PIPE).stdout.split()))
            pairs.append((times['hand'], times[lane]))
        for j, name in enumerate(('path', 'claims', 'read', 'encode', 'decode')):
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
