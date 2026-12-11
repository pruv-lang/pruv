"""Pinned worker limit and account cases, mutants and performance on both backends."""
import argparse
from collections import Counter
import importlib.util
import json
import os
from pathlib import Path
import re
import statistics
import subprocess
import sys

sys.dont_write_bytecode = True
HERE = Path(__file__).resolve().parent
WORK = Path(os.environ.get('WORKERLIMIT_WORK', HERE / 'work')).resolve()
ROOT = HERE / 'root.pruv'
MANIFEST = HERE / 'pruv.json'
HAND = HERE / 'hand/workerlimit.rs'
JUDGE = HERE / 'judge.mjs'


def gen_cases(seed=1, count=20_000, dest=WORK / 'cases.json'):
    dest.parent.mkdir(parents=True, exist_ok=True)
    subprocess.run(['node', str(JUDGE), '--generate', str(dest), str(seed), str(count)], check=True)
    return json.loads(dest.read_text(encoding='utf-8'))['cases']


def judged_cases(seed, count, lair_copy):
    gen_cases(seed, count)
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
    if len(expect) != len(cases):
        raise ValueError(f'row count mismatch: harness={len(cases)}, judge={len(expect)}')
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


def build(driver, args, backend, tag, root=None, omit_empty_engine=False):
    root = root or ROOT
    out = WORK / tag
    out.mkdir(exist_ok=True)
    host = HERE / 'account_host.rs'
    library = WORK / 'libaccount_host.rlib'
    if not library.exists() or library.stat().st_mtime_ns < host.stat().st_mtime_ns:
        subprocess.run([driver.RUSTC, '-O', '--edition', '2021', '--crate-type', 'rlib',
                        str(host), '-o', str(library)], check=True)
    rust_extern = f'account_host={library}'
    flags = ['--manifest', str(manifest(root)), '--rust-extern', rust_extern]
    if args.no_verify:
        flags.append('--no-verify')
    sol = driver.compile_pruv('rs', str(root), str(out), backend, flags)
    if sol['rc']:
        return None, sol['errors'] or sol['stderr']
    extra = []
    if sol['ll']:
        extra, err = driver.build_llvm_objects(sol['ll'], 'workerlimit', str(out))
        if err:
            raise RuntimeError(err)
    harness = out / 'main.rs'
    harness_source = (HERE / 'harness.rs').read_text()
    if omit_empty_engine:
        # The corrupt decision supplies an empty marker; simulate the missing wire argument.
        harness_source = harness_source.replace('outcome.engine = Some(engine);',
            'if engine.is_empty() { outcome.error = Some(String::new()); } '
            'else { outcome.engine = Some(engine); }')
    harness.write_text(harness_source.replace('@SOL@', sol['rs']).replace('@HAND@', str(HAND)))
    exe = out / 'runner'
    p = subprocess.run([driver.RUSTC, '-O', '--edition', '2021', str(harness), '-o', str(exe),
                        '--extern', rust_extern, *extra], capture_output=True, text=True)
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


# Match executable branches exactly once, leaving the proof clauses intact.
MUTANTS = [
    ('retry_code', 'else if failure == 2 && cause_overloaded {',
     'else if failure == 1 && cause_overloaded {'),
    ('retry_no_cause', 'else if failure == 2 && cause_overloaded {',
     'else if failure == 2 {'),
    ('codex_text', 'if engine == 0 {', 'if engine == 2 {'),
    ('error_kind', 'if err_kind == 1 {', 'if err_kind == 2 {'),
    ('allowed_warning', 'if status != 1 ||', 'if status != 2 ||'),
    ('rejected_reset', 'if resets_at_present {', 'if !resets_at_present {'),
    ('previous_state', 'if previous_state == 1 {', 'if previous_state != 1 {'),
    ('grok_guard', 'if engine == 1 && !has_windows {', 'if engine == 1 && has_windows {'),
    ('grok_engine', 'if engine == 1 && !has_windows {', 'if engine == 2 && !has_windows {'),
    ('swap_refs', 'let pinned: bool = string_eq(main_account, account_id);',
     'let pinned: bool = !string_eq(main_account, account_id);'),
    ('blocks_first', ('            if ready.status == Status::LoginRequired {\n'
                      '                return AccountDecision::Unavailable(string_from(name), string_from("로그인이 필요합니다"), string_from("login required"));\n'
                      '            }\n'
                      '            if (use_credits && ready.credit_use && ready.blocks_with_credits)\n'
                      '                || (!(use_credits && ready.credit_use) && ready.blocks_without_credits) {\n'
                      '                return limited(name);\n'
                      '            }'),
     ('            if (use_credits && ready.credit_use && ready.blocks_with_credits)\n'
      '                || (!(use_credits && ready.credit_use) && ready.blocks_without_credits) {\n'
      '                return limited(name);\n'
      '            }\n'
      '            if ready.status == Status::LoginRequired {\n'
      '                return AccountDecision::Unavailable(string_from(name), string_from("로그인이 필요합니다"), string_from("login required"));\n'
      '            }')),
    ('credits_and', 'if ev_has != now_has || ev_unlimited != now_unlimited {',
     'if ev_has != now_has && ev_unlimited != now_unlimited {'),
    ('balance_presence', 'if ev_balance_present != now_balance_present {',
     'if ev_balance_present == now_balance_present {'),
]

