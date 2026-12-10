#!/usr/bin/env python3
"""Verify and compare the LMAP-GU video duration kernels."""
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
ROOT = HERE / 'root.pruv'
HAND = HERE / 'hand/videodur.rs'
MANIFEST = HERE / 'pruv.json'
PAYLOAD = WORK / 'cases.txt'
LAIR = Path(os.environ.get('LAIR_REPO', str(Path.home() / 'Projects/lair')))
LAIR_COMMIT = '7ef7449c'
SOURCE = 'src/backend/video-duration.ts'

MUTANTS = [
    ('drive_prefix', 'if 97 <= drive && drive <= 122 { start = 2; }',
     'if 97 <= drive && drive <= 122 { start = 0; }'),
    ('hidden_name', 'if end - start < 5', 'if end - start < 4'),
    ('zero_size', 'size = end - position;', 'size = 8;'),
    ('reject_exact_fit', 'size > end - position {', 'size >= end - position {'),
    ('wide_limit', 'if high > 2097151 { return none; }', 'if high >= 2097151 { return none; }'),
    ('v0_sentinel', 'duration == 4294967295', 'duration == 4294967294'),
    ('round_half_down', '(scaled % timescale) * 2 >= timescale', '(scaled % timescale) * 2 > timescale'),
    ('large_moov', 'size > moov_max() ||', 'size >= moov_max() ||'),
    ('top_limit', '&& end < file_size {', '&& count < 62 && end < file_size {'),
    ('child_limit', '&& next < end {', '&& count < 62 && next < end {'),
    ('body_limit', 'extra: min(mvhd_bytes(), size - header)', 'extra: min(31, size - header)'),
]


def command(argv, timeout=120):
    result = subprocess.run(argv, check=False, capture_output=True, text=True, timeout=timeout, cwd=HERE)
    if result.returncode:
        raise RuntimeError(f'{argv}: exit {result.returncode}\n{result.stdout}{result.stderr}')
    return result


def check_structure():
    # Compare the full implementation after undoing the syntax-only port changes.
    pruv = re.sub(r'^[ \t]*(?:requires|ensures|invariant|decreases|&&) .*\n', '', ROOT.read_text(), flags=re.M)
    rust = re.sub(r'^#\[derive\(Clone, Copy\)\]\n', '', HAND.read_text(), flags=re.M)
    rust = re.sub(r'^    pub ', '    ', rust, flags=re.M)
    rust = rust.replace('&[u8]', '[u8]').replace('&str', 'str').replace('usize', 'i64')
    rust = rust.replace('.as_bytes()', '').replace(' as i64', '')
    rust = re.sub(r'\b(\w+)\.len\(\)', r'len(\1)', rust)
    tokens = r'\w+|[^\w\s]'
    if re.findall(tokens, rust) != re.findall(tokens, pruv):
        raise RuntimeError('hand/Pruv implementation structure differs')
    print('Structure diff: 0 (implementation tokens after syntax normalization)', flush=True)


def oracle_source(lair_copy):
    if lair_copy:
        return (lair_copy / SOURCE).resolve()
    path = WORK / Path(SOURCE).name
    path.write_bytes(subprocess.run(['git', '-C', str(LAIR), 'show', f'{LAIR_COMMIT}:{SOURCE}'],
                                    check=True, capture_output=True, timeout=60).stdout)
    return path


def judged_cases(args):
    source = oracle_source(args.lair_copy)
    result = command(['node', HERE / 'judge.mjs', source, WORK / 'oracle.ts', PAYLOAD,
                      str(args.seed), str(args.random)])
    print(result.stderr.strip(), flush=True)
    cases = PAYLOAD.read_text().splitlines()
    expected = result.stdout.splitlines()
    if len(cases) != len(expected):
        raise RuntimeError('judge returned the wrong number of answers')
    return cases, expected


