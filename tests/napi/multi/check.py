"""Build one native addon from a target-specific root and four Pruv modules."""
import argparse
import json
import os
from pathlib import Path
import shutil
import sqlite3
import subprocess
import sys
import tempfile

HERE = Path(__file__).resolve().parent
BRIDGE = HERE.parents[2] / "bridge"
EXPORTS = {
    "exec": ["exec_file"],
    "store": ["open_store", "read_value", "close_store"],
    "host": ["inflate_raw", "local_offset_minutes"],
    "tree_windows": ["taskkill"],
    "tree_unix": ["capture_start_id", "signal_raw"],
}


def flags(modules):
    args = []
    for mod in modules:
        for name in EXPORTS[mod]:
            path = f"crate::{mod}::{name}"
            args.extend(["--napi-entry", path])
            if name not in ("exec_file", "inflate_raw"):
                args.extend(["--napi-sync", path])
    return args


def emit(compiler, work):
    for os_name in ("windows", "unix"):
        dest = work / (os_name + ".rs")
        subprocess.run([compiler, HERE / (os_name + ".pruv"), "--emit", "napi",
                        "--rust-extern", "pruv_host=adapter", "--rust-extern", "pruv_sqlite=adapter",
                        *flags(["exec", "store", "host", "tree_" + os_name]), "-o", dest], check=True)
        text = dest.read_text(encoding="utf-8")
        for marker in ("mod pruv_node {", "mod pruv_impl {", "fn pruv_proc_run<",
                       "::pruv_host::inflate_raw(", "::pruv_sqlite::open_read("):
            assert text.count(marker) == 1, marker
        assert ('js_name = "taskkill"' in text) == (os_name == "windows")
        assert ('js_name = "signalRaw"' in text) == (os_name == "unix")
    return work / ("windows.rs" if os.name == "nt" else "unix.rs")


def build(work, source):
    # The compiler checks extern names. Cargo resolves each adapter once.
    (work / "src").mkdir(exist_ok=True)
    shutil.copy(source, work / "src/lib.rs")
    shutil.copy(BRIDGE / "node/build.rs", work)
    (work / "Cargo.toml").write_text(f"""[package]
name = "multi"
version = "0.1.0"
edition = "2021"
[lib]
crate-type = ["cdylib"]
[dependencies]
napi = {{ version = "=3.17.0", default-features = false, features = ["napi4"] }}
napi-derive = "=3.8.0"
pruv_host = {{ path = "{(BRIDGE / 'host').as_posix()}" }}
pruv_sqlite = {{ path = "{(BRIDGE / 'sqlite').as_posix()}" }}
[build-dependencies]
napi-build = "=2.7.0"
[workspace]
[profile.release]
opt-level = "s"
lto = true
codegen-units = 1
strip = "symbols"
""", encoding="utf-8")
    target = work / "target"
    subprocess.run(["cargo", "build", "--release", "--target-dir", target], cwd=work, check=True)
    lib = {"darwin": "libmulti.dylib", "linux": "libmulti.so", "win32": "multi.dll"}[sys.platform]
    shutil.copy(target / "release" / lib, work / "multi.node")


