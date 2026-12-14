"""Compare each synthetic decision with Lair's pinned TypeScript."""
import argparse
import hashlib
import json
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
SOURCES = ['src/backend/automation/effect-gate.ts', 'src/shared/automation-ops.ts']
EXPECTED = '494c902151013c005fcc9c5a34fb9e07fdc28e76a5b810cd07a04df51457f486'
COUNT = 1017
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
            if 'cargo' in jobs or 'rustc' in jobs:
                raise RuntimeError('Rust build in progress')
        if free < 30 + cost:
            raise RuntimeError('Insufficient free memory for this step')


def oracle(lair):
    with tempfile.TemporaryDirectory(dir=WORK, prefix='effectgate_', suffix='_lair') as stage:
        print('archive', stage, flush=True)
        with subprocess.Popen(['git', '-C', lair, 'archive', PIN, *SOURCES], stdout=subprocess.PIPE) as git:
            run('tar', '-x', '-C', stage, stdin=git.stdout)
            if git.wait():
                raise RuntimeError('Lair archive failed')
        resources(8)
        run('node', 'oracle.mjs', stage, env=dict(os.environ, TZ='UTC'))


def check_gaps(compiler):
    for path in sorted((HERE/'gaps').glob('*.pruv')):
        for mode in ('rs', 'll'):
            result = subprocess.run([compiler, path, '--emit', mode, '-o', WORK/('gap.'+mode)],
                                    stdout=subprocess.PIPE, stderr=subprocess.STDOUT, cwd=HERE)
            if path.name == 'settle.pruv' and mode == 'rs':
                if result.returncode or json.loads(result.stdout) != {'ok': True}:
                    raise RuntimeError(f'{path.name} ({mode}) changed: {result.stdout!r}')
                print(path.name, mode, 'accepted')
                continue
            expected = json.loads(path.with_suffix('.json').read_bytes())
            if result.returncode != 1 or json.loads(result.stdout) != expected:
                raise RuntimeError(f'{path.name} ({mode}) changed: {result.stdout!r}')
            print(path.name, mode, expected['code'], 'confirmed')


def build(compiler):
    resources(8)
    for mode, output in [('rs', 'work/generated.rs'), ('ll', 'work/native.ll')]:
        result = run(compiler, 'root.pruv', '--manifest', 'pruv.json',
                     '--emit', mode, '-o', output, stdout=subprocess.PIPE)
        if json.loads(result.stdout) != {'ok': True}:
            raise RuntimeError(result.stdout)
        print('verified', mode, flush=True)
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
    types = {}
    for kind, name, body in re.findall(r'(struct|enum) (\w+)\s*\{([^}]*)\}', source):
        if kind == 'enum':
            body = re.sub(r'\w+:\s*', '', body)
        types[name] = kind, re.sub(r'\bpub\b|\s', '', body.replace('[u16]', 'Vec<u16>')).rstrip(',')
    functions = {}
    for indent, name, args, ret, body in re.findall(
            r'^( *)(?:pub )?fn (\w+)\(([^)]*)\)([^{}]*?)\{(.*?)^\1\}', source, re.M | re.S):
        if path.endswith('.pruv'):
            args = re.sub(r'inout (\w+): ', r'\1: &mut ', args).replace('inout self', '&mut self')
            args = re.sub(r': (Value|Args|str|Option<String>)\b', r': &\1', args)
            args = args.replace('label: Option<String>', 'label: &Option<String>').replace('take ', '')
        args = re.sub(r'(?<!&)\bmut\b|\s', '', args).rstrip(',')
        ret = re.split(r'!|requires|ensures', ret)[0].replace('[u16]', 'Vec<u16>')
        patterns = [
            r'\bfor\b', r'\bwhile\b', r'\.to_owned\(|string_from\(', r'\.clone\(',
            r'String::new\(|string_new\(', r'Vec::new\(|alloc\(', r'with_capacity\(',
            r'\.encode_utf16\(', r'\.chars\(', r'\bscalar\(', r'\bclip\(',
            r'\bclip_action\(', r'\biso\(', r'\bsummarize\(', r'\bprepare_effect\(',
            r'\.report\(', r'arr_push\(|\bout\.push\(u\)', r'\.is_finite\(|f64_is_finite\(',
        ]
        functions[name] = args, re.sub(r'\s', '', ret), tuple(len(re.findall(p, body)) for p in patterns)
    return types, functions


def structure():
    hand, pruv = shape('hand.rs'), shape('gate.pruv')
    for a, b in zip(hand, pruv):
        for name in a.keys() | b.keys():
            if a.get(name) != b.get(name):
                raise RuntimeError(f'Structure: {name}: {a.get(name)} vs {b.get(name)}')
    if (len(hand[0]), len(hand[1])) != (14, 10):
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
        payload = f.readline()
    for lane in LANES[1:]:
        pairs = []
        for i in range(10):
            times = {}
            for tag in (('hand', lane) if i % 2 == 0 else (lane, 'hand')):
                times[tag] = int(run(WORK / tag, 'smoke', input=payload, stdout=subprocess.PIPE).stdout)
                if times[tag] <= 0:
                    raise RuntimeError(f'Invalid smoke sample from {tag}')
            pairs.append(times[lane] / times['hand'])
        ratio = statistics.median(pairs)
        flag = ' >=1.5x' if ratio >= 1.5 else ''
        print(f'summarize {lane}: paired median {ratio:.3f}x{flag}')


if __name__ == '__main__':
    parser = argparse.ArgumentParser()
    parser.add_argument('--lair', type=Path, default=os.getenv('LAIR_REPO', Path.home()/'Projects/lair'))
    parser.add_argument('--pruvc', type=Path, default=os.getenv('PRUVC', ROOT/'pruvc-rs/target/release/pruvc'))
    parser.add_argument('--check-gaps', action='store_true')
    parser.add_argument('--smoke', action='store_true')
    args = parser.parse_args()
    WORK.mkdir(exist_ok=True)
    structure()
    if args.check_gaps:
        check_gaps(args.pruvc.resolve())
    oracle(args.lair.resolve())
    build(args.pruvc.resolve())
    judge()
    if args.smoke:
        smoke()
