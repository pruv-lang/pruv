"""Exercise the checked directory callback inside the async fixture crate."""
import os
from pathlib import Path
import shutil
import subprocess
import sys


def check_cancel(work, compile_entry, gate):
    src = Path(__file__).with_suffix(".pruv")
    out = work / "src/lib.rs"
    result = compile_entry(src, "--rust-extern", "pruv_fs=adapter", "--foreign-checks", "off", dest=out)
    assert result.returncode == 0, result
    text = out.read_text(encoding="utf-8")
    assert 'ts_arg_type = "AbortSignal | PruvCancel"' in text
    call = "::pruv_fs::readdir_cancel_checked(path, flag, err, |pruv_value| { "
    bound = "(pruv_value.name.len() as u128) > (1u128 << 40)"
    assert text.count(call + "if " + bound + " { pruv_g6_repr(") == 1
    assert "result.iter().any(|pruv_value|" not in text
    # Hold a worker inside the real per-entry callback. Only lower its field
    # bound, so a nine-byte name exercises G6 without a terabyte allocation.
    text = text.replace(call + "if " + bound, call + "crate::pruv_gate::enter(); if " +
                        bound.replace("1u128 << 40", "8u128"))
    out.write_text(text + gate, encoding="utf-8")
    target = Path(os.environ.get("CARGO_TARGET_DIR", work.parent / "target")).resolve()
    subprocess.run(["cargo", "build", "--release", "--lib", "--target-dir", target], cwd=work, check=True)
    lib = {"win32": "pruv_async_check.dll", "darwin": "libpruv_async_check.dylib",
           "linux": "libpruv_async_check.so"}[sys.platform]
    addon = work / "cancel.node"
    shutil.copy(target / "release" / lib, addon)
    subprocess.run(["node", src.with_suffix(".cjs"), addon], check=True, timeout=30,
                   env={**os.environ, "UV_THREADPOOL_SIZE": "2"})
