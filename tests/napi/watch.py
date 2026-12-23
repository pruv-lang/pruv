"""Compile and exercise the opt-in R-7-11 Node binding."""
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
BRIDGE = ROOT / "bridge/node"


def run(work):
    source = ROOT / "tests/spec/r7_11_watch.pruv"
    out = work / "src/lib.rs"
    out.parent.mkdir()
    emit = [sys.argv[1], source, "--emit", "napi", "-o", out]
    subprocess.run(emit, check=True)
    assert "mod watch_binding" not in out.read_text(encoding="utf-8")
    subprocess.run([*emit, "--rust-extern", "pruv_watch=adapter"], check=True)
    for name in ("build.rs", "build.mjs", "Cargo.lock"):
        shutil.copy(BRIDGE / name, work)
    manifest = (BRIDGE / "Cargo.toml").read_text(encoding="utf-8")
    manifest = manifest.replace("../../bench", (ROOT / "bench").as_posix())
    manifest = manifest.replace("[dependencies]", f'[dependencies]\npruv_watch = {{ path = "{(ROOT / "bridge/watch").as_posix()}" }}')
    (work / "Cargo.toml").write_text(manifest, encoding="utf-8")
    subprocess.run(["node", work / "build.mjs"], check=True,
                   env={**os.environ, "CARGO_TARGET_DIR": str(work / "target")})
    subprocess.run(["node", "--expose-gc", HERE / "watch.cjs", work / "pruv_bridge.node"],
                   check=True, timeout=40)


if __name__ == "__main__":
    with tempfile.TemporaryDirectory(prefix="pruv_watch_napi_") as tmp:
        run(Path(tmp))