def selection(compiler, work):
    root = work / "root.pruv"
    out = work / "probe.rs"

    def probe(*args, kind="napi", error=None):
        result = subprocess.run([compiler, root, "--emit", kind, "-o", out, *args],
                                text=True, capture_output=True)
        if error == "cli":
            assert result.returncode == 2 and "--napi-entry requires" in result.stderr, result
        elif error:
            assert result.returncode == 1 and json.loads(result.stdout)["code"] == error, result
        else:
            assert result.returncode == 0, result
            return out.read_text(encoding="utf-8")

    root.write_text("mod a; mod b; pub fn root_fn() -> bool { return true; }", encoding="utf-8")
    (work / "a").mkdir()
    (work / "a.pruv").write_text("mod child; fn hidden() -> bool { return true; }", encoding="utf-8")
    (work / "a/child.pruv").write_text("""
pub fn get_id(x: i64) -> i64 ! fs requires x > 0 { return x; }
pub fn generic<T>(x: T) -> T { return x; }
pub struct Point { x: i64 }
impl Point { pub fn coord(self) -> i64 { return self.x; } }
pub fn ref() -> bool { return true; }
pub fn restricted(inout n: i64) -> () { n = 9; }
""", encoding="utf-8")
    (work / "b.pruv").write_text("""
pub fn getId() -> bool { return true; }
pub fn get_id() -> bool { return true; }
pub fn root_fn() -> bool { return true; }
""", encoding="utf-8")
    path = "crate::a::child::get_id"
    entry = ("--napi-entry", path)
    original = probe()
    assert 'js_name = "rootFn"' in original and original.count("fn export_") == 1
    text = probe(*entry, "--napi-sync", path, "--napi-entry", "crate::a::child::ref")
    assert 'js_name = "getId"' in text and 'js_name = "ref"' in text
    assert "fn export_root_fn(" in text and "PromiseRaw" not in text
    assert "checked(|| super::pruv_impl::pruv_m_f_" in text
    assert "pruv: requires violated: crate::a::child::get_id" in text
    assert probe(*entry) == probe(*entry, *entry)
    probe(*entry, kind="rs", error="cli")
    for name in ("crate::a::hidden", "crate::a::child::generic", "crate::a::child::Point::coord",
                 "crate::a::child::Point__coord", "crate::missing", "crate::root_fn",
                 "crate::b::get_id", "crate::b::getId", "crate::b::root_fn"):
        probe(*entry, "--napi-entry", name, error="napi_glue")
    for name in ("get_id", "getId", "crate::b::get_id"):
        probe(*entry, "--napi-sync", name, error="napi_glue")
    probe("--napi-sync", path, error="napi_glue")
    # R-7-9a: --napi-async uses the same names as --napi-sync.
    child = "crate::a::child::ref"
    text = probe(*entry, "--napi-entry", child, "--napi-async", child, "--napi-async", "root_fn")
    assert text.count("pruv_async::start(env, signal,") == 2 and "fn export_root_fn(env: napi::Env, " in text
    assert text == probe(*entry, "--napi-entry", child, "--napi-async", child, "--napi-async", child,
                         "--napi-async", "root_fn")
    for args in (("--napi-async", "ref"), ("--napi-async", "crate::a::child::Ref"), ("--napi-async", path),
                 ("--napi-async", child, "--napi-sync", child), ("--napi-async", "crate::a::hidden")):
        probe(*entry, "--napi-entry", child, *args, error="napi_glue")
    probe("--napi-async", child, error="napi_glue")
    # R-7-9d: two state types with one JS class name are ambiguous.
    saved = root.read_text(encoding="utf-8")
    (work / "c.pruv").write_text("pub struct Acc { n: i64 }\npub fn make() -> Acc { return Acc { n: 1 }; }", encoding="utf-8")
    (work / "d.pruv").write_text("pub struct Acc { n: i64 }\npub fn build() -> Acc { return Acc { n: 2 }; }", encoding="utf-8")
    root.write_text("mod c; mod d;", encoding="utf-8")
    states = ("--napi-entry", "crate::c::make", "--napi-entry", "crate::d::build")
    assert 'js_name = "Acc"' in probe(*states, "--napi-state", "crate::c::Acc")
    probe(*states, "--napi-state", "crate::c::Acc", "--napi-state", "crate::d::Acc", error="napi_glue")
    root.write_text(saved, encoding="utf-8")
    probe("--napi-entry", "crate::a::child::restricted", error="entry_signature")
    (work / "ref").mkdir()
    (work / "ref.pruv").write_text("mod ref;", encoding="utf-8")
    (work / "ref/ref.pruv").write_text("pub fn ref() -> i64 ! fs { return 1; }", encoding="utf-8")
    root.write_text("mod ref;", encoding="utf-8")
    keyword = "crate::ref::ref::ref"
    assert 'js_name = "ref"' in probe("--napi-entry", keyword, "--napi-sync", keyword)
    # Mount keys use the same source spelling. A dependency cannot become an entry.
    (work / "ref.pruv").unlink()
    (work / "dep").mkdir()
    (work / "dep/lib.pruv").write_text("pub fn answer() -> i64 { return 1; }", encoding="utf-8")
    (work / "dep/pruv.json").write_text(json.dumps({
        "name": "dep", "version": "0.1.0", "root": "lib.pruv",
    }), encoding="utf-8")
    manifest = work / "pruv.json"
    manifest.write_text(json.dumps({
        "name": "app", "version": "0.1.0", "root": "root.pruv",
        "dependencies": {"ref": {"path": "dep", "version": "0.1"}},
    }), encoding="utf-8")
    root.write_text("mod ref; pub fn run() -> i64 { return crate::ref::answer(); }", encoding="utf-8")
    probe("--manifest", manifest)
    probe("--manifest", manifest, "--napi-entry", "crate::ref::answer", error="napi_glue")
    shutil.copy(HERE / "tree_windows.pruv", work)
    root.write_text("mod tree_windows; pub fn ProcessHandle() -> i64 { return 2; }", encoding="utf-8")
    probe("--napi-entry", "crate::tree_windows::taskkill", error="napi_glue")
    (work / "a.pruv").write_text("pub fn ProcessHandle() -> i64 { return 1; }", encoding="utf-8")
    root.write_text("mod tree_windows; mod a;", encoding="utf-8")
    probe("--napi-entry", "crate::tree_windows::taskkill", "--napi-entry", "crate::a::ProcessHandle", error="napi_glue")
    root.write_text("fn legacy() -> bool { return true; }", encoding="utf-8")
    probe(*entry, error="napi_glue")
    root.write_text("pub fn optional_bytes() -> Option<[u8]> ! alloc { return None; }", encoding="utf-8")
    assert "pub fn optional_bytes() -> ::std::option::Option<::std::vec::Vec<u8>>" in probe(kind="rs")
    assert "pub fn export_optional_bytes() -> napi::Result<Option<PruvNodeBytes>>" in probe()
    # Standalone fallible constructors must be selected before signature checks.
    root.write_text("mod request;", encoding="utf-8")
    shutil.copy(HERE.parents[1] / "iod/request.pruv", work)
    extern = ("--rust-extern", "pruv_sqlite=adapter")
    probe(*extern, error="entry_signature")
    probe(*extern, "--napi-entry", "crate::request::open_store",
          "--napi-entry", "crate::request::held_request", "--napi-entry", "crate::request::close_store")


def check(compiler, work):
    selection(compiler, work)
    build(work, emit(compiler, work))
    db = work / "data.db"
    connection = sqlite3.connect(db)
    connection.execute("CREATE TABLE sample(value TEXT)")
    connection.execute("INSERT INTO sample VALUES('Pruv 🌳')")
    connection.commit()
    connection.close()
    subprocess.run(["node", HERE / "check.cjs", work / "multi.node", db],
                   env={**os.environ, "TZ": "Asia/Seoul"}, timeout=30, check=True)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("compiler", type=Path)
    parser.add_argument("--output", type=Path, help="keep the tested .node file")
    args = parser.parse_args()
    with tempfile.TemporaryDirectory(prefix="pruv_multi_") as tmp:
        check(args.compiler.resolve(), Path(tmp))
        if args.output:
            shutil.copyfile(Path(tmp) / "multi.node", args.output)
