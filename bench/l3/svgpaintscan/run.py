#!/usr/bin/env python3
"""Judge the SVG bitmap paint scan against the pinned Lair implementation."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import platform
import shutil
import statistics
import subprocess
import sys
import tempfile

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
sys.dont_write_bytecode = True
sys.path.insert(0, str(REPO / 'tests'))
import llvm_lto  # noqa: E402

SEED = 0x5A1A208B
MUTANTS = {
    'omit_alpha': (
        ' ||\n      u8(bitmap[offset + 3]) != a',
        '',
        'second-alpha-only',
    ),
    'compare_incomplete_tail': (
        '  return a != 0',
        '  if offset < size && u8(bitmap[offset]) != r { return true; }\n  return a != 0',
        'nonmatching-tail',
    ),
    'reject_opaque_black': (
        '  return a != 0',
        '  return (r != 0 || g != 0 || b != 0 || a != 255) && a != 0',
        'opaque-black',
    ),
}


def run(command, payload=None, allow_failure=False):
    result = subprocess.run(
        [str(part) for part in command], cwd=HERE, input=payload,
        capture_output=True, text=True, encoding='utf-8', timeout=300,
    )
    if result.returncode and not allow_failure:
        raise RuntimeError(f'{command[0]} exited {result.returncode}\n{result.stdout}{result.stderr}')
    return result


def sha256(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def judge(args):
    if args.lair_copy:
        mode, source = 'copy', args.lair_copy.expanduser().resolve()
    else:
        mode = 'git'
        source = Path(os.environ.get('LAIR_REPO', Path.home() / 'Projects/lair')).expanduser().resolve()
    node = os.environ.get('NODE', 'node')
    data = json.loads(run([node, HERE / 'judge.mjs', mode, source, args.seed, args.generated]).stdout)
    print(f'JS {run([node, "--version"]).stdout.strip()} via {mode}: '
          f'{data["revision"]}:{data["sourcePath"]} SHA-256 {data["sha256"]}; '
          f'seed {args.seed:#010x}, {data["fixed"]} fixed + {data["generated"]} generated', flush=True)
    return data['cases']


def compile_port(backend, source, out, tools, *, verify=True):
    compiler, rustc, clang = tools
    out.mkdir()
    root = out / 'root.pruv'
    root.write_text(source, encoding='utf-8')
    manifest = out / 'pruv.json'
    shutil.copyfile(HERE / 'pruv.json', manifest)
    binding = out / 'port.rs'
    artifact = out / 'gen.ll' if backend == 'llvm' else binding
    command = [compiler, root, '--manifest', manifest, '--backend', backend,
               '--proof-cache', out.parent / 'proof', '--module-cache', out.parent / 'modules',
               '-o', artifact]
    if backend == 'llvm':
        command += ['--rust-bindings', binding]
    if not verify:
        command.append('--no-verify')
    result = run(command, allow_failure=True)
    diagnostics = result.stdout + result.stderr
    if result.returncode:
        if verify:
            try:
                errors = [json.loads(line) for line in diagnostics.splitlines() if line.startswith('{')]
            except json.JSONDecodeError:
                errors = []
            if errors and all(error.get('stage') == 'verify' for error in errors):
                return None, diagnostics
        raise RuntimeError(f'{backend} compilation failed\n{diagnostics}')

    link = []
    if backend == 'llvm':
        link = llvm_lto.bench_link_args(clang, artifact, REPO / 'pruvc/runtime.c', rustc=rustc)
    entry = out / 'main.rs'
    harness = (HERE / 'harness.rs').read_text(encoding='utf-8')
    entry.write_text(harness.replace('@PORT@', str(binding)).replace('@HAND@', str(HERE / 'hand.rs')),
                     encoding='utf-8')
    executable = out / 'runner'
    run([rustc, '--edition=2021', '-O', entry, '-o', executable, *link])
    return executable, ''


def compare(executable, cases, payload):
    lines = run([executable], payload).stdout.splitlines()
    if len(lines) != len(cases):
        raise RuntimeError(f'{executable}: got {len(lines)} results for {len(cases)} cases')
    mismatches = {}
    for (name, _, expected), line in zip(cases, lines):
        hand, port = map(int, line.split())
        if hand != expected:
            raise RuntimeError(f'{name}: independent Rust {hand} != JS {expected}')
        if port != expected:
            mismatches[name] = (port, expected)
    return mismatches


def exercise_mutants(backend, source, work, tools, cases, payload):
    for name, (old, new, witness) in MUTANTS.items():
        if source.count(old) != 1:
            raise RuntimeError(f'{name}: expected exactly one mutation site')
        changed = source.replace(old, new)
        out = work / f'{backend}-{name}'
        executable, diagnostics = compile_port(backend, changed, out, tools)
        proof = 'proof accepted'
        if executable is None:
            proof = 'proof rejected'
            # A rejected mutant is judged separately to establish a runtime witness.
            executable, _ = compile_port(backend, changed, out.with_name(out.name + '-runtime'), tools,
                                         verify=False)
        mismatches = compare(executable, cases, payload)
        if witness not in mismatches:
            raise RuntimeError(f'{backend} {name}: fixed witness {witness} survived')
        print(f'{backend} {name}: {proof}, JS killed at {witness}, got/expected '
              f'{mismatches[witness]}, {len(mismatches)} differing cases', flush=True)


def time_run(executable, lane, calls, fixture):
    with tempfile.TemporaryFile() as output:
        fixture.seek(0)
        proc = subprocess.Popen(
            [str(executable), lane, str(calls)], cwd=HERE,
            stdin=fixture, stdout=output, stderr=output,
        )
        _, status, usage = os.wait4(proc.pid, 0)
        proc.returncode = os.waitstatus_to_exitcode(status)
        output.seek(0)
        reply = output.read().decode('utf-8').strip()
    if proc.returncode:
        raise RuntimeError(f'{executable} {lane} exited {proc.returncode}: {reply}')
    ns, allocations, peak, linux_rss = reply.split()
    wait4_rss = usage.ru_maxrss / 1024 if sys.platform == 'darwin' else usage.ru_maxrss
    rss = int(linux_rss) or wait4_rss
    return float(ns), int(allocations), int(peak), rss


def measure(executables, rounds):
    rust, llvm = (executables[backend] for backend in ('rust', 'llvm'))
    lanes = {'hand': (rust, 'hand'), 'rust': (rust, 'port'), 'llvm': (llvm, 'port')}
    cells = [('short', bytes(7), 2_000_000)]
    for pixels in (16, 2048, 65536):
        for change, at in (('second', 1), ('last', pixels - 1), ('uniform', None)):
            fixture = bytearray(b'\xff' * (pixels * 4))
            if at is not None:
                fixture[at * 4 + 3] = 0
            calls = 2_000_000 if at == 1 else max(400, 40_000_000 // len(fixture))
            cells.append((f'{pixels}px-{change}', fixture, calls))
    for cell, fixture, calls in cells:
        samples = {lane: [] for lane in lanes}
        order = tuple(lanes)
        with tempfile.TemporaryFile() as prepared:
            prepared.write(fixture.hex().encode('ascii'))
            for i in range(rounds):
                # Rotate each sample position and reverse the second group.
                rotated = order[i % 3:] + order[:i % 3]
                if (i // 3) % 2:
                    rotated = rotated[::-1]
                for lane in rotated:
                    exe, mode = lanes[lane]
                    samples[lane].append(time_run(exe, mode, calls, prepared))
        print(f'{cell}: {len(fixture)} bytes, {calls} calls/sample (smoke, {platform.system()})', flush=True)
        hand_time = [sample[0] for sample in samples['hand']]
        hand_rss = statistics.median(sample[3] for sample in samples['hand'])
        for lane, values in samples.items():
            ns, allocations, peak, rss = map(statistics.median, zip(*values))
            paired_ratio = statistics.median(value[0] / base for value, base in zip(values, hand_time))
            print(f'  {lane}: {ns:.4f} ns/call, {allocations:g} allocations, {peak:g} B scan peak heap, '
                  f'{rss:g} KiB max RSS; time/hand {paired_ratio:.6f}, RSS/hand {rss / hand_rss:.6f}')
            print(f'    samples (ns/call, allocations, peak B, max RSS KiB) {values}', flush=True)


def verify(args, cases, work):
    compiler = Path(os.environ.get('PRUVC_RS', REPO / 'pruvc-rs/target/release/pruvc')).expanduser().resolve()
    if not compiler.is_file():
        raise RuntimeError('release pruvc missing; set PRUVC_RS to the existing release binary')
    os.environ['PRUVC_RS'] = str(compiler)
    rustc = os.environ.get('RUSTC') or shutil.which('rustc') or str(Path.home() / '.cargo/bin/rustc')
    clang = os.environ.get('PRUV_CLANG') or shutil.which('clang') or 'clang'
    tools = compiler, rustc, clang
    print(f'host {platform.platform()}; pruvc SHA-256 {sha256(compiler)}; '
          f'checkout {run(["git", "rev-parse", "HEAD"]).stdout.strip()}; '
          f'{run([rustc, "--version"]).stdout.strip()}', flush=True)
    print(f'Pruv SHA-256 {sha256(HERE / "root.pruv")}; hand SHA-256 {sha256(HERE / "hand.rs")}', flush=True)
    if 'llvm' in args.backends:
        plan = llvm_lto.plan(rustc, clang)
        print('LLVM link:', f'ThinLTO (LLVM {plan["major"]})' if 'major' in plan else plan['reason'], flush=True)
    payload = ''.join(encoded + '\n' for _, encoded, _ in cases)
    source = (HERE / 'root.pruv').read_text(encoding='utf-8')
    executables = {}
    for backend in args.backends:
        executable, diagnostics = compile_port(backend, source, work / backend, tools)
        if executable is None:
            raise RuntimeError(f'{backend}: unmodified source rejected by verifier\n{diagnostics}')
        executables[backend] = executable
        mismatches = compare(executable, cases, payload)
        if mismatches:
            raise RuntimeError(f'{backend}: {len(mismatches)} differing outputs: {list(mismatches.items())[:4]}')
        print(f'{backend}: {len(cases)} complete outputs matched pinned JS and hand Rust', flush=True)
        if not args.no_mutants:
            exercise_mutants(backend, source, work, tools, cases, payload)
    if args.bench:
        measure(executables, args.bench)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--lair-copy', type=Path, help='root preserving the pinned Lair source path')
    parser.add_argument('--oracle-only', action='store_true', help='check pinned JS and fixtures without compiling')
    parser.add_argument('--seed', type=lambda value: int(value, 0), default=SEED)
    parser.add_argument('--generated', type=int, default=20_000)
    parser.add_argument('--backend', dest='backends', action='append', choices=('rust', 'llvm'))
    parser.add_argument('--no-mutants', action='store_true')
    parser.add_argument('--bench', type=int, default=0, metavar='ROUNDS')
    parser.add_argument('--shape-checked', action='store_true', help='confirm zero reviewed structural differences')
    args = parser.parse_args()
    args.backends = tuple(dict.fromkeys(args.backends or ('rust', 'llvm')))
    if args.generated < 0 or not 0 < args.seed < 2**32:
        parser.error('expected a nonnegative generated count and a nonzero unsigned 32-bit seed')
    if args.bench and (args.bench < 5 or not args.shape_checked or args.oracle_only
                       or set(args.backends) != {'rust', 'llvm'}):
        parser.error('smoke needs at least five rounds, both compiled lanes, and --shape-checked')
    cases = judge(args)
    if not args.oracle_only:
        with tempfile.TemporaryDirectory(prefix='aha_', dir='/tmp') as temp:
            print(f'temporary build: {temp} (removed on exit)', flush=True)
            verify(args, cases, Path(temp))


if __name__ == '__main__':
    main()
