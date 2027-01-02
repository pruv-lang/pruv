"""Exercise selected proc and net workers in the existing async addon crate."""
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
    # Entries in the default single-flight queue, for environment teardown.
    entries += """
pub fn single_job(flag: Stop, file: str, mode: [u8], script: [u8], system_root: str) -> bool ! proc, fs, alloc {
  let seen: Observation = execute(flag, file, mode, script, str_bytes(""), 4096, false, 60000, 2000, 100,
                                  false, system_root);
  return seen.cancelled;
}
pub fn single_plain(file: str, args: Vec<String>) -> bool ! proc, alloc {
  match proc_run(file, args, "", proc_args_new(), proc_args_new(), 60000, 4096, false, false) {
    Ok(text) => { return true; }
    Err(code) => { return false; }
  }
}
"""
    src.write_text(entries, encoding="utf-8")
    result = compile_entry(src, *flags, "--napi-key", "execute=file", "--napi-key", "execute_tail=file",
                           "--napi-key", "next_job=store@git", dest=out)
    assert result.returncode == 0, result
    text = out.read_text(encoding="utf-8")
    # Only single_plain keeps a libuv FIFO: a cancellable entry must be stoppable at teardown.
    assert "pruv_exec::submit" in text and text.count("static QUEUE:") == 1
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
    addon = build_addon(work, "lanes")
    subprocess.run(["node", HERE / "lanes.cjs", addon], check=True, timeout=60,
                   env={**os.environ, "UV_THREADPOOL_SIZE": "1"})

    check_net(work, compile_entry)
    check_live(work, compile_entry, gate)


def check_net(work, compile_entry):
    fixture = HERE.parent / "spec/r7_9_net"
    flags = json.loads(fixture.with_suffix(".json").read_text(encoding="utf-8"))["flags"][2:]
    result = compile_entry(fixture.with_suffix(".pruv"), *flags, dest=work / "src/lib.rs")
    assert result.returncode == 0, result
    addon = build_addon(work, "net")
    result = subprocess.run(["node", HERE / "net.cjs", addon], check=True, timeout=60, stdout=subprocess.PIPE,
                            env={**os.environ, "UV_THREADPOOL_SIZE": "2"})
    assert b"PASS net" in result.stdout.splitlines(), result.stdout


def build_addon(work, name):
    target = Path(os.environ.get("CARGO_TARGET_DIR", work.parent / "target")).resolve()
    subprocess.run(["cargo", "build", "--release", "--lib", "--target-dir", target], cwd=work, check=True)
    lib = {"win32": "pruv_async_check.dll", "darwin": "libpruv_async_check.dylib",
           "linux": "libpruv_async_check.so"}[sys.platform]
    addon = work / f"{name}.node"
    shutil.copy(target / "release" / lib, addon)
    return addon


