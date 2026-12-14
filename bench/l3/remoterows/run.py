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
SOURCES = ['src/backend/remote-rows.ts', 'src/backend/session-folder-order.ts',
           'src/logic/schedule-marks.ts', 'src/backend/requests/common.ts', 'src/shared/i18n/wire.ts']
EXPECTED = '4a94731873a04704e31ca0f3e4ce9e4968d57c151081aaac013c3c14003e1a24'
COUNT = 632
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
                    if len(parts) > 1 and parts[0].isdigit()]
            # This runner only builds small standalone binaries with rustc.
            # Leave extra headroom for a concurrent compiler build or link.
            cost += max(20 * jobs.count('cargo'), 4 * jobs.count('rustc'))
        if free < 30 + cost:
            raise RuntimeError('Insufficient free memory for this step')


def oracle(lair):
    with tempfile.TemporaryDirectory(dir=WORK, prefix='shadowremoterows1_', suffix='_lair') as stage:
        print('archive', stage, flush=True)
        with subprocess.Popen(['git', '-C', lair, 'archive', PIN, *SOURCES], stdout=subprocess.PIPE) as git:
            run('tar', '-x', '-C', stage, stdin=git.stdout)
            if git.wait():
                raise RuntimeError('Lair archive failed')
        resources(8)
        run('node', 'oracle.mjs', stage, env=dict(os.environ, TZ='UTC'))


def build(compiler):
    resources(12)
    run(compiler, 'root.pruv', '--manifest', 'pruv.json', '--proof-cache', 'work/proofs',
        '--emit', 'rs', '-o', 'work/generated.rs', '--also-llvm', 'work/native.ll', 'work/native.rs')
    generated_shape()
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


def structure():
    for name in ('schedmarks', 'folderorder'):
        source = HERE.parent / name
        for path, dest in [('root.pruv', name+'.pruv'), ('hand/'+name+'.rs', name+'.rs')]:
            if (source/path).read_bytes() != (HERE/dest).read_bytes():
                raise RuntimeError('Snapshot differs from '+str(source/path))
    def schema(file):
        src = (HERE/file).read_text(encoding='utf8')
        layouts = {name:re.sub(r'\bpub\b|\s', '', fields).rstrip(',')
                   for name,fields in re.findall(r'(?:struct|enum) (\w+)\s*\{([^}]*)\}',src)}
        functions = {}
        for match in re.finditer(r'^(?:pub )?fn (\w+)\(',src,re.M):
            start = src.index('{',match.end())
            depth = 1
            end = start+1
            while depth:
                depth += (src[end]=='{')-(src[end]=='}')
                end += 1
            body = src[start:end]
            functions[match[1]] = tuple(len(re.findall(p,body)) for p in (
                r'\bfor\b', r'\bwhile\b', r'\.sort_by\(|vec_sort_by::', r'\.extend_from_slice\(|vec_extend_from_slice::',
                r'\b(?:clone_folder|clone_status|clone_draft|schedule_marks_of|ordered_folders|base_paths|lookup|live_session|row)\('))
        return layouts,functions
    hand, pruv = schema('hand.rs'), schema('root.pruv')
    for a,b in zip(hand,pruv):
        for name in a.keys() | b.keys():
            if a.get(name) != b.get(name):
                raise RuntimeError(f'{name}: {a.get(name)} vs {b.get(name)}')
    print(len(hand[0]),'types,',len(hand[1]),'functions: layouts, loops and operations match')


def generated_shape():
    """Compare Rust function bodies, excluding ABI wrappers and copied modules."""
    def functions(file):
        src = (HERE/file).read_text(encoding='utf8')
        src = src.replace('pub fn ', 'fn ') if file == 'hand.rs' else src
        src = re.sub(r'::std::(?:option|collections|string|vec)::|pruv_m_[ft]_1_\d+_|<\'a>|\'a ', '', src)
        out = {}
        for name, signature, body in re.findall(r'^fn (\w+)([^{}]*)\{(.*?)^\}', src, re.M | re.S):
            if name.startswith('pruv_'):
                continue
            name = name.removesuffix('__pruv_body')
            sites = [r'\bfor\b', r'\bwhile\b', r'\.insert\(', r'\.sort_by\(', r'\.extend_from_slice\(',
                     r'Clone::clone\(|pruv_g6_string_from\(|\.(?:clone|to_owned|into)\(',
                     r'with_capacity\(|vec!\[', r'\.push\(|vec!\[']
            # alloc(0, 0) lowers to a zero-length repetition, equivalent to Vec::new().
            body = re.sub(r'let pruv_n: i64 = 0i64; [^{}]*?vec!\[pruv_v; pruv_n as usize\]', '', body)
            counts = [len(re.findall(p, body)) for p in sites]
            out[name] = re.sub(r'\s', '', signature), counts
        return out
    hand = functions('hand.rs')
    generated = functions('work/generated.rs')
    if len(hand)!=19:
        raise RuntimeError(f'Unexpected hand function count: {len(hand)}')
    for name,shape in hand.items():
        if generated.get(name) != shape:
            raise RuntimeError(f'{name}: {shape} vs {generated.get(name)}')
    print('19 generated signatures, loops and allocation sites match')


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
        payload = b''.join(next(f) for _ in range(3))
    for lane in LANES[1:]:
        pairs = []
        for i in range(10):
            times = {}
            for tag in (('hand', lane) if i % 2 == 0 else (lane, 'hand')):
                times[tag] = list(map(int, run(WORK / tag, 'smoke', input=payload, stdout=subprocess.PIPE).stdout.split()))
                if len(times[tag]) != 3 or min(times[tag]) <= 0:
                    raise RuntimeError(f'Invalid smoke sample from {tag}')
            pairs.append((times['hand'], times[lane]))
        for j, name in enumerate(('all', 'listed', 'open')):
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
