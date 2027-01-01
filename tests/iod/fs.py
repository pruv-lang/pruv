"""Link the same filesystem module into a Rust executable and a Node addon."""
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile

HERE = Path(__file__).resolve().parent
BRIDGE = HERE.parents[1] / "bridge"
SOURCE = HERE.parent / "spec/fsmeta/root.pruv"


def check_contracts(paths):
    source = (paths / "path.pruv").read_text(encoding="utf-8")
    for name, entry in [("join", "join"), ("resolve", "resolved")]:
        # The resolve ABI splits the tuple into a string and an inout error code.
        header = source.split(f"pub fn {entry}(", 1)[1].split("{", 1)[0]
        expected = header.split("! ", 1)[1].replace("result.1", "err").replace("result.0", "result")
        for file in [BRIDGE.parent / "SPEC.md", SOURCE.with_name("ops.pruv")]:
            text = file.read_text(encoding="utf-8")
            decl = text.split(f"trusted rust fn {name}(", 1)[1].split(";", 1)[0]
            contract, link = decl.split("! ", 1)[1].rsplit(" = ", 1)
            if contract.split() != expected.split() or link != f'"::pruv_fs::{name}"':
                raise SystemExit(f"{file}: {name} contract differs from path.pruv")


def check(work):
    compiler = Path(sys.argv[1]).resolve()
    # Both filesystem crates compile this same checked-in module, even in offline builds.
    paths = BRIDGE.parent / "pkgs/engineimport/native/fs"
    check_contracts(paths)
    generated = work / "path_generated.rs"
    subprocess.run([compiler, paths / "path.pruv", "--emit", "rs", "--rust-extern",
                    "path_host=adapter", "-o", generated], check=True)
    if generated.read_text(encoding="utf-8") != (paths / "src/path_generated.rs").read_text(encoding="utf-8"):
        raise SystemExit("Stale path_generated.rs. Regenerate it as described in SPEC.md.")
    watch = BRIDGE / "watch"
    generated = work / "watch_generated.rs"
    subprocess.run([compiler, watch / "watch.pruv", "--emit", "rs", "--rust-extern",
                    "watch_host=adapter", "-o", generated], check=True)
    if generated.read_text(encoding="utf-8") != (watch / "src/watch_generated.rs").read_text(encoding="utf-8"):
        raise SystemExit("Stale watch_generated.rs. Regenerate it as described in SPEC.md.")
    generated = work / "kind_generated.rs"
    subprocess.run([compiler, BRIDGE / "fs/kind.pruv", "--emit", "rs", "-o", generated], check=True)
    if generated.read_text(encoding="utf-8") != (BRIDGE / "fs/src/kind_generated.rs").read_text(encoding="utf-8"):
        raise SystemExit("Stale kind_generated.rs. Regenerate it as described in SPEC.md.")
    generated = work / "fstype_generated.rs"
    subprocess.run([compiler, BRIDGE / "fs/fstype.pruv", "--emit", "rs", "-o", generated], check=True)
    if generated.read_text(encoding="utf-8") != (BRIDGE / "fs/src/fstype_generated.rs").read_text(encoding="utf-8"):
        raise SystemExit("Stale fstype_generated.rs. Regenerate it as described in SPEC.md.")
    generated = work / "realpath_generated.rs"
    subprocess.run([compiler, BRIDGE / "fs/realpath.pruv", "--emit", "rs", "--rust-extern",
                    "path_host=adapter", "-o", generated], check=True)
    if generated.read_text(encoding="utf-8") != (BRIDGE / "fs/src/realpath_generated.rs").read_text(encoding="utf-8"):
        raise SystemExit("Stale realpath_generated.rs. Regenerate it as described in SPEC.md.")
    flags = ["--napi-sync", "plain_dir"]
    for name in "install_candidate path_kind modified_ms has_chats child_kind canonical spelled read_in read_follow follow_error absolute joined resolved verbatim parent base sep within copy_session_folder remove_session_copy".split():
        entry = "crate::ops::" + name
        flags.extend(["--napi-entry", entry])
        if name in ("install_candidate", "path_kind", "modified_ms", "has_chats", "child_kind", "canonical", "spelled", "read_in", "read_follow", "follow_error", "resolved",
                    "verbatim", "copy_session_folder", "remove_session_copy"):
            flags.extend(["--napi-sync", entry])
    for kind, dest, extra in [("rs", "generated.rs", []), ("napi", "lib.rs", flags)]:
        subprocess.run([compiler, SOURCE, "--emit", kind, "--rust-extern", "pruv_fs=adapter",
                        "-o", work / dest, *extra], check=True)
    subprocess.run([compiler, HERE.parent / "spec/r6d_12_fields.pruv", "--emit", "rs",
                    "--rust-extern", "pruv_fs=adapter", "-o", work / "handles.rs", "--trust-report", work / "trust.json"], check=True)
    trusted = json.loads((work / "trust.json").read_text(encoding="utf-8"))["packages"][0]["trusted"]
    assert [(t["path"], t["drop_effects"]) for t in trusted if t["kind"] == "trusted_rust_type"] == [
        ("::std::fs::File", ["fs"])]
    # tests/iod/fsgap.pruv: opened-file check, folder move, URL parts, package write, NFKD and number text on the real bridges.
    subprocess.run([compiler, HERE / "fsgap.pruv", "--emit", "rs", "--rust-extern", "pruv_fs=adapter",
                    "--rust-extern", "pruv_text=adapter", "-o", work / "gaps.rs"], check=True)
    (work / "main.rs").write_text('''mod gaps;
mod generated;
mod handles;
#[cfg(unix)]
fn descriptors() -> usize {
    std::fs::read_dir(if cfg!(target_os = "linux") { "/proc/self/fd" } else { "/dev/fd" }).unwrap().count()
}
fn main() {
    #[cfg(unix)]
    let before = descriptors();
    for _ in 0..32 { assert_eq!(handles::probe("main.rs"), 1); }
    #[cfg(unix)]
    assert_eq!(descriptors(), before);
    assert!(generated::plain_dir("."));
    assert!(!generated::plain_dir("main.rs"));
    check_gaps();
}
fn check_gaps() {
    for (url, shown) in [
        ("https://u:p@a/?#", "https://***@a/?#"),
        ("https://u@a", "https://***@a/"),
        ("https://:p@a:8/x?q=1#f", "https://***@a:8/x?q=1#***"),
        ("HTTP://A/b", "http://a/b"),
        ("mailto:a@b", "mailto:a@b"),
        ("not a url", ""),
    ] {
        assert_eq!(gaps::shown_url(url), shown, "{url}");
    }
    assert_eq!(gaps::url_fields("https://u:p@a:8/x?q=1#f"), "https\\nu\\np\\na\\n8\\n/x\\nq=1\\nf");
    assert_eq!(gaps::url_fields("file:///x"), "file\\n\\n\\n\\n\\n/x\\n\\n");
    let mut err = 0;
    std::fs::create_dir_all("gap/root/dir").unwrap();
    std::fs::write("gap/root/dir/file", b"x").unwrap();
    std::fs::write("gap/outside", b"x").unwrap();
    let root = pruv_fs::realpath("gap/root", &mut err);
    assert_eq!(err, 0);
    assert_eq!(gaps::size_inside(&root, "gap/root/dir/file"), 1);
    assert_eq!(gaps::size_inside(&root, "gap/outside"), -1);
    assert_eq!(gaps::size_inside(&root, "gap/root/missing"), -1);
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink("..", "gap/root/out").unwrap();
        assert_eq!(gaps::size_inside(&root, "gap/root/out/outside"), -1);
    }
    assert_eq!(gaps::move_folder("gap/root/dir", "gap/root/staged"), 0);
    std::fs::create_dir_all("gap/root/dir/kept").unwrap();
    assert_eq!(gaps::move_folder("gap/root/staged", "gap/root/dir"), 4);
    assert_eq!(gaps::move_folder("gap/root/missing", "gap/root/other"), 1);
    assert!(std::fs::metadata("gap/root/staged/file").is_ok());
    // Into itself: the exclusive rename answers 2, so the plain-rename path runs.
    #[cfg(unix)]
    assert_eq!(gaps::move_folder("gap/root/staged", "gap/root/staged/sub"), 2);
    assert_eq!(gaps::write_package("gap/package", b"????", b"body", b"HEAD", 1_234_567_890_123), 0);
    assert_eq!(std::fs::read("gap/package").unwrap(), b"HEADbody");
    let mtime = std::fs::metadata("gap/package").unwrap().modified().unwrap();
    assert_eq!(mtime.duration_since(std::time::UNIX_EPOCH).unwrap().as_millis(), 1_234_567_890_123);
    assert_eq!(gaps::write_package("gap/package", b"", b"", b"", 0), 4);
    assert_eq!(gaps::decomposed("\\u{fb01}\\u{e9}"), "fie\\u{301}");
    // fs.cjs compares these with String(x): random bit patterns, and random
    // digits around the two exponent thresholds (1e-6 and 1e21).
    let mut state = 0x9e37_79b9_7f4a_7c15u64;
    let mut next = move || {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        state
    };
    let mut lines = String::new();
    for i in 0..20_000 {
        let x = f64::from_bits(next());
        let near = (next() % 1_000_000) as f64 * 10f64.powi((next() % 36) as i32 - 13);
        for x in [x, if i % 2 == 0 { near } else { -near }] {
            lines += &format!("{:016x} {}\\n", x.to_bits(), gaps::number_text(x));
        }
    }
    std::fs::write("numbers.txt", lines).unwrap();
    check_urls();
}
// url.cjs writes urls.hex and compares these with `new URL`: url_parts, the url_parse
// href and the parts read from its offsets in Pruv.
fn check_urls() {
    let hex = |text: &str| text.bytes().map(|b| format!("{b:02x}")).collect::<String>();
    let mut out = String::new();
    for line in std::fs::read_to_string("urls.hex").unwrap().lines() {
        let bytes = (0..line.len()).step_by(2).map(|i| u8::from_str_radix(&line[i..i + 2], 16).unwrap()).collect();
        let text = String::from_utf8(bytes).unwrap();
        let parts = hex(&pruv_text::url_parts(&text));
        let href = pruv_text::url_parse(&text).map_or("-".into(), |u| hex(&u.href));
        out += &format!("{line}\\t{parts}\\t{href}\\t{}\\n", hex(&gaps::url_fields(&text)));
    }
    std::fs::write("urls.out", out).unwrap();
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
pruv_text = {{ path = "{(BRIDGE / 'text').as_posix()}" }}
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
    subprocess.run(["node", HERE / "url.cjs", "gen"], cwd=work, check=True, timeout=60)
    subprocess.run([dest / ("probe.exe" if os.name == "nt" else "probe")], cwd=work, check=True)
    subprocess.run(["node", HERE / "url.cjs", "check"], cwd=work, check=True, timeout=120)
    lib = {"win32": "fsmeta.dll", "darwin": "libfsmeta.dylib", "linux": "libfsmeta.so"}[sys.platform]
    shutil.copy(dest / lib, work / "fsmeta.node")
    subprocess.run(["node", HERE / "fs.cjs", work / "fsmeta.node"], cwd=work, check=True, timeout=60)


if __name__ == "__main__":
    with tempfile.TemporaryDirectory(prefix="pruv_fs_") as tmp:
        check(Path(tmp))
