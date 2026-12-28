"""Compile harness.pruv over pkgs/cipher on both back ends and run host.rs against each."""
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
COMPILER = Path(sys.argv[1]).resolve()
CLANG = shutil.which("clang") or "/usr/bin/clang"

MANIFEST = """[package]
name = "cipher_probe"
version = "0.1.0"
edition = "2021"
[[bin]]
name = "cipher_probe"
path = "main.rs"
[dependencies]
aes = "=0.8.4"
aes-gcm = "=0.10.3"
cbc = { version = "=0.1.2", features = ["alloc"] }
des = "=0.8.1"
[workspace]
"""


def pruvc(*args):
    subprocess.run([COMPILER, HERE / "harness.pruv", "--lib", ROOT / "pkgs/cipher", *args], check=True)


def run(work, backend):
    project = work / backend
    project.mkdir()
    shutil.copy(HERE / "host.rs", project / "main.rs")
    shutil.copy(HERE / "Cargo.lock", project / "Cargo.lock")
    (project / "Cargo.toml").write_text(MANIFEST, encoding="utf-8")
    if backend == "rust":
        pruvc("--emit", "rs", "-o", project / "sol.rs")
    else:
        pruvc("--backend", "llvm", "--emit", "ll", "-o", project / "sol.ll", "--rust-bindings", project / "sol.rs")
        objects = [project / "sol.o", project / "runtime.o"]
        subprocess.run([CLANG, "-O2", "-Wno-override-module", "-c", project / "sol.ll", "-o", objects[0]],
                       check=True)
        # On Windows the C object has to use the C runtime that rustc links: the static one with crt-static (as CI
        # sets it), the DLL one otherwise.
        crt = []
        if os.name == "nt":
            static = "+crt-static" in os.environ.get("RUSTFLAGS", "")
            crt = ["-fms-runtime-lib=" + ("static" if static else "dll"), "-D_CRT_SECURE_NO_WARNINGS"]
        subprocess.run([CLANG, "-std=c11", "-O2", *crt, "-DPRUV_RUST_ALLOCATOR", "-c", ROOT / "pruvc/runtime.c",
                        "-o", objects[1]], check=True)
        links = "".join(f'    println!("cargo:rustc-link-arg={o.as_posix()}");\n' for o in objects)
        (project / "build.rs").write_text(f"fn main() {{\n{links}}}\n", encoding="utf-8")
    target = work / "target"
    subprocess.run(["cargo", "build", "--locked", "--release", "--target-dir", target], cwd=project, check=True)
    exe = target / "release" / ("cipher_probe.exe" if os.name == "nt" else "cipher_probe")
    print(f"{backend}: ", end="", flush=True)
    subprocess.run([exe], cwd=project, check=True, timeout=600)


with tempfile.TemporaryDirectory() as directory:
    for name in ("rust", "llvm"):
        run(Path(directory).resolve(), name)
