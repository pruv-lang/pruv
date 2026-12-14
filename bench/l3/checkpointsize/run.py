"""Verify the policy and compare whole sequences with pinned Lair TypeScript."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import statistics
import subprocess
import tempfile

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
WORK = HERE / 'work'
PIN = '83dad069e'
SOURCES = ['src/backend/checkpoint-size-policy.ts', 'src/shared/i18n/wire.ts']
FULL = (149, 82319, '15b7b5f2b2a1d0e61ea9151a4c139ecbc50380b2959dd3c16a3c2cd729155743')
CORE = (118, 41221, '64500699969389abc5e0355c660a2ad950ebd23b54c6b5efbe8ee2351f83fac8')
NOTICE = HERE / 'gaps/take_large_notice.pruv'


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
            cost += 2 * jobs.count('rustc')
            if 'cargo' in jobs:
                cost += 20  # Reserve another 3 GiB for an overlapping cargo link.
        if free < 30 + cost:
            raise RuntimeError('Insufficient free memory for this step')


def oracle(lair):
    with tempfile.TemporaryDirectory(prefix='shadowckpt1_', suffix='_lair') as stage:
        print('archive', stage, flush=True)
        with subprocess.Popen(['git', '-C', lair, 'archive', PIN, *SOURCES], stdout=subprocess.PIPE) as git:
            run('tar', '-x', '-C', stage, stdin=git.stdout)
            if git.wait():
                raise RuntimeError('Lair archive failed')
        resources(8)
        run('node', 'oracle.mjs', stage)


def build(compiler):
    resources(8)
    run(compiler, 'root.pruv', '--manifest', 'pruv.json', '--emit', 'rs', '-o', 'work/generated.rs',
        '--also-llvm', 'work/native.ll', 'work/native.rs')
    result = subprocess.run([compiler, NOTICE, '--lib', '.', '--emit', 'll', '-o', 'work/gap.ll'],
                            cwd=HERE, stdout=subprocess.PIPE, stderr=subprocess.STDOUT)
    if result.returncode != 1 or json.loads(result.stdout) != json.loads(NOTICE.with_suffix('.json').read_bytes()):
        raise RuntimeError(f'Notice gap changed: {result.stdout!r}')
    print('LLVM gap confirmed:', json.loads(result.stdout)['message'])
    # Include the unmodified notice function in the Rust-backend judge.
    full = (HERE/'root.pruv').read_text().replace('mod policy;', NOTICE.read_text())
    full = full.replace('        // NOTICE_DISPATCH', (HERE/'gaps/dispatch.pruv.inc').read_text())
    (WORK/'full.pruv').write_text(full)
    run(compiler, 'work/full.pruv', '--lib', '.', '--emit', 'rs', '-o', 'work/full.rs')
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


def shape(source):
    def compact(s):
        return re.sub(r'\s|\bpub\b', '', s).rstrip(',')

    fields = re.search(r'struct State \{([^}]*)\}', source)[1].split('invariant')[0]
    functions = {}
    for name, args, ret, body in re.findall(
            r'^(?:pub )?fn (\w+)\(([^)]*)\)([^{}]*?)\{(.*?)^\}', source, re.M | re.S):
        args = args.replace('crate::policy::', '').replace('inout s: State', 's: &mut State')
        args = args.replace('s: State', 's: &State').replace(': str', ': &str').replace(
            'reason: Option<String>', 'reason: &Option<String>')
        ret = re.split(r'!|requires|ensures', ret)[0]
        patterns = [r'\bfor\b', r'\bwhile\b', r'\.to_owned\(|string_from\(', r'\.clone\(',
                    r'\.push\(|vec_push::', r'\.insert\(|(?:map|set)_insert::',
                    r'\.remove\(|(?:vec|map|set)_remove::', r'\.drain\(|vec_drain::',
                    r'::new\(|(?:vec|map|set)_new::', r'\.get_mut\(|map_get_mut::']
        functions[name] = compact(args), compact(ret) or '->()', tuple(len(re.findall(p, body)) for p in patterns)
    return compact(fields), functions


def structure():
    hand = shape((HERE/'hand.rs').read_text())
    pruv = shape((HERE/'policy.pruv').read_text() + NOTICE.read_text())
    if hand[0] != pruv[0] or len(hand[1]) != 7:
        raise RuntimeError(f'State or function inventory: {hand[0]} vs {pruv[0]}')
    for name in hand[1].keys() | pruv[1].keys():
        if hand[1].get(name) != pruv[1].get(name):
            raise RuntimeError(f'{name}: {hand[1].get(name)} vs {pruv[1].get(name)}')
    print('State and 7 function signatures and structure counters match')


def judge():
    cases = []
    with (WORK/'inputs').open('rb') as f:
        for line in (WORK/'oracle').read_bytes().splitlines(keepends=True):
            count = next(f)
            ops = [next(f) for _ in range(int(count))]
            cases.append((count + b''.join(ops), line, len(ops), any(op.startswith(b'5 ') for op in ops)))
        if f.read():
            raise RuntimeError('Extra inputs')
    core = [case for case in cases if not case[3]]
    for group, expected, lanes in [(cases, FULL, ('hand', 'rust')), (core, CORE, ('hand', 'rust', 'llvm'))]:
        payload = b''.join(case[0] for case in group)
        rows = [case[1] for case in group]
        stream = b''.join(rows)
        stats = len(rows), sum(case[2] for case in group), hashlib.sha256(stream).hexdigest()
        if stats != expected:
            raise RuntimeError(f'Oracle changed: {stats}')
        print('TS', *stats, flush=True)
        for lane in lanes:
            resources(4)
            out = run(WORK/lane, input=payload, stdout=subprocess.PIPE).stdout
            actual = out.splitlines(keepends=True)
            if len(actual) != len(rows):
                raise RuntimeError(f'{lane}: got {len(actual)} sequences')
            for i, (a, b) in enumerate(zip(rows, actual)):
                if hashlib.sha256(a).digest() != hashlib.sha256(b).digest():
                    j = next((k for k, (x, y) in enumerate(zip(a, b)) if x != y), min(len(a), len(b)))
                    start = max(0, j - 40)
                    raise RuntimeError(f'{lane} sequence {i} byte {j}: {a[start:j+64]!r} vs {b[start:j+64]!r}')
            if stream != out:
                raise RuntimeError(f'{lane}: output stream differs')
            print(lane, *stats, flush=True)
    return core[-1][0], cases[-1][0]


def smoke(common, mixed):
    print('smoke, loaded')
    for lane, payload in [('rust', common), ('llvm', common), ('rust', mixed)]:
        resources(4)
        pairs = []
        for i in range(10):
            times = {}
            for tag in (('hand', lane) if i % 2 == 0 else (lane, 'hand')):
                times[tag] = int(run(WORK/tag, 'smoke', input=payload, stdout=subprocess.PIPE).stdout)
            pairs.append(times[lane] / times['hand'])
        ratio = statistics.median(pairs)
        name = 'core' if payload == common else 'mixed'
        flag = ' >=1.5x' if ratio >= 1.5 else ''
        print(f'{name} {lane}/hand: {ratio:.3f}x{flag}', flush=True)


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
    samples = judge()
    if args.smoke:
        smoke(*samples)
