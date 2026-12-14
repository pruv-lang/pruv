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
SOURCES = ['src/backend/request-source.ts', 'src/backend/provider-accounts.ts', 'src/shared/request-source.ts']
EXPECTED = '273447616b0494d29bb3f37e900be0a03c50520c52f24b35ec051628a3bb9e39'
PORT = '039f242a32f48bb0731e977b81b90f88e85bd24844e1172bfcec7af25cb278cd'
OPS = (b'redact', b'title', b'incoming', b'clear', b'queue')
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
    with tempfile.TemporaryDirectory(dir=WORK, prefix='shadowreqsrc1_', suffix='_lair') as stage:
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
    if 'Clone::clone(scheduled)' not in (WORK/'generated.rs').read_text():
        raise RuntimeError('Review scheduled ownership before timing')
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
    inputs = (WORK / 'inputs').read_bytes().splitlines(keepends=True)
    rows = (WORK / 'oracle').read_bytes().splitlines(keepends=True)
    if len(rows) != len(inputs) or len(rows) != 3099 or hashlib.sha256(b''.join(rows)).hexdigest() != EXPECTED:
        raise RuntimeError('TS cases changed')
    selected = [i for i, x in enumerate(inputs) if x.split(b' ', 1)[0] in OPS]
    if len(selected) != 2209 or hashlib.sha256(b''.join(rows[i] for i in selected)).hexdigest() != PORT:
        raise RuntimeError('Pruv subset changed')
    for lane in LANES:
        resources(4)
        group = range(len(rows)) if lane == 'hand' else selected
        payload = b''.join(inputs[i] for i in group)
        result = run(WORK / lane, input=payload, stdout=subprocess.PIPE).stdout
        actual = result.splitlines(keepends=True)
        if len(actual) != len(group):
            raise RuntimeError(f'{lane}: {len(actual)} rows, expected {len(group)}')
        for i, line in zip(group, actual):
            if hashlib.sha256(line).digest() != hashlib.sha256(rows[i]).digest() or line != rows[i]:
                j = next((j for j, (a,b) in enumerate(zip(rows[i],line)) if a != b), min(len(rows[i]),len(line)))
                start = max(0,j-32)
                raise RuntimeError(f'{lane} case {i+1} byte {j}: expected {rows[i][start:j+80]!r}, got {line[start:j+80]!r}')
        print(lane, len(actual), hashlib.sha256(result).hexdigest(), flush=True)


def shape(path):
    text = (HERE / path).read_text(encoding='utf8')
    if path.endswith('.rs'):
        # Queue borrows its result from the session, never the start spec.
        text = (text[:text.index('pub struct IncomingDelivery {')]
                + text[text.index("pub fn queued_deliveries_for_start"):text.index('pub fn apply_turn_delivery(')])
        if not re.search(r"queued_deliveries_for_start<'a>\(\s*session: &'a Session,\s*spec: &TurnStartSpec,\s*\) -> Vec<&'a Item>", text):
            raise RuntimeError('Queue must borrow from the session')
        text = text.replace("queued_deliveries_for_start<'a>", "queued_deliveries_for_start").replace("&'a ", "&")
    text = re.sub(r'//[^\n]*', '', text)
    compact = lambda s: re.sub(r'\bpub\b|\s', '', s).rstrip(',')
    types = {}
    for kind, name, body in re.findall(r'(struct|enum) (\w+)\s*\{([^}]*)\}', text):
        if kind == 'enum':
            body = re.sub(r'\w+:\s*', '', body)
        types[name] = kind, compact(body)
    operations = [r'\b(?:for|while)\b', r'\.push\(', r'\.push_str\(',
                  r'with_capacity(?:::<\w+>)?\(', r'Vec::new\(|vec_new::',
                  r'String::new\(|string_new\(', r'\.clone\(|\.to_owned\(|string_from\(',
                  r'\.truncate\(|string_truncate\(']
    functions = {}
    for name, args, ret, body in re.findall(
            r'^(?:pub )?fn (\w+)\(([^)]*)\)([^{}]*?)\{(.*?)^\}', text, re.M | re.S):
        if path.endswith('.rs'):
            # Pruv read parameters borrow text, records, slices and owned options.
            # Preserve the difference between a borrowed and an owned parameter.
            if re.search(r': (?:Option<|Remote|SentFrom|String|Vec<)', args):
                raise RuntimeError(f'Review ownership of {name}')
            args = re.sub(r'(\w+): &mut ', r'inout \1: ', args)
            args = re.sub(r'&|\bmut\b', '', args)
        ret = re.split(r'!|requires|ensures|from\(', ret)[0].replace('ref str','&str')
        # Returning a read Option<Record> clones it (checked in generated.rs).
        body = body.replace('return scheduled;', 'return scheduled.clone();')
        counts = [len(re.findall(p, body)) for p in operations]
        if name == 'queued_deliveries_for_start':
            ret = ret.replace('ref Item', '&Item')
            if path.endswith('.rs'):
                # Count the filter traversal and insertion into the collected vector.
                # The empty early return and the collected result are mutually exclusive.
                if (compact(body).count('session.queue.iter().flatten().filter(') != 1
                        or not compact(body).endswith('.collect()')
                        or body.count('return Vec::new();') != 1):
                    raise RuntimeError('Review the queue collection path')
                counts[0] += body.count('.filter(')
                counts[1] += body.count('.collect()')
            else:
                counts[1] += body.count('vec_push::<ref Item>(')
            if counts != [1, 1, 0, 0, 1, 0, 0, 0]:
                raise RuntimeError(f'Unexpected queue traversal or allocation: {counts}')
        functions[name] = compact(args), compact(ret) or '->()', tuple(counts)
    return types, functions


