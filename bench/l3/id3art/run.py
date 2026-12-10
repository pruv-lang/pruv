#!/usr/bin/env python3
"""Compare the ID3 artwork kernels to Lair and optionally run smoke timings."""

import argparse
from collections import Counter
import importlib.util
import os
from pathlib import Path
import re
import subprocess
import sys

sys.dont_write_bytecode = True
HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
HAND = HERE / 'hand/id3art.rs'
ROOT = HERE / 'root.pruv'
MANIFEST = HERE / 'pruv.json'
PAYLOAD = WORK / 'cases.txt'
SOURCE = 'src/desktop/audio-art.ts'
LAIR = Path(os.environ.get('LAIR_REPO', str(Path.home() / 'Projects/lair')))
COMMIT = '8bd72631'

MUTANTS = [
    ('keep_inserted_zero', 'byte == 255 &&', 'byte == 254 &&'),
    ('missing_footer', 'return length + 10;', 'return length + 9;'),
    ('accept_v4_encrypted', 'format & 12 != 0', 'format & 8 != 0'),
    ('reverse_cover_priority', '(rows[at] == 3) == (pass == 0)', '(rows[at] == 3) != (pass == 0)'),
    ('reject_exact_art_limit', 'length > art_limit()', 'length >= art_limit()'),
    ('reject_zero_box_size', 'size = end - at;', 'size = 0;'),
]


def checked(argv, timeout=180):
    result = subprocess.run(argv, cwd=HERE, text=True, capture_output=True, timeout=timeout)
    if result.returncode:
        raise RuntimeError(f'{argv}: exit {result.returncode}\n{result.stdout}{result.stderr}')
    return result


def check_structure():
    # Normalize representation syntax, ownership markers and proof-only bindings.
    pruv = re.sub(r'^\s*(?:requires|ensures|invariant|decreases) [^\n]*\n', '\n', ROOT.read_text(), flags=re.M)
    pruv = re.sub(r'^\s*ghost let \w+: (?:i64|bool) = [^\n]+\n', '\n', pruv, flags=re.M)
    pruv = re.sub(r'^\s*let mut (?:arena|at): (?:\[u8\]|i64) = (?:move )?(?:arena|at)0;\n',
                  '\n', pruv, flags=re.M)
    # An owned `[u8]` (take, result, local, tuple field) is hand `Vec<u8>`; borrowed `[u8]` stays a slice.
    pruv = re.sub(r'(take \w+: |-> |let (?:mut )?\w+: |Vec<i64>, )\[u8\]', r'\1Vec<u8>', pruv)
    pruv = re.sub(r'arr_push\(inout (\w+), ([^;]+)\);', r'\1.push(\2);', pruv)
    pruv = re.sub(r'arr_reserve\(inout (\w+), (len\(\w+\))\);', r'\1.reserve_exact(\2);', pruv)
    pruv = pruv.replace('alloc(0, 0)', 'Vec::new()')
    # `inout [u8]` is hand `&mut Vec<u8>`.
    pruv = re.sub(r'inout (\w+): \[u8\]', r'\1: mut Vec<u8>', pruv).replace('inout ', 'mut ')
    # No shadowing in Pruv: a parameter hand declares `mut` is `<name>0`, copied into the local `<name>`.
    pruv = re.sub(r'\b(arena|at)0\b', r'\1', pruv)
    pruv = re.sub(r'\b(?:ref|take|move) ', '', pruv).replace(' ! alloc', '').replace(' -> ()', '')
    pruv = re.sub(r'vec_new::<i64>\(\)', 'Vec::new()', pruv)
    pruv = re.sub(r'(\w+) = vec_push::<i64>\(\1, ([^;]+)\);', r'\1.push(\2);', pruv)
    pruv = re.sub(r'subview\((\w+), (\w+), (len\(\w+\)|\w+)\)', r'\1[\2..\3]', pruv)
    rust = re.sub(r'^#\[derive\(Clone, Copy\)\]\n', '', HAND.read_text(), flags=re.M)
    rust = re.sub(r'^    pub ', '    ', rust, flags=re.M)
    rust = re.sub(r'\bmut (at|out|arena)(?=: [^,()]+[,)](?=[^{]*\{))', r'\1', rust)
    rust = rust.replace('&mut ', 'mut ')
    rust = re.sub(r'&(?=\[|\w+\[|arena,)', '', rust)
    rust = re.sub(r' as (?:i64|usize)\b', '', rust).replace('usize', 'i64')
    rust = re.sub(r'(: |-> )u8\b', r'\1i64', rust)
    rust = re.sub(r'\b(\w+)\.len\(\)', r'len(\1)', rust)
    tokens = r'\w+|[^\w\s]'
    a, b = re.findall(tokens, rust), re.findall(tokens, pruv)
    if a != b:
        mismatch = next((i for i, pair in enumerate(zip(a, b)) if pair[0] != pair[1]), min(len(a), len(b)))
        raise RuntimeError(f'structure differs near token {mismatch}: {a[mismatch:mismatch+12]} / {b[mismatch:mismatch+12]}')
    print('Structure diff: 0 (normalized implementation tokens)', flush=True)