def check_live(work, compile_entry, gate):
    fixture = HERE.parent / "spec/r6l_13_live"
    flags = json.loads(fixture.with_suffix(".json").read_text(encoding="utf-8"))["flags"][2:]
    src = work / "live.pruv"
    out = work / "src/lib.rs"
    entries = fixture.with_suffix(".pruv").read_text(encoding="utf-8") + """
pub struct Filled { used: i64 }
pub fn parallel_next(inout s: S, flag: Stop) -> i64 ! proc
  requires 0 <= s.used && s.used < len(s.line)
{ return next(inout s, flag); }
pub fn parallel_into(inout s: S, flag: Stop, inout out: [u8]) -> Filled ! proc
  requires 0 <= s.used && s.used < len(s.line)
  ensures 0 <= result.used && result.used <= len(out)
{
  let from: i64 = s.used;
  let got: i64 = next(inout s, flag);
  if got <= 0 || len(out) == 0 { return Filled { used: 0 }; }
  out[0] = s.line[from];
  return Filled { used: 1 };
}
pub fn parallel_used(s: S) -> i64 ! proc
  requires s.used > 1
{ return s.used; }
pub fn parallel_drop(take s: S) -> i64 ! proc { return s.used; }
pub fn parallel_stop(take s: S, flag: Stop) -> i64 ! proc { return s.used; }
pub fn hold_pool() -> i64 ! proc { return 1; }
// The exit status of End without a grace.
pub fn finish_now(inout s: S) -> i64 ! proc, alloc {
  let Some(p) = replace(inout s.child, None::<LiveProcess>) else { return -100; };
  let mut log: [u8] = alloc(0, 0);
  let ended: Result<i64> = proc_live_end(move p, 0, inout log);
  match ended {
    Ok(code) => { return code; }
    Err(e) => { assert e == 5 || e == 6; return -100 - e; }
  }
}
pub fn first_into(flag: Stop, file: str, script: [u8], inout out: [u8]) -> Filled ! proc, alloc
  ensures 0 <= result.used && result.used <= len(out)
{
  let mut s: S = open_live(file, script);
  let got: i64 = next(inout s, flag);
  let _code: i64 = finish(inout s);
  if got <= 0 || len(out) == 0 { return Filled { used: 0 }; }
  out[0] = s.line[1];
  return Filled { used: 1 };
}
pub fn parallel_room(inout s: S, flag: Stop) -> i64 ! proc { return wait_room(inout s, flag); }
// R-7-9l: the bodies of next and wait_room with the read in the entry itself.
pub fn loop_next(inout s: S, flag: Stop) -> i64 ! proc
  requires 0 <= s.used && s.used < len(s.line)
  ensures len(s.line) == len(old(s.line))
  ensures -4 <= result && old(s.used) + result <= len(s.line)
{
  let from: i64 = s.used;
  let mut got: i64 = -2;
  if let Some(p) = inout s.child {
    got = proc_live_read(inout p, inout s.line, from, flag);
  }
  if got > 0 { s.used = from + got; }
  return got;
}
pub fn loop_room(inout s: S, flag: Stop) -> i64 ! proc
{
  let end: i64 = len(s.line);
  let mut got: i64 = -2;
  if let Some(p) = inout s.child {
    got = proc_live_read(inout p, inout s.line, end, flag);
  }
  return got;
}
// Reads at the start of the buffer, so any number of calls fits.
pub fn loop_take(inout s: S, flag: Stop) -> i64 ! proc
{
  let mut got: i64 = -2;
  if let Some(p) = inout s.child {
    let pid: i64 = proc_live_pid(p);
    assert pid <= 4294967295;
    got = proc_live_read(inout p, inout s.line, 0, flag);
  }
  return got;
}
// Many reads in one call.
pub fn loop_flood(inout s: S, flag: Stop) -> i64 ! proc
{
  let mut got: i64 = -2;
  for turn in 0..1000000000 {
    if let Some(p) = inout s.child {
      got = proc_live_read(inout p, inout s.line, 0, flag);
    }
    if got <= 0 { break; }
  }
  return got;
}
"""
    src.write_text(entries + (HERE.parent / "runtime/g10p_live.pruv").read_text(encoding="utf-8"), encoding="utf-8")
    parallel = ("parallel_next", "parallel_into", "parallel_used", "parallel_drop", "parallel_stop", "parallel_room",
                "hold_pool")
    loop = ("loop_next", "loop_room", "loop_take", "loop_flood")
    result = compile_entry(src, *flags, *(arg for name in parallel for arg in ("--napi-parallel", name)),
                           *(arg for name in loop for arg in ("--napi-loop", name)), dest=out)
    assert result.returncode == 0, result
    # Observe entry to the unbounded poll without a sleep or a timing assumption.
    text = out.read_text(encoding="utf-8")
    hold = "let answer = checked(|| super::pruv_impl::hold_pool("
    assert text.count(hold) == 1
    text = text.replace(hold, "crate::pruv_gate::enter(); " + hold)
    marker = "let n = unsafe { poll(fds.as_mut_ptr(), fds.len() as Count, ms) };"
    assert text.count(marker) == 1
    text = text.replace(marker, "if ms == -1 { crate::LIVE_WAITS.fetch_add(1, ::std::sync::atomic::Ordering::Release); } " + marker)
    marker = "let result = unsafe { WaitForMultipleObjects(n, handles.as_ptr(), 0, ms) };"
    assert text.count(marker) == 1
    text = text.replace(marker, "if ms == u32::MAX { crate::LIVE_WAITS.fetch_add(1, ::std::sync::atomic::Ordering::Release); } " + marker)
    # A read of an open pipe waits alertably, so that its completion can run.
    marker = "let signalled = unsafe { WaitForMultipleObjectsEx(count, stop.as_ptr(), 0, u32::MAX, 1) };"
    assert text.count(marker) == 1
    text = text.replace(marker, "crate::LIVE_WAITS.fetch_add(1, ::std::sync::atomic::Ordering::Release); " + marker)
    # So does the pool read of a pipe the loop has adopted, on its own event.
    marker = "let first = unsafe { WaitForMultipleObjects(count as u32, handles.as_ptr(), 0, u32::MAX) };"
    assert text.count(marker) == 1
    text = text.replace(marker, "crate::LIVE_WAITS.fetch_add(1, ::std::sync::atomic::Ordering::Release); " + marker)
    # Always send the real KILL. Only fault its reported result.
    kill = "let killed = tree.kill(child).is_ok();"
    assert text.count(kill) == 1
    text = text.replace(kill, kill + " let killed = killed && !crate::FAIL_KILL.swap(false, ::std::sync::atomic::Ordering::AcqRel);")
    # Linux KILL through the pidfd of a reaped leader does not come that way.
    kill = "matches!(signal_group(fd, 9), 0 | 1 | 3)"
    assert text.count(kill) == 1
    text = text.replace(kill, "(" + kill + " && !crate::FAIL_KILL.swap(false, ::std::sync::atomic::Ordering::AcqRel))")
    out.write_text(text + gate + """
static FAIL_KILL: ::std::sync::atomic::AtomicBool = ::std::sync::atomic::AtomicBool::new(false);
#[napi_derive::napi(js_name = "failNextKill")]
pub fn fail_next_kill() { FAIL_KILL.store(true, ::std::sync::atomic::Ordering::Release); }
static LIVE_WAITS: ::std::sync::atomic::AtomicU32 = ::std::sync::atomic::AtomicU32::new(0);
#[napi_derive::napi(js_name = "liveWaits")]
pub fn live_waits() -> u32 { LIVE_WAITS.load(::std::sync::atomic::Ordering::Acquire) }
""", encoding="utf-8")
    addon = build_addon(work, "live")
    # The loop cases run in their own process, with their own time limit.
    for cases in ((), ("loop",)):
        subprocess.run(["node", "--expose-gc", HERE.parent / "runtime/g10p_live.cjs", addon, *cases],
                       check=True, timeout=60,
                       env={**os.environ, "UV_THREADPOOL_SIZE": "1", "PRUV_PYTHON": sys.executable})

    # A lane on a native state must not depend on a Cancel or on pruv_fs.
    src.write_text("""pub struct S { n: i64 }
pub fn make(n: i64) -> S { return S { n: n }; }
pub fn read(s: S) -> i64 ! proc { return s.n; }
pub fn close(take s: S) -> i64 ! proc { return s.n; }
""", encoding="utf-8")
    result = compile_entry(src, "--napi-state", "S", "--napi-parallel", "read", "--napi-parallel", "close", dest=out)
    assert result.returncode == 0, result
    assert "pruv_fs" not in out.read_text(encoding="utf-8")
    addon = build_addon(work, "state")
    subprocess.run(["node", "-e", """
const assert = require('node:assert/strict'), m = require(process.argv[1]);
(async () => {
  const s = m.make(7);
  assert.equal(await m.read(s), 7);
  assert.equal(await m.close(s), 7);
  assert.throws(() => m.read(s), /state consumed/);
})();
""", addon], check=True, timeout=60)
    check_state_invariant(work, compile_entry)


