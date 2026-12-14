"""Compare each synthetic decision with Lair's pinned TypeScript."""
import argparse
import hashlib
import json
import re
import os
from pathlib import Path
import shutil
import statistics
import subprocess
import tempfile

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
WORK = HERE / 'work'
PIN = '83dad069e'
SOURCES = ['src/'+name+'.ts' for name in (
    'backend/approval-respond', 'backend/approval-answer', 'backend/approval-shapes',
    'backend/command-allows', 'backend/run-end', 'backend/steer-steps', 'backend/app-actions',
    'backend/inputs/common', 'backend/requests/common', 'shared/requests/command-allows',
    'shared/contracts', 'shared/approval', 'shared/i18n/core', 'shared/i18n/wire',
    'shared/i18n/wire-work', 'shared/i18n/wire-requests')]
EXPECTED = '86726b44988da1cf8dceed3cefe02c970cfab31ac25624862b582785dc5bb711'
COUNT = 668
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
            if any(len(parts) > 1 and Path(parts[1]).name in ('cargo', 'rustc')
                   for parts in map(str.split, busy.stdout.splitlines())):
                raise RuntimeError('Another compiler job is active')
        if free < 30 + cost:
            raise RuntimeError('Insufficient free memory for this step')


def oracle(lair):
    with tempfile.TemporaryDirectory(dir=WORK, prefix='shadowapprovalresp1_', suffix='_lair') as stage:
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
    resources(19)
    run(*rust, '--cfg', 'hand', 'harness.rs', '-o', 'work/hand')
    resources(19)
    run(*rust, '--cfg', 'generated', 'harness.rs', '-o', 'work/rust')
    resources(19)
    run(clang, '-O2', '-Wno-override-module', '-c', 'work/native.ll', '-o', 'work/native.o')
    resources(4)
    run(clang, '-O2', '-std=c11', '-DPRUV_RUST_ALLOCATOR', '-c', ROOT / 'pruvc/runtime.c', '-o', 'work/rt.o')
    resources(19)
    run(*rust, '--cfg', 'native', 'harness.rs', '-C', 'link-arg=work/native.o',
        '-C', 'link-arg=work/rt.o', '-o', 'work/llvm')


# Mirror the product records in a test-only token stream. The TS oracle and
# the equality check both operate on JSON. No response logic in the codec.
def schema():
    source = (HERE / 'root.pruv').read_text()
    types = {name: re.findall(r'(\w+):\s*([\w<>]+)', fields)
             for name, fields in re.findall(r'pub struct (\w+)\s*\{([^}]*)\}', source)}
    (WORK/'codec.rs').write_text(''.join(
        f'record!({name}, ' + ', '.join(k for k, _ in fields) + ');\n'
        for name, fields in types.items()))
    return types


def encode(ty, value, types):
    if ty.startswith('Option<'):
        yield str(int(value is not None))
        if value is not None:
            yield from encode(ty[7:-1], value, types)
    elif ty.startswith('Vec<'):
        yield str(len(value))
        for item in value:
            yield from encode(ty[4:-1], item, types)
    elif ty == 'Value':
        tag, *args = value
        yield tag
        for arg in args:
            yield from encode({'T':'String', 'B':'bool', 'D':'f64'}.get(tag, 'usize'), arg, types)
    elif ty == 'String':
        yield 's' + value.encode().hex()
    elif ty == 'bool':
        yield str(int(value))
    elif ty in ('i64', 'usize', 'f64'):
        yield str(value)
    else:
        assert set(value) == {k for k, _ in types[ty]}, (ty, list(value))
        for key, field in types[ty]:
            yield from encode(field, value[key], types)


def decode(ty, tokens, types):
    if ty.startswith('Option<'):
        return decode(ty[7:-1], tokens, types) if int(next(tokens)) else None
    if ty.startswith('Vec<'):
        return [decode(ty[4:-1], tokens, types) for _ in range(int(next(tokens)))]
    if ty == 'String':
        return bytes.fromhex(next(tokens)[1:]).decode()
    if ty == 'bool':
        return bool(int(next(tokens)))
    if ty in ('i64', 'usize'):
        return int(next(tokens))
    return {key:decode(field, tokens, types) for key, field in types[ty]}


def canonical(row):
    return json.dumps(row, sort_keys=True, separators=(',', ':'), ensure_ascii=False).encode()+b'\n'


