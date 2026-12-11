#!/usr/bin/env python3
"""Compare complete PDF range labels against the pinned Lair JavaScript."""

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
HAND = HERE / 'hand/range_text.rs'
SEED = 0x0A4C4781

sys.path.insert(0, str(REPO / 'tests'))
import llvm_lto  # noqa: E402

MUTANTS = {
    'missing_last_endpoint': (
        '      out = string_push_int(move out, pages[last]);\n', '',
    ),
    'join_across_gap': (
        'pages[last + 1] == pages[last] + 1',
        '(pages[last + 1] == pages[last] + 1 || pages[last + 1] == pages[last] + 2)',
    ),
    'missing_singleton_suffix': (
        '    out = string_push_str(move out, "쪽");',
        '    if first != last { out = string_push_str(move out, "쪽"); }',
    ),
}


def run(command, payload=None, check=True):
    result = subprocess.run(list(map(str, command)), cwd=HERE, input=payload, capture_output=True,
                            text=True, encoding='utf-8', timeout=300)
    if check and result.returncode:
        raise RuntimeError(f'{command[0]} exited {result.returncode}\n{result.stdout}{result.stderr}')
    return result


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def judge(args):
    node = os.environ.get('NODE', 'node')
    if args.lair_copy:
        mode, location = 'copy', args.lair_copy.expanduser().resolve()
    else:
        mode, location = 'git', os.environ.get('LAIR_REPO', Path.home() / 'Projects/lair')
    judged = json.loads(run([node, '--disable-warning=ExperimentalWarning', HERE / 'judge.mjs',
                             mode, location, args.seed, args.random]).stdout)
    print(f'JS {run([node, "--version"]).stdout.strip()} via {mode}: '
          f'{judged["revision"]}:{judged["sourcePath"]}, SHA-256 {judged["sourceHash"]}; '
          f'seed {args.seed:#010x}, {judged["fixed"]} fixed + {judged["generated"]} generated', flush=True)
    return judged


def proof_diagnostics(log):
    diagnostics = []
    for line in log.splitlines():
        try:
            diagnostics.append(json.loads(line))
        except json.JSONDecodeError:
            continue
    return diagnostics if all(isinstance(d, dict) and d.get('stage') == 'verify' for d in diagnostics) else []


def build(backend, source, out, compiler, rustc, clang, verify=True):
    out.mkdir()
    root = out / 'root.pruv'
    root.write_text(source, encoding='utf-8')
    manifest = out / 'pruv.json'
    shutil.copyfile(HERE / 'pruv.json', manifest)
    binding = out / 'port.rs'
    artifact = out / 'port.ll' if backend == 'llvm' else binding
    command = [compiler, root, '--manifest', manifest, '--backend', backend,
               '--proof-cache', out.parent / 'proof', '-o', artifact]
    if backend == 'llvm':
        command += ['--rust-bindings', binding]
    if not verify:
        command += ['--no-verify']
    compiled = run(command, check=False)
    log = compiled.stdout + compiled.stderr
    (out / 'compiler.log').write_text(log, encoding='utf-8')
    if compiled.returncode:
        diagnostics = proof_diagnostics(log)
        if verify and diagnostics:
            return None, diagnostics
        raise RuntimeError(f'{backend} compiler failed\n{log}')
    link = llvm_lto.bench_link_args(clang, artifact, REPO / 'pruvc/runtime.c', rustc=rustc) if backend == 'llvm' else []
    main = out / 'main.rs'
    harness = (HERE / 'harness.rs').read_text(encoding='utf-8')
    main.write_text(harness.replace('@HAND@', str(HAND)).replace('@PORT@', str(binding)), encoding='utf-8')
    exe = out / 'runner'
    run([rustc, '--edition=2021', '-O', main, '-o', exe, *link])
    return exe, []


def compare(exe, cases, payload):
    rows = run([exe], payload).stdout.splitlines()
    if len(rows) != len(cases):
        raise RuntimeError(f'{exe}: expected {len(cases)} outputs, received {len(rows)}')
    differences = {'hand': [], 'pruv': []}
    for case, row in zip(cases, rows):
        hand, pruv = row.split('\t')
        for lane, actual in (('hand', hand), ('pruv', pruv)):
            if actual != case['expected']:
                differences[lane].append((case['name'], case['wire'], case['expected'], actual))
    return differences


