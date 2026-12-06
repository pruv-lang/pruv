"""LMAP-OL cases, mutants and perf for the rs/rust and rs/llvm back ends."""
import argparse
from collections import Counter
import importlib.util
import json
from pathlib import Path
import re
import subprocess
import sys

sys.dont_write_bytecode = True
HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
ROOT = HERE / 'root.pruv'
MANIFEST = HERE / 'pruv.json'
HAND = HERE / 'hand/keyvalid.rs'
JUDGE = HERE / 'judge.mjs'


def gen_cases(seed=1, count=320, dest=WORK / 'cases.json'):
    dest.parent.mkdir(parents=True, exist_ok=True)
    subprocess.run(['node', str(JUDGE), '--generate', str(dest), str(seed), str(count)], check=True)
    return json.loads(dest.read_text(encoding='utf-8'))['cases']


def judged_cases(seed, count, lair_copy):
    raw = gen_cases(seed, count)
    harness = WORK / 'cases.txt'
    result = subprocess.run(
        ['node', str(JUDGE), str(lair_copy), str(WORK / 'cases.json'), str(harness)],
        check=True, stdout=subprocess.PIPE, text=True,
    )
    expect = [tuple(row.split('\t')) for row in result.stdout.splitlines()]
    cases = harness.read_text(encoding='utf-8').splitlines()
    if not (len(expect) == len(cases) == len(raw)):
        raise ValueError(f'row count mismatch: raw={len(raw)}, harness={len(cases)}, judge={len(expect)}')
    for index, row in enumerate(expect, 1):
        if len(row) != 3 or row[0] != row[1] or row[2] != '-':
            raise ValueError(f'judge row {index}: {row}')
    return cases, expect


def manifest(root):
    root = Path(root)
    if root == ROOT:
        return MANIFEST
    m = root.parent / 'pruv.json'
    m.write_text(json.dumps({**json.loads(MANIFEST.read_text()), 'root': root.name}))
    return m


def build(driver, args, backend, tag, root=None):
    root = root or ROOT
    out = WORK / tag
    out.mkdir(exist_ok=True)
    flags = ['--manifest', str(manifest(root))] + (['--no-verify'] if args.no_verify else [])
    sol = driver.compile_pruv('rs', str(root), str(out), backend, flags)
    if sol['rc']:
        return None, sol['errors'] or sol['stderr']
    extra = []
    if sol['ll']:
        extra, err = driver.build_llvm_objects(sol['ll'], 'keyvalid', str(out))
        if err:
            raise RuntimeError(err)
    harness = out / 'main.rs'
    harness.write_text((HERE / 'harness.rs').read_text().replace('@SOL@', sol['rs']).replace('@HAND@', str(HAND)))
    exe = out / 'runner'
    p = subprocess.run([driver.RUSTC, '-O', '--edition', '2021', str(harness), '-o', str(exe), *extra], capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-3000:])
    return exe, None


def compare(exe, cases, expect, lanes=('hand', 'pruv')):
    result = subprocess.run(
        [str(exe), 'cases', str(WORK / 'cases.txt')],
        check=True, capture_output=True, text=True, timeout=300,
    )
    rows = result.stdout.splitlines()
    if len(rows) != len(cases):
        raise ValueError(f'harness printed {len(rows)} rows for {len(cases)} cases')
    diffs = []
    for index, (case, (ts, spec, _), row) in enumerate(zip(cases, expect, rows), 1):
        hand, pruv = row.split('\t')
        for lane, got, want in [('hand', hand, ts), ('pruv', pruv, spec)]:
            if lane in lanes and got != want:
                diffs.append((lane, index, case[:100], want, got))
    return diffs


def run_cases(driver, args, cases, expect, pairs):
    failed = False
    counts = Counter(case[0] for case in cases)
    for _, backend in pairs:
        exe, err = build(driver, args, backend, f'rs_{backend}')
        if err:
            print(f'rs/{backend}: compile/verify failed: {err}')
            failed = True
            continue
        diffs = compare(exe, cases, expect)
        print(f'rs/{backend}: {len(cases)} cases {dict(counts)}, {len(diffs)} mismatches')
        for lane, index, case, want, got in diffs[:15]:
            print(f'  {lane} row {index} ({case}): expected {want}, got {got}')
        failed |= bool(diffs)
    return failed


