#!/usr/bin/env python3
"""Judge Lair completion-tail eligibility and GhostWidget LF counts."""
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
sys.path.insert(0, str(REPO / 'tests'))
import llvm_lto  # noqa: E402

MUTANTS = {
    'admit_opening_delimiters': (
        'first == 125 { return 1; }',
        'first == 125 || first == 40 || first == 91 || first == 123 { return 1; }',
    ),
    'drop_feff': (
        '  if first == 239 && second == 187 && third == 191 { return 3; } // BOM\n',
        '',
    ),
    'accept_nel': (
        'first == 194 && second == 160',
        'first == 194 && (second == 160 || second == 133)',
    ),
    'count_cr': ('if bytes[i] == 10 { count_lf', 'if bytes[i] == 10 || bytes[i] == 13 { count_lf'),
}
SEED = 0xC0A66115


def run(command, payload=None, allow_failure=False):
    result = subprocess.run(
        list(map(str, command)), cwd=HERE, input=payload, capture_output=True,
        text=True, encoding='utf-8', timeout=300,
    )
    if result.returncode and not allow_failure:
        raise RuntimeError(f'{command[0]} exited {result.returncode}\n{result.stdout}{result.stderr}')
    return result


def sha256(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def proof_rejection(result):
    diagnostics = []
    for line in (result.stdout + result.stderr).splitlines():
        try:
            diagnostics.append(json.loads(line))
        except json.JSONDecodeError:
            continue
    return diagnostics if diagnostics and all(isinstance(d, dict) and d.get('stage') == 'verify'
                                               for d in diagnostics) else []


def build(backend, source, out, compiler, rustc, clang, verify=True):
    out.mkdir()
    root = out / 'root.pruv'
    root.write_text(source, encoding='utf-8')
    manifest = out / 'pruv.json'
    shutil.copyfile(HERE / 'pruv.json', manifest)
    binding = out / 'solution.rs'
    artifact = out / 'gen.ll' if backend == 'llvm' else binding
    command = [compiler, root, '--manifest', manifest, '--backend', backend,
               '--proof-cache', out.parent / 'proof', '--module-cache', out.parent / 'modules',
               '-o', artifact]
    if not verify:
        command.append('--no-verify')
    if backend == 'llvm':
        command += ['--rust-bindings', binding]
    compilation = run(command, allow_failure=True)
    (out / 'compiler.log').write_text(compilation.stdout + compilation.stderr, encoding='utf-8')
    if compilation.returncode:
        diagnostics = proof_rejection(compilation)
        if diagnostics and verify:
            return None, diagnostics
        raise RuntimeError(f'{backend} compiler error\n{compilation.stdout}{compilation.stderr}')
    link = []
    if backend == 'llvm':
        link = llvm_lto.bench_link_args(clang, artifact, REPO / 'pruvc/runtime.c', rustc=rustc)
    main = out / 'main.rs'
    harness = (HERE / 'harness.rs').read_text(encoding='utf-8')
    main.write_text(harness.replace('@HAND@', str(HERE / 'hand.rs')).replace('@SOL@', str(binding)),
                    encoding='utf-8')
    executable = out / 'runner'
    run([rustc, '--edition=2021', '-O', main, '-o', executable, *link])
    return executable, []


def compare(executable, cases, payload):
    rows = run([executable], payload).stdout.splitlines()
    if len(rows) != len(cases):
        raise RuntimeError(f'expected {len(cases)} runner outputs, received {len(rows)}')
    differences = {'hand': [], 'pruv': []}
    for row, (name, _, tail, breaks) in zip(rows, cases):
        hand_tail, hand_breaks, pruv_tail, pruv_breaks = map(int, row.split('\t'))
        expected = (tail, breaks)
        for lane, actual in (('hand', (hand_tail, hand_breaks)), ('pruv', (pruv_tail, pruv_breaks))):
            if actual != expected:
                differences[lane].append((name, expected, actual))
    return differences


def exercise_mutants(backend, source, work, tools, cases, payload):
    killed = 0
    for name, (old, new) in MUTANTS.items():
        if source.count(old) != 1:
            raise RuntimeError(f'{name}: expected exactly one mutation site')
        mutated = source.replace(old, new)
        output = work / f'{backend}-{name}'
        executable, diagnostics = build(backend, mutated, output, *tools)
        if executable is None:
            codes = ','.join(sorted({d['code'] for d in diagnostics}))
            proof = f'proof rejected ({codes})'
            # A proof rejection alone does not tell us whether the differential cases exercise the change.
            executable, _ = build(backend, mutated, work / f'{backend}-{name}-oracle', *tools, verify=False)
        else:
            proof = 'proof accepted'
        differences = compare(executable, cases, payload)
        if differences['hand']:
            raise RuntimeError(f'{name}: hand control differs from pinned oracle')
        mismatch = differences['pruv']
        if mismatch:
            witness, expected, actual = mismatch[0]
            print(f'{backend} {name}: {proof}; oracle killed at {witness}, {expected} vs {actual}, '
                  f'{len(mismatch)} cases', flush=True)
            killed += 1
        else:
            print(f'{backend} {name}: {proof}; survived oracle', flush=True)
    return killed


def time_run(executable, lane, cell, calls, payload):
    with tempfile.TemporaryFile() as input_file, tempfile.TemporaryFile() as output:
        input_file.write(payload.encode('ascii'))
        input_file.seek(0)
        proc = subprocess.Popen(
            [str(executable), 'bench', lane, cell, str(calls)], cwd=HERE,
            stdin=input_file, stdout=output, stderr=output,
        )
        _, status, usage = os.wait4(proc.pid, 0)
        proc.returncode = os.waitstatus_to_exitcode(status)
        output.seek(0)
        reply = output.read().decode('utf-8').strip()
        if proc.returncode:
            raise RuntimeError(f'{lane} {cell} exited {proc.returncode}: {reply}')
    ns, allocations, peak = reply.split()
    rss = usage.ru_maxrss / 1024 if sys.platform == 'darwin' else usage.ru_maxrss
    return float(ns), int(allocations), int(peak), rss


def measure(executable, backend, cells, rounds, calls):
    for cell, text in cells.items():
        # Use a larger batch for immediate rejection because the scan consumes one scalar.
        cell_calls = calls * 100 if cell == 'tail-reject-early' else calls
        samples = {'hand': [], 'pruv': []}
        for i in range(rounds):
            order = ('hand', 'pruv') if i % 2 == 0 else ('pruv', 'hand')
            for lane in order:
                samples[lane].append(time_run(executable, lane, cell, cell_calls, text))
        hand_times = [sample[0] for sample in samples['hand']]
        pruv_times = [sample[0] for sample in samples['pruv']]
        ratio = statistics.median(p / h for h, p in zip(hand_times, pruv_times))
        print(f'{backend} {cell} ({len(text) // 2} bytes, {cell_calls} calls per sample): '
              f'paired median ratio {ratio:.3f}, best ratio {min(pruv_times) / min(hand_times):.3f}')
        for lane, lane_samples in samples.items():
            medians = [statistics.median(column) for column in zip(*lane_samples)]
            ns, allocations, peak, rss = medians
            print(f'  {lane}: {ns:.3f} ns/call, {allocations:g} total allocations, '
                  f'{peak:g} B scan peak heap, {rss:g} KiB max RSS')
            print(f'    samples (ns/call, total allocations, scan peak B, max RSS KiB) {lane_samples}')
        print('', flush=True)


def judge(args):
    if args.lair_copy:
        mode, location = 'copy', args.lair_copy.expanduser().resolve()
    else:
        mode, location = 'git', os.environ.get('LAIR_REPO', Path.home() / 'Projects/lair')
    node = os.environ.get('NODE', 'node')
    data = json.loads(run([node, HERE / 'judge.mjs', mode, location, args.seed, args.random]).stdout)
    print(f'JS {run([node, "--version"]).stdout.strip()} via {mode}: {data["revision"]}:{data["sourcePath"]} '
          f'SHA-256 {data["sha256"]}; seed {args.seed:#010x}, {data["fixed"]} fixed + '
          f'{data["generated"]} generated', flush=True)
    return data


def execute(args, judged, work):
    compiler = Path(os.environ.get('PRUVC_RS', REPO / 'pruvc-rs/target/release/pruvc')).expanduser().resolve()
    if not compiler.is_file():
        raise RuntimeError('release pruvc missing; set PRUVC_RS to the existing release binary')
    os.environ['PRUVC_RS'] = str(compiler)  # Pair host_objects' IR tool with the tested compiler.
    rustc = os.environ.get('RUSTC') or shutil.which('rustc') or str(Path.home() / '.cargo/bin/rustc')
    clang = os.environ.get('PRUV_CLANG') or shutil.which('clang') or 'clang'
    print(f'host {platform.platform()}; compiler {compiler} SHA-256 {sha256(compiler)}; '
          f'checkout {run(["git", "rev-parse", "HEAD"]).stdout.strip()}; '
          f'{run([rustc, "--version"]).stdout.strip()}', flush=True)
    source = (HERE / 'root.pruv').read_text(encoding='utf-8')
    print(f'Pruv source SHA-256 {sha256(HERE / "root.pruv")}; hand source SHA-256 {sha256(HERE / "hand.rs")}',
          flush=True)
    cases = judged['cases']
    payload = ''.join(case[1] + '\n' for case in cases)
    tools = (compiler, rustc, clang)
    backends = tuple(dict.fromkeys(args.backend or ('rust', 'llvm')))
    if 'llvm' in backends:
        lto = llvm_lto.plan(rustc, clang)
        print(f'LLVM link: {lto.get("reason", "ThinLTO " + lto.get("clang", ""))}', flush=True)
    failed = False
    executables = {}
    for backend in backends:
        executable, diagnostics = build(backend, source, work / backend, *tools)
        if executable is None:
            print(f'{backend} baseline proof rejected: {diagnostics}', flush=True)
            failed = True
            continue
        differences = compare(executable, cases, payload)
        mismatch_count = sum(map(len, differences.values()))
        print(f'{backend}: {len(cases)} complete output pairs for JS, hand and verified Pruv; '
              f'{mismatch_count} differences', flush=True)
        for lane, mismatch in differences.items():
            for diff in mismatch[:5]:
                print(f'  {lane}: {diff}', flush=True)
        failed |= bool(mismatch_count)
        if not args.no_mutants:
            killed = exercise_mutants(backend, source, work, tools, cases, payload)
            print(f'{backend}: {killed}/{len(MUTANTS)} named mutants killed by oracle', flush=True)
            failed |= killed != len(MUTANTS)
        executables[backend] = executable
    if args.bench and not failed:
        for backend, executable in executables.items():
            measure(executable, backend, judged['cells'], args.bench, args.calls)
    return int(failed)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--lair-copy', type=Path, help='full pinned TypeScript file or Lair source root')
    parser.add_argument('--seed', type=lambda value: int(value, 0), default=SEED)
    parser.add_argument('--random', type=int, default=20000)
    parser.add_argument('--backend', choices=('rust', 'llvm'), action='append')
    parser.add_argument('--oracle-only', action='store_true')
    parser.add_argument('--no-mutants', action='store_true')
    parser.add_argument('--artifacts', type=Path, help='new directory to retain generated code and logs')
    parser.add_argument('--bench', type=int, metavar='ROUNDS')
    parser.add_argument('--calls', type=int, default=4096, help='base invocations per perf sample')
    parser.add_argument('--shape-reviewed', action='store_true',
                        help='confirm identical measured structure after reviewing both emitted backends')
    args = parser.parse_args()
    if args.random < 0 or not 1 <= args.seed <= 0xffffffff:
        parser.error('use a nonnegative random count and a nonzero u32 seed')
    if args.bench is not None and (args.bench < 5 or args.calls < 1 or not args.shape_reviewed
                                   or args.oracle_only or args.random < 20000):
        parser.error('timing requires reviewed structural parity, at least five rounds and 20000 generated cases')
    judged = judge(args)
    if args.oracle_only:
        return 0
    if args.artifacts:
        out = args.artifacts.resolve()
        out.mkdir()
        return execute(args, judged, out)
    with tempfile.TemporaryDirectory(prefix='completiontail-') as directory:
        return execute(args, judged, Path(directory))


if __name__ == '__main__':
    sys.exit(main())