def build(g, backend, output, root=ROOT, manifest=MANIFEST):
    output.mkdir(parents=True, exist_ok=True)
    result = g.compile_pruv('rs', str(root), str(output), backend, ['--manifest', str(manifest)], wall=60)
    if result['rc']:
        return None, result
    extra = []
    if result['ll']:
        extra, error = g.build_llvm_objects(result['ll'], 'videodur', str(output))
        if error:
            raise RuntimeError(error)
    harness = output / 'main.rs'
    harness.write_text((HERE / 'harness.rs').read_text().replace('@SOL@', result['rs']).replace('@HAND@', str(HAND)))
    runner = output / 'runner'
    command([g.RUSTC, '-O', '--edition', '2021', harness, '-o', runner, *extra])
    return runner, None


def compare(runner, cases, expected, lanes=(0, 1)):
    actual = command([runner, 'cases', PAYLOAD]).stdout.splitlines()
    if len(actual) != len(cases):
        raise RuntimeError('harness returned the wrong number of answers')
    differences = []
    for case, want, row in zip(cases, expected, actual):
        values = row.split('\t')
        if len(values) != 2:
            raise RuntimeError(f'malformed harness row {row!r}')
        for lane in lanes:
            if values[lane] != want:
                differences.append((['hand', 'pruv'][lane], case[:120], want, values[lane]))
    return differences


def run_mutants(g, cases, expected):
    text = ROOT.read_text()
    survivors = 0
    for name, old, new in MUTANTS:
        if text.count(old) != 1:
            raise RuntimeError(f'mutant {name}: expected one mutation site')
        folder = WORK / 'mutants' / name
        folder.mkdir(parents=True, exist_ok=True)
        root, manifest = folder / ROOT.name, folder / MANIFEST.name
        root.write_text(text.replace(old, new))
        manifest.write_bytes(MANIFEST.read_bytes())
        runner, rejection = build(g, 'rust', folder, root, manifest)
        if rejection:
            errors = rejection['errors']
            if not errors or any(error.get('stage') != 'verify' for error in errors):
                raise RuntimeError(f'mutant {name}: unexpected compiler failure {rejection}')
            print(f"mutant {name}: killed by verification ({', '.join(e['code'] for e in errors)})", flush=True)
            continue
        differences = compare(runner, cases, expected, lanes=(1,))
        survivors += not differences
        outcome = f'killed by {len(differences)} case(s)' if differences else 'SURVIVED'
        print(f'mutant {name}: {outcome}', flush=True)
    print(f'Mutants: {len(MUTANTS) - survivors}/{len(MUTANTS)} killed', flush=True)
    return bool(survivors)


def main():
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument('--only', choices=['cases', 'mutants', 'perf'])
    ap.add_argument('--lair-copy', type=Path, help='directory containing src/backend/video-duration.ts at 7ef7449c')
    ap.add_argument('--seed', type=int, default=1)
    ap.add_argument('--random', type=int, default=3000)
    ap.add_argument('--rounds', type=int, default=11)
    args = ap.parse_args()
    if args.random < 0 or args.rounds < 1:
        ap.error('--random must be nonnegative and --rounds must be positive')
    WORK.mkdir(exist_ok=True)
    os.environ['TMPDIR'] = str(WORK)
    spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
    common = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(common)
    g, _ = common.configure(WORK)
    check_structure()
    if args.only != 'perf':
        cases, expected = judged_cases(args)
    failed = False
    if args.only != 'mutants':
        for _, backend in common.PAIRS:
            try:
                runner, rejection = build(g, backend, WORK / f'rs_{backend}')
                if rejection:
                    raise RuntimeError(rejection['errors'] or rejection['stderr'])
                if args.only != 'perf':
                    differences = compare(runner, cases, expected)
                    counts = dict(Counter(case[0] for case in cases))
                    print(f'rs/{backend}: {len(cases)} cases {counts}, {len(differences)} unexplained differences')
                    for diff in differences[:8]:
                        print('  DIFF', diff)
                    failed |= bool(differences)
                if args.only != 'cases':
                    print(f'rs/{backend} perf, median of {args.rounds} rounds, 1,000,000 calls per round')
                    print(command([runner, 'perf', str(args.rounds)]).stdout, end='')
            except RuntimeError as error:
                print(f'rs/{backend}: {error}', file=sys.stderr)
                failed = True
    if args.only in (None, 'mutants'):
        failed |= run_mutants(g, cases, expected)
    return int(failed)


if __name__ == '__main__':
    sys.exit(main())
