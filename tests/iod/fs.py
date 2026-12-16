"""Link the same filesystem module into a Rust executable and a Node addon."""
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile

HERE = Path(__file__).resolve().parent
BRIDGE = HERE.parents[1] / "bridge"
SOURCE = HERE.parent / "spec/fsmeta/root.pruv"


def check(work):
    compiler = Path(sys.argv[1]).resolve()
    flags = ["--napi-sync", "plain_dir"]
    for name in "install_candidate path_kind modified_ms has_chats child_kind canonical read_in absolute joined resolved parent base sep within copy_grok_session remove_grok_copy".split():
        entry = "crate::ops::" + name
        flags.extend(["--napi-entry", entry])
        if name in ("install_candidate", "path_kind", "modified_ms", "has_chats", "child_kind", "canonical", "read_in", "resolved",
                    "copy_grok_session", "remove_grok_copy"):
            flags.extend(["--napi-sync", entry])
    for kind, dest, extra in [("rs", "generated.rs", []), ("napi", "lib.rs", flags)]:
        subprocess.run([compiler, SOURCE, "--emit", kind, "--rust-extern", "pruv_fs=adapter",
                        "-o", work / dest, *extra], check=True)
    (work / "main.rs").write_text('''mod generated;
fn main() {
    assert!(generated::plain_dir("."));
    assert!(!generated::plain_dir("main.rs"));
}
''', encoding="utf-8")
    shutil.copy(BRIDGE / "node/build.rs", work)
    (work / "Cargo.toml").write_text(f'''[package]
name = "fsmeta"
version = "0.1.0"
edition = "2021"
[lib]
path = "lib.rs"
crate-type = ["cdylib"]
[[bin]]
name = "probe"
path = "main.rs"
[dependencies]
pruv_fs = {{ path = "{(BRIDGE / 'fs').as_posix()}" }}
napi = {{ version = "=3.17.0", default-features = false, features = ["napi4"] }}
napi-derive = "=3.8.0"
[build-dependencies]
napi-build = "=2.7.0"
[profile.fast-release]
inherits = "release"
incremental = true
''', encoding="utf-8")
    profile = "fast-release" if "--fast" in sys.argv else "release"
    target = Path(os.environ.get("CARGO_TARGET_DIR", work / "target")).resolve()
    subprocess.run(["cargo", "build", "--profile", profile, "--target-dir", target], cwd=work, check=True)
    dest = target / profile
    subprocess.run([dest / ("probe.exe" if os.name == "nt" else "probe")], cwd=work, check=True)
    lib = {"win32": "fsmeta.dll", "darwin": "libfsmeta.dylib", "linux": "libfsmeta.so"}[sys.platform]
    shutil.copy(dest / lib, work / "fsmeta.node")
    subprocess.run(["node", HERE / "fs.cjs", work / "fsmeta.node"], cwd=work, check=True, timeout=60)


if __name__ == "__main__":
    with tempfile.TemporaryDirectory(prefix="pruv_fs_") as tmp:
        check(Path(tmp))
