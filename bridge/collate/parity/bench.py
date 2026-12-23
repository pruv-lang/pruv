"""Run on an idle machine. Write perf_cells.json in the current directory."""
import argparse
import itertools
import json
import os
from pathlib import Path
from statistics import median
import subprocess
import sys
import tempfile

sys.dont_write_bytecode = True
from pruv.check import build, names

HERE = Path(__file__).resolve().parent


def measure(work, lanes, count, mixed, numeric, base, rounds):
    source = work / "names"
    source.write_bytes("\n".join(names(count, mixed)).encode())
    samples = {key: [] for key in lanes}
    repeats = 200000 // count
    reference = None
    for turn in range(rounds):
        for lane in (reversed(lanes) if turn % 2 else lanes):
            output = work / f"{turn}-{lane}"
            cmd = [*lanes[lane], source, str(int(numeric) + 2 * int(base)), output]
            proc = subprocess.run(cmd, check=True, stdout=subprocess.PIPE, timeout=180)
            if lane in ("node", "electron"):
                data = Path(str(output) + ".time").read_bytes()
            else:
                data = proc.stdout
            sort_ns, compare_ns, checksum = map(int, data.split())
            result = output.read_bytes(), checksum
            if reference is None:
                reference = result
            if result != reference:
                raise ValueError(f"sort or comparison mismatch: {lane}, {count=}, {mixed=}, {numeric=}, {base=}")
            samples[lane].append((sort_ns / repeats, compare_ns / (repeats * (count - 1))))
    metrics = {}
    for i, unit in enumerate(("ns_per_sort", "ns_per_compare")):
        times = {key: median(row[i] for row in data) for key, data in samples.items()}
        metrics[unit] = {key: {"median": value, "vs_hand": value / times["hand"],
                               "vs_node": value / times["node"]} for key, value in times.items()}
    return dict(count=count, dataset="mixed" if mixed else "ascii", numeric=numeric, base=base,
                samples_ns=samples, **metrics)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("compiler")
    parser.add_argument("electron")
    parser.add_argument("--rounds", type=int, default=4)
    args = parser.parse_args()
    if args.rounds < 2:
        parser.error("at least two rounds required")
    if os.environ.get("ELECTRON_RUN_AS_NODE"):
        parser.error("unset ELECTRON_RUN_AS_NODE to measure Electron main")
    with tempfile.TemporaryDirectory(dir=HERE) as tmp:
        work = Path(tmp)
        lanes = {k: [v] for k, v in build(args.compiler, work, bench=True).items()}
        lanes.update(node=["node", HERE / "bench.mjs", "node"],
                     electron=[args.electron, HERE / "bench.mjs", "electron"])
        cells = []
        for count, mixed, numeric, base in itertools.product((1000, 20000), *[(False, True)] * 3):
            with tempfile.TemporaryDirectory(dir=work) as cell:
                cells.append(measure(Path(cell), lanes, count, mixed, numeric, base, args.rounds))
        Path("perf_cells.json").write_text(json.dumps(cells, indent=2) + "\n", encoding="utf8")


if __name__ == "__main__":
    main()
