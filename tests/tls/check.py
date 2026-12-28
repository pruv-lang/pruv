"""Compile pkgs/tls/client.pruv, then run it against TLS servers on loopback (host.rs)."""
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
COMPILER = Path(sys.argv[1]).resolve()


def main(work):
    src = ROOT / "pkgs/tls/client.pruv"
    externs = [arg for crate in ("pruv_fs", "pruv_host", "pruv_tls")
               for arg in ("--rust-extern", f"{crate}=adapter")]
    for mode, name in (("off", "generated.rs"), ("all", "checked.rs")):
        result = subprocess.run([COMPILER, src, "--emit", "rs", "--foreign-checks", mode, *externs,
                                 "-o", work / name], capture_output=True, text=True)
        assert result.returncode == 0, result
    shutil.copy(HERE / "host.rs", work / "main.rs")
    shutil.copy(ROOT / "bridge/tls/tests/common/mod.rs", work / "pki.rs")
    # The crate's lock file keeps the probe on the same dependency versions.
    shutil.copy(ROOT / "bridge/tls/Cargo.lock", work / "Cargo.lock")
    (work / "Cargo.toml").write_text(f"""[package]
name = "tls_probe"
version = "0.1.0"
edition = "2021"
[[bin]]
name = "tls_probe"
path = "main.rs"
[dependencies]
pruv_fs = {{ path = "{(ROOT / 'bridge/fs').as_posix()}" }}
pruv_host = {{ path = "{(ROOT / 'bridge/host').as_posix()}" }}
pruv_tls = {{ path = "{(ROOT / 'bridge/tls').as_posix()}" }}
rcgen = {{ version = "=0.14.8", default-features = false, features = ["crypto", "pem", "ring"] }}
ring = "=0.17.14"
rustls = {{ version = "=0.23.46", default-features = false, features = ["ring", "std", "tls12"] }}
""", encoding="utf-8")
    target = work / "target"
    subprocess.run(["cargo", "build", "--release", "--target-dir", target], cwd=work, check=True)
    exe = target / "release" / ("tls_probe.exe" if os.name == "nt" else "tls_probe")
    subprocess.run([exe], cwd=work, check=True, timeout=300)


with tempfile.TemporaryDirectory() as directory:
    main(Path(directory))
