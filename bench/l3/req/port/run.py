"""Build and run the synchronous request differential and timing harness."""
import argparse
import os
from pathlib import Path
import subprocess
import sys

sys.dont_write_bytecode = True
PORT = Path(__file__).resolve().parent
WORK = PORT.parent / "work/port"
sys.path.insert(0, str(PORT.parents[1] / "supervisor"))
import common

parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument("--only", choices=["gates", "perf", "product", "llvm"])
parser.add_argument("--rounds", type=int, default=7)
parser.add_argument("--out", type=Path, default=WORK / "perf_cells.json")
args = parser.parse_args()
if args.rounds < 7:
    parser.error("--rounds must be >= 7")
os.environ.setdefault("PRUVC_RS", "/Users/spica4345/Projects/pruv/pruvc-rs/target/release/pruvc")
if args.only == 'product':
    import build_product
    g, run = common.configure(WORK / 'scenario')
    build_product.build(g, run, build_product.dependencies(run, g.RUSTC), WORK/'scenario', WORK/'product')
    sys.exit(0)
if args.only == 'llvm':
    # rs/llvm: the compiler's rejection is a language row (RESHAPE.md §3 REQ-LLVM-1), not a failure of this run
    import build_product
    g, run = common.configure(WORK / 'scenario')
    blocker = build_product.llvm_blocker(g)
    if blocker is None:
        sys.exit("rs/llvm: port.pruv compiles for LLVM; the LLVM product link is not wired yet (REQ-LLVM-2)")
    print(f"rs/llvm: blocked by a language row: {blocker}", flush=True)
    sys.exit(0)
g, run = common.configure(WORK)
rlib = WORK / "libreqport_host.rlib"
ext = f"reqport_host={rlib}"
run([g.RUSTC, "-O", "--edition=2021", "--crate-type=rlib", "--crate-name=reqport_host",
     PORT / "host.rs", "-o", rlib])
built = g.compile_pruv("rs", str(PORT / "port.pruv"), str(WORK), "rust",
                       ["--rust-extern", ext, "--manifest", str(PORT / "pruv.json")])
if built["rc"]:
    sys.exit(str(built["errors"] or built["stderr"]))
main = WORK / "main.rs"
main.write_text((PORT / "harness.rs").read_text().replace("@SOL@", built["rs"])
                .replace("@REQ@", str(PORT.parent / "hand/req.rs")))
exe = WORK / "runner"
run([g.RUSTC, "-O", "--edition=2021", main, "--extern", ext, "-o", exe])
if args.only != "perf":
    subprocess.run([exe, "gates"], check=True)
if args.only != "gates":
    subprocess.run([exe, "perf", str(args.rounds), args.out], check=True)
