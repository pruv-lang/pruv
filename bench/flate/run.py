"""pkgs/flate against the same algorithm in hand Rust (hand.rs): time and peak memory, alternating.

usage: python3 bench/flate/run.py PRUVC WORKDIR [--rounds N] [--zlib-rs]
--zlib-rs also measures zlib-rs (through flate2; cargo downloads it) for information.
"""
import json
import os
from pathlib import Path
import random
import shutil
import statistics
import struct
import subprocess
import sys
import zlib

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]


def datasets():
    source = b"".join(p.read_bytes() for p in sorted((ROOT / "pruvc").glob("*.py")))
    text = (ROOT.joinpath("SPEC.md").read_bytes() + source)[:4 << 20]
    rnd = random.Random(7)
    records = "".join(json.dumps({"id": i, "name": f"user{rnd.randrange(5000)}", "active": rnd.random() < 0.5,
                                  "score": rnd.randrange(100000), "tags": rnd.sample("abcdefgh", 3)}) + "\n"
                      for i in range(45000)).encode()[:4 << 20]
    noise = rnd.randbytes(4 << 20)
    return {"text64k": text[:65536], "text": text, "records": records, "noise": noise, "msg1k": text[:2 << 20]}


WBITS = {0: -15, 1: 15, 2: 31}
INFLATE = [("text64k", 0, 6), ("text", 0, 6), ("text", 0, 1), ("text", 1, 6), ("text", 2, 6), ("records", 0, 6),
           ("noise", 0, 6), ("msg1k", 0, 6)]
DEFLATE = [("text64k", 0), ("text", 0), ("text", 1), ("text", 2), ("records", 0), ("noise", 0), ("msg1k", 0)]


def write_inputs(work, data):
    for name, plain in data.items():
        (work / f"{name}.plain").write_bytes(plain)


def compressed(work, name, plain, fmt, level):
    c = zlib.compressobj(level, zlib.DEFLATED, WBITS[fmt])
    if name.startswith("msg"):
        out, ends = b"", []
        for at in range(0, len(plain), 1024):
            out += c.compress(plain[at:at + 1024]) + c.flush(zlib.Z_SYNC_FLUSH)
            ends.append(len(out))
        (work / f"{name}.{fmt}.ends").write_bytes(struct.pack(f"<{len(ends)}I", *ends))
    else:
        out = c.compress(plain) + c.flush()
    (work / f"{name}.{fmt}.comp").write_bytes(out)


def run(exe, work, op, name, fmt):
    """(nanoseconds per pass, peak resident bytes, compressed size)"""
    child = subprocess.Popen([exe, work, op, name, str(fmt)], stdout=subprocess.PIPE, text=True)
    text = child.stdout.read()
    _, status, usage = os.wait4(child.pid, 0)
    assert status == 0, (exe, op, name, fmt)
    ns, _, size = text.split()
    return float(ns), usage.ru_maxrss * (1 if sys.platform == "darwin" else 1024), int(size)


def build(work, compiler, with_zlib_rs):
    subprocess.run([compiler, ROOT / "pkgs/flate/root.pruv", "--emit", "rs", "-o", work / "generated.rs"], check=True)
    for name in ("main.rs", "hand.rs"):
        shutil.copy(HERE / name, work / name)
    exes = {}
    for label, cfg in (("pruv", []), ("hand", ["--cfg", "hand"])):
        exes[label] = work / f"bench_{label}"
        subprocess.run(["rustc", "--edition", "2021", "-C", "opt-level=3", "-C", "codegen-units=1", "-A", "warnings",
                        *cfg, "-o", exes[label], work / "main.rs"], check=True)
    if with_zlib_rs:
        crate = work / "zrs"
        crate.mkdir(exist_ok=True)
        shutil.copy(HERE / "main.rs", crate / "main.rs")
        (crate / "Cargo.toml").write_text("""[package]
name = "bench_zrs"
version = "0.1.0"
edition = "2021"
[[bin]]
name = "bench_zrs"
path = "main.rs"
[dependencies]
flate2 = { version = "1", default-features = false, features = ["zlib-rs"] }
[profile.release]
codegen-units = 1
[workspace]
""")
        subprocess.run(["cargo", "build", "--release", "--target-dir", crate / "target"], cwd=crate, check=True,
                       env={**os.environ, "RUSTFLAGS": "--cfg zrs"})
        exes["zlib-rs"] = crate / "target/release/bench_zrs"
    return exes


def main():
    compiler, work = Path(sys.argv[1]).resolve(), Path(sys.argv[2]).resolve()
    rounds = int(sys.argv[sys.argv.index("--rounds") + 1]) if "--rounds" in sys.argv else 7
    work.mkdir(parents=True, exist_ok=True)
    exes = build(work, compiler, "--zlib-rs" in sys.argv)
    data = datasets()
    write_inputs(work, data)
    cases = [("inflate", name, fmt, level) for name, fmt, level in INFLATE]
    cases += [(op, name, fmt, level) for op, level in (("deflate", 1), ("deflate6", 6)) for name, fmt in DEFLATE]
    print(f"{'case':30} {'pruv MB/s':>10} {'hand MB/s':>10} {'time pruv/hand':>15} {'(min..max)':>15} {'peak RSS':>9}",
          end="")
    print("  zlib-rs time/pruv  bytes ours / zlib (relative)" if "zlib-rs" in exes else "  bytes ours / zlib (relative)")
    missed = []
    for op, name, fmt, level in cases:
        if op == "inflate":
            compressed(work, name, data[name], fmt, level)
        got = {label: [] for label in exes}
        for turn in range(rounds):
            order = list(exes) if turn % 2 == 0 else list(exes)[::-1]
            for label in order:
                got[label].append(run(exes[label], work, op, name, fmt))
        times = {label: [r[0] for r in rows] for label, rows in got.items()}
        ratios = [p / h for p, h in zip(times["pruv"], times["hand"])]
        rss = statistics.median(r[1] for r in got["pruv"]) / statistics.median(r[1] for r in got["hand"])
        size = len(data[name])
        speed = {label: size / statistics.median(t) * 1000 for label, t in times.items()}
        title = f"{op} {name} f{fmt}" + (f" l{level}" if level else "")
        line = (f"{title:30} {speed['pruv']:10.0f} {speed['hand']:10.0f} "
                f"{statistics.median(times['pruv']) / statistics.median(times['hand']):15.3f} "
                f"{min(ratios):6.3f}..{max(ratios):6.3f} {rss:9.3f}")
        if "zlib-rs" in exes:
            line += f"  {statistics.median(times['zlib-rs']) / statistics.median(times['pruv']):17.3f}"
        if op in ("deflate", "deflate6"):
            c = zlib.compressobj(level, zlib.DEFLATED, WBITS[fmt])
            if name.startswith("msg"):
                ref = sum(len(c.compress(data[name][at:at + 1024]) + c.flush(zlib.Z_SYNC_FLUSH))
                          for at in range(0, size, 1024))
            else:
                ref = len(c.compress(data[name]) + c.flush())
            assert got["pruv"][0][2] == got["hand"][0][2], "pruv and hand emit different sizes"
            ours = got["pruv"][0][2]
            line += f"  {ours} / {ref} ({ours / ref:.5f}x)"
            if op == "deflate6" and abs(ours - ref) * 100 > ref:
                line += "  outside 1%"
                missed.append(title)
        print(line, flush=True)
    assert not missed, f"level 6 sizes outside 1%: {missed}"


if __name__ == "__main__":
    main()