ACCOUNT_MUTANTS = [
    ('missing_display_name', 'if !string_eq(ready.engine, engine) {\n                return AccountDecision::Missing(string_from(account_id), string_from(engine));',
     'if !string_eq(ready.engine, engine) {\n                return AccountDecision::Missing(string_from(ready.name), string_from(engine));'),
    ('missing_engine_label', 'None => { return AccountDecision::Missing(string_from(account_id), string_from(engine)); }',
     'None => { return AccountDecision::Missing(string_from(label), string_from(engine)); }'),
    ('omit_missing_engine', 'None => { return AccountDecision::Missing(string_from(account_id), string_from(engine)); }',
     'None => { return AccountDecision::Missing(string_from(account_id), string_from("")); }'),
    ('collapse_missing', 'None => { return AccountDecision::Missing(string_from(account_id), string_from(engine)); }',
     'None => { return limited(account_id); }'),
    ('limited_before_blocked', 'if ready.blocked {',
     ('if ready.blocked && ((use_credits && ready.credit_use && ready.blocks_with_credits)\n'
      '                || (!(use_credits && ready.credit_use) && ready.blocks_without_credits)) {\n'
      '                return limited(name);\n'
      '            }\n'
      '            if ready.blocked {')),
    ('ref_on_rejection', 'if ready.blocked {\n                return unavailable',
     'if ready.blocked {\n                let ignored: bool = lookup_account_ref(account_id, turn, false);\n                return unavailable'),
]


def run_mutants(driver, args, cases, expect):
    src = ROOT.read_text()
    results = []
    all_mutants = MUTANTS + ACCOUNT_MUTANTS
    selected = all_mutants[args.mutants]
    for backend, mutants in [('rust', selected), ('llvm', [m for m in selected if m in ACCOUNT_MUTANTS])]:
        for name, old, new in mutants:
            if src.count(old) != 1:
                raise ValueError(f'{name}: expected exactly one replacement site')
            root = WORK / f'mut_{backend}_{name}' / 'root.pruv'
            root.parent.mkdir(parents=True, exist_ok=True)
            root.write_text(src.replace(old, new))
            exe, err = build(driver, args, backend, root.parent.name, root,
                             omit_empty_engine=name == 'omit_missing_engine')
            if err:
                detail = str(err)
                proof = re.search(r'["\']stage["\']:\s*["\']verify["\'].*?["\']code["\']:\s*["\']([\w/]+)', detail)
                status = f'rejected ({proof.group(1)})' if proof else f'ERROR ({detail[:180]})'
            else:
                diffs = compare(exe, cases, expect, lanes=('pruv',))
                status = f'detected ({len(diffs)} cases, first row {diffs[0][1]})' if diffs else 'SURVIVED'
            results.append({'backend': backend, 'mutant': name, 'status': status})
            print(f'rs/{backend} mutant {name}: {status}', flush=True)
    (WORK / 'mutants.json').write_text(json.dumps(results, indent=2) + '\n')
    killed = sum(row['status'].startswith(('detected', 'rejected')) for row in results)
    print(f'mutants: {killed}/{len(results)} killed')
    return killed != len(results)


