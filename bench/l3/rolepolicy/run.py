"""Compare typed role policy results with the fixed offline TypeScript oracle."""
import argparse
import collections
import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import statistics
import struct
import subprocess
import tempfile

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
WORK = HERE / 'work'
PIN = 'a7f495457'
EXPECTED = '762bd09956a6160e2977e0a19135a48d014313dfb1e454b1affd4407b2ee33e0'
RUSTC = shutil.which('rustc') or str(Path.home() / '.cargo/bin/rustc')
CLANG = os.getenv('CLANG') or next((str(p) for p in [Path('/opt/homebrew/opt/llvm@22/bin/clang'),
                                                   Path('/usr/bin/clang-22')] if p.exists()), 'clang')
source = (HERE / 'root.pruv').read_text()
records = {name: re.findall(r'(\w+):\s*([\w<>]+)', fields)
           for name, fields in re.findall(r'pub struct (\w+)\s*\{([^}]+)\}', source)}
entries = {name: (re.findall(r':\s*([\w<>]+)', args), ret)
           for name, args, ret in re.findall(r'pub fn (\w+)\(([^)]*)\) -> ([\w<>]+)', source)}


def run(*cmd, **kw):
    return subprocess.run(cmd, cwd=HERE, check=True, **kw)


def codec():
    # Exactly the fields in the Pruv API, in declaration order, for all three binaries.
    with (WORK / 'codec.rs').open('w') as file:
        for name, fields in records.items():
            if name in ("Eligibility", "Block", "Rating"):
                continue
            print(f'record!({name},' + ','.join(k for k, t in fields) + ');', file=file)
        print('fn dispatch(id:&str,src:&mut &[u8],repeat:i64,out:&mut Vec<u8>)->u128 {match id {', file=file)
        for name, (args, _) in entries.items():
            print(f'"{name}"=>{{', file=file)
            params = []
            for i, t in enumerate(args):
                ty = 'String' if t == 'str' else t
                print(f'let a{i}:{ty}=Codec::read(src);', file=file)
                borrow = '' if t in ('bool', 'i64', 'f64') else '&'
                params.append(f'black_box({borrow}a{i})')
            print(f'measure(||{name}(' + ','.join(params) + '),repeat,out)},', file=file)
        print('_=>panic!("unknown entry {id}")}}', file=file)


def guard(percent):
    if os.name != 'posix' or os.uname().sysname != 'Darwin' or not os.getenv('SHADOW_MEMORY_GUARD'):
        return
    mem = subprocess.check_output(['memory_pressure'], text=True)
    free = int(re.search(r'free percentage: (\d+)%', mem).group(1))
    print('Free', free, 'load', os.getloadavg(), flush=True)
    run('sysctl', 'vm.swapusage')
    if free < 30 + percent:
        raise RuntimeError('Insufficient headroom')


def build(pruvc):
    codec()
    rust = [RUSTC, '--edition=2021', '-O', '-Clto=thin', '-Awarnings', 'harness.rs']
    guard(4)
    cargo = shutil.which('cargo') or str(Path.home() / '.cargo/bin/cargo')
    run(cargo, 'rustc', '--locked', '--release', '--target-dir', 'work/target', '--bin', 'hand',
        '--', '--cfg', 'hand', '-Awarnings')
    suffix = '.exe' if os.name == 'nt' else ''
    shutil.copy2(WORK / 'target/release' / ('hand' + suffix), WORK / ('hand' + suffix))
    guard(2)
    run(pruvc, 'root.pruv', '--lib', '../lib', '--proof-cache', 'work/proofs',
        '--emit', 'rs', '-o', 'work/gen.rs', '--also-llvm', 'work/gen.ll', 'work/llvm.rs')
    guard(4)
    run(*rust, '--cfg', 'generated', '-o', 'work/rust')
    guard(4)
    run(CLANG, '-O2', '-c', 'work/gen.ll', '-o', 'work/gen.o')
    run(CLANG, '-O2', '-std=c11', '-DPRUV_RUST_ALLOCATOR', '-c',
        ROOT / 'pruvc/runtime.c', '-o', 'work/rt.o')
    guard(3)
    run(*rust, '--cfg', 'native', '-C', 'link-arg=work/gen.o', '-C', 'link-arg=work/rt.o', '-o', 'work/llvm')


