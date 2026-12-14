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
ROOT = HERE.parents[3]
WORK = HERE / 'work'
PIN = '83dad069e'
SOURCES = ['src/logic/font-file.ts', 'src/shared/theme-catalog.ts']
EXPECTED = '3defd11efab29e1ccabb886733b81c70c331164b89c679411d425a998b404635'
COUNT = 5712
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
    tmp = '/tmp' if os.name == 'posix' else None
    with tempfile.TemporaryDirectory(dir=tmp, prefix='shadowfont1_', suffix='_lair') as stage:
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
    resources(12)
    run(*rust, '--cfg', 'hand', 'harness.rs', '-o', 'work/hand')
    resources(12)
    run(*rust, '--cfg', 'generated', 'harness.rs', '-o', 'work/rust')
    resources(12)
    run(clang, '-O2', '-Wno-override-module', '-c', 'work/native.ll', '-o', 'work/native.o')
    resources(4)
    run(clang, '-O2', '-std=c11', '-DPRUV_RUST_ALLOCATOR', '-c', ROOT / 'pruvc/runtime.c', '-o', 'work/rt.o')
    resources(12)
    run(*rust, '--cfg', 'native', 'harness.rs', '-C', 'link-arg=work/native.o',
        '-C', 'link-arg=work/rt.o', '-o', 'work/llvm')


def shape(path):
    # Check the reviewed signatures, borrowed fields and allocation/loop sites.
    source = re.sub(r'(?m)^\s*//[^\n]*', '', (HERE / path).read_text(encoding='utf8'))
    source = re.sub(r"<'[a_]>|&'a ", lambda m: 'ref ' if m[0].startswith('&') else '', source)
    source = source.replace('pub ', '')
    compact = lambda s: re.sub(r'\s', '', s).rstrip(',')
    types = {name: (kind, compact(body)) for kind, name, body in
             re.findall(r'(struct|enum) (\w+)\s*\{([^}]*)\}', source)}
    functions = {}
    for name, args, ret, body in re.findall(
            r'^fn (\w+)\(([^)]*)\)([^{}]*?)\{(.*?)^\}', source, re.M | re.S):
        if name in ('be16', 'be32'):  # Pruv built-in load_be
            continue
        args = args.replace('&[u8]', '[u8]').replace('&FontTables', 'FontTables')
        args = re.sub(r'(\w+): &mut ', r'inout \1: ', args)
        ret = re.split(r'!|requires|ensures|from\(', ret)[0].replace('&[u8]', 'ref [u8]')
        body = body.replace('string_push_char(', 'text.push(').replace('vec_push::<Woff2Table>(', 'tables.push(')
        sites = re.findall(r'\b(?:while|for)\b|\w+\.push\(', body)
        for op in (r'Vec::new\(|vec_new::<\w+>\(', r'String::new\(|string_new\(',
                   r'String::with_capacity\(|string_with_capacity\(', r'clone\(|copy\(|to_vec\('):
            sites.append(len(re.findall(op, body)))
        functions[name] = compact(args), compact(ret), sites
    return types, functions


def structure():
    hand, pruv = shape('hand.rs'), shape('root.pruv')
    for a, b in zip(hand, pruv):
        for name in a.keys() | b.keys():
            if a.get(name) != b.get(name):
                raise RuntimeError(f'Structure: {name}: {a.get(name)} vs {b.get(name)}')
    if (len(hand[0]), len(hand[1])) != (10, 14):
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
    if [line.split(b' ', 1)[0] for line in data] != [b'sfnt', b'woff2', b'mac']:
        raise RuntimeError('Unexpected smoke fixtures')
    payload = b''.join(data)
    for lane in LANES[1:]:
        pairs = []
        for i in range(10):
            times = {}
            for tag in (('hand', lane) if i % 2 == 0 else (lane, 'hand')):
                times[tag] = list(map(int, run(WORK / tag, 'smoke', input=payload, stdout=subprocess.PIPE).stdout.split()))
            pairs.append((times['hand'], times[lane]))
        for j, name in enumerate(('sniff', 'sfnt', 'woff2', 'mac')):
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
    oracle(args.lair.resolve())
    build(args.pruvc.resolve())
    judge()
    structure()
    if args.smoke:
        smoke()
