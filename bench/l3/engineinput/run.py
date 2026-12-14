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
SOURCES = ['src/backend/engine-input.ts', 'src/backend/handoff.ts',
           'src/backend/delegation/contract.ts', 'src/backend/delegation/texts.ts',
           'src/logic/engines.ts', 'src/shared/i18n'] + [
    f'src/shared/{name}.ts' for name in (
        'engine-text', 'engine-text-service', 'engine-release-data', 'contracts', 'common-memory',
        'sub-session-types', 'role-policy', 'reply-blocks', 'schedule-lists', 'delegation-types')]
EXPECTED = 'f363a99319490dd674b04b8b2fb2eb4c794973199802a94d8836712eaad0ccf7'
COUNT = 5444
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
            # This driver only invokes single-file rustc, never Cargo.
            # Reserve room for an existing Cargo link and its active workers.
            cost += 18 * jobs.count('cargo') + 2 * jobs.count('rustc')
            print('Active jobs', jobs.count('cargo'), 'cargo,', jobs.count('rustc'), 'rustc', flush=True)
        if free < 30 + cost:
            raise RuntimeError('Insufficient free memory for this step')


def oracle(lair):
    with tempfile.TemporaryDirectory(dir=WORK, prefix='engineinput_', suffix='_lair') as stage:
        print('archive', stage, flush=True)
        with subprocess.Popen(['git', '-C', lair, 'archive', PIN, *SOURCES], stdout=subprocess.PIPE) as git:
            run('tar', '-x', '-C', stage, stdin=git.stdout)
            if git.wait():
                raise RuntimeError('Lair archive failed')
        resources(8)
        run('node', 'oracle.mjs', stage)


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
    # Guard the manual review against drift in layouts, ownership, loops and builders.
    source = (HERE / path).read_text(encoding='utf8')
    records = {}
    for kind, name, fields in re.findall(r'pub (struct|enum) (\w+)\s*\{([^}]*)\}', source):
        records[name] = kind, re.sub(r'\bpub\b|\s', '', fields).rstrip(',')
    functions = {}
    for name, args, ret, body in re.findall(
            r'^(?:pub )?fn (\w+)(?:<[^>]*>)?\(([^)]*)\)([^{}]*)\{(.*?)^\}', source, re.M | re.S):
        args = args.replace("&'a ", '&').replace('mut a:', 'a:').replace('mut b:', 'b:')
        if path == 'root.pruv':
            args = args.replace('inout out: String', 'out: &mut String')
            args = re.sub(
                r': (str|\[\w+\]|Option<String>|Session|Turn|Relocation|Execution|Answer|Deps)(?=,|$)',
                r': &\1', args)
        ret = re.split(r'!|requires|ensures|from\(', ret)[0].strip() or '-> ()'
        ret = ret.replace('ref str', '&str').replace("&'a str", '&str').replace("-> str", "-> &'static str")
        body = re.sub(r'"(?:[^"\\]|\\.)*"', '""', body)
        patterns = [r'\bfor\b', r'\bwhile\b', r'\.to_owned\(|string_from\(', r'\.clone\(',
                    r'String::new\(|string_new\(', r'\.push_str\(', r'write!\(|\.push_uint\(',
                    r'\bseparator\(', r'\bblock\(', r'\bengine_text\(', r'\bfind_plan\(']
        functions[name] = re.sub(r'\s', '', args).rstrip(','), ret, [
            len(re.findall(p, body)) for p in patterns]
    return records, functions


def structure():
    hand, pruv = shape('hand.rs'), shape('root.pruv')
    for a, b in zip(hand, pruv):
        for name in a.keys() | b.keys():
            if a.get(name) != b.get(name):
                raise RuntimeError(f'Structure: {name}: {a.get(name)} vs {b.get(name)}')
    if (len(hand[0]), len(hand[1])) != (13, 24):
        raise RuntimeError('Incomplete structure review')
    print('13 types, 24 functions, structure counters match')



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
                times[tag] = list(map(int, run(WORK / tag, 'smoke', input=payload, stdout=subprocess.PIPE).stdout.split()))
                if len(times[tag]) != 1 or min(times[tag]) <= 0:
                    raise RuntimeError(f'Invalid smoke sample from {tag}')
            pairs.append((times['hand'], times[lane]))
        ratio = statistics.median(p[0] / h[0] for h, p in pairs)
        flag = ' >=1.5x' if ratio >= 1.5 else ''
        print(f'engine_request_text {lane}: paired median {ratio:.3f}x{flag}')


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