def oracle(args):
    def evaluate(path):
        guard(3)
        data = run('node', 'oracle.mjs', path, env=dict(os.environ, TZ='UTC'), stdout=subprocess.PIPE)
        return [json.loads(line) for line in data.stdout.splitlines()]
    if args.lair_copy:
        return evaluate(args.lair_copy.resolve())
    with tempfile.TemporaryDirectory(prefix='rolepolicy_', dir=WORK) as folder:
        with subprocess.Popen(['git', '-C', args.lair, 'archive', PIN, 'src'], stdout=subprocess.PIPE) as archive:
            run('tar', '-x', '-C', folder, stdin=archive.stdout)
            if archive.wait():
                raise RuntimeError('git archive failed')
        return evaluate(folder)


def number(i):
    return struct.pack('<q', i)


def pack(ty, obj):
    if ty in ('String', 'str'):
        raw = (obj or '').encode()
        return number(len(raw)) + raw
    if ty in ('i64', 'bool'):
        return number(obj or 0)
    if ty == 'f64':
        return struct.pack('<d', obj or 0)
    if ty.startswith('Vec<'):
        return number(len(obj or [])) + b''.join(pack(ty[4:-1], x) for x in obj or [])
    vals = obj or {}
    assert not vals.keys() - {k for k, t in records[ty]}, (ty, vals)
    return b''.join(pack(t, vals.get(k, -1 if k == 'index' else None)) for k, t in records[ty])


def digest(raw):
    return hashlib.sha256(raw).hexdigest()


def judge(rows, repeat):
    tags = ['hand', 'rust', 'llvm']
    payload = bytearray()
    hashes = {}
    expected = {}
    inventory = collections.Counter()
    for key, name, args, value in rows:
        assert key not in hashes, key
        types, ret = entries[name]
        assert len(types) == len(args)
        inventory[name] += 1
        payload.extend(pack('String', name))
        for t, x in zip(types, args):
            payload.extend(pack(t, x))
        expected[key] = pack(ret, value)
        hashes[key] = {'ts': digest(expected[key])}
    assert inventory and set(inventory) == set(entries), set(entries) - set(inventory)
    print('Cases', len(rows), dict(sorted(inventory.items())), flush=True)
    times = {tag: [] for tag in tags}
    failures = []
    for i in range(9 if repeat else 1):
        for tag in tags if i % 2 == 0 else tags[::-1]:
            result = run(WORK / tag, str(repeat), input=payload, capture_output=True)
            times[tag].append(int(result.stderr))
            data = result.stdout
            pos = 0
            for key, want in expected.items():
                size, = struct.unpack_from('<q', data, pos)
                pos += 8
                got = data[pos:pos + size]
                pos += size
                hashes[key][tag] = digest(got)
                if hashes[key][tag] != hashes[key]['ts']:
                    j = next((j for j, (a, b) in enumerate(zip(want, got)) if a != b), min(len(want), len(got)))
                    failures.append((tag, key, j, want[j:j+48], got[j:j+48]))
            assert pos == len(data)
        (WORK / 'hashes.json').write_text(json.dumps(hashes, indent=2, sort_keys=True) + '\n')
        if failures:
            for row in failures[:30]:
                print(row)
            raise SystemExit(f'{len(failures)} differences')
    # Keep the original ledger pinned. Each extra path must select project 1.
    baseline = hashes.copy()
    for key in ('policy_project/nfc-session', 'policy_project/nfc-root'):
        if baseline.pop(key) != {tag: digest(number(1)) for tag in ['ts', *tags]}:
            raise SystemExit(f'Unexpected project for {key}')
    ledger = digest(json.dumps(baseline, sort_keys=True).encode())
    if len(rows) != 1992 or ledger != EXPECTED:
        raise SystemExit(f'Unexpected inventory or ledger: {len(rows)}, {ledger}')
    print('All equal', digest(json.dumps(hashes, sort_keys=True).encode()))
    if repeat:
        print('Median ns/call', {tag: statistics.median(t) / repeat / len(rows) for tag, t in times.items()})
        print('Nine rounds, ns', times)


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--pruvc', type=Path, default=os.getenv('PRUVC', ROOT / 'pruvc-rs/target/release/pruvc'))
    parser.add_argument('--lair', type=Path, default=os.getenv('LAIR_REPO', Path.home() / 'Projects/lair'))
    parser.add_argument('--lair-copy', type=Path)
    parser.add_argument('--reuse', action='store_true', help='reuse local test binaries')
    parser.add_argument('--repeat', type=int, default=0, help='calls per case for each of nine timing rounds')
    args = parser.parse_args()
    WORK.mkdir(exist_ok=True)
    if not args.reuse:
        os.environ['RUSTUP_TOOLCHAIN'] = (ROOT / 'pruvc-rs/rust-toolchain.toml').read_text().split('"')[1]
        build(args.pruvc.resolve())
    judge(oracle(args), args.repeat)
