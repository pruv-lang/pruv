"""pkgs/x509 on both back ends against the same code in hand Rust (hand.rs): time and peak memory, alternating.

usage: python3 bench/x509/run.py PRUVC WORKDIR [--rounds N]
"""
import os
from pathlib import Path
import shutil
import statistics
import subprocess
import sys

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
CLANG = shutil.which("clang") or "/usr/bin/clang"
SIDES = ("hand", "rust", "llvm")
# (input, operation)
CASES = [("chain", "anchor"), ("chain", "verify"), ("names-S", "verify"), ("names-M", "verify"),
         ("names-L", "verify"), ("offered-S", "verify"), ("offered-M", "verify"), ("offered-L", "verify"),
         ("search-8", "verify"), ("search-limit", "verify")]
MANIFEST = """[package]
name = "bench_x509"
version = "0.1.0"
edition = "2021"
[[bin]]
name = "bench_x509"
path = "main.rs"
[dependencies]
pruv_x509 = {{ path = "{adapter}" }}
rcgen = {{ version = "=0.14.8", default-features = false, features = ["crypto", "pem", "ring"] }}
[profile.release]
codegen-units = 1
[workspace]
"""


def build(work, compiler, side):
    project = work / side
    project.mkdir(parents=True, exist_ok=True)
    shutil.copy(HERE / "main.rs", project / "main.rs")
    shutil.copy(HERE / "Cargo.lock", project / "Cargo.lock")
    adapter = (ROOT / "pkgs/x509/adapter").as_posix()
    (project / "Cargo.toml").write_text(MANIFEST.format(adapter=adapter), encoding="utf-8")
    pruvc = [compiler, ROOT / "pkgs/x509/x509.pruv", "--rust-extern", "pruv_x509=adapter"]
    if side == "hand":
        shutil.copy(HERE / "hand.rs", project / "x509.rs")
    elif side == "rust":
        subprocess.run([*pruvc, "--emit", "rs", "-o", project / "x509.rs"], check=True)
    else:
        subprocess.run([*pruvc, "--backend", "llvm", "--emit", "ll", "-o", project / "x509.ll",
                        "--rust-bindings", project / "x509.rs"], check=True)
        objects = [project / "x509.o", project / "runtime.o"]
        subprocess.run([CLANG, "-O3", "-Wno-override-module", "-c", project / "x509.ll", "-o", objects[0]], check=True)
        subprocess.run([CLANG, "-std=c11", "-O3", "-DPRUV_RUST_ALLOCATOR", "-c", ROOT / "pruvc/runtime.c",
                        "-o", objects[1]], check=True)
        links = "".join(f'    println!("cargo:rustc-link-arg={o.as_posix()}");\n' for o in objects)
        (project / "build.rs").write_text(f"fn main() {{\n{links}}}\n", encoding="utf-8")
    target = work / "target"
    subprocess.run(["cargo", "build", "--locked", "--release", "--target-dir", target], cwd=project, check=True)
    exe = work / f"bench_{side}"
    shutil.copy(target / "release/bench_x509", exe)
    return exe


def run(exe, path, op):
    """(nanoseconds per call, peak heap bytes of one call, peak resident bytes, verdict)"""
    child = subprocess.Popen([exe, "run", path, op], stdout=subprocess.PIPE, text=True)
    text = child.stdout.read()
    _, status, usage = os.wait4(child.pid, 0)
    assert status == 0, (exe, path, op)
    ns, heap, verdict = text.split()
    return float(ns), int(heap), usage.ru_maxrss * (1 if sys.platform == "darwin" else 1024), verdict


def main():
    compiler, work = Path(sys.argv[1]).resolve(), Path(sys.argv[2]).resolve()
    rounds = int(sys.argv[sys.argv.index("--rounds") + 1]) if "--rounds" in sys.argv else 7
    work.mkdir(parents=True, exist_ok=True)
    exes = {side: build(work, compiler, side) for side in SIDES}
    inputs = work / "inputs"
    inputs.mkdir(exist_ok=True)
    subprocess.run([exes["hand"], "gen", inputs], check=True)
    print(f"{'case':20} {'hand ns':>12} {'rust/hand':>9} {'(min..max)':>13} {'llvm/hand':>9} {'(min..max)':>13} "
          f"{'heap hand/rust/llvm':>24} {'RSS rust,llvm/hand':>19}  verdict")
    for name, op in CASES:
        got = {side: [] for side in SIDES}
        for turn in range(rounds):
            for side in SIDES[turn % 3:] + SIDES[:turn % 3]:
                got[side].append(run(exes[side], inputs / name, op))
        verdicts = {r[3] for rows in got.values() for r in rows}
        assert len(verdicts) == 1, (name, op, verdicts)
        time = {side: statistics.median(r[0] for r in rows) for side, rows in got.items()}
        spread = {side: [r[0] / h[0] for r, h in zip(got[side], got["hand"])] for side in SIDES}
        heap = {side: max(r[1] for r in rows) for side, rows in got.items()}
        rss = {side: statistics.median(r[2] for r in rows) for side, rows in got.items()}
        print(f"{op + ' ' + name:20} {time['hand']:12.0f} "
              f"{time['rust'] / time['hand']:9.3f} {min(spread['rust']):5.2f}..{max(spread['rust']):5.2f}  "
              f"{time['llvm'] / time['hand']:9.3f} {min(spread['llvm']):5.2f}..{max(spread['llvm']):5.2f}  "
              f"{heap['hand']:8}/{heap['rust']:7}/{heap['llvm']:7} "
              f"{rss['rust'] / rss['hand']:9.3f},{rss['llvm'] / rss['hand']:6.3f}  {verdicts.pop()}", flush=True)


if __name__ == "__main__":
    main()
