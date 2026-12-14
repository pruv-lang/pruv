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
SOURCES = ['scripts/build-app-actions.mjs', 'tsconfig.json', 'src/shared',
           *['src/backend/app-action' + suffix + '.ts' for suffix in
             ('-search', '-catalog', '-english', '-descriptions', '-args-english', 's')]]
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
            cost += 2 * jobs.count('rustc')
        if free < 30 + cost:
            raise RuntimeError('Insufficient free memory for this step')


def oracle(lair):
    with tempfile.TemporaryDirectory(dir=WORK, prefix='actionsearch_', suffix='_lair') as stage:
        print('archive', stage, flush=True)
        with subprocess.Popen(['git', '-C', lair, 'archive', PIN, *SOURCES], stdout=subprocess.PIPE) as git:
            run('tar', '-x', '-C', stage, stdin=git.stdout)
            if git.wait():
                raise RuntimeError('Lair archive failed')
        resources(10)
        run('node','scripts/build-app-actions.mjs',cwd=stage,stdout=subprocess.PIPE)
        resources(8)
        run('node', 'oracle.mjs', stage, env=dict(os.environ, TZ='UTC'))


def build(compiler):
    rust = [shutil.which('rustc') or Path.home()/'.cargo/bin/rustc', '--edition=2021', '-O', '-Awarnings']
    clang = os.getenv('CLANG') or next((p for p in ('/opt/homebrew/opt/llvm@22/bin/clang',
                                                   '/usr/bin/clang-22') if Path(p).exists()), 'clang')
    resources(8)
    shutil.copyfile(HERE/'pruv.json', WORK/'pruv.json')
    shared = (HERE/'root.pruv').read_text() + (HERE/'probes.pruv').read_text()
    (WORK/'root.pruv').write_text(shared)
    flags = [compiler, 'root.pruv', '--manifest', 'pruv.json', '--proof-cache', 'proofs']
    run(*flags,'--emit','rs','-o','core.rs','--also-llvm','native.ll','native.rs',cwd=WORK)
    (WORK/'root.pruv').write_text(shared + (HERE/'gaps/index.pruv').read_text() +
                                   (HERE/'gaps/batch.pruv').read_text())
    run(*flags,'--emit','rs','-o','generated.rs',cwd=WORK)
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
    for source, dest in [('common','subset'),('expected','subexpected')]:
        with (WORK/source).open('rb') as src, (WORK/dest).open('wb') as dst:
            dst.writelines(line for line in src if line.split(None,1)[0] != b'D')

    for mode, source, output, lanes, count, digest in [
        ('common', 'common', 'expected', LANES[:2], 46242,
         '1fbbfb80b6e304aa68d2dc8a3ddb75470feb8ca1f66cfcba0df8bf2b19000c88'),
        ('shared', 'subset', 'subexpected', LANES, 46236,
         'ad16558035e00e17bfd2b92a726b7a3fa24c81ac58e42ef32a9e851b517403f7'),
        ('full', 'input', 'oracle', LANES[:2], 3320,
         'd795da727b06e585257ec5c022adea23d9f7425cf90439cfe968425e7596d0ec')
    ]:
        expected = (WORK/output).read_bytes()
        rows = expected.splitlines()
        if len(rows) != count or hashlib.sha256(expected).hexdigest() != digest:
            raise RuntimeError(f'Oracle changed: {mode} {len(rows)} {hashlib.sha256(expected).hexdigest()}')
        for lane in lanes:
            resources(4)
            with (WORK/source).open('rb') as data:
                result = run(WORK/lane, mode, stdin=data, stdout=subprocess.PIPE).stdout
            for i, (a,b) in enumerate(zip(rows,result.splitlines()),1):
                if hashlib.sha256(a).digest() != hashlib.sha256(b).digest():
                    j = next((k for k,(x,y) in enumerate(zip(a,b)) if x != y), min(len(a),len(b)))
                    start = max(0,j-32)
                    raise RuntimeError(f'{mode} {lane} case {i} byte {j}: expected {a[start:j+60]!r}, got {b[start:j+60]!r}')
            if result != expected:
                raise RuntimeError(f'{mode} {lane}: stream size differs')
            print(mode,lane,count,digest,flush=True)


