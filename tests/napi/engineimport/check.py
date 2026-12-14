"""R-7-9a-d on the engine-import shadow (bench/l3/engineimport).

Builds two Node-API 8 addons from the same root: the default exports and a build with
`--napi-async inspect --napi-async codex_page`. check.cjs compares them on the generated
cases, the input size boundaries and the incremental Codex reader.

    python3 tests/napi/engineimport/check.py pruvc-rs/target/release/pruvc
"""
import argparse
import os
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
SHADOW = ROOT / "bench/l3/engineimport"
BRIDGE = ROOT / "bridge"
STATE = ("--napi-state", "crate::catalog::CodexState")
BUILDS = {
    "sync": STATE,
    "async": (*STATE, "--rust-extern", "pruv_fs=adapter", "--napi-async", "inspect", "--napi-async", "codex_page"),
}


def build(compiler, work, name, flags):
    crate = work / name
    (crate / "src").mkdir(parents=True)
    subprocess.run([compiler, "root.pruv", "--manifest", "pruv.json", "--rust-extern", "pruv_str=adapter",
                    "--proof-cache", work / "proofs", "--module-cache", work / "modules",
                    "--emit", "napi", *flags, "-o", crate / "src/lib.rs"], cwd=SHADOW, check=True)
    shutil.copy(BRIDGE / "node/build.rs", crate)
    fs = f'pruv_fs = {{ path = "{(BRIDGE / "fs").as_posix()}" }}\n' if "pruv_fs=adapter" in flags else ""
    (crate / "Cargo.toml").write_text(f'''[package]
name = "ei_{name}"
version = "0.1.0"
edition = "2021"
publish = false
[lib]
crate-type = ["cdylib"]
[dependencies]
pruv_str = {{ package = "pruv-str-adapter", path = "{(SHADOW.parent / "json/str_adapter").as_posix()}" }}
{fs}napi = {{ version = "=3.17.0", default-features = false, features = ["napi8"] }}
napi-derive = "=3.8.0"
[build-dependencies]
napi-build = "=2.7.0"
[workspace]
''', encoding="utf-8")
    target = Path(os.environ.get("CARGO_TARGET_DIR", work / "target")).resolve()
    subprocess.run(["cargo", "build", "--release", "--target-dir", target], cwd=crate, check=True)
    lib = {"win32": f"ei_{name}.dll", "darwin": f"libei_{name}.dylib", "linux": f"libei_{name}.so"}[sys.platform]
    shutil.copy(target / "release" / lib, work / f"{name}.node")


def main():
    cli = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    cli.add_argument("compiler", type=Path)
    args = cli.parse_args()
    with tempfile.TemporaryDirectory(prefix="napi_ei_") as tmp:
        work = Path(tmp)
        for name, flags in BUILDS.items():
            build(args.compiler.resolve(), work, name, flags)
        subprocess.run(["node", HERE / "check.cjs", work / "sync.node", work / "async.node"], check=True,
                       timeout=600, env={**os.environ, "UV_THREADPOOL_SIZE": "1"})


if __name__ == "__main__":
    main()