def structure():
    hand, pruv = shape('hand.rs'), shape('root.pruv')
    for a, b in zip(hand, pruv):
        for name in sorted(a.keys() | b.keys()):
            if a.get(name) != b.get(name):
                raise RuntimeError(f'Structure: {name}: {a.get(name)} vs {b.get(name)}')
    if (len(hand[0]),len(hand[1])) != (18,21):
        raise RuntimeError('Incomplete structure check')
    print('18 types and 21 functions match. Excluded: reproduce, apply.')


def gaps(compiler):
    files = sorted((HERE/'gaps').glob('*.pruv'))
    if len(files) != 7:
        raise RuntimeError('Expected two blocked entries and five positive examples')
    for path in files:
        positive = path.stem not in ('apply', 'reproduce')
        expected = None if positive else json.loads(path.read_text(encoding='utf8').split('// Diagnostic: ')[1])
        for backend in ['rs', 'll']:
            proc = subprocess.run([compiler, path, '--emit', backend, '-o', WORK/('gap.'+backend)],
                                  cwd=HERE, stdout=subprocess.PIPE, stderr=subprocess.STDOUT)
            if positive and proc.returncode == 0:
                continue
            if positive or proc.returncode != 1 or not any(
                    expected.items() <= json.loads(line).items() for line in proc.stdout.splitlines()):
                raise RuntimeError(f'Changed gap {path.name} {backend}: {proc.stdout[:500]!r}')
        if positive:
            print(path.name, 'accepted')
            continue
        print(path.name, expected['stage'], expected['code'], expected['line'], expected['col'])


def smoke():
    resources(4)
    # One registry-hit fixture, including the remote AI path for incoming.
    data = (WORK/'inputs').read_bytes().splitlines(keepends=True)
    marker = b's' + b'abcdefghijkl'.hex().encode()
    device = b's' + '컴퓨터'.encode().hex().encode()
    key = b's' + b'abcdefgh'.hex().encode()
    payload = b''.join(next(x for x in data if x.startswith(op+b' ') and marker in x.split()
                            and key in x.split() and (op != b'incoming' or device in x.split()))
                       for op in OPS)
    print('smoke, loaded')
    for lane in LANES[1:]:
        ratios = [[] for op in OPS]
        for i in range(10):
            times = {}
            for tag in (('hand', lane) if i % 2 == 0 else (lane, 'hand')):
                output = run(WORK/tag, 'smoke', input=payload, stdout=subprocess.PIPE).stdout
                times[tag] = list(map(int,output.split()))
            for j in range(len(OPS)):
                ratios[j].append(times[lane][j]/times['hand'][j])
        for op, samples in zip(OPS, ratios):
            ratio = statistics.median(samples)
            flag = ' >=1.5x' if ratio >= 1.5 else ''
            print(f'{op.decode()} {lane}: paired median {ratio:.3f}x{flag}')


if __name__ == '__main__':
    parser = argparse.ArgumentParser()
    parser.add_argument('--lair', type=Path, default=os.getenv('LAIR_REPO', Path.home()/'Projects/lair'))
    parser.add_argument('--pruvc', type=Path, default=os.getenv('PRUVC', ROOT/'pruvc-rs/target/release/pruvc'))
    parser.add_argument('--smoke', action='store_true')
    parser.add_argument('--check-gaps', action='store_true')
    args = parser.parse_args()
    WORK.mkdir(exist_ok=True)
    structure()
    oracle(args.lair.resolve())
    build(args.pruvc.resolve())
    judge()
    if args.check_gaps:
        gaps(args.pruvc.resolve())
    if args.smoke:
        smoke()