def shape(source, pruv):
    source = re.sub(r'//.*', '', source)
    records = {name: re.sub(r'\bpub\b|\s', '', fields).rstrip(',')
               for name, fields in re.findall(r'struct (\w+)\s*\{([^}]*)\}', source)}
    functions = {}
    for name, args, result, body in re.findall(
            r'^(?:pub )?fn (\w+)(?:<[^>]+>)?\(([^)]*)\)\s*(?:->\s*([\w<>]+|\(\)))?[^{}]*?\{(.*?)^\}',
            source, re.M | re.S):
        args = re.sub(r"'a |\s+", ' ', args).strip().strip(',')
        params = []
        for arg in re.split(r',(?![^<]*>)',args):
            binding, ty = arg.split(':',1)
            ty = ty.replace(' ', '').replace('refstr','&str')
            if pruv:
                if binding.strip().startswith('inout '):
                    ty = '&mut'+ty
                elif not binding.strip().startswith('take ') and ty not in ('u8','char','i64','usize','bool'):
                    ty = '&'+ty
            params.append(ty)
        # A range collect is one loop and one reserved vector. vec![id]
        # allocates and writes its one element in the vacant map arm.
        patterns = [r'\b(?:for|while)\b|\.collect\(',r'\.sort_by(?:_key)?\(',
                    r'::with_capacity\(|vec_with_capacity::|\.collect\(|vec!\[',
                    r'(?:Vec|HashMap|HashSet|String)::new\(|(?:map|vec|set)_new::|string_new\(',
                    r'\.to_lowercase\(|\.clone\(|\.to_owned\(|String::from\(|string_from\(',
                    r'\.insert\(|(?:map|set)_insert::']
        functions[name] = (params,result or '()',tuple(len(re.findall(p,body)) for p in patterns))
    return records, functions


def structure():
    types, hand = shape((HERE/'hand.rs').read_text(),False)
    records, pruv = shape((HERE/'root.pruv').read_text()+(HERE/'gaps/index.pruv').read_text(),True)
    if records != types or len(types) != 6 or hand.keys() != pruv.keys() or len(hand) != 19:
        raise RuntimeError('Review type or function inventory')
    gaps = {'page':(1,'&[usize]','&Vec<usize>'), 'hints':(1,'&[usize]','&Vec<usize>'),
            'weigh':(3,'&mut[Score]','&mutVec<Score>')}
    for name,(params,result,counts) in hand.items():
        if name in gaps:
            pos, before, after = gaps[name]
            if params[pos] != before:
                raise RuntimeError(f'Review {name}')
            params[pos] = after
        if (params,result,counts) != pruv[name]:
            raise RuntimeError(f'{name}: {hand[name]} vs {pruv[name]}')
    print('6 records, 19 functions, 3 slice signature differences (page, hints, weigh)')


def smoke():
    # Only the shape-matched search_fields path. Ten alternating pairs.
    resources(5)
    with (WORK/'input').open('rb') as src:
        header = next(line for line in src if line.startswith(b'C real '))
        data = header + b''.join(next(src) for _ in range(int(header.split()[2])))
    for lane in LANES[1:]:
        ratios = []
        for i in range(10):
            pair = ('hand',lane) if i%2 == 0 else (lane,'hand')
            times = {tag:int(run(WORK/tag, 'smoke', input=data, stdout=subprocess.PIPE).stdout)
                     for tag in pair}
            ratios.append(times[lane]/times['hand'])
        ratio = statistics.median(ratios)
        flag = ' >=1.5x' if ratio >= 1.5 else ''
        print(f'smoke, loaded: search_fields {lane} {ratio:.3f}x{flag}')


if __name__ == '__main__':
    parser = argparse.ArgumentParser()
    parser.add_argument('--lair', type=Path, default=os.getenv('LAIR_REPO', Path.home()/'Projects/lair'))
    parser.add_argument('--pruvc', type=Path, default=os.getenv('PRUVC', ROOT/'pruvc-rs/target/release/pruvc'))
    parser.add_argument('--smoke', action='store_true')
    args = parser.parse_args()
    WORK.mkdir(exist_ok=True)
    structure()
    if not (WORK/'node_modules/typescript/package.json').exists():
        resources(6)
        run('npm','install','--prefix','work','--ignore-scripts','--no-fund','--no-audit',
            '--no-save','typescript@5.7.3')
    oracle(args.lair.resolve())
    build(args.pruvc.resolve())
    judge()
    if args.smoke:
        smoke()
