"""Build and compare the pinned Lair oracle, hand Rust and verified Pruv."""
import argparse
import json
import os
from pathlib import Path
import shutil
import statistics
import subprocess
import sys
import tempfile

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
REV = "8df146059"


def guard(reserve):
    if sys.platform == "darwin":
        pressure = subprocess.check_output(["memory_pressure"], text=True)
        free = int(pressure.strip().split()[-1].strip("%"))
        swap = subprocess.check_output(["sysctl", "vm.swapusage"], text=True)
        print(f"free={free}% load={os.getloadavg()[0]} {swap.strip()}", flush=True)
        if free - reserve < 30:
            raise RuntimeError("Insufficient memory headroom")


def build(work, args):
    with subprocess.Popen(["git", "-C", args.lair, "archive", REV, "src"],
                          stdout=subprocess.PIPE) as archive:
        subprocess.run(["tar", "-x", "-C", work], stdin=archive.stdout, check=True)
        if archive.wait():
            raise RuntimeError("Lair archive failed")
    # Only the store and export modules plus their imports are bundled.
    entry = work / "entry.ts"
    entry.write_text("\n".join(f'export * from "./src/backend/{mod}"'
                               for mod in ("session-export", "store", "turn-detail", "store-turn-details")))
    subprocess.run([args.esbuild, entry, "--bundle", "--platform=node", "--packages=external",
                    f"--outfile={work / 'oracle.cjs'}"], cwd=work, check=True)
    generated = work / "generated.rs"
    subprocess.run([args.compiler, "index.pruv", "--lib", "../lib", "--emit", "rs", "--rust-extern", "adapter=.",
                    "--rust-extern", "pruv_sqlite=../../../bridge/sqlite", "-o", generated],
                   cwd=HERE, check=True)
    env = dict(os.environ, PRUV_GENERATED=str(generated), CARGO_TARGET_DIR=str(work / "target"))
    guard(24)
    subprocess.run(["cargo", "build", "--locked", "--release"], env=env, cwd=HERE, check=True)
    lib = {"darwin": "libsessexport.dylib", "win32": "sessexport.dll"}.get(sys.platform, "libsessexport.so")
    shutil.copyfile(work / "target" / "release" / lib, work / "addon.node")


def run(work, pairs):
    def judge(mode, case=""):
        guard(8)
        return subprocess.check_output(["node", "--expose-gc", HERE / "judge.cjs", work, mode, case],
                                       env=dict(os.environ, TZ="Asia/Seoul"), text=True).strip()

    print(judge("prepare"))
    checks = judge("check")
    print(checks, flush=True)
    refs = {row["n"]: row["sha"] for row in map(json.loads, checks.splitlines()) if not row["en"]}
    if not pairs:
        return
    for case in ("full", "product"):
        rows = {mode: [] for mode in ("ts", "hand", "pruv")}
        for pair in range(pairs):
            order = ["hand", "pruv"] if pair % 2 == 0 else ["pruv", "hand"]
            order.insert(pair % 3, "ts")
            for mode in order:
                row = json.loads(judge(mode, case))
                if row["sha"] != refs[case]:
                    raise ValueError((case, mode, row))
                rows[mode].append(row)
                print(json.dumps(dict(row, case=case, pair=pair)), flush=True)
        for mode, data in rows.items():
            median = {key: statistics.median(r[key] for r in data)
                      for key in ("ms", "quiet", "before", "peak", "growth", "increment")}
            print(case, mode, "median", json.dumps(median), flush=True)


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--lair", required=True, type=Path)
    parser.add_argument("--compiler", type=Path, default=ROOT / "pruvc-rs/target/release/pruvc")
    parser.add_argument("--esbuild", default="esbuild")
    parser.add_argument("--pairs", type=int, default=0)
    options = parser.parse_args()
    if options.pairs and options.pairs < 9:
        parser.error("Use at least nine alternating pairs")
    options.compiler = options.compiler.resolve()
    with tempfile.TemporaryDirectory(prefix="shadowexp_", suffix="_lair",
                                     dir="/tmp" if sys.platform != "win32" else None) as directory:
        print(directory, flush=True)
        work = Path(directory)
        build(work, options)
        run(work, options.pairs)
