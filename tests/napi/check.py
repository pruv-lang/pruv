"""Test --emit napi headers and diagnostics. With --node, build and load the fixture."""
import json
import os
from pathlib import Path
import runpy
import shutil
import subprocess
import sys
import tempfile

HERE = Path(__file__).resolve().parent
BRIDGE = HERE.parents[1] / "bridge/node"


def check(work):
    out = work / "src/lib.rs"
    out.parent.mkdir()

    def compile_entry(src, *flags, dest=out):
        return subprocess.run([sys.argv[1], str(src), "-o", str(dest), "--emit", "napi", *flags],
                              capture_output=True, text=True)

    src = HERE / "entries.pruv"
    sync = ("--napi-sync", "launch_now", "--napi-sync", "start_marker", "--napi-sync", "raw_signal",
            "--napi-sync", "write_now")
    result = compile_entry(src, *sync)
    assert result.returncode == 0, result
    text = out.read_text(encoding="utf-8")
    for marker in ('#[napi(object)]', 'js_name = "leftX"', 'js_name = "tryValues"',
                   'checked(|| super::pruv_impl::next_value(', 'napi::Result<Buffer>', 'napi::Result<Vec<String>>',
                   'napi::Result<Option<f64>>', 'napi::Status::GenericFailure'):
        assert marker in text, marker
    assert "fn export_launch_now(a0: String, a1: String) -> napi::Result<ProcessHandle>" in text
    assert "fn export_raw_signal(a0: f64, a1: bool, a2: f64) -> napi::Result<f64>" in text
    assert "fn export_spawn_detached(env: napi::Env" in text
    assert "Box::new(run)" in text  # Share task code across worker entries.
    assert "fn export_write_now(a0: String, a1: Uint8Array) -> napi::Result<f64>" in text
    assert "fn export_write_bytes(env: napi::Env" in text
    capture = text.split("fn pruv_proc_run<", 1)[1].split("\n}", 1)[0]
    assert "thread::sleep" not in capture and "thread::spawn" not in capture
    # Only the legacy Unix exit waiter can start a thread, after both EOFs.
    for reader in capture.split("fn capture(")[1:]:
        assert "thread::" not in reader.split("\n    }", 1)[0]
    assert "WaitForMultipleObjects" in capture and "fn poll(" in capture
    assert ".chars().count() as i64" in text
    assert "::sha2::Digest>::digest(" in text
    assert "from_raw_parts_mut(" in text
    assert "overlapping byte arguments" in text
    assert "fn export_lookup(a0: std::collections::HashMap<String, String>)" in text
    assert "export_hidden" not in text
    assert "fn export_check_words(a0: Array<'_>)" in text
    assert "fn export_total_bytes(a0: Array<'_>)" in text
    assert "texts.read(i as u32).as_str()" in text
    assert "fn export_at_text(a0: Vec<String>" in text
    assert "fn export_names(a0: Vec<String>" in text
    # Each variant changes one eligibility condition of the same full scan.
    scan = """pub fn scan(texts: Vec<String>) -> i64 ! alloc {
  for i in 0..len(texts) {
    let n: i64 = len(vec_get::<String>(texts, i));
  }
  return len(texts);
}
"""
    probe = work / "scan.pruv"
    generated = work / "scan.rs"
    # Synchronous exports do not require erasing the only worker's closure.
    command = src.read_text(encoding="utf-8").split("pub fn run_command", 1)[1].split("\n}", 1)[0]
    probe.write_text(scan + "pub fn run_command" + command + "\n}\n", encoding="utf-8")
    result = compile_entry(probe, dest=generated)
    assert result.returncode == 0, result
    single = generated.read_text(encoding="utf-8")
    assert "run: Some(run)" in single and "Box::new(run)" not in single
    assert "let queue = Some(&QUEUE)" in single
    launch = """pub fn launch(file: str, script: str) -> Process ! proc, alloc
  ensures !proc_stdin_open(result) && proc_size(result, 1) == 0 && !proc_eof(result, 2)
{
  let mut args: ProcessArgs = proc_args_push(proc_args_new(), "-e");
  args = proc_args_push(move args, script);
  let child: Process = proc_spawn_direct(file, args, "");
  let pid: i64 = proc_pid(child);
  return move child;
}
"""
    probe.write_text(launch, encoding="utf-8")
    result = compile_entry(probe, "--napi-sync", "launch", "--foreign-checks", "all", dest=generated)
    assert result.returncode == 0, result
    compact = generated.read_text(encoding="utf-8")
    assert "struct pruv_NodeProcess(" in compact and "type Lane =" not in compact
    assert "PruvProcStream" not in compact and "pruv_proc_wf(&pruv_r)" in compact
    assert "impl napi::Task for ProcessTask {" in compact
    assert compact.count("env.spawn(task)?.promise_object()") == 1
    # A second entry can return a different handle even if the first is direct.
    probe.write_text(launch + launch.replace("launch(", "group(").replace("spawn_direct", "spawn_detached"),
                     encoding="utf-8")
    result = compile_entry(probe, "--napi-sync", "launch", dest=generated)
    assert result.returncode == 0, result
    mixed = generated.read_text(encoding="utf-8")
    assert "type pruv_NodeProcess = pruv_Process" in mixed and "type Lane =" in mixed
    assert "PruvProcStream" in mixed
    probe.write_text("pub fn ref(pid: i64) -> i64 ! proc { return proc_signal_raw(pid, false, 0); }",
                     encoding="utf-8")
    result = compile_entry(probe, "--napi-sync", "ref", dest=generated)
    assert result.returncode == 0, result
    immediate = generated.read_text(encoding="utf-8")
    assert 'js_name = "ref"' in immediate and "fn export_pruv_ident_ref(a0: f64) -> napi::Result<f64>" in immediate
    probe.write_text(scan, encoding="utf-8")
    result = compile_entry(probe, dest=generated)
    assert result.returncode == 0, result
    assert "fn export_scan(a0: Array<'_>)" in generated.read_text(encoding="utf-8")
    for body, flags in [
        (scan.replace("-> i64", "-> Result<i64, i64>").replace("return len(texts);", "return Ok(len(texts));")
             .replace("texts, i));", "texts, i)); if n > 0 { return Ok(i); }"), ()),
        (scan, ("--no-verify",)),
        (scan, ("--foreign-checks", "all")),
        (scan.replace("! alloc {", "! alloc, io { print(7);"), ()),
        (scan.replace("0..len(texts)", "(0..len(texts)).rev()"), ()),
        (scan.replace("let n:", "let again: i64 = len(vec_get::<String>(texts, i)); let n:"), ()),
        (scan.replace("! alloc {", "! alloc requires len(texts) > 0 && len(texts[0]) == 2 {"), ()),
        (scan + "pub fn relay(v: Vec<String>) -> i64 ! alloc { return scan(v); }", ()),
    ]:
        probe.write_text(body, encoding="utf-8")
        result = compile_entry(probe, *flags, dest=generated)
        assert result.returncode == 0, (body, result)
        eager = generated.read_text(encoding="utf-8")
        if "alloc, io" in body:
            assert "fn export_scan(env: napi::Env, a0: Vec<String>) -> napi::Result<PromiseRaw" in eager
        else:
            assert "fn export_scan(a0: Vec<String>)" in eager, (body, flags)
    for flag in ("--trust-callers", "--proven-entries", "--backend=llvm"):
        result = compile_entry(src, flag)
        assert result.returncode == 2, result
    for effect in ("proc", "io", "net", "async"):
        probe.write_text("pub fn mixed() -> bool ! fs, " + effect + " { return true; }", encoding="utf-8")
        result = compile_entry(probe, "--napi-sync", "mixed", dest=generated)
        if effect == "proc":
            assert result.returncode == 0, result
            assert "fn export_mixed() -> napi::Result<bool>" in generated.read_text(encoding="utf-8")
        else:
            assert result.returncode == 1 and json.loads(result.stdout)["code"] == "napi_glue", result
    for name in ("missing_entry", "async_point", "larger", "round_trip"):
        result = compile_entry(src, "--napi-sync", name)
        assert result.returncode == 1 and json.loads(result.stdout)["code"] == "napi_glue", result
    result = subprocess.run([sys.argv[1], str(src), "-o", str(out), "--napi-sync", "launch_now"],
                            capture_output=True, text=True)
    assert result.returncode == 2, result
    bad = work / "bad.pruv"
    for body, code in [
        ("pub fn f(b: [u8]) -> [u8] { return sha256(b); }", "missing_effect"),
        ("pub fn f(b: [u8]) -> [u8] ! alloc cost 32 { return sha256(b); }", "cost_bound"),
        ("pub fn f(s: str) -> i64 { return len(string_trim::<i64>(s)); }", "type_arity"),
        ("pub fn f(b: [i64]) -> [u8] ! alloc { return sha256(b); }", "type_mismatch"),
        ("pub fn f(b: [u8]) -> [u8] ! alloc ensures len(result) == 31 { return sha256(b); }", "ensures"),
        ("pub fn f(s: str) -> str { return s.trim_matches(' '); }", "view_context"),
        ("pub fn f(s: str) -> i64 { let t: str = s.trim(); return len(t); }", "view_context"),
        ("pub fn f(s: str, t: str) -> ref str from(s) { return t.trim(); }", "borrow_escape"),
        ("pub fn f(s: str) -> i64 requires len(s) > 0 { return len(subview(s, 0, 1)); }", "utf8_boundary"),
        ("pub fn f(p: i64) -> i64 ! proc ensures result <= 2 { return proc_signal_raw(p, false, 0); }", "ensures"),
        ("pub fn f() -> bool { return max(false, true); }", "type_mismatch"),
    ]:
        bad.write_text(body, encoding="utf-8")
        result = compile_entry(bad)
        assert result.returncode == 1 and json.loads(result.stdout)["code"] == code, result
    for body, reason in [
        ("pub enum Mode { A, B }\npub fn read_mode(m: Mode) -> bool { return true; }", "Mode"),
        ("pub enum String { A, B }\npub fn read(s: String) -> bool { return true; }", "String"),
        ("pub fn get_id() -> bool { return true; }\npub fn getId() -> bool { return false; }", "getId"),
    ]:
        bad.write_text(body, encoding="utf-8")
        result = compile_entry(bad)
        assert result.returncode == 1, result
        diag = json.loads(result.stdout)
        assert diag["code"] == "napi_glue" and reason in diag["message"], diag
    assert out.read_text(encoding="utf-8") == text
    counter = out.with_name("counter.rs")
    result = compile_entry(HERE.parent / "runtime/p9b_rt_counter.pruv", dest=counter)
    assert result.returncode == 0, result
    legacy = counter.read_text(encoding="utf-8")
    assert 'fn export_run(' in legacy and legacy.count("fn export_") == 1
    record = work / "record.pruv"
    record.write_text("pub struct String { n: i64 }\npub fn read(s: String) -> i64 { return s.n; }", encoding="utf-8")
    result = compile_entry(record, dest=out.with_name("record.rs"))
    assert result.returncode == 0, result
    assert "super::pruv_impl::String" in out.with_name("record.rs").read_text(encoding="utf-8")
    iod = runpy.run_path(str(HERE.parent / "iod/check.py"))
    source = HERE.parent / "iod/request.pruv"
    store = out.with_name("store.rs")
    flags = tuple(arg for name in ("request", "open_store", "held_request", "close_store", "column_probe")
                  for arg in ("--napi-sync", name))
    result = iod["emit"](source, store, extra=flags)
    assert result.returncode == 0, result
    direct = store.read_text(encoding="utf-8")
    assert "Queue" not in direct and "PromiseRaw" not in direct
    assert "fn export_request(a0: String" in direct and "napi::Result<Buffer>" in direct
    if "--node" in sys.argv:
        # Share the same SQLite class between the immediate and default exports.
        body = source.read_text(encoding="utf-8")
        entries = body[body.index("pub fn request("):body.index("pub fn column_probe(")]
        probe.write_text(body + "\n" + entries.replace("pub fn ", "pub fn async_") + """
pub fn checked_close(take db: Connection, n: i64) -> bool ! fs
  requires n > 0
{ return close(move db); }
""", encoding="utf-8")
        result = iod["emit"](probe, store, extra=(*flags, "--napi-sync", "checked_close"))
        assert result.returncode == 0, result
        db = work / "fixture"
        iod["fixture"](db, 3)
        # Exercise queue recovery without making Node fail real API calls. A
        # rejected submission cannot release the lane via a finally callback,
        # but a submitted task whose promise could not be linked still owns it.
        probe = r"""
    #[napi]
    pub fn queue_probe(env: napi::Env) -> bool {
        thread_local! { static Q: Queue = Default::default(); }
        let mut jobs = std::collections::VecDeque::<Start>::new();
        jobs.push_back(Box::new(|_| (false, Err(napi::Error::from_reason("submit")))));
        jobs.push_back(Box::new(|_| (true, Err(napi::Error::from_reason("link")))));
        jobs.push_back(Box::new(|_| (false, Ok(()))));
        Q.with(|q| *q.borrow_mut() = Some(jobs));
        matches!(advance(&Q, &env), Err(e) if e.reason == "submit")
            && Q.with(|q| q.borrow().as_ref().is_some_and(|jobs| jobs.len() == 1))
            && advance(&Q, &env).is_ok()
            && Q.with(|q| q.borrow().is_none())
    }
"""
        for name in ("build.rs", "Cargo.lock", "build.mjs"):
            shutil.copy(BRIDGE / name, work)
        manifest = (BRIDGE / "Cargo.toml").read_text(encoding="utf-8")
        manifest = manifest.replace("[dependencies]", f'[dependencies]\npruv_sqlite = {{ path = "{(BRIDGE.parent / "sqlite").as_posix()}" }}')
        (work / "Cargo.toml").write_text(manifest.replace("../../bench", (HERE.parents[1] / "bench").as_posix()),
                                        encoding="utf-8")
        out.write_text(compact, encoding="utf-8")
        subprocess.run(["node", str(work / "build.mjs")], check=True,
                       env={**os.environ, "CARGO_TARGET_DIR": str(work / "target")})
        subprocess.run(["node", "--expose-gc", str(HERE / "check.cjs"), str(work / "pruv_bridge.node"),
                        "compact"], check=True, timeout=15)
        out.write_text(single, encoding="utf-8")
        subprocess.run(["node", str(work / "build.mjs")], check=True,
                       env={**os.environ, "CARGO_TARGET_DIR": str(work / "target")})
        subprocess.run(["node", str(HERE / "check.cjs"), str(work / "pruv_bridge.node"),
                        "single"], check=True, timeout=15)
        # Also exercise the Unix lazy-reader path selected by a Loop in the module.
        for loop in (False, True):
            if loop:
                # Keep the ordinary build on 2021 and compile the async prelude and memchr on 2024.
                cargo = work / "Cargo.toml"
                cargo.write_text(cargo.read_text(encoding="utf-8").replace('edition = "2021"', 'edition = "2024"'),
                                 encoding="utf-8")
                # Compile the all-sync SQLite module without any worker definitions.
                store.write_text(direct, encoding="utf-8")
                variant = work / "loop.pruv"
                variant.write_text(src.read_text(encoding="utf-8") + """
pub fn find_probe() -> i64 { return find_byte("ab", 98, 0, 2); }
pub fn loop_probe() -> Result<i64> ! proc, async, net, alloc {
  let l: Loop = ev_new(1);
  return ev_close(move l);
}
""", encoding="utf-8")
                result = compile_entry(variant, *sync)
                assert result.returncode == 0, result
                text = out.read_text(encoding="utf-8")
                assert "fn pruv_proc_start(" in text
                assert "fn memchr(" in text
            out.write_text(text.replace("mod pruv_node {", "mod pruv_node {" + probe, 1), encoding="utf-8")
            # A host item can shadow the Rust backend's glob re-export, but not the checked call.
            with out.open("a", encoding="utf-8") as host:
                host.write("\nfn next_value(_: i64) -> i64 { 7 }\nmod counter;\nmod record;\nmod store;\n")
            subprocess.run(["node", str(work / "build.mjs")], check=True,
                           env={**os.environ, "CARGO_TARGET_DIR": str(work / "target")})
            subprocess.run(["node", "--expose-gc", str(HERE / "check.cjs"), str(work / "pruv_bridge.node"),
                            str(db), "direct" if loop else "mixed"], check=True, timeout=60)


if __name__ == "__main__":
    with tempfile.TemporaryDirectory(prefix="N1_napi_") as tmp:
        check(Path(tmp))
