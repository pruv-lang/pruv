#!/usr/bin/env python3
"""Judge the ordered tab projection and the separately supported Pruv component."""

import argparse
import hashlib
import json
import os
from pathlib import Path
import platform
import shutil
import subprocess
import sys
import tempfile

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
sys.path.insert(0, str(REPO / 'tests'))
import llvm_lto  # noqa: E402

GAPS = {
    'borrowed_byte_rows_append': None,
    'borrowed_text_rows_append': ('type', 'foreign_owned_type', 5),
    'borrowed_rows_result': ('type', 'borrow_signature', 4),
    'borrowed_rows_indexed_update': ('parse', 'syntax', 8),
    'borrowed_rows_indexed_replace': ('type', 'borrow_escape', 9),
}

MUTANTS = {
    'replace_with_empty_url': (
        'step.url.as_deref().filter(|url| !url.is_empty())', 'step.url.as_deref()',
        'empty-url-retains',
    ),
    'keep_only_first_url': (
        'if let Some(url) = url {', 'if let Some(url) = url.filter(|_| tabs[index].url.is_empty()) {',
        'interleaved-refresh-in-place',
    ),
    'sort_ids': (
        '    tabs\n}', '    tabs.sort_unstable_by(|a, b| a.tab_id.cmp(b.tab_id));\n    tabs\n}',
        'numeric-first-seen-order',
    ),
    'move_refreshed_id_to_end': (
        '                tabs[index].url = url;',
        '                let mut tab = tabs.remove(index);\n'
        '                tab.url = url;\n'
        '                for slot in slots.values_mut() {\n'
        '                    if *slot > index { *slot -= 1; }\n'
        '                }\n'
        '                slots.insert(id, tabs.len());\n'
        '                tabs.push(tab);',
        'interleaved-refresh-in-place',
    ),
    'exclude_human_steps': (
        '    for step in steps {', '    for step in steps {\n        if step.human { continue; }',
        'late-human-refresh',
    ),
}


def tool(name):
    return shutil.which(name) or str(Path.home() / '.cargo/bin' / name)


def run(command, payload=None, check=True):
    result = subprocess.run([str(item) for item in command], cwd=REPO, input=payload,
                            capture_output=True, text=True, encoding='utf-8', timeout=300)
    if check and result.returncode:
        raise RuntimeError(f'{command[0]} exited {result.returncode}\n{result.stdout}{result.stderr}')
    return result


def host(work, name, *, hand=None, binding=None, link=()):
    source = (HERE / 'harness.rs').read_text(encoding='utf-8')
    src = work / f'{name}.rs'
    src.write_text(source.replace('@HAND@', str(hand)).replace('@SOL@', str(binding)), encoding='utf-8')
    exe = work / name
    cfg = ['--cfg', 'pruv'] if binding else []
    run([tool('rustc'), '--edition=2021', '-O', *cfg, src, '-o', exe, *link])
    return exe


def outputs(exe, cases):
    payload = ''.join(case['input'] + '\n' for case in cases)
    lines = run([exe], payload).stdout.splitlines()
    if len(lines) != len(cases):
        raise RuntimeError(f'{exe.name}: {len(lines)} results for {len(cases)} cases')
    return lines


def compare(exe, cases, field):
    first = None
    count = 0
    for case, got in zip(cases, outputs(exe, cases)):
        want = str(case[field])
        if got != want:
            count += 1
            if first is None:
                first = f'{case["name"]}: expected {want!r}, got {got!r}'
    if count:
        raise RuntimeError(f'{exe.name}: {count} differences; first witness {first}')
    print(f'{exe.name}: {len(cases)} cases, 0 differences ({field})', flush=True)


def check_mutants(work, source, fixed):
    by_name = {case['name']: case for case in fixed}
    for name, (original, replacement, case_name) in MUTANTS.items():
        if source.count(original) != 1:
            raise RuntimeError(f'{name}: mutation site is missing or ambiguous')
        mutated = work / f'hand-{name}.rs'
        mutated.write_text(source.replace(original, replacement), encoding='utf-8')
        exe = host(work, name, hand=mutated)
        case = by_name[case_name]
        if outputs(exe, [case])[0] == case['output']:
            raise RuntimeError(f'{name}: survived {case_name}')
        print(f'mutant {name}: killed by {case_name}', flush=True)


