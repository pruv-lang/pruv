#!/usr/bin/env python3
"""Compare the DER TLV kernels to Lair and optionally run smoke timings."""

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
WORK = HERE / 'target'
HAND = HERE / 'hand/dertlv.rs'
ROOT = HERE / 'root.pruv'
MANIFEST = HERE / 'pruv.json'
PAYLOAD = WORK / 'cases.txt'
SOURCE = 'src/desktop/browser/import/firefox-nss.ts'

MUTANTS = [
    ('reject_exact_header', 'end - off < 2 {', 'end - off <= 2 {'),
    ('reject_four_length_bytes', 'n > 4 ||', 'n > 3 ||'),
    ('ignore_parent_end', 'read_tlv_in(buf, off, end)?', 'read_tlv(buf, off)?'),
    ('reverse_tag_match', 'got != tag {', 'got == tag {'),
    ('drop_oid_low_bit', 'b & 127', 'b & 126'),
    ('reject_safe_integer', 'v > 35184372088831 {', 'v >= 35184372088831 {'),
]


def checked(argv, timeout=180):
    result = subprocess.run(argv, cwd=HERE, text=True, capture_output=True, timeout=timeout)
    if result.returncode:
        raise RuntimeError(f'{argv}: exit {result.returncode}\n{result.stdout}{result.stderr}')
    return result


def check_structure():
    # Normalize types, proof annotations and equivalent Rust/Pruv builder syntax.
    pruv = re.sub(r'^\s*(?:requires|ensures|invariant|decreases) [^\n]*\n',
                  '\n', ROOT.read_text(), flags=re.M)
    pruv = re.sub(r'\blet (mut )?(\w+): (?:i64|Tlv|Vec<i64>|String) =', r'let \1\2 =', pruv)
    pruv = pruv.replace(' ! alloc', '').replace('move ', '')
    pruv = re.sub(r'\breturn (?!Err\b|[01];|-1;)([^;\n]+);(?=\n})', r'\1', pruv)
    pruv = re.sub(r'(?<=\n    )return 0;(?=\n})', '0', pruv)
    pruv = pruv.replace('vec_new::<i64>()', 'Vec::new()')
    pruv = re.sub(r'(\w+) = vec_push::<i64>\(\1, ([^;]+)\);', r'\1.push(\2);', pruv)
    pruv = pruv.replace('string_with_capacity(0)', 'String::new()')
    pruv = re.sub(r'out = string_push_int\(out, ([^;]+)\);', r'write!(&mut out, "{}", \1).unwrap();', pruv)
    pruv = pruv.replace('out = string_push_char(out, 46);', "out.push('.');")
    pruv = pruv.replace('tag: tag,', 'tag,').replace('(pos + length)', 'pos + length').replace('(b & 127)', 'b & 127')

    rust = re.sub(r'^use std::fmt::Write;\n|^#\[derive\(Clone, Copy\)\]\n', '', HAND.read_text(), flags=re.M)
    rust = re.sub(r'^    pub ', '    ', rust, flags=re.M)
    rust = re.sub(r'(?<=: )u8\b|\busize\b', 'i64', rust).replace('&[u8]', '[u8]')
    cast = r'((?:buf\[[^\]]+\])|(?:t\.tag)|(?:b & 127)|b)'
    rust = re.sub(r'(?:i64::from)\(' + cast + r'\)', r'\1', rust)
    rust = re.sub(r' as i64\b', '', rust)
    rust = rust.replace('buf.len()', 'len(buf)')
    rust = re.sub(r'(\w+) \+= ', r'\1 = \1 + ', rust)
    tokens = r'\w+|[^\w\s]'
    a, b = re.findall(tokens, rust), re.findall(tokens, pruv)
    if a != b:
        mismatch = next((i for i, pair in enumerate(zip(a, b)) if pair[0] != pair[1]), min(len(a), len(b)))
        raise RuntimeError(f'structure differs near token {mismatch}: {a[mismatch:mismatch+12]} / {b[mismatch:mismatch+12]}')
    print('Structure diff: 0 (normalized implementation tokens)', flush=True)


def judge(args):
    src = (args.lair_copy / SOURCE).resolve()
    node = os.environ.get('NODE', '/opt/homebrew/bin/node' if Path('/opt/homebrew/bin/node').exists() else 'node')
    result = checked([node, HERE / 'judge.mjs', src, WORK / 'oracle.ts', PAYLOAD,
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


def build(g, backend, folder, root=ROOT, manifest=MANIFEST, runtime_only=False):
    folder.mkdir(parents=True, exist_ok=True)
    flags = ['--manifest', str(manifest)]
    if runtime_only:
        flags.append('--no-verify')
    compiled = g.compile_pruv('rs', str(root), str(folder), backend, flags, wall=120)
    if compiled['rc']:
        return None, compiled
    extra = []
    if compiled['ll']:
        extra, error = g.build_llvm_objects(compiled['ll'], 'dertlv', str(folder))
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


def mutants(g, cases, expected, pruv, runtime_only):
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
        exe, rejection = build(g, 'rust', folder, root, manifest, runtime_only)
        if rejection:
            errors = rejection['errors']
            if runtime_only or not errors or any(error.get('stage') != 'verify' for error in errors):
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
    parser.add_argument('--lair-copy', type=Path, required=True)
    parser.add_argument('--runtime-only', action='store_true', help='diagnostic comparison without proof verification')
    parser.add_argument('--seed', type=int, default=1)
    parser.add_argument('--random', type=int, default=3000)
    parser.add_argument('--perf', action='store_true', help='also measure the three smoke cells')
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
    g.RUSTC = os.environ.get('RUSTC', g.RUSTC)
    if args.runtime_only:
        print('Runtime-only diagnostics: verification disabled', flush=True)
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
            exe, rejection = build(g, backend, WORK / f'rs_{backend}', runtime_only=args.runtime_only)
            if rejection:
                errors = rejection['errors']
                raise RuntimeError('compile failed\n' + '\n'.join(f"  line {e.get('line')}: {e.get('message', e)}" for e in errors)
                                   if errors else rejection['stderr'])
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
    failed |= mutants(g, cases, expected, rust_ready, args.runtime_only)
    return int(failed)


if __name__ == '__main__':
    sys.exit(main())
