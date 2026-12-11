#!/usr/bin/env python3
"""Judge the pinned version comparator and show both generated native entries."""

import argparse
import json
import os
from pathlib import Path
import re
import subprocess
import sys
import tempfile

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
sys.dont_write_bytecode = True
sys.path.insert(0, str(REPO / 'tests'))
import llvm_lto

MUTANTS = {
    'reject-missing': ('zero-tail', '            0.0', '            return true;'),
    'length-tiebreak': ('zero-tail', '    false\n', '    installed.len() < minimum.len()\n'),
    'later-overrides-first': (
        'first',
        '        if actual != required {\n            return actual < required;\n        }',
        '        if actual != required {\n'
        '            last_order = actual < required;\n        }',
    ),
}


def run(command, *, data=None):
    return subprocess.run(list(map(str, command)), input=data, capture_output=True,
                          check=True, timeout=300)


def judge(work, label, source, payload, rows, link=()):
    harness = work / f'{label}.rs'
    binary = work / label
    harness.write_text((HERE / 'harness.rs').read_text().replace('@IMPL@', source.as_posix()))
    run([os.environ.get('RUSTC', 'rustc'), '--edition=2021', '-O', harness, '-o', binary, *link])
    output = run([binary], data=payload).stdout.splitlines()
    if len(output) != len(rows):
        raise RuntimeError(f'{label}: {len(output)} results vs {len(rows)} fixtures')
    return {name for (name, _, expected), actual in zip(rows, output) if expected != actual}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--lair-copy', type=Path)
    parser.add_argument('--compiler', type=Path, default=os.environ.get(
        'PRUVC_RS', REPO / 'pruvc-rs/target/release/pruvc'))
    parser.add_argument('--seed', type=lambda s: int(s, 0), default=0x277A1501)
    parser.add_argument('--generated', type=int, default=20000)
    args = parser.parse_args()
    if not 0 < args.seed <= 0xffffffff or args.generated < 20000:
        parser.error('require a nonzero uint32 seed and at least 20000 generated fixtures')
    mode = 'copy' if args.lair_copy else 'git'
    directory = args.lair_copy or os.environ.get('LAIR_REPO', Path.home() / 'Projects/lair')
    raw = run([os.environ.get('NODE', 'node'), HERE / 'judge.mjs', mode, directory,
               args.seed, args.generated]).stdout.splitlines()
    pin = json.loads(raw[0])
    rows = [line.split(b'\t') for line in raw[1:]]
    if len(rows) != pin['fixed'] + args.generated or len({row[0] for row in rows}) != len(rows):
        raise RuntimeError('wrong fixture count or duplicate names')
    print(f'{mode}: {pin}; {len(rows)} full results', flush=True)
    payload = b'\n'.join(row[1] for row in rows) + b'\n'
    hand = HERE / 'hand/older.rs'
    with tempfile.TemporaryDirectory(prefix='lmap-ais-') as temp:
        work = Path(temp)
        if judge(work, 'hand', hand, payload, rows):
            raise RuntimeError('hand Rust differed')
        print(f'hand Rust: {len(rows)} equal results', flush=True)
        original = hand.read_text()
        for label, (witness, old, new) in MUTANTS.items():
            if original.count(old) != 1:
                raise RuntimeError(f'{label}: missing or ambiguous mutation site')
            mutant = work / f'mutant_{label}.rs'
            variant = original.replace(old, new)
            if label == 'later-overrides-first':
                variant = variant.replace('    let mut index', '    let mut last_order = false;\n    let mut index')
                variant = variant.replace('    false\n', '    last_order\n')
            mutant.write_text(variant)
            differences = judge(work, label.replace('-', '_'), mutant, payload, rows)
            if witness.encode() not in differences:
                raise RuntimeError(f'{label}: fixed witness survived')
            print(f'{label}: killed by {witness} ({len(differences)} differing rows)', flush=True)

        for backend in ('rust', 'llvm'):
            binding = work / f'{backend}_binding.rs'
            artifact = binding if backend == 'rust' else work / 'older.ll'
            command = [args.compiler, HERE / 'root.pruv', '--manifest', HERE / 'pruv.json',
                       '--backend', backend, '-o', artifact]
            if backend == 'llvm':
                command.extend(['--rust-bindings', binding])
            run(command)
            link = []
            if backend == 'llvm':
                link = llvm_lto.bench_link_args(os.environ.get('CLANG', 'clang'), artifact,
                                               REPO / 'pruvc/runtime.c')
            if judge(work, backend, binding, payload, rows, link):
                raise RuntimeError(f'{backend} differed')
            print(f'{backend}: {len(rows)} equal results', flush=True)
            for line in artifact.read_text().splitlines():
                if re.search(r'\bolder\b|older__pruv|1u64 << 40|1099511627776|'
                             r'get_unchecked|fcmp|array length|while |alloca double', line):
                    print(line)
        print('Inspect shape before smoke.')


if __name__ == '__main__':
    try:
        main()
    except subprocess.CalledProcessError as error:
        sys.stderr.buffer.write(error.stderr)
        sys.stderr.buffer.write(error.stdout)
        raise
