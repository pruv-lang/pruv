#!/usr/bin/env python3
"""Build the bridge sources (bench/l0/*.pruv, the list of bridge/node/regen.py) as wasm32 modules with JS glue.

For each source: pruvc-rs proves it and writes the Rust source with the wasm32 wrappers plus the JS glue
(`--wasm-glue`), then rustc builds <out>/<name>.wasm for wasm32-unknown-unknown. Output: <out>/<name>.mjs and
<out>/<name>.wasm (default out: bridge/wasm/out, not committed).

decode_bytes calls the trusted pruv_decode adapter crate (bench/l0/decode_adapter, encoding_rs); it is built
for wasm32 with cargo and passed to rustc with --extern. extract_version links sha2 through Cargo.

Usage: build.py [--out DIR] [--only a,b,...] [-j N]
Env: PRUVC_RS (default pruvc-rs/target/release/pruvc), CARGO, RUSTC.
Needs the wasm32-unknown-unknown target (rustup target add wasm32-unknown-unknown).
"""
import argparse
import concurrent.futures
import os
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parent.parent
sys.dont_write_bytecode = True
sys.path.insert(0, str(ROOT / "bridge" / "node"))
from regen import NAMES  # noqa: E402  (the same source list as the Node-API bridge)

TARGET = "wasm32-unknown-unknown"
RUSTC_FLAGS = ["--edition", "2021", "--crate-type", "cdylib", "--target", TARGET, "-C", "opt-level=3",
               "-C", "lto=fat", "-C", "codegen-units=1", "-C", "panic=abort", "-C", "strip=symbols",
               "-A", "warnings"]


def tool(env, name):
    return os.environ.get(env) or shutil.which(name) or str(Path.home() / ".cargo" / "bin" / name)


def build_decode(cargo):
    """pruv_decode for wasm32; returns the rustc flags."""
    target = HERE / "target" / "decode-adapter"
    subprocess.run([cargo, "build", "--release", "--locked", "--quiet", "--target", TARGET, "--manifest-path",
                    str(ROOT / "bench/l0/decode_adapter/Cargo.toml"), "--target-dir", str(target)], check=True,
                   env={**os.environ, "RUSTFLAGS": "-C embed-bitcode=yes"})  # the final rustc uses fat LTO
    rel = target / TARGET / "release"
    # proc-macro dependencies are host crates, built in the host release/deps
    return rel / "libpruv_decode.rlib", ["--extern", f"pruv_decode={rel / 'libpruv_decode.rlib'}",
                                         "-L", f"dependency={rel / 'deps'}",
                                         "-L", f"dependency={target / 'release' / 'deps'}"]


def one(name, out, pruvc, rustc, decode):
    src = ROOT / "bench" / "l0" / f"{name}.pruv"
    if name == "node_rules":
        # Same source choice as bridge/node/regen.py: the bridge rules live next to the bridge.
        src = ROOT / "bridge" / "node" / f"{name}.pruv"
    rs, glue, wasm = out / f"{name}.rs", out / f"{name}.mjs", out / f"{name}.wasm"
    extra, rflags = [], []
    if name == "decode_bytes":
        rlib, rflags = decode
        extra = ["--rust-extern", f"pruv_decode={rlib}", "--rust-search", str(rlib.parent / "deps")]
    r = subprocess.run([pruvc, str(src), "-o", str(rs), "--wasm-glue", str(glue)] + extra,
                       cwd=str(ROOT), capture_output=True, text=True)
    if r.returncode != 0:
        return name, f"pruvc rc {r.returncode}: {r.stdout.strip()} {r.stderr.strip()}"
    if name == "extract_version":
        # Compile the generated cdylib with the same pinned digest crate as the Node bridge.
        with tempfile.TemporaryDirectory(dir=out) as tmp:
            manifest = Path(tmp) / "Cargo.toml"
            manifest.write_text("""[package]
name = "extract_version"
version = "0.1.0"
edition = "2021"
[lib]
path = "../extract_version.rs"
crate-type = ["cdylib"]
[dependencies]
sha2 = "=0.10.9"
[profile.release]
lto = "fat"
codegen-units = 1
panic = "abort"
strip = "symbols"
[workspace]
""", encoding="utf-8")
            r = subprocess.run([tool("CARGO", "cargo"), "build", "--quiet", "--release", "--target", TARGET,
                                "--manifest-path", str(manifest), "--target-dir", tmp],
                               env={**os.environ, "RUSTC": rustc}, capture_output=True, text=True)
            if r.returncode:
                return name, f"cargo rc {r.returncode}: {r.stderr.strip()[:2000]}"
            shutil.copyfile(Path(tmp) / TARGET / "release" / wasm.name, wasm)
            return name, None
    r = subprocess.run([rustc] + RUSTC_FLAGS + rflags + [str(rs), "-o", str(wasm)], capture_output=True, text=True)
    if r.returncode != 0:
        return name, f"rustc rc {r.returncode}: {r.stderr.strip()[:2000]}"
    return name, None


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--out", default=str(HERE / "out"))
    ap.add_argument("--only", default="")
    ap.add_argument("-j", type=int, default=max(1, min(8, (os.cpu_count() or 2))))
    a = ap.parse_args()
    names = [n for n in a.only.split(",") if n] or NAMES
    unknown = [n for n in names if n not in NAMES]
    if unknown:
        print(f"unknown source(s): {', '.join(unknown)}", file=sys.stderr)
        return 2
    out = Path(a.out).resolve()
    out.mkdir(parents=True, exist_ok=True)
    pruvc = os.environ.get("PRUVC_RS") or str(ROOT / "pruvc-rs" / "target" / "release" / ("pruvc.exe" if os.name == "nt" else "pruvc"))
    rustc, cargo = tool("RUSTC", "rustc"), tool("CARGO", "cargo")
    decode = build_decode(cargo) if "decode_bytes" in names else None
    failed = []
    with concurrent.futures.ThreadPoolExecutor(a.j) as ex:
        for name, err in ex.map(lambda n: one(n, out, pruvc, rustc, decode), names):
            if err:
                failed.append(name)
                print(f"FAIL {name}: {err}", file=sys.stderr)
            else:
                print(f"ok {name} {(out / f'{name}.wasm').stat().st_size} bytes")
    print(f"built {len(names) - len(failed)}/{len(names)} into {out}")
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())
