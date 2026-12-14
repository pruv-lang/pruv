#!/usr/bin/env python3
"""Compare the pinned Lair median and native lanes on result and input bits."""
import argparse
import json
import os
from pathlib import Path
import platform
import re
import shutil
import subprocess
import sys
import tempfile

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
sys.dont_write_bytecode = True
sys.path.insert(0, str(REPO / 'tests'))
import llvm_lto

SEED = 0x6A485531
BACKENDS = ('rust', 'llvm')
MUTANTS = {
    'lower-median': (
        'upper-middle', [('sorted[sorted.len() / 2]', 'sorted[(sorted.len() - 1) / 2]')],
    ),
    'average-middle': (
        'upper-middle', [('sorted[sorted.len() / 2]', '''let middle = sorted.len() / 2;
    if sorted.len() % 2 == 0 {
        (sorted[middle - 1] + sorted[middle]) / 2.0
    } else {
        sorted[middle]
    }''')],
    ),
    'omitted-slice': (
        'skip-prefix', [('levels[start..].to_vec()', 'levels.to_vec()')],
    ),
    'in-place-sort': (
        'upper-middle', [
            ('levels: &[f64]', 'levels: &mut [f64]'),
            ('let mut sorted = levels[start..].to_vec();', 'let sorted = &mut levels[start..];'),
        ],
    ),
}


def run(command, *, payload=None, check=True):
    command = list(map(str, command))
    result = subprocess.run(command, input=payload, capture_output=True, timeout=300)
    if check and result.returncode:
        output = (result.stdout + result.stderr).decode('utf-8', errors='replace')
        raise RuntimeError(f'{command[0]} exited {result.returncode}\n{output}')
    return result


def cases(args):
    mode = 'copy' if args.lair_copy else 'git'
    location = args.lair_copy or os.environ.get('LAIR_REPO', str(Path.home() / 'Projects/lair'))
    node = os.environ.get('NODE', 'node')
    lines = run([node, HERE / 'judge.mjs', mode, location, args.seed, args.generated]).stdout.splitlines()
    pin = json.loads(lines[0])
    rows = [line.split(b'\t') for line in lines[1:]]
    if len(rows) != pin['fixed'] + args.generated or pin['count'] != args.generated or pin['seed'] != args.seed:
        raise RuntimeError(f'unexpected case counts or seed: {pin}, rows={len(rows)}')
    if len({row[0] for row in rows}) != len(rows):
        raise RuntimeError('duplicate fixture name')
    version = run([node, '--version']).stdout.decode().strip()
    print(f'{version} {mode} full pin {pin["revision"]}:{pin["sourcePath"]} SHA-256 {pin["digest"]}', flush=True)
    print(f'{pin["fixed"]} fixed + {pin["count"]} seeded ({pin["seed"]:#010x}); JS input and rank matched', flush=True)
    payload = b'\n'.join(row[1] for row in rows) + b'\n'
    return rows, payload


def rust_executable(directory, source, rustc, link=()):
    harness = (HERE / 'harness.rs').read_text().replace('@IMPL@', source.as_posix())
    main = directory / 'judge.rs'
    main.write_text(harness)
    exe = directory / 'judge'
    run([rustc, '--edition=2021', '-C', 'opt-level=3', '-C', 'target-cpu=native', main, '-o', exe, *link])
    return exe


def verdict(binary, rows, payload):
    output = run([binary], payload=payload).stdout.splitlines()
    if len(output) != len(rows):
        raise RuntimeError(f'{binary}: {len(output)} output lines for {len(rows)} cases')
    failures = {}
    for (name, _, expected), actual in zip(rows, output):
        if actual != expected:
            expected_value, _, expected_input = expected.partition(b' ')
            actual_value, _, actual_input = actual.partition(b' ')
            failures[name.decode()] = (actual_value.decode(), expected_value.decode(), actual_input != expected_input)
    return failures


def check_lane(name, exe, rows, payload):
    failures = verdict(exe, rows, payload)
    if failures:
        raise RuntimeError(f'{name}: {len(failures)} mismatches, first {next(iter(failures.items()))}')
    print(f'{name}: {len(rows)} result and complete input comparisons, 0 differences', flush=True)


def check_mutants(work, hand, rustc, rows, payload):
    original = hand.read_text()
    for label, (witness, edits) in MUTANTS.items():
        variant = original
        for before, after in edits:
            if variant.count(before) != 1:
                raise RuntimeError(f'{label}: missing or ambiguous mutation site')
            variant = variant.replace(before, after)
        directory = work / label
        directory.mkdir()
        changed = directory / 'changed.rs'
        changed.write_text(variant)
        failures = verdict(rust_executable(directory, changed, rustc), rows, payload)
        if witness not in failures:
            raise RuntimeError(f'{label}: fixed witness {witness} survived')
        actual, expected, input_changed = failures[witness]
        if label == 'in-place-sort' and (actual != expected or not input_changed):
            raise RuntimeError(f'{witness}: in-place mutant should fail on input preservation alone')
        detail = 'input changed' if input_changed else f'result {actual}, expected {expected}'
        print(f'{label}: killed by {witness} ({detail}); {len(failures)} differing rows', flush=True)


