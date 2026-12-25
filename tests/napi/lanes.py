"""Exercise selected proc workers in the existing async addon crate."""
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys

HERE = Path(__file__).resolve().parent


def check_lanes(work, compile_entry, gate):
    fixture = HERE.parent / "spec/r7_9i_lanes"
    flags = json.loads(fixture.with_suffix(".json").read_text(encoding="utf-8"))["flags"][2:]
    src = work / "lanes.pruv"
    out = work / "src/lib.rs"
    entries = fixture.with_suffix(".pruv").read_text(encoding="utf-8")
    for name in ("g10p_exec", "g10p_exec_tail"):
        process = (HERE.parent / f"runtime/{name}.pruv").read_text(encoding="utf-8")
        entries += "\n" + process.split('pub trusted rust type Stop = "::pruv_fs::Cancel";', 1)[1]
    src.write_text(entries, encoding="utf-8")
    result = compile_entry(src, *flags, "--napi-key", "execute=file", "--napi-key", "execute_tail=file",
                           "--napi-key", "next_job=store@git", dest=out)
    assert result.returncode == 0, result
    text = out.read_text(encoding="utf-8")
    assert "pruv_exec::submit" in text and "static QUEUE:" not in text
    assert text.count("mod pruv_exec_capture {") == 1
    capture = text.split("mod pruv_exec_capture {", 1)[1].split("\n}", 1)[0]
    assert capture.index("pruv_proc_sigpipe();") < capture.index("pruv_tree::spawn(")
    if "--node" not in sys.argv:
        return
    # All calls except the B probe enter the gate before checking contracts.
    for entry in ("parallel_job", "keyed_job", "next_job"):
        needle = f"let answer = checked(|| super::pruv_impl::{entry}("
        assert text.count(needle) == 1, entry
        skip = "if a2 != 99 { crate::pruv_gate::enter(); }" if entry != "parallel_job" else "crate::pruv_gate::enter();"
        text = text.replace(needle, skip + " " + needle)
    marker = "    fn get_state(env: sys::napi_env)"
    assert text.count(marker) == 1
    text = text.replace(marker, """
    #[napi_derive::napi(js_name = "laneCount")]
    pub fn lane_count(env: Env) -> napi::Result<u32> {
        let state = get_state(env.raw())?;
        let count = state.lanes.borrow().len();
        Ok(count as u32)
    }
""" + marker)
    out.write_text(text + gate, encoding="utf-8")
    target = Path(os.environ.get("CARGO_TARGET_DIR", work.parent / "target")).resolve()
    subprocess.run(["cargo", "build", "--release", "--lib", "--target-dir", target], cwd=work, check=True)
    lib = {"win32": "pruv_async_check.dll", "darwin": "libpruv_async_check.dylib",
           "linux": "libpruv_async_check.so"}[sys.platform]
    addon = work / "lanes.node"
    shutil.copy(target / "release" / lib, addon)
    subprocess.run(["node", HERE / "lanes.cjs", addon], check=True, timeout=60,
                   env={**os.environ, "UV_THREADPOOL_SIZE": "1"})
