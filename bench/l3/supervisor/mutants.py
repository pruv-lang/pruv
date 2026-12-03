#!/usr/bin/env python3
"""L3-2 Q mutants: single replacements in supervise.pruv, run against the A3 fixtures on rs/rust.

Each mutant is classified as rejected (verification or compilation fails), detected (a fixture differs or the run
fails) or SURVIVED. Writes results/mutants.json.
"""
import json
import os
import shutil
import subprocess
import sys

sys.dont_write_bytecode = True
import common  # noqa: E402
import test_a3  # noqa: E402

HERE = common.HERE
WORK = HERE / 'work' / 'mut'

MUTANTS = [
    ('stopped swapped', '                tag = 2;\n                p[4] = 1;', '                tag = 2;\n                p[4] = 2;'),
    # Built under the test-only end_defer hook (R-6n-2a, gap SD26-END): the first empty read of each stream after the
    # end event does not publish its end, so a loop that stops pumping at kind 3 never sees EOF.
    ('no draining after end', 'if ek == 3 { draining = true; }', 'if ek == 3 { draining = false; }', 'end_defer'),
    ('no drain on stop', 'let mut more: bool = true;', 'let mut more: bool = false;'),
    ('signal status dropped', 'if x >= -2147483648 && x <= 2147483647 {', 'if x >= 0 && x <= 2147483647 {'),
    ('spawn failure as exit', '    p[1] = 2;\n    p[2] = code;', '    p[1] = 1;\n    p[2] = code;'),
    ('reaped not set', '    p[5] = 1;\n  }\n  return move m;', '    p[5] = 0;\n  }\n  return move m;'),
    ('stream 2 dropped', 'f = take(move f, inout p, file_limit, inout tl, 1, subview(b2, 0, n2));', ''),
    ('stream index swapped', 'inout tl, 0, subview(b1, 0, n1));', 'inout tl, 1, subview(b1, 0, n1));'),
    ('file_open dropped', 'if file_writable(f) { p[8] = 1; }', 'if file_writable(f) { p[8] = 0; }'),
    ('stdin kept open', 'let child: Process = proc_close_stdin(move p0);\n  if !proc_ok(child) {',
     'let child: Process = move p0;\n  if !proc_ok(child) {'),
    ('slot check dropped', 'if s < 0 || s >= ev_cap(l) { return 0; }', ''),
]


def main():
    cases = []
    test_a3.run_lines = lambda name, root, harness, c, **kw: cases.extend(c) or 0
    test_a3.main()
    payload = ''.join(line + '\n' for _, line, _ in cases)
    g2, run = common.configure(WORK)
    src = (HERE / 'supervise.pruv').read_text()
    rows = []
    # Baseline per async hook: the unmutated source must pass every fixture under the hook, else a detection means nothing.
    hooks = sorted({m[3] for m in MUTANTS if len(m) > 3})
    for name, old, new, *hook in [(f'baseline {h}', '', '', h) for h in hooks] + MUTANTS:
        hook = hook[0] if hook else None
        assert not old or src.count(old) == 1, name
        d = WORK / name.replace(' ', '_')
        shutil.rmtree(d, ignore_errors=True)
        d.mkdir(parents=True)
        for m in ('capfile',):  # tail and args come from the shared packages (--manifest)
            shutil.copy(HERE / f'{m}.pruv', d / f'{m}.pruv')
        (d / 'supervise.pruv').write_text(src.replace(old, new) if old else src)
        common.copy_manifest(HERE / 'supervise.pruv', d)
        if hook:
            os.environ['PRUV_ASYNC_TEST_HOOK'] = hook  # compile-time hook (tests/run_all.py "async_hook")
        try:
            exe = common.build(g2, run, 'rs', 'rust', d / 'supervise.pruv', d / 'build', test_a3.HARNESS, 'mut',
                               common.manifest_flags(d / 'supervise.pruv'))
        except Exception as exc:
            os.environ.pop('PRUV_ASYNC_TEST_HOOK', None)
            rows.append(dict(mutant=name, result='rejected', detail=str(exc)[:300]))
            print(f'{name}: rejected', flush=True)
            continue
        os.environ.pop('PRUV_ASYNC_TEST_HOOK', None)
        try:
            r = subprocess.run([str(exe)], input=payload, capture_output=True, text=True, timeout=180)
            got = r.stdout.splitlines()
            bad = [lab for (lab, _, w), g in zip(cases, got) if w != g]
            if r.returncode != 0 or len(got) != len(cases):
                bad.append(f'rc={r.returncode} lines={len(got)}')
        except subprocess.TimeoutExpired:
            bad = ['timeout']
        if not old:
            result = 'baseline FAIL' if bad else 'baseline ok'
        else:
            result = 'detected' if bad else 'SURVIVED'
        rows.append(dict(mutant=name, result=result, detail=', '.join(bad)[:300]))
        print(f'{name}: {result} {bad[:5]}', flush=True)
    (HERE / 'results').mkdir(exist_ok=True)
    (HERE / 'results' / 'mutants.json').write_text(json.dumps(rows, indent=1, ensure_ascii=False) + '\n')
    return 0


if __name__ == '__main__':
    sys.exit(main())