# Each edit targets a branch or constant reached by a fixed fixture.
MUTANTS = [
    ('provider_constant', 'return 4096;', 'return 4097;'),
    ('participant_min_constant', 'return 20;', 'return 19;'),
    ('participant_max_constant', 'return 400;', 'return 401;'),
    ('status_linux', 'else if linux && basic_text {', 'else if basic_text {'),
    ('provider_limit', 'if u > 4096 {', 'if u > 4097 {'),
    ('participant_limit', 'if u > 400 {', 'if u > 401 {'),
    ('participant_min', 'if u < 20 {', 'if u < 19 {'),
    ('space_is_control', 'if b < 32 || b == 127 {', 'if b <= 32 || b == 127 {'),
    ('drop_del', 'if b < 32 || b == 127 {', 'if b < 32 {'),
    ('c1_top', 't[i + 1] <= 159 {', 't[i + 1] <= 160 {'),
    ('paragraph_separator', 't[i + 2] == 169)', 't[i + 2] == 170)'),
    ('astral_units', 'if b >= 240 {', 'if b >= 241 {'),
    ('account_hex', 'return (b >= 48 && b <= 57) || (b >= 97 && b <= 102);',
     'return (b >= 48 && b <= 57) || (b >= 97 && b <= 103);'),
    ('uuid_dash', 'i == 13 || i == 18', 'i == 14 || i == 18'),
    ('slot_separator', 't[36] != 58 {', 't[36] != 59 {'),
    ('person_offset', 'while i < n && t[i] != 58', 'while i < n && t[i] != 59'),
]


def run_mutants(driver, args, cases, expect):
    src = ROOT.read_text()
    results = []
    for name, old, new in MUTANTS[args.mutants]:
        if src.count(old) != 1:
            raise ValueError(f'{name}: expected exactly one replacement site')
        root = WORK / 'mutants' / name / 'root.pruv'
        root.parent.mkdir(parents=True, exist_ok=True)
        root.write_text(src.replace(old, new))
        exe, err = build(driver, args, 'rust', f'mut_{name}', root)
        if err:
            status = 'killed (compile/verify rejected)'
        else:
            diffs = compare(exe, cases, expect, lanes=('pruv',))
            status = f'killed ({len(diffs)} cases)' if diffs else 'survived'
        results.append({'mutant': name, 'status': status})
        print(f'mutant {name}: {status}', flush=True)
    (WORK / 'mutants.json').write_text(json.dumps(results, indent=2) + '\n')
    return any(row['status'] == 'survived' for row in results)


def run_perf(driver, args, pairs):
    failed = False
    for _, backend in pairs:
        exe, err = build(driver, args, backend, f'rs_{backend}')
        if err:
            print(f'rs/{backend}: compile/verify failed: {err}')
            failed = True
            continue
        for cell in args.cells.split(','):
            result = subprocess.run(
                [str(exe), 'perf', str(args.rounds), cell],
                check=True, capture_output=True, text=True, timeout=1800,
            )
            rows = {row['lane']: row for row in map(json.loads, result.stdout.splitlines())}
            hand, pruv = rows['keyvalid_hand'], rows['keyvalid_pruv']
            if hand['check'] != pruv['check']:
                raise ValueError(f'rs/{backend} {cell}: check sums differ')
            ratio = pruv['median_ns'] / max(hand['median_ns'], 1)
            smoke = ' (LMAPJE-P1 family, smoke only)' if cell == 'L' else ''
            print(f"rs/{backend} {cell}{smoke}: median ns hand={hand['median_ns']} "
                  f"pruv={pruv['median_ns']} ratio={ratio:.3f} "
                  f"allocs/round hand={hand['allocs_per_round']} pruv={pruv['allocs_per_round']}")
    return failed


def check_structure():
    pattern = re.compile(r'^\s*(?:pub\s+)?fn\s+(\w+)', re.M)
    pruv, hand = (pattern.findall(file.read_text()) for file in (ROOT, HAND))
    msg = 'same names in the same order' if pruv == hand else f'{pruv} != {hand}'
    print(f'structure: {len(pruv)} Pruv and {len(hand)} hand functions, {msg}')
    return pruv != hand


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--only', choices=['cases', 'mutants', 'perf'])
    parser.add_argument('--seed', type=int, default=1)
    parser.add_argument('--random', type=int, default=320, help='random cases per cleaner')
    parser.add_argument('--rounds', type=int, default=11)
    parser.add_argument('--cells', default='S,M,L')
    parser.add_argument('--lair-copy', type=Path, default=HERE / 'lair-copy')
    parser.add_argument('--no-verify', action='store_true')
    parser.add_argument('--mutants', default=':', help='slice a:b of MUTANTS')
    args = parser.parse_args()
    if args.random < 0 or args.rounds <= 0 or any(cell not in {'S', 'M', 'L'} for cell in args.cells.split(',')):
        parser.error('expected nonnegative --random, positive --rounds and cells from S,M,L')
    try:
        start, stop = args.mutants.split(':')
        args.mutants = slice(int(start) if start else None, int(stop) if stop else None)
    except ValueError:
        parser.error('--mutants must be a slice a:b')

    failed = check_structure()
    spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
    common = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(common)
    driver, _ = common.configure(WORK)
    if args.only in (None, 'cases', 'mutants'):
        cases, expect = judged_cases(args.seed, args.random, args.lair_copy)
        if args.only in (None, 'cases'):
            failed |= run_cases(driver, args, cases, expect, common.PAIRS)
        if args.only in (None, 'mutants'):
            failed |= run_mutants(driver, args, cases, expect)
    if args.only in (None, 'perf'):
        failed |= run_perf(driver, args, common.PAIRS)
    return int(failed)


if __name__ == '__main__':
    sys.exit(main())