def judge(args):
    if args.lair_copy:
        src = (args.lair_copy / SOURCE).resolve()
    else:
        src = WORK / 'audio-art.ts'
        src.write_bytes(subprocess.check_output(
            ['git', '-C', str(LAIR), 'show', f'{COMMIT}:{SOURCE}'], timeout=30))
    result = checked(['node', HERE / 'judge.mjs', src, WORK / 'oracle.ts', PAYLOAD,
                      str(args.seed), str(args.random)])
    print(result.stderr.strip(), flush=True)
    cases = PAYLOAD.read_text().splitlines()
    expected = result.stdout.splitlines()
    if len(cases) != len(expected):
        raise RuntimeError('judge returned a different number of answers from cases')
    print('Case counts:', dict(sorted(Counter(case.split()[0] for case in cases).items())), flush=True)
    return cases, expected


def link(g, folder, hand=HAND, sol=None, extra=()):
    harness = folder / 'main.rs'
    harness.write_text((HERE / 'harness.rs').read_text()
                       .replace('@HAND@', str(hand)).replace('@SOL@', str(sol or hand)))
    exe = folder / 'runner'
    cfg = [] if sol else ['--cfg', 'hand_only']
    checked([g.RUSTC, '-O', '--edition', '2021', *cfg, harness, '-o', exe, *extra])
    return exe


def build(g, backend, folder, root=ROOT, manifest=MANIFEST):
    folder.mkdir(parents=True, exist_ok=True)
    compiled = g.compile_pruv('rs', str(root), str(folder), backend, ['--manifest', str(manifest)], wall=120)
    if compiled['rc']:
        return None, compiled
    extra = []
    if compiled['ll']:
        extra, error = g.build_llvm_objects(compiled['ll'], 'id3art', str(folder))
        if error:
            raise RuntimeError(error)
    return link(g, folder, sol=compiled['rs'], extra=extra), None


def compare(exe, cases, expected, lanes):
    actual = checked([exe, 'cases', PAYLOAD]).stdout.splitlines()
    if len(actual) != len(expected):
        raise RuntimeError('harness returned a different number of answers from cases')
    diff = []
    for index, (case, want, line) in enumerate(zip(cases, expected, actual)):
        outputs = line.split('\t')
        if len(outputs) != (1 if lanes == (0,) else 2):
            raise RuntimeError(f'malformed harness row {index}')
        for lane in lanes:
            if outputs[lane] != want:
                diff.append((index, ('hand', 'Pruv')[lane], case[:90], want[:120], outputs[lane][:120]))
    return diff


def mutated(path, before, after):
    code = path.read_text()
    if code.count(before) != 1:
        raise RuntimeError(f'{path}: expected a unique mutation site for {before!r}')
    return code.replace(before, after)


