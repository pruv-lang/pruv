"""Compile pkgs/fetch with probe.pruv, then run it against servers on loopback (host.rs), with foreign checks on and off."""
import gzip
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import zlib

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
COMPILER = Path(sys.argv[1]).resolve()
BRIDGES = ("pruv_fs", "pruv_host", "pruv_tls", "pruv_brotli")


def compile_pruv(source, manifest, out, mode, crates, *flags):
    externs = [arg for crate in crates for arg in ("--rust-extern", f"{crate}=adapter")]
    # The second mode reuses the module proofs of the first one (same run, same directory).
    result = subprocess.run(
        [COMPILER, source, "--manifest", manifest, "--emit", "rs", "--foreign-checks", mode, *externs, *flags,
         "-o", out, "--module-cache", out.parent / "modules"],
        capture_output=True, text=True)
    assert result.returncode == 0, result


def compile_fetch(out, mode):
    compile_pruv(ROOT / "pkgs/fetch/fetch.pruv", ROOT / "pkgs/fetch/pruv.json", out, mode, BRIDGES)


def cargo_toml(name, main):
    paths = "".join(f'{crate} = {{ path = "{(ROOT / "bridge" / crate[5:]).as_posix()}" }}\n' for crate in BRIDGES)
    return f"""[package]
name = "{name}"
version = "0.1.0"
edition = "2021"
[[bin]]
name = "{name}"
path = "{main}"
[dependencies]
{paths}rcgen = {{ version = "=0.14.8", default-features = false, features = ["crypto", "pem", "ring"] }}
rustls = {{ version = "=0.23.46", default-features = false, features = ["ring", "std", "tls12"] }}
webpki-roots = "=1.0.10"
"""


def fixtures(work):
    data = bytes(i % 251 for i in range(1 << 20))
    (work / "pattern.gz").write_bytes(gzip.compress(data, mtime=0))
    (work / "pattern.zlib").write_bytes(zlib.compress(data))
    raw = zlib.compressobj(9, zlib.DEFLATED, -15)
    (work / "pattern.raw").write_bytes(raw.compress(data) + raw.flush())
    (work / "zeros.gz").write_bytes(gzip.compress(bytes(64 << 20), mtime=0))
    # the same 64 MiB as 2048 members, each decoding to less than one turn's worth
    (work / "members.gz").write_bytes(gzip.compress(bytes(32 << 10), mtime=0) * 2048)
    # one gzip stream, cut where it was flushed
    stream = zlib.compressobj(9, zlib.DEFLATED, 31)
    for i in range(3):
        part = stream.compress(f"data: {i}\n\n".encode()) + stream.flush(zlib.Z_SYNC_FLUSH)
        (work / f"event{i}.gz").write_bytes(part)
    (work / "event3.gz").write_bytes(stream.flush())
    # flushed after every byte, so much longer than the 20000 bytes it decodes to
    stream = zlib.compressobj(9, zlib.DEFLATED, 31)
    parts = [stream.compress(b"x") + stream.flush(zlib.Z_SYNC_FLUSH) for _ in range(20000)]
    (work / "flushed.gz").write_bytes(b"".join(parts) + stream.flush())
    # made once with `brotli -q 9`; Python has no encoder
    for name in ("pattern.br", "zeros.br"):
        shutil.copy(HERE / name, work / name)


def main(work):
    fixtures(work)
    shutil.copy(HERE / "host.rs", work / "main.rs")
    shutil.copy(HERE / "hand.rs", work / "hand.rs")
    shutil.copy(HERE / "stream_host.rs", work / "stream_host.rs")
    shutil.copy(HERE / "conn_host.rs", work / "conn_host.rs")
    shutil.copy(ROOT / "bridge/tls/tests/common/mod.rs", work / "pki.rs")
    # The crate's lock file keeps the probe on the same dependency versions.
    shutil.copy(ROOT / "bridge/tls/Cargo.lock", work / "Cargo.lock")
    (work / "Cargo.toml").write_text(cargo_toml("fetch_probe", "main.rs"), encoding="utf-8")
    target = work / "target"
    exe = target / "release" / ("fetch_probe.exe" if os.name == "nt" else "fetch_probe")
    for mode in ("off", "all"):
        print(f"foreign checks {mode}", flush=True)
        compile_pruv(HERE / "probe.pruv", HERE / "pruv.json", work / "probe.rs", mode, (*BRIDGES, "probe_host"))
        subprocess.run(["cargo", "build", "--release", "--target-dir", target], cwd=work, check=True)
        subprocess.run([exe], cwd=work, check=True, timeout=600)


if __name__ == "__main__":
    with tempfile.TemporaryDirectory() as directory:
        main(Path(directory))
