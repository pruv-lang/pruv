"""Test --emit napi headers and diagnostics. With --node, build and load the fixture."""
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile

HERE = Path(__file__).resolve().parent
BRIDGE = HERE.parents[1] / "bridge/node"


def check(work):
    out = work / "src/lib.rs"
    out.parent.mkdir()

    def compile_entry(src, *flags):
        return subprocess.run([sys.argv[1], str(src), "-o", str(out), "--emit", "napi", *flags],
                              capture_output=True, text=True)

    src = HERE / "entries.pruv"
    result = compile_entry(src)
    assert result.returncode == 0, result
    text = out.read_text(encoding="utf-8")
    for marker in ('#[napi(object)]', 'js_name = "leftX"', 'js_name = "tryValues"',
                   'checked(|| super::next_value(', 'napi::Result<Buffer>', 'napi::Result<Vec<String>>',
                   'napi::Result<Option<f64>>', 'napi::Status::GenericFailure'):
        assert marker in text, marker
    assert "export_hidden" not in text
    for flag in ("--trust-callers", "--proven-entries", "--backend=llvm"):
        result = compile_entry(src, flag)
        assert result.returncode == 2, result
    bad = work / "bad.pruv"
    for body, reason in [
        ("pub enum Mode { A, B }\npub fn read_mode(m: Mode) -> bool { return true; }", "Mode"),
        ("pub fn get_id() -> bool { return true; }\npub fn getId() -> bool { return false; }", "getId"),
    ]:
        bad.write_text(body, encoding="utf-8")
        result = compile_entry(bad)
        assert result.returncode == 1, result
        diag = json.loads(result.stdout)
        assert diag["code"] == "napi_glue" and reason in diag["message"], diag
    assert out.read_text(encoding="utf-8") == text
    if "--node" in sys.argv:
        for name in ("build.rs", "Cargo.lock", "build.mjs"):
            shutil.copy(BRIDGE / name, work)
        manifest = (BRIDGE / "Cargo.toml").read_text(encoding="utf-8")
        (work / "Cargo.toml").write_text(manifest.replace("../../bench", (HERE.parents[1] / "bench").as_posix()),
                                        encoding="utf-8")
        subprocess.run(["node", str(work / "build.mjs")], check=True,
                       env={**os.environ, "CARGO_TARGET_DIR": str(work / "target")})
        subprocess.run(["node", str(HERE / "check.cjs"), str(work / "pruv_bridge.node")], check=True)


if __name__ == "__main__":
    with tempfile.TemporaryDirectory(prefix="N1_napi_") as tmp:
        check(Path(tmp))