def compile_pruv(work, compiler, source, backend):
    directory = work / f'{source.stem}-{backend}'
    directory.mkdir()
    root = directory / 'root.pruv'
    manifest = directory / 'pruv.json'
    shutil.copyfile(source, root)
    shutil.copyfile(HERE / 'pruv.json', manifest)
    binding = directory / 'generated.rs'
    artifact = directory / 'generated.ll' if backend == 'llvm' else binding
    command = [compiler, root, '--manifest', manifest, '--backend', backend,
               '--trust-callers', '-o', artifact]
    if backend == 'llvm':
        command += ['--rust-bindings', binding]
    # The fixture generator has already checked the full input domain.
    result = run(command, check=False)
    return result, binding, artifact


def report_rejection(label, result):
    output = (result.stdout + result.stderr).decode('utf-8', errors='replace')
    messages = []
    for line in output.splitlines():
        if line.lstrip().startswith('{'):
            parsed = json.loads(line)
            if 'stage' in parsed and 'code' in parsed:
                messages.append(parsed)
    if not messages:
        print(f'{label}: compiler exited {result.returncode}\n{output}', flush=True)
    for msg in messages:
        print(f'{label}: {msg["stage"]}/{msg["code"]} at {msg.get("line")}:{msg.get("col")}: '
              f'{msg.get("message", msg)}', flush=True)
    return messages


def show_probe(label, artifact):
    patterns = r'(1u64 << 40|1099511627776|to_vec\(|@pruv_copy\(|get_unchecked|sort_by\(|' \
               r'alloca \[4096 x i8\]|sortpass|call i64 @\w*numeric_order|^\s*fn \w*numeric_order)'
    lines = [(n, line.strip()) for n, line in enumerate(artifact.read_text().splitlines(), 1)
             if re.search(patterns, line) and not line.startswith('declare ')]
    for number, line in lines[:30]:
        print(f'{label} {artifact.name}:{number}: {line}', flush=True)


def check_pruv(work, args, compiler, rustc, rows, payload):
    blocked = []
    unexpected = []
    for backend in BACKENDS:
        result, binding, artifact = compile_pruv(work, compiler, HERE / 'root.pruv', backend)
        if result.returncode:
            code = report_rejection(f'rs/{backend} exact entry', result)
            if not any(msg['stage'] == 'type' and msg['code'] == 'type_mismatch'
                       and 'Vec<f64>' in msg.get('message', '') and '[f64]' in msg.get('message', '') for msg in code):
                unexpected.append(backend)
            blocked.append(backend)
            print(f'rs/{backend}: {len(rows)} comparisons blocked by the exact-entry rejection', flush=True)
        else:
            link = []
            if backend == 'llvm':
                clang = os.environ.get('CLANG', 'clang')
                link = llvm_lto.bench_link_args(clang, artifact, REPO / 'pruvc/runtime.c', rustc=rustc, native=True)
            executable = rust_executable(binding.parent, binding, rustc, link)
            check_lane(f'rs/{backend}', executable, rows, payload)
            if args.show_entries:
                show_probe(f'rs/{backend} exact entry', artifact)

        for probe in ('copy_suffix', 'comparator_sort'):
            result, binding, artifact = compile_pruv(work, compiler, HERE / 'repro' / f'{probe}.pruv', backend)
            label = f'rs/{backend} {probe}'
            if result.returncode:
                report_rejection(label, result)
            else:
                print(f'{label}: verified and emitted', flush=True)
                if args.show_entries:
                    show_probe(label, artifact)

    if blocked:
        print(f'Smoke ineligible: exact entry rejected for {", ".join(blocked)}', flush=True)
    else:
        print('Smoke requires comparison of the generated native entry and sort shape', flush=True)
    if unexpected:
        raise RuntimeError(f'unexpected exact-entry rejection for {", ".join(unexpected)}')


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--lair-copy', type=Path)
    parser.add_argument('--seed', type=lambda value: int(value, 0), default=SEED)
    parser.add_argument('--generated', type=int, default=20000)
    parser.add_argument('--compiler', type=Path, default=os.environ.get(
        'PRUVC_RS', REPO / 'pruvc-rs/target/release/pruvc'))
    parser.add_argument('--hand-only', action='store_true')
    parser.add_argument('--show-entries', action='store_true')
    args = parser.parse_args()
    rustc = os.environ.get('RUSTC') or shutil.which('rustc') or Path.home() / '.cargo/bin/rustc'
    if not args.hand_only and not args.compiler.is_file():
        parser.error('set --compiler or PRUVC_RS to the release pruvc binary')
    print(f'{platform.system()} {platform.machine()}, {run([rustc, "--version"]).stdout.decode().strip()}', flush=True)
    rows, payload = cases(args)
    with tempfile.TemporaryDirectory(prefix='ahu_uttermedian_', dir='/tmp') as temp:
        work = Path(temp)
        print(f'AHU TEMP {work}', flush=True)
        hand = HERE / 'hand/uttermedian.rs'
        check_lane('hand Rust', rust_executable(work, hand, rustc), rows, payload)
        check_mutants(work, hand, rustc, rows, payload)
        if not args.hand_only:
            check_pruv(work, args, args.compiler.resolve(), rustc, rows, payload)


if __name__ == '__main__':
    main()
