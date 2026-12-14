"""Compare each synthetic DB snapshot with Lair's pinned TypeScript."""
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
SOURCES = ['src/backend/record-digest.ts']
EXPECTED = 'adeb6c838aa6a129cdbc344d5d5d04f9a2986f0df5c933b42ed2ed2f8327ba97'
COUNT = 200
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
    with tempfile.TemporaryDirectory(dir=WORK, prefix='shadowdigest1_', suffix='_lair') as stage:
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
        '--emit', 'rs', '-o', 'work/product.rs', '--also-llvm', 'work/product.ll', 'work/product_bind.rs')
    # Keep fixture-only inputs out of the product.
    (WORK/'test.pruv').write_bytes((HERE/'root.pruv').read_bytes() + (HERE/'fixture.pruv').read_bytes())
    resources(8)
    run(compiler, 'work/test.pruv', '--proof-cache', 'work/proofs',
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


def shapes(path):
    source = re.sub(r'(?m)^\s*//[^\n]*', '', (HERE / path).read_text(encoding='utf8'))
    types = {}
    for kind, name, body in re.findall(r'(struct|enum) (\w+)\s*\{([^}]*)\}', source):
        if kind == 'enum':
            body = re.sub(r'\w+:\s*', '', body)
        types[name] = kind, re.sub(r'\bpub\b|\s', '', body.replace('Vec<u8>', '[u8]')).rstrip(',')
    functions = {}
    starts = list(re.finditer(r'^(?:pub )?fn (\w+)\(([^)]*)\)([^{}]*?)\{', source, re.M))
    for j, match in enumerate(starts):
        name, args, ret = match.groups()
        body = source[match.end():starts[j+1].start() if j+1 < len(starts) else len(source)]
        body = re.split(r'(?m)^(?:pub )?(?:enum|struct) ', body)[0]
        signature = []
        for arg in args.rstrip().rstrip(',').split(','):
            if not arg.strip():
                continue
            var, ty = arg.strip().split(':', 1)
            if var.startswith('inout ') or '&mut ' in ty:
                mode = 'mut '
            elif '&' in ty or (path.endswith('.pruv') and (ty.strip().startswith('[')
                    or ty.strip() in ('str', 'Token', 'Record', 'Row'))):
                mode = 'borrow '
            else:
                mode = ''
            ty = ty.replace('&mut ', '').replace('&','').strip()
            signature.append(mode+ty)
        ret = re.split(r'!|requires|ensures|from\(', ret)[0].replace('ref str', '&str')
        ret = re.sub(r'\s', '', ret) or '->()'
        # String builders, vector constructors, copies and growth sites.
        patterns = [
            r'\b(?:for|while)\b', r'\.push\(', r'\.push_str\(',
            r'with_capacity(?:::\w+|::<\w+>)?\(',
            r'\.to_owned\(|\.clone\(|string_from\(|String::from\(',
            r'String::new\(|string_new\(', r'Vec::new\(|vec_new::',
            r'\.sort_by_key\(', r'write!\(|string_push_(?:int|f64)\(',
        ]
        body = re.sub(r'replace\(inout parsed\.(text|units), (?:string_new|vec_new::<Unit>)\(\)\)', 'take', body)
        functions[name] = signature, ret, tuple(len(re.findall(p, body)) for p in patterns)
    return types, functions


def structure():
    generated = shapes('root.pruv')
    gaps = ({'Table'}, {'digest_records', 'digest_tables'})
    for hand, pruv, blocked in zip(shapes('hand.rs'), generated, gaps):
        if hand.keys() - pruv.keys() != blocked:
            raise RuntimeError('Update the recorded gaps')
        for name, shape in pruv.items():
            if hand.get(name) != shape:
                raise RuntimeError(f'{name} differs: {hand.get(name)} vs {shape}')
    if tuple(map(len, generated)) != (18, 48):
        raise RuntimeError('Incomplete structure review')
    print('18 types, 48 functions match structural counters. Excluded: Table, digest_tables, digest_records')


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
        # Case 72 has split turns and projects. Only matched functions are timed.
        payload = next(line for i, line in enumerate(f, 1) if i == 72)
    for lane in LANES[1:]:
        pairs = []
        for i in range(10):
            times = {}
            for tag in (('hand', lane) if i % 2 == 0 else (lane, 'hand')):
                times[tag] = list(map(int, run(WORK / tag, 'smoke', input=payload, stdout=subprocess.PIPE).stdout.split()))
            pairs.append((times['hand'], times[lane]))
        for j, name in enumerate(('digest_schema', 'find_copies')):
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