def check_state_invariant(work, compile_entry):
    # R-7-9m: a state with a struct invariant and a child process, kept between host calls.
    fixture = HERE.parent / "spec/r7_9m_state_invariant"
    flags = json.loads(fixture.with_suffix(".json").read_text(encoding="utf-8"))["flags"][2:]
    out = work / "src/lib.rs"
    result = compile_entry(fixture.with_suffix(".pruv"), *flags, dest=out)
    assert result.returncode == 0, result
    text = out.read_text(encoding="utf-8")
    # Safe Rust has no entry that assumes the invariant, also after a crate-root `include!`.
    for name in ("feed", "line_ends", "tail_lines", "pending", "poke"):
        assert f"pub(super) unsafe fn pruv_napi_lease_{name}(" in text and f"fn {name}(" not in text, name
    assert "pub(super) unsafe fn pruv_napi_lease_live_watch(" in text and "fn live_watch(s:" not in text
    addon = build_addon(work, "invariant")
    subprocess.run(["node", HERE / "state_invariant.cjs", addon], check=True, timeout=60,
                   env={**os.environ, "PRUV_PYTHON": sys.executable})
    # An unverified build keeps the ordinary entries, which other entries call by name.
    result = compile_entry(fixture.with_suffix(".pruv"), *flags, "--no-verify", dest=out)
    assert result.returncode == 0, result
    build_addon(work, "invariant_unverified")
