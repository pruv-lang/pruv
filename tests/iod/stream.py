"""Compile the zlib and SHA-1 stream example, then link and run it on a Git loose object."""
import hashlib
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


def main(work):
    src = ROOT / "tests/spec/stream_zlib.pruv"
    for mode, name in (("off", "generated.rs"), ("all", "checked.rs")):
        result = subprocess.run([COMPILER, src, "--emit", "rs", "--foreign-checks", mode,
                                 "--rust-extern", "pruv_host=adapter", "--rust-extern", "pruv_crypto=adapter",
                                 "-o", work / name], capture_output=True, text=True)
        assert result.returncode == 0, result
    # More than one 64 KiB output buffer, so the loop runs several rounds.
    content = b"".join(b"line %d of a tracked file\n" % i for i in range(20000))
    raw = b"blob %d\0" % len(content) + content
    (work / "object.raw").write_bytes(raw)
    (work / "object.zlib").write_bytes(zlib.compress(raw))
    packer = zlib.compressobj(wbits=-15)
    (work / "object.deflate").write_bytes(packer.compress(raw) + packer.flush())
    (work / "object.sha1").write_bytes(hashlib.sha1(raw).digest())
    (work / "object.crc").write_text(str(zlib.crc32(raw)), encoding="utf-8")
    shutil.copy(HERE / "stream.rs", work / "main.rs")
    (work / "Cargo.toml").write_text(f"""[package]
name = "stream_probe"
version = "0.1.0"
edition = "2021"
[[bin]]
name = "stream_probe"
path = "main.rs"
[dependencies]
pruv_host = {{ path = "{(ROOT / 'bridge/host').as_posix()}" }}
pruv_crypto = {{ path = "{(ROOT / 'bridge/crypto').as_posix()}" }}
""", encoding="utf-8")
    target = work / "target"
    subprocess.run(["cargo", "build", "--release", "--target-dir", target], cwd=work, check=True)
    exe = target / "release" / ("stream_probe.exe" if os.name == "nt" else "stream_probe")
    subprocess.run([exe], cwd=work, check=True)


with tempfile.TemporaryDirectory() as directory:
    main(Path(directory))
