"""Build the engine-import parser from this bundle. Needs only pruvc, Python 3 and Rust (cargo).

    python3 build.py --pruvc PATH core               # Rust library crate, built for the host
    python3 build.py --pruvc PATH core --wasm        # the same crate also for wasm32-unknown-unknown
    python3 build.py --pruvc PATH node               # Node-API addon (native only)
    python3 build.py --pruvc PATH node --async       # Node-API addon with async inspect/codex_page,
                                                     # PruvBytes and AbortSignal cancellation

The core crate has no dependency besides the pruv_str adapter in json/adapter/, so it builds offline. The
Node-API layer adds napi crates (pinned below) and the pruv_fs adapter in native/fs; with --offline it
needs them in the local cargo registry or a vendored source. Output goes to --out (default ./out).
"""
import argparse
import json
import os
import shutil
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
# The shared JSON package: inside the bundle, or next to this package in the source tree.
JSON = HERE / "json" if (HERE / "json").is_dir() else HERE.parent / "json"
VERSION = json.loads((HERE / "pruv.json").read_text())["version"]
STATE = ["--napi-state", "crate::catalog::CodexState"]
ASYNC = ["--rust-extern", "pruv_fs=adapter", "--napi-async", "inspect", "--napi-async", "codex_page"]
NAPI = '''napi = { version = "=3.17.0", default-features = false, features = ["napi8"] }
napi-derive = "=3.8.0"
[build-dependencies]
napi-build = "=2.7.0"
'''


def toml_path(p):
    return json.dumps(p.as_posix())


def pruvc(args, emit, out, *flags):
    cache = args.out / "cache"
    subprocess.run([args.pruvc, HERE / "root.pruv", "--manifest", HERE / "pruv.json",
                    "--rust-extern", "pruv_str=adapter", "--proof-cache", cache / "proofs",
                    "--module-cache", cache / "modules", "--emit", emit, *flags, "-o", out], check=True)


def cargo(args, crate, *extra):
    cmd = ["cargo", "build", "--release", "--target-dir", args.out / "target", *extra]
    if args.offline:
        cmd.append("--offline")
    subprocess.run(cmd, cwd=crate, check=True)


def core(args):
    crate = args.out / "core"
    (crate / "src").mkdir(parents=True, exist_ok=True)
    pruvc(args, "rs", crate / "src/lib.rs")
    (crate / "Cargo.toml").write_text(f'''[package]
name = "pruv-engineimport"
version = "{VERSION}"
edition = "2021"
license = "MIT OR Apache-2.0"
publish = false
[lib]
name = "engineimport"
[dependencies]
pruv_str = {{ package = "pruv-str-adapter", path = {toml_path(JSON / "adapter")} }}
[workspace]
''', encoding="utf-8")
    cargo(args, crate)
    if args.wasm:
        cargo(args, crate, "--target", "wasm32-unknown-unknown")
    print(f"engineimport {VERSION} core: {crate}")


def node(args):
    name = "engineimport_node"
    crate = args.out / ("node_async" if args.async_ else "node")
    (crate / "src").mkdir(parents=True, exist_ok=True)
    pruvc(args, "napi", crate / "src/lib.rs", *STATE, *(ASYNC if args.async_ else []))
    shutil.copy(HERE / "native/build.rs", crate / "build.rs")
    fs = f"pruv_fs = {{ path = {toml_path(HERE / 'native/fs')} }}\n" if args.async_ else ""
    (crate / "Cargo.toml").write_text(f'''[package]
name = "{name}"
version = "{VERSION}"
edition = "2021"
license = "MIT OR Apache-2.0"
publish = false
[lib]
crate-type = ["cdylib"]
[dependencies]
pruv_str = {{ package = "pruv-str-adapter", path = {toml_path(JSON / "adapter")} }}
{fs}{NAPI}[workspace]
''', encoding="utf-8")
    cargo(args, crate)
    lib = {"win32": f"{name}.dll", "darwin": f"lib{name}.dylib"}.get(sys.platform, f"lib{name}.so")
    addon = args.out / ("engineimport_async.node" if args.async_ else "engineimport.node")
    shutil.copy(args.out / "target/release" / lib, addon)
    print(f"engineimport {VERSION} addon: {addon}")


def main():
    cli = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    cli.add_argument("what", choices=["core", "node"])
    cli.add_argument("--pruvc", type=Path, default=os.getenv("PRUVC", "pruvc"))
    cli.add_argument("--out", type=Path, default=HERE / "out")
    cli.add_argument("--wasm", action="store_true", help="core: also build for wasm32-unknown-unknown")
    cli.add_argument("--async", dest="async_", action="store_true", help="node: async entries and PruvBytes")
    cli.add_argument("--offline", action="store_true", help="pass --offline to cargo")
    args = cli.parse_args()
    args.out = args.out.resolve()
    if args.pruvc.parent != Path("."):
        args.pruvc = args.pruvc.resolve()
    (core if args.what == "core" else node)(args)


if __name__ == "__main__":
    main()
