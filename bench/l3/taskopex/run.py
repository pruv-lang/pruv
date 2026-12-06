# Compiler correctness review of a proof-checked programming language (wrong results, missing tests, spec mismatch). No security work.
"""LMAP-ON cases, mutants and perf for the rs/rust and rs/llvm back ends."""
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
HAND = HERE / 'hand/taskopex.rs'
JUDGE = HERE / 'judge.mjs'


def gen_cases(seed=1, count=2400, dest=WORK / 'cases.json'):
    dest.parent.mkdir(parents=True, exist_ok=True)
    subprocess.run(['node', str(JUDGE), '--generate', str(dest), str(seed), str(count)], check=True)
    return json.loads(dest.read_text(encoding='utf-8'))['cases']


def judged_cases(seed, count, lair_copy):
    raw = gen_cases(seed, count)
    harness = WORK / 'cases.txt'
    command = ['node', str(JUDGE)]
    if lair_copy is not None:
        command.extend(['--lair-copy', str(lair_copy)])
    result = subprocess.run(
        [*command, str(WORK / 'cases.json'), str(harness)],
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
        extra, err = driver.build_llvm_objects(sol['ll'], 'taskopex', str(out))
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
    counts = Counter(case.split()[0] for case in cases)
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


# Match executable branches exactly once, leaving the proof clauses intact.
MUTANTS = [
    ('mutates_drop_clear_site_data',
     "return op == 1 || op == 2 || op == 3 || op == 4 || op == 7 || op == 8 || op == 14;",
     "return op == 1 || op == 2 || op == 3 || op == 4 || op == 7 || op == 8;"),
    ('mutates_add_wait',
     "|| op == 14;",
     "|| op == 14 || op == 9;"),
    ('native_drop_hotkey',
     "return op == 10 || op == 11 || op == 12;",
     "return op == 10 || op == 11;"),
    ('mutating_drop_expression',
     "return op_mutates(op) || (op == 9 && has_expression);",
     "return op_mutates(op);"),
    ('wait_default_60000',
     "return 65000;",
     "return 60000;"),
    ('wait_explicit_drop_grace',
     "return timeout_ms + 5000;",
     "return timeout_ms;"),
    ('goto_30000',
     "if op == 4 || op == 6 {",
     "if op == 6 {"),
    ('handoff_show_30000',
     "if op == 4 || op == 6 {",
     "if op == 4 {"),
    ('timer_drop_grace',
     "return op_ms(op, has_timeout, timeout_ms) + 5000;",
     "return op_ms(op, has_timeout, timeout_ms);"),
    ('call_swap_refusals',
     "if !has_sender {\n        return 1;\n    }\n    if aborted {\n        return 2;\n    }",
     "if !has_sender {\n        return 2;\n    }\n    if aborted {\n        return 1;\n    }"),
    ('cancel_ignore_posted',
     "if mutating && posted {",
     "if mutating {"),
    ('abort_invert',
     "if mutating {\n        return 3;",
     "if !mutating {\n        return 3;"),
    ('timeout_always_unknown',
     "if mutating {\n        return 2;\n    }\n    return 0;",
     "return 2;"),
    ('receive_unknown_false',
     "if kind == 1 {\n        return 0;\n    }\n    return 2;",
     "if kind == 1 {\n        return 0;\n    }\n    return 0;"),
    ('op_held_before_not_found',
     "if !has_target && !op_native(op) {\n        return 2;\n    }\n    if held {\n        return 3;\n    }",
     "if held {\n        return 3;\n    }\n    if !has_target && !op_native(op) {\n        return 2;\n    }"),
]


def run_mutants(driver, args, cases, expect):
    src = ROOT.read_text()
    results = []
    for name, old, _ in MUTANTS:
        assert src.count(old) == 1, f'{name}: expected exactly one replacement site'
    for name, old, new in MUTANTS[args.mutants]:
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
            hand, pruv = rows['taskopex_hand'], rows['taskopex_pruv']
            if hand['check'] != pruv['check']:
                raise ValueError(f'rs/{backend} {cell}: check sums differ')
            ratio = pruv['median_ns'] / max(hand['median_ns'], 1)
            smoke = ' (LMAPJE-P1 family, smoke only)' if cell in {'S', 'R'} else ''
            print(f"rs/{backend} {cell}{smoke}: median ns hand={hand['median_ns']} "
                  f"pruv={pruv['median_ns']} ratio={ratio:.3f} "
                  f"allocs/round hand={hand['allocs_per_round']} pruv={pruv['allocs_per_round']}")
    return failed


def check_structure():
    pattern = re.compile(r'^pub\s+fn\s+(\w+)', re.M)
    pruv, hand = (pattern.findall(file.read_text()) for file in (ROOT, HAND))
    msg = 'same names in the same order' if pruv == hand else f'{pruv} != {hand}'
    print(f'structure: {len(pruv)} Pruv and {len(hand)} hand functions, {msg}')
    return len(pruv) != 12 or pruv != hand


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--only', choices=['cases', 'mutants', 'perf'])
    parser.add_argument('--seed', type=int, default=1)
    parser.add_argument('--random', type=int, default=2400, help='total seeded cases in addition to the fixed sweep')
    parser.add_argument('--rounds', type=int, default=11)
    parser.add_argument('--cells', default='S,R,M')
    parser.add_argument('--lair-copy', type=Path, help='Lair source copy, otherwise use pinned git show')
    parser.add_argument('--no-verify', action='store_true')
    parser.add_argument('--mutants', default=':', help='slice a:b of MUTANTS')
    args = parser.parse_args()
    if args.random < 0 or args.rounds <= 0 or any(cell not in {'S', 'R', 'M'} for cell in args.cells.split(',')):
        parser.error('expected nonnegative --random, positive --rounds and cells from S,R,M')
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