def mutants(backend, source, work, tools, cases, payload):
    killed = 0
    for name, (old, new) in MUTANTS.items():
        if source.count(old) != 1:
            raise RuntimeError(f'{name}: expected exactly one mutation site')
        changed = source.replace(old, new)
        out = work / f'{backend}-{name}'
        exe, diagnostics = build(backend, changed, out, *tools)
        proof = 'proof accepted'
        if exe is None:
            proof = 'proof rejected (' + ', '.join(sorted({d['code'] for d in diagnostics})) + ')'
            exe, _ = build(backend, changed, out.with_name(out.name + '-oracle'), *tools, verify=False)
        differences = compare(exe, cases, payload)
        if differences['hand']:
            raise RuntimeError(f'{name}: hand control differs from the pinned oracle')
        if differences['pruv']:
            first = differences['pruv'][0]
            print(f'{backend} {name}: {proof}; oracle killed on {first!r} '
                  f'({len(differences["pruv"])} differing cases)', flush=True)
            killed += 1
        else:
            print(f'{backend} {name}: {proof}; survived oracle', flush=True)
    return killed


def time_run(exe, lane, payload, calls, expected_checksum):
    with tempfile.TemporaryFile() as input_file, tempfile.TemporaryFile() as output_file:
        input_file.write(payload.encode('ascii'))
        input_file.seek(0)
        proc = subprocess.Popen([str(exe), 'bench', lane, str(calls)], cwd=HERE, stdin=input_file,
                                stdout=output_file, stderr=output_file)
        _, status, usage = os.wait4(proc.pid, 0)
        proc.returncode = os.waitstatus_to_exitcode(status)
        output_file.seek(0)
        reply = output_file.read().decode('utf-8').strip()
    if proc.returncode:
        raise RuntimeError(f'{lane} smoke exited {proc.returncode}: {reply}')
    ns, allocations, peak, checksum = reply.split()
    if int(checksum) != expected_checksum:
        raise RuntimeError(f'{lane} smoke output checksum {checksum} != {expected_checksum}')
    rss = usage.ru_maxrss / 1024 if sys.platform == 'darwin' else usage.ru_maxrss
    return float(ns), int(allocations) / calls, int(peak), rss


def smoke(exes, cells, rounds, calls):
    lanes = {'hand': (exes['rust'], 'hand'), 'rust': (exes['rust'], 'pruv'), 'llvm': (exes['llvm'], 'pruv')}
    for cell in cells:
        samples = {lane: [] for lane in lanes}
        checksum = calls * sum(cell['expected'].encode('utf-8')) % (1 << 64)
        for round_index in range(rounds):
            order = lanes if round_index % 2 == 0 else reversed(lanes)
            for lane in order:
                exe, entry = lanes[lane]
                samples[lane].append(time_run(exe, entry, cell['wire'], calls, checksum))
        print(f'{cell["name"]}, {len(cell["wire"].split())} pages, {calls} calls/sample (smoke, {platform.system()})')
        for lane, values in samples.items():
            ns, alloc, peak, rss = map(statistics.median, zip(*values))
            ratios = []
            if lane != 'hand':
                for port, hand in zip(zip(*values), zip(*samples['hand'])):
                    ratios.append(statistics.median(p / h if h else (float('inf') if p else 1.0)
                                                    for p, h in zip(port, hand)))
            relative = ', ratios to hand ' + '/'.join(f'{ratio:.3f}x' for ratio in ratios) if ratios else ''
            print(f'  {lane}: {ns:.3f} ns/call, {alloc:g} allocs/call, {peak:g} B peak heap, '
                  f'{rss:g} KiB max RSS{relative}\n    samples: {values}', flush=True)


