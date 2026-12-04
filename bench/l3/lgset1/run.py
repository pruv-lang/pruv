"""LG-SET-1 bench runner: compile root.pruv on rs/rust and rs/llvm, link the harness with hand/lgset1.rs and time the
cells (set_dedupe_i64, set_dedupe_str, keyword_table) with alternating hand / Pruv rounds.
usage: run.py [--rounds N]   exit 1 when a compile fails or a Pruv answer differs from hand."""
import sys
sys.dont_write_bytecode = True
import argparse, importlib.util, json, subprocess
from pathlib import Path
HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
c = importlib.util.module_from_spec(spec); spec.loader.exec_module(c)
ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--rounds', type=int, default=15)
args = ap.parse_args()
g, run = c.configure(WORK)
failed = False
for _, backend in c.PAIRS:
    out = WORK / f'rs_{backend}'
    out.mkdir(parents=True, exist_ok=True)
    sol = g.compile_pruv('rs', str(HERE / 'root.pruv'), str(out), backend, [])
    if sol['rc']:
        print(f'rs/{backend}: compile/verify failed: {sol["errors"] or sol["stderr"]}'); failed = True; continue
    extra = []
    if sol['ll']:
        extra, err = g.build_llvm_objects(sol['ll'], 'lgset1', str(out))
        if err:
            print(f'rs/{backend}: {err}'); failed = True; continue
    main = out / 'main.rs'
    main.write_text((HERE / 'harness.rs').read_text().replace('@SOL@', sol['rs']).replace('@HAND@', str(HERE / 'hand/lgset1.rs')))
    exe = out / 'runner'
    run([g.RUSTC, '-O', '--edition', '2021', main, '-o', exe] + extra)
    p = subprocess.run([str(exe), 'perf', str(args.rounds)], capture_output=True, text=True, timeout=1800)
    if p.returncode:
        print(f'rs/{backend}: perf failed {p.stderr[-500:]}'); failed = True; continue
    rows = [json.loads(line) for line in p.stdout.splitlines()]
    print(f'rs/{backend} (median ns per call over {args.rounds} alternating rounds; ratio = Pruv / hand; allocs per call)')
    for h, q in zip(rows[0::2], rows[1::2]):
        same = h['check'] == q['check']
        failed |= not same
        print(f"  {h['cell']:<15} pruv {q['median_ns']:>11} hand {h['median_ns']:>11} ratio {q['median_ns'] / max(h['median_ns'], 1):6.3f}"
              f" allocs {q['allocs_per_call']}/{h['allocs_per_call']} answer {q['check']}{'' if same else ' MISMATCH hand ' + str(h['check'])}")
sys.exit(1 if failed else 0)