def prepare():
    types = schema()
    cases = json.loads((WORK/'cases.json').read_bytes())
    rows = []
    samples = {}
    with (WORK/'inputs').open('w') as f:
        for args, result in cases:
            row = ' '.join(t for ty, v in zip(('Session','Request','Vec<Node>','Deps','Option<usize>'), args)
                           for t in encode(ty, v, types))+'\n'
            f.write(row)
            rows.append(canonical(result))
            if result['committed'] and result['decision'] == 'accept':
                if len(args[0]['allows']) >= 50:
                    continue
                if result['edit']['allows'] is not None:
                    samples.setdefault('allow', row)
                else:
                    samples.setdefault(result['edit']['labels']['en'], row)
    (WORK/'samples').write_text(''.join(samples.values()))
    (WORK/'oracle.jsonl').write_bytes(b''.join(rows))
    digest = hashlib.sha256(b''.join(rows)).hexdigest()
    print('TS', len(rows), digest, flush=True)
    if len(rows) != COUNT or digest != EXPECTED:
        raise RuntimeError('Oracle changed')
    return types, rows


def judge(types, rows):
    for lane in LANES:
        resources(4)
        with (WORK/'inputs').open('rb') as data:
            result = run(WORK/lane, stdin=data, stdout=subprocess.PIPE).stdout
        output = result.decode().splitlines()
        assert len(output) == len(rows), (lane, len(output))
        digest = hashlib.sha256()
        with (WORK/(lane+'.jsonl')).open('wb') as f:
            for i, (line, expected) in enumerate(zip(output, rows), 1):
                tokens = iter(line.split())
                result_row = decode('Outcome', tokens, types)
                result_row['copy'] = decode('Option<Turn>', tokens, types)
                actual = canonical(result_row)
                assert next(tokens, None) is None
                digest.update(actual)
                f.write(actual)
                if hashlib.sha256(actual).digest() != hashlib.sha256(expected).digest():
                    j = next((k for k, (a,b) in enumerate(zip(expected,actual)) if a != b),
                             min(len(actual),len(expected)))
                    start = max(j-40,0)
                    raise RuntimeError(f'{lane} case {i} at {j}: {expected[start:j+80]!r} vs {actual[start:j+80]!r}')
        print(lane, len(output), digest.hexdigest(), flush=True)


def structure():
    """Check the inventory, field types and loops behind the manual shape table."""
    def inspect(path):
        text = (HERE/path).read_text()
        records = {name: re.sub(r'\bpub\b|\s', '', fields).rstrip(',')
                   for name, fields in re.findall(r'struct (\w+)\s*\{([^}]*)\}', text)}
        code = re.sub(r'//[^\n]*|"(?:\\.|[^"\\])*"', '', text)
        loops = {name: len(re.findall(r'\b(?:for|while)\b', body))
                 for name, body in re.findall(r'^(?:pub )?fn (\w+)(.*?)(?=^(?:pub )?fn |\Z)',
                                              code, re.M | re.S)}
        return records, loops

    records, loops = inspect('root.pruv')
    hand, baseline = inspect('hand.rs')
    assert records == hand
    for test in ['has_sender', 'has_answers', 'defined']:
        assert loops.pop(test) == 0  # inline Option predicates on the Rust side
    loops['trimmed'] += loops.pop('trim_lo') + loops.pop('trim_hi')
    assert len(loops) == len(baseline) == 59
    # cmdallows uses str_cmp in Pruv and an explicit byte loop in hand Rust.
    # That inherited helper is reached only by eviction, never timed here.
    assert loops.pop('at_less') == 0 and baseline.pop('at_less') == 1
    assert loops == baseline


def smoke():
    resources(4)
    print('smoke, loaded')
    data = (WORK/'samples').read_bytes()
    for lane in LANES[1:]:
        pairs = []
        for i in range(10):
            order = (lane, 'hand') if i%2 else ('hand', lane)
            times = {k:int(run(WORK/k, 'smoke', input=data, stdout=subprocess.PIPE).stdout) for k in order}
            pairs.append(times[lane]/times['hand'])
        ratio = statistics.median(pairs)
        print(lane, f'{ratio:.3f}x', '>=1.5x' if ratio >= 1.5 else '')


if __name__ == '__main__':
    parser = argparse.ArgumentParser()
    parser.add_argument('--lair', type=Path, default=os.getenv('LAIR_REPO', Path.home()/'Projects/lair'))
    parser.add_argument('--pruvc', type=Path, default=os.getenv('PRUVC', ROOT/'pruvc-rs/target/release/pruvc'))
    parser.add_argument('--smoke', action='store_true')
    args = parser.parse_args()
    WORK.mkdir(exist_ok=True)
    oracle(args.lair.resolve())
    structure()
    types, rows = prepare()
    build(args.pruvc.resolve())
    judge(types, rows)
    if args.smoke:
        smoke()