def sample(exe, lane, cell):
    command = [str(exe), 'perf', lane, cell, str(WORK / 'cases.txt')]
    with subprocess.Popen(command, stdout=subprocess.PIPE, text=True) as child:
        output = child.stdout.read()
        _, status, usage = os.wait4(child.pid, 0)
        child.returncode = os.waitstatus_to_exitcode(status)
        if child.returncode:
            raise RuntimeError(f'{lane} {cell}: sample exited {child.returncode}')
    ns, allocations, heap, rss, checksum = output.split()
    rss = int(rss) or usage.ru_maxrss * (1 if sys.platform == 'darwin' else 1024)
    return (float(ns), float(allocations), int(heap), rss), checksum


def run_perf(driver, args, pairs):
    rows = []
    for _, backend in pairs:
        exe, err = build(driver, args, backend, f'rs_{backend}')
        if err:
            raise RuntimeError(f'rs/{backend}: compile/verify failed: {err}')
        for cell in args.cells.split(','):
            samples = {'hand': [], 'pruv': []}
            checksums = set()
            for i in range(args.rounds):
                for lane in ('hand', 'pruv') if i % 2 == 0 else ('pruv', 'hand'):
                    values, checksum = sample(exe, lane, cell)
                    samples[lane].append(values)
                    checksums.add(checksum)
            if len(checksums) != 1:
                raise ValueError(f'rs/{backend} {cell}: check sums differ')
            hand, pruv = [tuple(statistics.median(column) for column in zip(*samples[lane]))
                          for lane in ('hand', 'pruv')]
            ratios = [p / h if h else (1.0 if not p else float('inf')) for h, p in zip(hand, pruv)]
            metrics = ', '.join(f'{h:g}/{p:g} {unit}' for h, p, unit in zip(
                hand, pruv, ('ns/call', 'allocs/call', 'peak heap bytes', 'max RSS bytes')))
            print(f'rs/{backend} {cell}: {metrics} hand/Pruv, ratios {", ".join(f"{r:.3f}" for r in ratios)}', flush=True)
            rows.append(dict(backend=backend, cell=cell, hand=hand, pruv=pruv, ratios=ratios, samples=samples))
    (WORK / 'perf.json').write_text(json.dumps(rows, indent=2) + '\n')
    return False


def check_structure():
    pattern = re.compile(r'^(?:pub )?fn (\w+)', re.M)
    pruv, hand = (pattern.findall(file.read_text()) for file in (ROOT, HAND))
    msg = 'same names in the same order' if pruv == hand else f'{pruv} != {hand}'
    print(f'structure: {len(pruv)} Pruv and {len(hand)} hand functions, {msg}')
    return len(pruv) != 7 or pruv != hand


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--only', choices=['cases', 'mutants', 'perf'])
    parser.add_argument('--seed', type=int, default=1)
    parser.add_argument('--random', type=int, default=20_000, help='seeded random account cases')
    parser.add_argument('--rounds', type=int, default=11)
    parser.add_argument('--cells', default='S,M,L')
    parser.add_argument('--lair-copy', type=Path, help='Lair source copy, otherwise use pinned git show')
    parser.add_argument('--no-verify', action='store_true')
    parser.add_argument('--mutants', default=':', help='slice a:b of MUTANTS')
    args = parser.parse_args()
    if args.random < 0 or args.rounds < 5 or any(cell not in {'S', 'M', 'L'} for cell in args.cells.split(',')):
        parser.error('expected nonnegative --random, --rounds >= 5 and cells from S,M,L')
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
    if args.only in (None, 'cases', 'mutants', 'perf'):
        cases, expect = judged_cases(args.seed, args.random, args.lair_copy)
        if args.only in (None, 'cases'):
            failed |= run_cases(driver, args, cases, expect, common.PAIRS)
        if args.only in (None, 'mutants'):
            failed |= run_mutants(driver, args, cases, expect)
    if not failed and args.only == 'perf':
        failed |= run_perf(driver, args, common.PAIRS)
    return int(failed)


if __name__ == '__main__':
    sys.exit(main())