def execute(args, judged, work):
    compiler = Path(os.environ.get('PRUVC_RS', REPO / 'pruvc-rs/target/release/pruvc')).expanduser().resolve()
    if not compiler.is_file():
        raise RuntimeError('release pruvc missing; set PRUVC_RS to the existing release binary')
    os.environ['PRUVC_RS'] = str(compiler)
    rustc = os.environ.get('RUSTC') or shutil.which('rustc') or str(Path.home() / '.cargo/bin/rustc')
    clang = os.environ.get('PRUV_CLANG') or shutil.which('clang') or 'clang'
    backends = tuple(dict.fromkeys(args.backend or ('rust', 'llvm')))
    if 'llvm' in backends:
        lto = llvm_lto.plan(rustc, clang)
        print(f'LLVM link: {lto.get("reason", "ThinLTO " + lto.get("clang", ""))}', flush=True)
    print(f'host {platform.platform()}, {run([rustc, "--version"]).stdout.strip()}; '
          f'checkout {run(["git", "rev-parse", "HEAD"]).stdout.strip()}; '
          f'release pruvc SHA-256 {digest(compiler)}', flush=True)
    source_path = HERE / 'root.pruv'
    source = source_path.read_text(encoding='utf-8')
    print(f'Pruv SHA-256 {digest(source_path)}; hand SHA-256 {digest(HAND)}', flush=True)
    cases = judged['cases']
    payload = ''.join(case['wire'] + '\n' for case in cases)
    tools = (compiler, rustc, clang)
    exes = {}
    failed = False
    for backend in backends:
        exe, diagnostics = build(backend, source, work / backend, *tools)
        if exe is None:
            print(f'{backend} baseline proof rejected: {diagnostics}', flush=True)
            failed = True
            continue
        differences = compare(exe, cases, payload)
        mismatches = sum(map(len, differences.values()))
        print(f'{backend}: {len(cases)} complete cases per lane (JS, hand and verified Pruv); '
              f'{mismatches} differences', flush=True)
        for lane, values in differences.items():
            for value in values[:5]:
                print(f'  {lane}: {value}', flush=True)
        failed |= mismatches != 0
        if not args.no_mutants:
            killed = mutants(backend, source, work, tools, cases, payload)
            print(f'{backend}: {killed}/{len(MUTANTS)} named mutants killed by oracle', flush=True)
            failed |= killed != len(MUTANTS)
        exes[backend] = exe
    if args.bench and not failed:
        smoke(exes, judged['cells'], args.bench, args.calls)
    return int(failed)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--lair-copy', type=Path, help='complete pinned pdf.ts or a Lair source directory')
    parser.add_argument('--seed', type=lambda value: int(value, 0), default=SEED)
    parser.add_argument('--random', type=int, default=20000)
    parser.add_argument('--backend', choices=('rust', 'llvm'), action='append')
    parser.add_argument('--oracle-only', action='store_true')
    parser.add_argument('--no-mutants', action='store_true')
    parser.add_argument('--artifacts', type=Path, help='new directory to retain generated outputs for shape review')
    parser.add_argument('--bench', type=int, metavar='ROUNDS')
    parser.add_argument('--calls', type=int, default=4096, help='invocations per smoke sample')
    parser.add_argument('--shape-reviewed', action='store_true', help='confirm zero structural differences before timing')
    args = parser.parse_args()
    if not 1 <= args.seed <= 0xffffffff or args.random < 0:
        parser.error('use a nonzero u32 seed and a nonnegative generated count')
    if args.bench is not None and (args.bench < 5 or args.calls < 1 or not args.shape_reviewed or
                                   args.oracle_only or args.random < 20000 or
                                   set(args.backend or ('rust', 'llvm')) != {'rust', 'llvm'}):
        parser.error('smoke requires both backends, reviewed structural parity, at least 20000 cases and five rounds')
    judged = judge(args)
    if args.oracle_only:
        return 0
    if args.artifacts:
        work = args.artifacts.expanduser().resolve()
        work.mkdir()
        return execute(args, judged, work)
    with tempfile.TemporaryDirectory(prefix='ahc_judge_') as temp:
        return execute(args, judged, Path(temp))


if __name__ == '__main__':
    sys.exit(main())
