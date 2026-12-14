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
SOURCES = ['src/shared/i18n', *['src/backend/'+name+'.ts' for name in
           ('folder-placement', 'workspace', 'file-targets', 'requests/common', 'wire-reason',
            'path-compare', 'broad-scope')]]
EXPECTED = '29ef8a9cc7fa812c8a8cdd34db9131ae2edd885c0a2896f72c1cf77cda6d1292'
COUNT = 13628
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
            cost += 2 * jobs.count('rustc')
            if 'cargo' in jobs:
                raise RuntimeError('Rust build in progress')
        if free < 30 + cost:
            raise RuntimeError('Insufficient free memory for this step')


def oracle(lair):
    with tempfile.TemporaryDirectory(dir=WORK, prefix='folderplace_', suffix='_lair') as stage:
        print('archive', stage, flush=True)
        with subprocess.Popen(['git', '-C', lair, 'archive', PIN, *SOURCES], stdout=subprocess.PIPE) as git:
            run('tar', '-x', '-C', stage, stdin=git.stdout)
            if git.wait():
                raise RuntimeError('Lair archive failed')
        resources(8)
        run('node', 'oracle.mjs', stage, env=dict(os.environ, TZ='UTC'))


def build(compiler):
    # Both reused roots declare their own crate-level form. Hoist those declarations once.
    for name in ('root.pruv', 'pruv.json', 'form.pruv', 'winroot.pruv'):
        shutil.copyfile(HERE/name, WORK/name)
    for name in ('broadscope.pruv', 'wsfolder.pruv'):
        text = re.sub(r'^mod (form|winroot);$', '', (HERE/name).read_text(), flags=re.M)
        (WORK/name).write_text(text)
    resources(8)
    run(compiler, 'root.pruv', '--manifest', 'pruv.json', '--proof-cache', 'proofs',
        '--emit', 'rs', '-o', 'generated.rs', '--also-llvm', 'native.ll', 'native.rs', cwd=WORK)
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


def shape(path):
    src = (HERE/path).read_text(encoding='utf8')
    types = {}
    for kind, name, body in re.findall(r'(struct|enum) (\w+)\s*\{([^}]*)\}', src):
        if kind == 'enum':
            body = re.sub(r'\b\w+:\s+', '', body)
        types[name] = kind, re.sub(r'\bpub\b|\s', '', body)
    functions = {}
    for name, args, ret, body in re.findall(
            r'^(?:pub )?fn (\w+)\(([^)]*)\) -> (ref str|\S+)[^{]*\{(.*?)^\}', src, re.M | re.S):
        # Normalize read / take / inout parameter conventions.
        args = args.replace('calls: &mut Vec<Call>', 'inout calls: Vec<Call>')
        args = re.sub(r'(\w+): &(?!mut )', r'\1: ', args)
        if path == 'hand.rs' and name == 'fault':
            args = args.replace('message: String', 'take message: String').replace('args: Vec', 'take args: Vec')
        # Compare the entire operation sequence, keeping branch order, literals,
        # loop bodies, allocations, result ownership and call sites.
        body = body.replace('WireValue::Number(*n)', 'WireValue::Number(n)')
        body = body.replace('root_path(d).is_empty()', 'len(root_path(d)) == 0')
        body = body.replace('crate::', '').replace('ref str', 'str').replace('inout calls', '&mut calls')
        body = re.sub(r'(?<!&)&(?=\w)', '', body).replace('mut calls);','calls);')
        body = body.replace('.iter()', '').replace('.as_bytes()', '')
        body = re.sub(r'\bmove ', '', body)
        body = re.sub(r'("[^"]*"|[\w.]+)\.to_owned\(\)', r'string_from(\1)', body)
        body = re.sub(r'vec_new::<\w+>', 'Vec::new', body).replace('string_new', 'String::new')
        body = re.sub(r'!([\w.]+)\.is_empty\(\)', r'len(\1) != 0', body)
        body = re.sub(r'([\w.]+)\.is_empty\(\)', r'len(\1) == 0', body)
        body = re.sub(r'([\w.]+)\.len\(\)', r'len(\1)', body)
        body = body.replace('let result: Outcome', 'let answer: Outcome').replace('outcome: result', 'outcome: answer')
        functions[name] = args, ret.replace('&str', 'ref str'), re.sub(r'},', '}', body).split()
    return types, functions


def structure():
    for module, origin in [('form','pathcmp'), ('winroot','broadscope'),
                           ('wsfolder','wsfolder'), ('broadscope','broadscope')]:
        for local, original in [(module+'.pruv', 'root.pruv' if module == origin else module+'.pruv'),
                                ('hand/'+module+'.rs', 'hand/'+module+'.rs')]:
            if (HERE/local).read_bytes() != (HERE.parent/origin/original).read_bytes():
                raise RuntimeError('Reused source changed: '+local)
    hand = shape('hand.rs')
    for a, b in zip(hand, shape('root.pruv')):
        for name in sorted(a.keys() | b.keys()):
            if a.get(name) != b.get(name):
                raise RuntimeError('Structure differs: '+name)
    if (len(hand[0]),len(hand[1])) != (14,23):
        raise RuntimeError('Missing shape comparison')
    print('14 types and 23 functions matched, 8 reused files identical')


def smoke():
    resources(4)
    print('smoke, loaded')
    with (WORK/'inputs').open('rb') as f, (WORK/'oracle').open('rb') as g:
        selected = {}
        for row, result in zip(f,g):
            if not result.startswith(b'ok '):
                continue
            if row.startswith(b'1 '):
                key = 'project'
            elif row.startswith(b'0 1 '):
                key = 'new'
            elif b' outside ' in result:
                # /home/me needs inherited broad consent.
                if row.split()[2] != b's2f686f6d652f6d65':
                    continue
                key = 'inherited'
            else:
                key = 'existing'
            selected.setdefault(key,row)
    if len(selected) != 4:
        raise RuntimeError('Missing smoke case')
    for lane in LANES[1:]:
        pairs = []
        for i in range(10):
            times = {}
            for tag in (('hand',lane) if i%2 == 0 else (lane,'hand')):
                out = run(WORK/tag, 'smoke', input=b''.join(selected.values()), stdout=subprocess.PIPE)
                times[tag] = list(map(int,out.stdout.split()))
                if len(times[tag]) != 4 or min(times[tag]) <= 0:
                    raise RuntimeError('Bad sample: '+tag)
            pairs.append((times['hand'],times[lane]))
        for j, name in enumerate(selected):
            ratio = statistics.median(p[j]/h[j] for h,p in pairs)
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
