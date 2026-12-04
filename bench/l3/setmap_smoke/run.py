"""LG-MAP-L perf smoke (smoke only, counted in REMEAS-n): set / map param + contains, M 1,000 / L 100,000 keys, Pruv on
rs/rust and rs/llvm against hand Rust std HashSet / HashMap.
usage: run.py [--rounds N] [--sizes M,L]"""
import sys
sys.dont_write_bytecode = True
import argparse, importlib.util, json, subprocess
from pathlib import Path
HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
c = importlib.util.module_from_spec(spec); spec.loader.exec_module(c)
ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--rounds', type=int, default=9)
ap.add_argument('--sizes', default='1000,100000')
args = ap.parse_args()
g, run = c.configure(WORK)
src = (HERE / 'harness.rs').read_text().replace('@HAND@', str(HERE / 'hand.rs'))
for _, backend in c.PAIRS:
    exe = c.build(g, run, 'rs', backend, HERE / 'root.pruv', WORK / backend, src, 'setmap_smoke',
                  ['--manifest', str(HERE / 'pruv.json')])
    for n in args.sizes.split(','):
        p = subprocess.run([str(exe), str(args.rounds), n], capture_output=True, text=True, timeout=1800)
        if p.returncode:
            print(f'rs/{backend} n={n}: failed {p.stderr[-500:]}'); sys.exit(1)
        rows = {j['lane']: j for j in map(json.loads, p.stdout.splitlines())}
        h, s = rows['hand']['median_ns'], rows['pruv']['median_ns']
        print(f"rs/{backend} keys={n:<7} pruv {s:>11} ns hand {h:>11} ns ratio {s / max(h, 1):6.3f}", flush=True)