def check_gaps(compiler, work, backend):
    for name, expected in GAPS.items():
        path = HERE / 'gaps' / f'{name}.pruv'
        result = run([compiler, path, '--backend', backend, '-o', work / f'gap-{backend}-{name}'], check=False)
        if expected is None:
            if result.returncode:
                raise RuntimeError(f'{name}: positive control failed on {backend}: {result.stdout}{result.stderr}')
            print(f'{backend} {name}: accepted', flush=True)
            continue
        message = json.loads(result.stdout or result.stderr)
        actual = (message.get('stage'), message.get('code'), message.get('line'))
        if result.returncode != 1 or actual != expected:
            raise RuntimeError(f'{name}: expected {expected} on {backend}, got {message}')
        print(f'{backend} {name}: {actual[0]}/{actual[1]} at line {actual[2]}: {message["message"]}', flush=True)


def witness(compiler, work, backend):
    binding = work / f'witness-{backend}.rs'
    generated = work / 'witness.ll' if backend == 'llvm' else binding
    command = [compiler, HERE / 'root.pruv', '--manifest', HERE / 'pruv.json', '--backend', backend,
               '--proof-cache', work / 'proof', '--module-cache', work / 'modules', '-o', generated]
    if backend == 'llvm':
        command += ['--rust-bindings', binding]
    run(command)
    link = []
    if backend == 'llvm':
        clang = os.environ.get('PRUV_CLANG') or tool('clang')
        link, error = llvm_lto.host_objects(tool('rustc'), clang, generated, REPO / 'pruvc/runtime.c', work, 'witness')
        if error:
            raise RuntimeError(error)
    return host(work, f'pruv-{backend}-cardinality', binding=binding, link=link)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--lair-copy', type=Path, help='tree holding the pinned src/renderer/browser-evidence.ts')
    parser.add_argument('--compiler', type=Path, default=os.environ.get('PRUVC_RS', REPO / 'pruvc-rs/target/release/pruvc'))
    parser.add_argument('--seed', type=int, default=912401)
    parser.add_argument('--random', type=int, default=20_000)
    parser.add_argument('--backend', choices=('rust', 'llvm'), action='append')
    parser.add_argument('--hand-only', action='store_true')
    args = parser.parse_args()
    if not 0 < args.seed <= 0xffffffff or args.random < 20_000:
        parser.error('need a nonzero 32-bit seed and at least 20,000 generated cases')
    if args.hand_only and args.backend:
        parser.error('--backend requires Pruv checks')
    compiler = args.compiler.expanduser().resolve()
    if not args.hand_only and not compiler.is_file():
        parser.error('point --compiler or PRUVC_RS at the release compiler')

    provenance = ['copy', args.lair_copy.resolve()] if args.lair_copy else ['git', '-']
    judged = run([tool('node'), '--disable-warning=ExperimentalWarning', HERE / 'judge.mjs',
                  *provenance, args.seed, args.random])
    cases = [json.loads(line) for line in judged.stdout.splitlines()]
    fixed = cases[:-args.random]
    print(judged.stderr.strip(), flush=True)
    print(f'{platform.platform()}; {run([tool("rustc"), "--version"]).stdout.strip()}', flush=True)
    print(f'Pruv tree {run(["git", "rev-parse", "HEAD"]).stdout.strip()}', flush=True)
    with tempfile.TemporaryDirectory(prefix='evidencetabs-') as directory:
        work = Path(directory)
        hand = HERE / 'hand/evidencetabs.rs'
        compare(host(work, 'hand', hand=hand), cases, 'output')
        check_mutants(work, hand.read_text(encoding='utf-8'), fixed)
        if not args.hand_only:
            print(f'Release compiler SHA-256 {hashlib.sha256(compiler.read_bytes()).hexdigest()}', flush=True)
            for backend in dict.fromkeys(args.backend or ('rust', 'llvm')):
                check_gaps(compiler, work, backend)
                compare(witness(compiler, work, backend), cases, 'rows')
            print('Full Pruv projection blocked by borrowed-row gaps; no structural parity or timings.', flush=True)


if __name__ == '__main__':
    main()
