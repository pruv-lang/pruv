"""Compile harness.pruv over pkgs/sys and pkgs/ct, then run host.rs against the operating system. Rust back end only:
both packages call bridge crates."""
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
COMPILER = Path(sys.argv[1]).resolve()

MANIFEST = f"""[package]
name = "sys_probe"
version = "0.1.0"
edition = "2021"
[[bin]]
name = "sys_probe"
path = "main.rs"
[dependencies]
pruv_crypto = {{ path = "{(ROOT / 'bridge/crypto').as_posix()}" }}
pruv_host = {{ path = "{(ROOT / 'bridge/host').as_posix()}" }}
[workspace]
"""


def run(work, mode):
    project = work / mode
    project.mkdir()
    externs = [arg for crate in ("pruv_crypto", "pruv_host") for arg in ("--rust-extern", f"{crate}=adapter")]
    subprocess.run([COMPILER, HERE / "harness.pruv", "--manifest", HERE / "pruv.json", "--emit", "rs",
                    "--foreign-checks", mode, *externs, "-o", project / "sol.rs"], check=True)
    shutil.copy(HERE / "host.rs", project / "main.rs")
    shutil.copy(HERE / "Cargo.lock", project / "Cargo.lock")
    (project / "Cargo.toml").write_text(MANIFEST, encoding="utf-8")
    target = work / "target"
    subprocess.run(["cargo", "build", "--locked", "--release", "--target-dir", target], cwd=project, check=True)
    exe = target / "release" / ("sys_probe.exe" if os.name == "nt" else "sys_probe")
    print(f"foreign-checks {mode}: ", end="", flush=True)
    subprocess.run([exe], cwd=project, check=True, timeout=600)


with tempfile.TemporaryDirectory() as directory:
    for name in ("off", "all"):
        run(Path(directory).resolve(), name)
