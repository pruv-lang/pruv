"""Check the trusted host declarations, then link and run both Rust check modes."""
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import zlib

HERE = Path(__file__).resolve().parent
COMPILER = Path(sys.argv[1]).resolve()


def emit(work):
    src = HERE / "host.pruv"

    def compile_case(source, out, kind="rs", mode="all", extra=()):
        return subprocess.run([COMPILER, source, "--emit", kind, "--foreign-checks", mode,
                               "--rust-extern", "pruv_host=adapter", "-o", out, *extra],
                              capture_output=True, text=True)

    for mode, name in (("off", "generated.rs"), ("all", "checked.rs")):
        out = work / name
        result = compile_case(src, out, mode=mode)
        assert result.returncode == 0, result
        rust = out.read_text(encoding="utf-8")
        assert rust.count("::pruv_host::inflate_raw(data, cap)") == 1
        assert "result.as_ref().is_some_and" in rust and "inflate_raw: result length" in rust
        assert ".to_vec()" not in rust and ".clone()" not in rust
        # An owned option is private at a Pruv entry boundary.
        probe = "pub fn probe(data: &[u8], cap: i64) -> Option<Vec<u8>> { inflate(data, cap) }"
        assert rust.count("mod pruv_impl {") == 1
        out.write_text(rust.replace("mod pruv_impl {", "mod pruv_impl {\n" + probe), encoding="utf-8")

    bad = work / "bad.pruv"
    for before, after, code in (("! alloc", "", "missing_effect"),
                                ("! fs, alloc {", "! alloc {", "missing_effect"),
                                ("is_some(result) ==> len(some_val(result)) <= cap", "true", "ensures"),
                                ("Option<[u8]>", "Option<[i64]>", "foreign_signature")):
        bad.write_text(src.read_text(encoding="utf-8").replace(before, after, 1), encoding="utf-8")
        result = compile_case(bad, work / "bad.rs")
        assert result.returncode == 1 and json.loads(result.stdout)["code"] == code, result
    result = compile_case(src, work / "bad.ll", kind="ll")
    assert result.returncode == 1 and json.loads(result.stdout)["code"] == "unsupported_type", result

    # No direct [u8] parameter or let binding to request the safe indexing helper.
    source, out = work / "first.pruv", work / "first.rs"
    source.write_text('''trusted rust fn fetch() -> Option<[u8]> ! alloc ensures true = "::adapter::read_bytes";
fn first() -> i64 ! alloc {
  match fetch() {
    Some(b) => { if len(b) > 0 { return b[0]; } return 0; }
    None => { return 0; }
  }
}
''', encoding="utf-8")
    result = compile_case(source, out, extra=("--no-verify", "--rust-extern", "adapter=adapter"))
    assert result.returncode == 0, result
    with out.open("a", encoding="utf-8") as f:
        f.write("\nextern crate self as adapter; pub fn read_bytes() -> Option<Vec<u8>> { Some(vec![42]) }\n")
    subprocess.run(["rustc", "--edition=2021", "--crate-type=lib", "--emit=metadata", out], cwd=work, check=True)


def run(work):
    xml = b"<w:document>" + b"<w:p><w:r><w:t>hello</w:t></w:r></w:p>" * 135000 + b"</w:document>"
    (work / "document.xml").write_bytes(xml)
    encoder = zlib.compressobj(wbits=-15)
    (work / "document.deflate").write_bytes(encoder.compress(xml) + encoder.flush())
    shutil.copy(HERE / "host.rs", work / "main.rs")
    (work / "Cargo.toml").write_text(f"""[package]
name = "host_probe"
version = "0.1.0"
edition = "2021"
[[bin]]
name = "host_probe"
path = "main.rs"
[dependencies]
pruv_host = {{ path = "{(HERE.parents[1] / 'bridge/host').as_posix()}" }}
""", encoding="utf-8")
    target = work / "target"
    subprocess.run(["cargo", "build", "--release", "--target-dir", target], cwd=work, check=True)
    exe = target / "release" / ("host_probe.exe" if os.name == "nt" else "host_probe")
    # One millisecond before and at each 2024 New York transition.
    instants = [-1, 0, 1710053999999, 1710054000000, 1730613599999, 1730613600000]
    js = "console.log(JSON.stringify(" + json.dumps(instants) + ".map(ms => new Date(ms).getTimezoneOffset())))"
    for zone in ("America/New_York", "Asia/Seoul", "Asia/Kathmandu", "Africa/Monrovia", None):
        env = os.environ.copy()
        if zone:
            env["TZ"] = zone
        else:
            env.pop("TZ", None)
        expected = json.loads(subprocess.check_output(["node", "-e", js], env=env))
        pairs = [str(x) for pair in zip(instants, expected) for x in pair]
        subprocess.run([exe, *pairs], cwd=work, env=env, check=True)
    for zone, want in (("Unknown/Zone", 0), (":America/New_York", 300),
                       ("posix/America/New_York", 300), ("right/America/New_York", 300),
                       ("KST-9", -540), ("EST5", 300), (":/usr/share/zoneinfo/America/New_York", 300)):
        subprocess.run([exe, "0", str(want)], cwd=work, env={**os.environ, "TZ": zone}, check=True)
    if os.supports_bytes_environ:
        subprocess.run([exe, "0", "0"], cwd=work, env={**os.environb, b"TZ": b"\xff"}, check=True)
    if "--bench" in sys.argv:
        subprocess.run([exe], cwd=work, check=True)


with tempfile.TemporaryDirectory() as directory:
    emit(Path(directory))
    if "--emit-only" not in sys.argv:
        run(Path(directory))