def mutants(g, cases, expected, pruv):
    hand_killed = pruv_killed = 0
    for name, before, after in MUTANTS:
        folder = WORK / 'mutants' / name
        folder.mkdir(parents=True, exist_ok=True)
        hand = folder / HAND.name
        hand.write_text(mutated(HAND, before, after))
        diff = compare(link(g, folder, hand), cases, expected, (0,))
        hand_killed += bool(diff)
        print(f'mutant {name}, hand: {len(diff)} distinguishing cases', flush=True)
        if not pruv:
            continue
        root, manifest = folder / ROOT.name, folder / MANIFEST.name
        root.write_text(mutated(ROOT, before, after))
        manifest.write_bytes(MANIFEST.read_bytes())
        exe, rejection = build(g, 'rust', folder, root, manifest)
        if rejection:
            errors = rejection['errors']
            if not errors or any(error.get('stage') != 'verify' for error in errors):
                raise RuntimeError(f'mutant {name}: unexpected compiler failure {rejection}')
            pruv_killed += 1
            print(f'mutant {name}, Pruv: killed by verification', flush=True)
        else:
            diff = compare(exe, cases, expected, (1,))
            pruv_killed += bool(diff)
            print(f'mutant {name}, Pruv: {len(diff)} distinguishing cases', flush=True)
    print(f'Hand mutants: {hand_killed}/{len(MUTANTS)} killed', flush=True)
    if pruv:
        print(f'Pruv mutants: {pruv_killed}/{len(MUTANTS)} killed', flush=True)
    else:
        print('Pruv mutants: unmeasured (base rs/rust build unavailable)', flush=True)
    return hand_killed != len(MUTANTS) or (pruv and pruv_killed != len(MUTANTS))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--lair-copy', type=Path)
    parser.add_argument('--seed', type=int, default=1)
    parser.add_argument('--random', type=int, default=3000)
    parser.add_argument('--perf', action='store_true', help='also measure the four smoke cells')
    parser.add_argument('--rounds', type=int, default=7)
    args = parser.parse_args()
    if args.random < 0 or args.rounds < 1:
        parser.error('--random must be nonnegative and --rounds must be positive')
    WORK.mkdir(exist_ok=True)
    os.environ['TMPDIR'] = str(WORK)
    spec = importlib.util.spec_from_file_location('l3_common', HERE.parent / 'supervisor/common.py')
    common = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(common)
    g, _ = common.configure(WORK)
    print(f'Host: {os.uname().sysname} {os.uname().machine}; compiler: {g.COMPILERS["rs"][0]}', flush=True)
    check_structure()
    cases, expected = judge(args)
    folder = WORK / 'hand'
    folder.mkdir(exist_ok=True)
    diff = compare(link(g, folder), cases, expected, (0,))
    print(f'hand/TS: {len(cases)} cases, {len(diff)} unexplained differences', flush=True)
    for row in diff[:8]:
        print('  DIFF', row, flush=True)
    failed = bool(diff)
    rust_ready = False
    for _, backend in common.PAIRS:
        try:
            exe, rejection = build(g, backend, WORK / f'rs_{backend}')
            if rejection:
                raise RuntimeError(rejection['errors'] or rejection['stderr'])
            rust_ready |= backend == 'rust'
            diff = compare(exe, cases, expected, (0, 1))
            print(f'rs/{backend}: {len(cases)} cases per lane, {len(diff)} unexplained differences', flush=True)
            for row in diff[:8]:
                print('  DIFF', row, flush=True)
            failed |= bool(diff)
            if args.perf:
                print(f'rs/{backend} smoke, median of {args.rounds} paired rounds', flush=True)
                print(checked([exe, 'perf', str(args.rounds)]).stdout, end='', flush=True)
        except RuntimeError as error:
            failed = True
            print(f'rs/{backend}: {error}', flush=True)
            if args.perf:
                print(f'rs/{backend} smoke: unmeasured', flush=True)
    failed |= mutants(g, cases, expected, rust_ready)
    return int(failed)


if __name__ == '__main__':
    sys.exit(main())
