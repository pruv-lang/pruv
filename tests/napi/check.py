"""Test --emit napi headers and diagnostics. With --node, build and load the fixture."""
import functools
import json
import os
from pathlib import Path
import re
import runpy
import shutil
import subprocess
import sys
import tempfile

HERE = Path(__file__).resolve().parent
BRIDGE = HERE.parents[1] / "bridge/node"
ASYNC = ("--napi-state", "Acc", "--napi-state", "Mark", *(arg for name in ("digest", "pair_len", "need", "fails", "scan", "acc_page", "mark_get", "mark_take")
                                   for arg in ("--napi-async", name)))

# Test-only instrumentation. Register each original allocation before the
# conversion loop. Observe actual deallocation, including untouched suffixes.
DROPS = r"""
mod usage_drops {
    use std::alloc::{GlobalAlloc, Layout, System};
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::Relaxed};

    static ACTIVE: AtomicBool = AtomicBool::new(false);
    static PTRS: [AtomicUsize; 601] = [const { AtomicUsize::new(0) }; 601];
    pub fn track(index: usize, ptr: usize) {
        PTRS[index].store(ptr, Relaxed);
        if index == 600 { ACTIVE.store(true, Relaxed); }
    }
    struct Tracking;
    #[global_allocator]
    static ALLOC: Tracking = Tracking;
    unsafe impl GlobalAlloc for Tracking {
        unsafe fn alloc(&self, layout: Layout) -> *mut u8 { unsafe { System.alloc(layout) } }
        unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
            if ACTIVE.load(Relaxed) {
                for slot in &PTRS {
                    if slot.load(Relaxed) == ptr as usize {
                        slot.store(0, Relaxed);
                        break;
                    }
                }
            }
            unsafe { System.dealloc(ptr, layout) }
        }
    }
    #[napi_derive::napi(js_name = "usageLive")]
    pub fn live() -> i32 {
        if !ACTIVE.swap(false, Relaxed) { return -1; }
        PTRS.iter().filter(|p| p.load(Relaxed) != 0).count() as i32
    }
}
"""

# Test-only gate: hold the pool thread inside a task, and count started and finished checked calls.
GATE = r"""
mod pruv_gate {
    use napi_derive::napi;
    use std::sync::{Condvar, Mutex};
    static GATE: Mutex<(bool, u32, u32)> = Mutex::new((false, 0, 0));
    static CHANGED: Condvar = Condvar::new();
    thread_local! { static FAIL: std::cell::Cell<bool> = const { std::cell::Cell::new(false) }; }
    #[napi(js_name = "failConversion")]
    pub fn fail_conversion() { FAIL.set(true); }
    pub struct Probe<J>(pub J);
    impl<J: napi::bindgen_prelude::ToNapiValue> napi::bindgen_prelude::ToNapiValue for Probe<J> {
        unsafe fn to_napi_value(raw: napi::sys::napi_env, value: Self) -> napi::Result<napi::sys::napi_value> {
            if FAIL.replace(false) {
                let env = napi::Env::from_raw(raw);
                let _: bool = env.run_script("globalThis.probeBusy()")?;
                return Err(napi::Error::from_reason("injected JS conversion failure"));
            }
            unsafe { J::to_napi_value(raw, value.0) }
        }
    }
    pub fn enter() {
        let mut g = GATE.lock().unwrap();
        g.1 += 1;
        CHANGED.notify_all();
        while g.0 { g = CHANGED.wait(g).unwrap(); }
    }
    pub fn leave() {
        GATE.lock().unwrap().2 += 1;
        CHANGED.notify_all();
    }
    #[napi(js_name = "gateArm")]
    pub fn arm() { GATE.lock().unwrap().0 = true; }
    #[napi(js_name = "gateRelease")]
    pub fn release() { GATE.lock().unwrap().0 = false; CHANGED.notify_all(); }
    #[napi(js_name = "gateWaitStarted")]
    pub fn wait_started(n: u32) {
        let mut g = GATE.lock().unwrap();
        while g.1 < n { g = CHANGED.wait(g).unwrap(); }
    }
    #[napi(js_name = "gateCounts")]
    pub fn counts() -> Vec<u32> { let g = GATE.lock().unwrap(); vec![g.1, g.2] }
}

// A second gate inside readPruvBytes, between the stat and the reads.
mod pruv_read_gate {
    use napi_derive::napi;
    use std::sync::{Condvar, Mutex};
    static GATE: Mutex<(bool, u32)> = Mutex::new((false, 0));
    static CHANGED: Condvar = Condvar::new();
    pub fn pass() {
        let mut g = GATE.lock().unwrap();
        g.1 += 1;
        CHANGED.notify_all();
        while g.0 { g = CHANGED.wait(g).unwrap(); }
    }
    #[napi(js_name = "readGateArm")]
    pub fn arm() -> u32 { let mut g = GATE.lock().unwrap(); g.0 = true; g.1 }
    #[napi(js_name = "readGateRelease")]
    pub fn release() { GATE.lock().unwrap().0 = false; CHANGED.notify_all(); }
    #[napi(js_name = "readGateWait")]
    pub fn wait(n: u32) {
        let mut g = GATE.lock().unwrap();
        while g.1 < n { g = CHANGED.wait(g).unwrap(); }
    }
}
"""


def check_state_lease(work, compile_entry):
    src = work / "lease.pruv"
    out = work / "lease.rs"
    src.write_text("""pub struct Store { names: Vec<String> }
pub fn probe(s: Store, other: Vec<String>, label: str, n: i64) -> i64 ! alloc
requires n > 0
{
  if len(s.names) > 0 { return len(vec_get::<String>(s.names, 0)); }
  if len(other) > 0 { return len(vec_get::<String>(other, 0)); }
  return len(label);
}
""", encoding="utf-8")
    state = ("--napi-state", "Store")
    result = compile_entry(src, *state, dest=out)
    assert result.returncode == 0, result
    text = out.read_text(encoding="utf-8")
    checked = text.split("pub fn probe(", 1)[1].split("\n}", 1)[0]
    leased = text.split("pub(super) unsafe fn pruv_napi_lease_probe(", 1)[1].split("\n}", 1)[0]
    for guard in ("s.names.len()", "s.names.iter()"):
        assert guard in checked and guard not in leased, guard
    for guard in ("other.len() as u64", "label.len() as u64", "requires violated: crate::probe"):
        assert guard in checked and guard in leased, guard
    assert "checked(|| unsafe { super::pruv_impl::pruv_napi_lease_probe(" in text

    result = subprocess.run([sys.argv[1], str(src), "-o", str(out), "--emit", "rs"],
                            capture_output=True, text=True)
    assert result.returncode == 0 and "pruv_napi_lease_" not in out.read_text(encoding="utf-8"), result
    for flags in [(), (*state, "--no-verify")]:
        result = compile_entry(src, *flags, dest=out)
        assert result.returncode == 0 and "pruv_napi_lease_" not in out.read_text(encoding="utf-8"), result
    with src.open("a", encoding="utf-8") as f:
        # R-6d-2a: this trusted fn assumes a bound. Checked growth keeps the lease sound;
        # under --foreign-checks off a bound may rest on the assumption, so the walk stays.
        f.write('trusted rust fn read(n: i64) -> i64 ! io ensures result >= 0 = "::host::read";\n'
                'pub fn fetch(n: i64) -> i64 ! io { return read(n); }\n')
    trusted = (*state, "--rust-extern", "host=adapter")
    for flags, lease in [(trusted, True), ((*trusted, "--foreign-checks", "off"), False)]:
        result = compile_entry(src, *flags, dest=out)
        assert result.returncode == 0, result
        assert ("pruv_napi_lease_probe(" in out.read_text(encoding="utf-8")) == lease, flags


def check_close_direct(work, compact, mixed):
    # Exercise the actual Windows close loop on every host. Only the OS child
    # is a test double. Never start or kill a real process to simulate failure.
    def close(text):
        start = text.index("fn pruv_close_direct(")
        assert "return pruv_close_direct(child);" in text
        return text[start:text.index("\n}", start) + 2]

    body = close(compact)
    assert body == close(mixed)
    assert "#[cfg(not(windows))]\n            let _ = c.wait();" in mixed
    assert "#[cfg(not(windows))]\n            let _ = child.wait();" in compact
    src = work / "close.rs"
    exe = work / ("close.exe" if os.name == "nt" else "close")
    src.write_text(body.replace("pruv_tree::Child", "Child") + r"""
mod pruv_clock { pub use std::time::Instant; }
type Poll = Result<Option<i64>, ()>;
struct Child { polls: std::vec::IntoIter<Poll>, kill: Option<Result<(), ()>> }
impl Child {
    fn try_wait(&mut self) -> Poll { self.polls.next().unwrap_or(Ok(None)) }
    fn kill(&mut self) -> Result<(), ()> { self.kill.take().expect("unexpected kill") }
}
fn pruv_proc_status(status: i64) -> i64 { status }
fn main() {
    let run = |polls: Vec<Poll>, kill| pruv_close_direct(Child { polls: polls.into_iter(), kill });
    let pending = Ok(None);
    let exited = Ok(Some(17));
    let failed = Some(Err(()));
    let killed = Some(Ok(()));
    assert_eq!(run(vec![exited], None), Ok(17));
    assert_eq!(run(vec![pending, exited], failed), Ok(17));
    assert_eq!(run(vec![pending, pending], failed), Err(6));
    assert_eq!(run(vec![pending, Err(())], failed), Err(6));
    assert_eq!(run(vec![pending, Err(())], killed), Err(5));
    assert_eq!(run(vec![pending, pending, exited], killed), Ok(17));
    let start = std::time::Instant::now();
    assert_eq!(run(vec![pending], killed), Err(6));
    assert!(start.elapsed().as_millis() >= 250);
}
""", encoding="utf-8")
    subprocess.run(["rustc", "--edition=2021", str(src), "-o", str(exe)], check=True)
    subprocess.run([str(exe)], check=True, timeout=5)


def check_loop_flags(work, compile_entry):
    """R-7-9l: --napi-loop eligibility. Each probe changes one thing in a program the flag accepts."""
    probe = work / "loop_probe.pruv"
    out = work / "loop_probe.rs"
    types = """pub trusted rust type Stop = "::pruv_fs::Cancel";
pub struct S { child: Option<LiveProcess>, line: [u8] }
pub fn make() -> S ! alloc {
  let line: [u8] = alloc(4096, 0);
  return S { child: None::<LiveProcess>, line: move line };
}
"""
    read = "    got = proc_live_read(inout p, inout s.line, 0, flag);\n"

    def entry(body=read, before="", after="", params="inout s: S, flag: Stop", effects="proc"):
        return (f"pub fn loop_next({params}) -> i64 ! {effects} {{\n  let mut got: i64 = -2;\n{before}"
                f"  if let Some(p) = inout s.child {{\n{body}  }}\n{after}  return got;\n}}\n")

    def line_of(source, needle):
        assert source.count(needle) == 1, needle
        return source[:source.index(needle)].count("\n") + 1

    flags = ("--rust-extern", "pruv_fs=adapter", "--napi-state", "S")
    loop = ("--napi-loop", "loop_next")

    def accept(source, *extra):
        probe.write_text(source, encoding="utf-8")
        result = compile_entry(probe, *flags, *extra, dest=out)
        assert result.returncode == 0, (source, extra, result)
        return out.read_text(encoding="utf-8")

    def reject(source, reasons, extra=(), name="loop_next"):
        probe.write_text(source, encoding="utf-8")
        result = compile_entry(probe, *flags, *extra, "--napi-loop", name, dest=out)
        assert result.returncode == 1, (source, extra, result)
        diag = json.loads(result.stdout)
        assert diag["code"] == "napi_glue", (source, extra, diag)
        assert diag["message"].startswith(f"--napi-loop {name}: "), (source, extra, diag)
        assert any(reason in diag["message"] for reason in reasons), (reasons, diag)

    base = types + entry()
    # The accepted forms of the one read.
    accepted = (
        base,
        types + entry(body="    let count: i64 = proc_live_read(inout p, inout s.line, 0, flag);\n    got = count;\n"),
        types + entry(body="    return proc_live_read(inout p, inout s.line, 0, flag);\n"),
    )
    for source in accepted:
        text = accept(source, *loop)
        for marker in ("pruv_ready_", "pruv_async::live_ready(", "pruv_async::live(env,"):
            assert marker in text, (marker, source)

    reject(base, ("unknown entry",), name="missing")
    keyed = types + entry(params="inout s: S, flag: Stop, n: i64")
    for source, mode in ((base, ("--napi-sync", "loop_next")), (base, ("--napi-async", "loop_next")),
                         (base, ("--napi-parallel", "loop_next")), (keyed, ("--napi-key", "loop_next=n"))):
        accept(source, *loop)
        reject(source, ("conflicts with another worker mode",), extra=mode)

    # Every source below is a valid program without --napi-loop.
    def probe_case(source, *reasons, extra=()):
        accept(source, *extra)
        reject(source, reasons, extra=extra)

    close = "    proc_live_close_stdin(inout p);\n"
    probe_case(types + entry(body=close, params="inout s: S"),
               "requires a native state first and a borrowed Cancel second")
    probe_case(types + entry(effects="proc, fs"), "effect fs is not allowed")
    probe_case(types + entry(body=read + read), "requires exactly one proc_live_read in the entry body")
    probe_case(types + entry(body=close), "requires exactly one proc_live_read in the entry body")
    probe_case(types + entry(body="    got = proc_live_read(inout p, inout s.line, 0, flag) + 0;\n"),
               "proc_live_read must be a whole statement")

    helper = """fn read_line(inout p: LiveProcess, inout buf: [u8], flag: Stop) -> i64 ! proc {
  return proc_live_read(inout p, inout buf, 0, flag);
}
"""
    probe_case(types + helper + entry(body=read + "    got = read_line(inout p, inout s.line, flag);\n"),
               "proc_live_read in helper read_line")

    # A trusted function with a proc effect, reached through a helper.
    trusted = """trusted rust fn poke(n: i64) -> i64 ! proc ensures true = "::host::poke";
fn touch() -> i64 ! proc { return poke(1); }
"""
    source = types + trusted + entry(after="  let _poked: i64 = touch();\n")
    probe_case(source, f"touch line {line_of(source, 'return poke(1);')}: poke is not allowed on the loop",
               extra=("--rust-extern", "host=adapter"))

    swap = "replace(inout s.child, None::<LiveProcess>)"
    source = types + entry(after=f"  let _old: Option<LiveProcess> = {swap};\n")
    probe_case(source, f"loop_next line {line_of(source, swap)}: LiveProcess move is not allowed on the loop")

    # An owned child can only come from a move out of the state, so either
    # operation of this block may be reported, each at its own line.
    source = types + entry(effects="proc, alloc", after=f"""  if got == 0 {{
    if let Some(old) = {swap} {{
      let mut tail: [u8] = alloc(0, 0);
      let _ended: Result<i64> = proc_live_end(move old, 0, inout tail);
    }}
  }}
""")
    probe_case(source,
               f"loop_next line {line_of(source, 'proc_live_end(')}: proc_live_end is not allowed on the loop",
               f"loop_next line {line_of(source, swap)}: LiveProcess move is not allowed on the loop")

    source = types + entry(effects="proc, alloc", after="""  let args: Vec<ref [u8]> = vec_new::<ref [u8]>();
  let mut err: i64 = 0;
  let _other: Option<LiveProcess> = proc_live_spawn("true", args, false, "", proc_args_new(), proc_args_new(), false, false, 0, inout err);
""")
    probe_case(source, f"loop_next line {line_of(source, 'proc_live_spawn(')}: proc_live_spawn is not allowed on the loop")

    source = types + entry(effects="proc, alloc", after="""  let args: Vec<String> = vec_new::<String>();
  let _ran: Result<String, i64> = proc_run("true", args, "", proc_args_new(), proc_args_new(), 10000, 4096, false, false);
""")
    probe_case(source, f"loop_next line {line_of(source, 'proc_run(')}: proc_run is not allowed on the loop")

    pair = "fn idle_a() -> () { }\nfn idle_b() -> () { }\n"
    source = types + pair + entry(before="  par { idle_a(); idle_b(); }\n")
    probe_case(source, f"loop_next line {line_of(source, 'par {')}: par is not allowed on the loop")

    output = types + """pub struct Filled { used: i64 }
pub fn loop_next(inout s: S, flag: Stop, inout out: [u8]) -> Filled ! proc
  ensures 0 <= result.used && result.used <= len(out)
{
  let mut got: i64 = -2;
  if let Some(p) = inout s.child {
    got = proc_live_read(inout p, inout s.line, 0, flag);
  }
  if got <= 0 || len(out) == 0 { return Filled { used: 0 }; }
  out[0] = 1;
  return Filled { used: 1 };
}
"""
    probe_case(output, "inout [u8] output is not supported")

    probe.write_text(base, encoding="utf-8")
    result = subprocess.run([sys.argv[1], str(probe), "-o", str(out), *flags[:2], *loop],
                            capture_output=True, text=True)
    assert result.returncode == 2 and "--napi-loop requires --emit napi" in result.stdout + result.stderr, result


def check_async(work, compile_entry):
    """R-7-9a-e: --napi-async, PruvBytes, cancellation and --napi-state."""
    src = HERE / "async.pruv"
    out = work / "async/src/lib.rs"
    out.parent.mkdir(parents=True)
    combined = work / "tracker.pruv"
    tracker = HERE.parent / "spec/r7_9d_tracker.pruv"
    # Ordinary JS records still cannot expose a native process index.
    ordinary = compile_entry(tracker, dest=work / "ordinary.rs")
    assert ordinary.returncode == 1 and json.loads(ordinary.stdout)["code"] == "entry_signature", ordinary
    sources = [src, tracker, HERE / "large.pruv"]
    flags = ("--rust-extern", "pruv_fs=adapter", *ASYNC, "--napi-async", "digest",
             "--napi-state", "Tracker", "--napi-state", "Registry",
             "--napi-state", "Bulk", "--napi-state", "Index", "--napi-async", "index_start")
    combined.write_text("\n".join(p.read_text(encoding="utf-8") for p in sources), encoding="utf-8")
    result = compile_entry(combined, *flags, dest=out)
    assert result.returncode == 0, result
    leased = out.read_text(encoding="utf-8")
    # Synchronous and proc leases use the verified alias. Async workers
    # and entries without an input state keep their normal checked calls.
    for name in ("tracker_count", "tracking_table"):
        assert f"checked(|| unsafe {{ super::pruv_impl::pruv_napi_lease_{name}(" in leased
    for name in ("acc_page", "acc_start"):
        assert f"checked(|| super::pruv_impl::{name}(" in leased
    for name in ("r7_9e_cancel", "streamprim", "stream_ed"):
        source = HERE.parent / "spec" / (name + ".pruv")
        sources.append(source)
        # LLVM has no --napi-state selection. Use the standalone Cancel entry.
        llvm = source.with_name("r7_9e_sync.pruv") if name == "r7_9e_cancel" else source
        result = subprocess.run([sys.argv[1], str(llvm), "--backend", "llvm", "--rust-extern",
                                 "pruv_fs=adapter", "--rust-extern", "pruv_crypto=adapter",
                                 "-o", str(work / (name + ".ll"))], capture_output=True, text=True)
        assert result.returncode == 1 and json.loads(result.stdout)["code"] == "unsupported_type", result
    combined.write_text("\n".join(p.read_text(encoding="utf-8") for p in sources), encoding="utf-8")
    resource = HERE.parent / "spec/r7_9g_state_file.pruv"
    combined.write_text(combined.read_text(encoding="utf-8") + "\n" + resource.read_text(encoding="utf-8"), encoding="utf-8")
    result = compile_entry(combined, *flags, "--napi-state", "ReaderState",
                           "--napi-sync", "reader_open", "--napi-sync", "reader_read", "--napi-sync", "reader_finish",
                           "--napi-state", "Progress", "--rust-extern", "pruv_crypto=adapter", dest=out)
    assert result.returncode == 0, result
    text = out.read_text(encoding="utf-8")
    # Trusted functions disable unchecked collection access for the entire
    # module, but growth stays checked, so synchronous state entries still lease.
    assert "checked(|| unsafe { super::pruv_impl::pruv_napi_lease_tracker_count(" in text
    for entry in ("run_progress", "run_fs_progress"):
        assert f"checked(|| super::pruv_impl::{entry}(a0.get(), &watch.flag))" in text
    assert "pruv_async::serial(env, &QUEUE" in text and "pub struct PruvState_Tracker" in text
    assert "aborted(" not in text.split("fn launch<H,", 1)[1].split("let call = Call", 1)[0]
    misplaced = HERE.parent / "must_reject/r7_9d_proc_inout_position.pruv"
    result = compile_entry(misplaced, "--napi-state", "Tally", dest=work / "misplaced.rs")
    diag = json.loads(result.stdout)
    assert result.returncode == 1 and (diag["stage"], diag["code"]) == ("type", "entry_signature"), result
    # Selection reaches Rust generation: the async scan converts its array eagerly.
    assert "fn export_scan(env: napi::Env, a0: Vec<String>, " in text
    assert 'a0: &pruv_async::PruvBytes, a1: String, #[napi(ts_arg_type = "PruvBytes")] a2: &pruv_async::PruvBytes' in text
    # Submission clones the Arc. No byte input is copied on the async path.
    tasks = [part.split("\n    }\n", 1)[0] for part in text.split("pub fn export_")[1:] if "pruv_async::start(" in part.split("\n    }\n", 1)[0]]
    assert len(tasks) == 12 and not any(".to_vec()" in task for task in tasks)
    # R-7-9h: the contract selects the output buffer. It exists before the lease.
    assert 'a2: f64, #[napi(ts_arg_type = "AbortSignal")] signal' in text
    assert 'let a2 = pruv_async::Output::new(&env, integer(a2, 0.0, 4294967295.0)? as usize, c"out")?;\n        let mut a0 = pruv_state::lease(' in text
    assert "let value = hold.2.attach(env, value, used)?; hold.0.restore(Some(env)); Ok(value)" in text
    assert "let a0 = a0.bytes.clone();" in text
    assert "fn export_acc_start(a0: f64) -> napi::Result<pruv_state::Made<super::pruv_impl::Acc, PruvState_Acc>>" in text
    assert "pruv_state::Access::Write)?;\n        pruv_async::start(" in text
    assert "fn export_acc_count(a0: &PruvState_Acc) -> napi::Result<f64>" in text
    # A settled writer returns an opaque JS handle to napi-rs. Keep the
    # original declaration for records, unit and unwrapped Result values.
    for entry, result_type in (("accStep", "PruvOutSyncStep"), ("accReset", "void"), ("accSet", "number")):
        assert f'#[napi(js_name = "{entry}", ts_return_type = "{result_type}")]' in text
    # No FIFO or handle lane: each call is its own pool task.
    assert not any("queue" in task or "submit(" in task for task in tasks) and "fn read_pruv_bytes(" in text
    plain = work / "plain.rs"
    probe = work / "async_bad.pruv"
    base = src.read_text(encoding="utf-8")
    # Without --napi-state, an inout struct has no Node representation.
    result = compile_entry(src, dest=plain)
    assert result.returncode == 1 and "unsupported type mut Acc" in json.loads(result.stdout)["message"], result
    probe.write_text(base.split("// A state kept")[0], encoding="utf-8")
    result = compile_entry(probe, dest=plain)
    assert result.returncode == 0, result
    default = plain.read_text(encoding="utf-8")
    assert "fn export_scan(a0: Array<'_>)" in default and "pruv_async" not in default
    # Duplicate selections are idempotent. Without pruv_fs there is no reader.
    result = compile_entry(probe, "--napi-async", "digest", "--napi-async", "digest", dest=plain)
    assert result.returncode == 0, result
    assert "fn read_pruv_bytes(" not in plain.read_text(encoding="utf-8")
    check_loop_flags(work, compile_entry)
    for flag in ("--napi-async", "--napi-state", "--napi-key", "--napi-parallel", "--napi-loop"):
        result = subprocess.run([sys.argv[1], str(src), "-o", str(plain), flag, "digest"], capture_output=True, text=True)
        assert result.returncode == 2, result
    for body, flags, reason in [
        (base + "pub fn job(a: Acc) -> i64 ! proc { return a.pages; }", ("--napi-key", "job=a"), "native state"),
        (base + 'pub trusted rust type Conn = "::host::Conn";\npub fn job(a: Conn) -> i64 ! proc { return 0; }',
         ("--rust-extern", "host=adapter", "--napi-parallel", "job"), "handle inputs"),
        (base, ("--napi-key", "missing=n"), "unknown entry"),
        (base, ("--napi-key", "digest"), "expected NAME"),
        (base, ("--napi-key", "digest=n", "--napi-async", "digest"), "conflicts"),
        (base + "pub fn job(n: i64) -> i64 ! proc { return n; }", ("--napi-key", "job=n@"), "invalid group"),
        (base + "pub fn job(n: i64) -> i64 ! fs { return n; }", ("--napi-parallel", "job"), "parallel requires proc"),
        (base, ("--napi-parallel", "digest"), "requires a worker"),
        (base + "pub fn job(n: i64) -> i64 ! proc { return n; }", ("--napi-key", "job=bad"), "unknown key"),
        (base + "pub fn job(n: bool) -> bool ! proc { return n; }", ("--napi-key", "job=n"), "key must be"),
        (base + "pub fn job(n: i64) -> i64 ! proc { return n; }", ("--napi-key", "job=n", "--napi-parallel", "job"), "conflicting lanes"),
        (base + "pub fn job(n: i64) -> i64 ! proc { return n; }", ("--napi-parallel", "job", "--napi-sync", "job"), "conflicts"),
        (base + "pub fn job(n: i64) -> i64 ! proc { return n; }\npub fn other(k: str) -> i64 ! proc { return len(k); }",
         ("--napi-key", "job=n@g", "--napi-key", "other=k@g"), "group key types"),
        (base, ("--napi-async", "missing"), "no exported entry named missing"),
        (base, ("--napi-async", "pairLen"), "no exported entry named pairLen"),
        (base, ("--napi-async", "noisy"), "effect io"),
        (base + "fn hidden(n: i64) -> i64 { return n; }", ("--napi-async", "hidden"), "no exported entry named hidden"),
        (base + "pub fn touch(p: str) -> bool ! fs { return true; }", ("--napi-sync", "touch", "--napi-async", "touch"), "conflicts"),
        (base + "pub fn fill(inout b: [u8]) -> () { if len(b) > 0 { b[0] = 1; } }", ("--napi-async", "fill"), "inout [u8]"),
        (base + "pub fn own(take b: [u8]) -> i64 { return len(b); }", ("--napi-async", "own"), "take [u8]"),
        (base + "pub struct Blob { data: [u8] }\npub fn blob(b: Blob) -> i64 { return len(b.data); }", ("--napi-async", "blob"), "nested byte input"),
        (base + "pub struct Blob { data: [u8] }\npub fn many(v: Vec<Blob>) -> i64 { return len(v); }", ("--napi-async", "many"), "nested byte input"),
        (base, ("--napi-state", "Missing"), "no struct"),
        (base + "pub struct Unused { n: i64 }", ("--napi-state", "Acc", "--napi-state", "Unused"), "no exported entry creates or receives it"),
        (base + "pub struct Box2 { a: Acc }\npub fn boxed(b: Box2) -> i64 { return b.a.pages; }", ("--napi-state", "Acc"), "top-level"),
        (base + "pub fn later(n: i64, s: Acc) -> i64 { return n; }", ("--napi-state", "Acc"), "first parameter"),
        (base + "pub fn emit_acc(inout s: Acc) -> i64 ! io { print(1); return s.pages; }", ("--napi-state", "Acc"), "first parameter"),
        (base + "pub struct PruvBytes { n: i64 }\npub fn pb(n: i64) -> PruvBytes { return PruvBytes { n: n }; }",
         ("--napi-state", "Acc", "--napi-state", "PruvBytes", "--napi-async", "digest"), "ambiguous JS name PruvBytes"),
        (base + 'pub trusted rust type Conn = "::host::Conn";\n'
         'trusted rust fn open(n: i64) -> Conn ! io ensures true = "::host::open";\n'
         "pub fn connect(n: i64) -> Conn ! io { return open(n); }\n"
         "pub struct PruvHandle_Conn { n: i64 }\npub fn conn_state(n: i64) -> PruvHandle_Conn { return PruvHandle_Conn { n: n }; }",
         ("--napi-state", "Acc", "--napi-state", "PruvHandle_Conn", "--rust-extern", "host=adapter"),
         "ambiguous JS name PruvHandle_Conn"),
    ]:
        probe.write_text(body, encoding="utf-8")
        result = compile_entry(probe, *flags, *(() if "--napi-state" in flags else ("--napi-state", "Acc")), dest=plain)
        assert result.returncode == 1, (flags, result)
        diag = json.loads(result.stdout)
        assert diag["code"] == "napi_glue" and reason in diag["message"], (flags, diag)
    # R-7-9h: only `0 <= result.F && result.F <= len(P)` selects P, and the
    # delivered buffer never shadows a result field of the same JS name.
    cancel = (HERE.parent / "spec/r7_9e_cancel.pruv").read_text(encoding="utf-8")
    sig = "pub fn bad(inout p: Progress, flag: Stop, inout out: [u8]{extra}) -> {ret} ! fs\n  ensures {ens} {{ return {ret} {{ {init} }}; }}\n"
    filled = dict(ret="Filled", init="count: 0, used: 0", extra="")
    for body, reason in [
        (sig.format(ens="result.used <= len(out)", **filled), "inout [u8]"),
        (sig.format(ens="0 <= result.count && result.used <= len(out)", **filled), "inout [u8]"),
        (sig.format(ens="0 <= result.used || result.used <= len(out)", **filled), "inout [u8]"),
        (sig.format(ens="0 <= result.used && result.used <= len(out)", **{**filled, "extra": ", inout more: [u8]"}), "inout [u8]"),
        ("pub struct Clash { out: i64, used: i64 }\n" + sig.format(ens="0 <= result.used && result.used <= len(out)",
         ret="Clash", init="out: 0, used: 0", extra=""), "Clash.out (result field has the output buffer's JS name)"),
    ]:
        probe.write_text(cancel + body, encoding="utf-8")
        result = compile_entry(probe, "--rust-extern", "pruv_fs=adapter", "--napi-state", "Progress", dest=plain)
        assert result.returncode == 1, (body, result)
        diag = json.loads(result.stdout)
        assert diag["code"] == "napi_glue" and reason in diag["message"], (body, diag)
    if "--node" not in sys.argv:
        return
    run_async(work, out, leased, streams=False)
    run_async(work, out, text, streams=True)


def write_crate(root):
    shutil.copy(BRIDGE / "build.rs", root)
    (root / "Cargo.toml").write_text(f'''[package]
name = "pruv_async_check"
version = "0.1.0"
edition = "2021"
publish = false
[lib]
crate-type = ["cdylib"]
[dependencies]
pruv_fs = {{ path = "{(BRIDGE.parent / 'fs').as_posix()}" }}
pruv_crypto = {{ path = "{(BRIDGE.parent / 'crypto').as_posix()}" }}
sha2 = "=0.10.9"
napi = {{ version = "=3.17.0", default-features = false, features = ["napi8"] }}
napi-derive = "=3.8.0"
[build-dependencies]
napi-build = "=2.7.0"
[workspace]
''', encoding="utf-8")


def run_async(work, out, text, streams):
    # napi8 for type tags. The bytes refcount probe sees the PruvBytes storage.
    probe_fn = """
    #[napi(js_name = "bytesRefs")]
    pub fn bytes_refs(b: &pruv_async::PruvBytes) -> u32 { std::sync::Arc::strong_count(&b.bytes) as u32 }
    #[napi(js_name = "externalBytes")]
    pub fn external_bytes(env: napi::Env) -> napi::Result<i64> { env.adjust_external_memory(0) }
"""
    text = text.replace("mod pruv_node {", "mod pruv_node {" + probe_fn, 1)
    # The gate sits after the entry check, so a held task is running its checked call.
    # The reader gate sits between the stat and the reads, so a test can truncate the file there.
    # Freeze the first completed cancellation observation inside the Pruv loop.
    if streams:
        observe = "::pruv_fs::cancelled(flag);"
        assert text.count(observe) == 1
        text = text.replace(observe, observe + " crate::pruv_read_gate::pass();")
        # Run the checked byte postcondition in a separate Rust binary so the
        # combined Node fixture still exercises its default foreign checks.
        main = out.with_name("main.rs")
        subprocess.run([sys.argv[1], str(HERE.parent / "spec/streamprim.pruv"), "-o", str(main),
                        "--rust-extern", "pruv_fs=adapter", "--rust-extern", "pruv_crypto=adapter",
                        "--foreign-checks", "all"], check=True)
        assert "out.to_vec()" in main.read_text(encoding="utf-8")
        with main.open("a", encoding="utf-8") as rust:
            rust.write("""
fn main() {
    let mut out = [7u8; 34];
    digest_into(b"abc", &mut out);
    assert_eq!(&out[..32], digest_pair(b"a", b"bc").as_slice());
    assert_eq!(&out[32..], &[7, 7]);
}
""")
    for old, new in [("J::to_napi_value(env.raw(), value)?",
                      "napi::bindgen_prelude::ToNapiValue::to_napi_value(env.raw(), crate::pruv_gate::Probe(value))?"),
                     ("let value = run(&mut self.hold);", "crate::pruv_gate::enter(); let value = run(&mut self.hold); crate::pruv_gate::leave();"),
                     ("let size = info.size as u64;", "let size = info.size as u64; crate::pruv_read_gate::pass();")]:
        assert text.count(old) == 1, old
        text = text.replace(old, new)
    if streams:
        # run_progress queues, so it runs on the worker pool rather than in the libuv task above.
        text, count = re.subn(r"let answer = checked\(\|\|[^\n]*run_progress\([^\n]*;",
                              r"crate::pruv_gate::enter(); \g<0> crate::pruv_gate::leave();", text)
        assert count == 1
    out.write_text(text + GATE, encoding="utf-8")
    write_crate(out.parents[1])
    target = Path(os.environ.get("CARGO_TARGET_DIR", work / "target")).resolve()
    subprocess.run(["cargo", "build", "--release", "--target-dir", target], cwd=out.parents[1], check=True)
    if streams:
        exe = "pruv_async_check.exe" if sys.platform == "win32" else "pruv_async_check"
        subprocess.run([str(target / "release" / exe)], check=True, timeout=10)
    lib = {"win32": "pruv_async_check.dll", "darwin": "libpruv_async_check.dylib", "linux": "libpruv_async_check.so"}[sys.platform]
    shutil.copy(target / "release" / lib, work / "async.node")
    subprocess.run(["node", "--expose-gc", str(HERE / "check_async.cjs"), str(work / "async.node"), "streams" if streams else "lease"],
                   check=True, timeout=300,
                   env={**os.environ, "UV_THREADPOOL_SIZE": "1"})
    if streams:
        subprocess.run(["node", "--expose-gc", str(HERE / "check_async.cjs"), str(work / "async.node"), "parallel"],
                       check=True, timeout=300, env={**os.environ, "UV_THREADPOOL_SIZE": "2"})


def check_command_strings(work, compile_entry):
    # Share the existing exec fixture and the columns addon's napi10 build.
    src = work / "commands.pruv"
    out = work / "src/commands.rs"
    entry = (HERE / "multi/exec.pruv").read_text(encoding="utf-8")
    # Windows measures the deadline on a worker thread, so it must cover a cold node start on a busy
    # machine. columns.cjs blocks the event loop for longer than this value.
    short_ms = 3000 if sys.platform == "win32" else 350
    src.write_text(entry + """
pub struct Session { id: i64 }
pub fn new_session() -> Session { return Session { id: 1 }; }
pub trusted rust type Stop = "::pruv_fs::Cancel";
pub fn exec_capped(file: str, args: Vec<String>, cap: i64) -> Result<String, i64> ! proc, alloc {
  return proc_run(file, args, "", proc_args_new(), proc_args_new(), 10000, cap, false, false);
}
fn capture_result(file: str, args: Vec<String>) -> Result<String, i64> ! proc, alloc {
  return proc_run(file, args, "", proc_args_new(), proc_args_new(), 10000, 2097152, true, false);
}
fn forward_result(file: str, args: Vec<String>) -> Result<String, i64> ! proc, alloc {
  return capture_result(file, args);
}
pub fn exec_forward(file: str, args: Vec<String>) -> Option<String> ! proc, alloc {
  match forward_result(file, args) {
    Ok(text) => { return Some::<String>(move text); }
    Err(code) => { return None::<String>; }
  }
}
pub fn exec_capped_sync(file: str, args: Vec<String>, cap: i64) -> Result<String, i64> ! proc, alloc {
  return exec_capped(file, args, cap);
}
""" + entry.replace("exec_file(", "exec_sync(")
        + entry.replace("exec_file(", "exec_flood(").replace("10000, 2097152", "100, 1073741824")
        + entry.replace("exec_file(", "exec_short(").replace("10000, 2097152", f"{short_ms}, 8192")
        + entry.replace("exec_file(", "exec_serial(session: Session, ")
        + entry.replace("exec_file(", "exec_cancel(flag: Stop, "), encoding="utf-8")
    result = compile_entry(src, "--napi-external-string", "--napi-sync", "exec_sync",
                           "--napi-sync", "exec_capped_sync",
                           "--napi-state", "Session", "--rust-extern", "pruv_fs=adapter", dest=out)
    assert result.returncode == 0, result
    text = out.read_text(encoding="utf-8")
    # pruv_exec::submit, for exec_cancel, is a different function.
    assert "fn submit<T" not in text and "Box::new(run)" not in text
    # One napi-rs worker specialization serves both main and worker threads.
    submission = text.split("fn submit_output<", 1)[1].split("\n    }", 1)[0]
    assert submission.count("env.spawn(") == 1 and "env.spawn(OutputJob" in submission
    # Fail only the spawn expression so both production error branches run.
    spawn = "env.spawn(OutputJob { job, result })"
    release_deferred = "unsafe { napi::sys::napi_resolve_deferred(env.raw(), result, nil) };"
    assert text.count(spawn) == text.count(release_deferred) == 1
    text = text.replace(spawn, """(if FAIL_SUBMIT.replace(false) {
                let mode = if result.is_null() { "worker" } else { "deferred" };
                Err(napi::Error::from_reason(format!("injected {mode} spawn failure")))
            } else { """ + spawn + " })")
    text = text.replace(release_deferred, """
                    let status = unsafe { napi::sys::napi_resolve_deferred(env.raw(), result, nil) };
                    if status == napi::sys::Status::napi_ok { RELEASED_DEFERRED.set(RELEASED_DEFERRED.get() + 1); }""")
    assert "<&str as ToNapiValue>::to_napi_value(" in text
    assert "node_api_create_external_string_utf16(" in text
    assert text.count("mod output_alarm {") == 1
    assert text.count("output_alarm::schedule(env)") == 1
    for name, marker in [("exec_file", "submit_output(env, queue"), ("exec_sync", "fn export_exec_sync(#[napi(ts_arg_type = \"string\")] a0:"),
                         ("exec_serial", "signal, a0, move"), ("exec_cancel", "signal, watch, move")]:
        wrapper = text[text.index(f"fn export_{name}("):].split("\n    }", 1)[0]
        assert marker in wrapper and "output.recycler(" in wrapper, wrapper
        assert wrapper.index("let output =") < wrapper.index("checked("), wrapper

    # Count successful takes, so output equality alone cannot hide a disabled recycler.
    take = "if let Some((_, bytes)) = spare {"
    assert text.count(take) == 1
    # A conversion failure on the JS thread must reject the exported promise.
    conversion = "unsafe fn to_napi_value(env: napi::sys::napi_env, value: Self) -> napi::Result<napi::sys::napi_value> {"
    assert text.count(conversion) == 1
    text = text.replace(conversion, conversion + """
            RECYCLABLE.store(value.recycle.is_some(), std::sync::atomic::Ordering::Relaxed);
            if value.bytes.as_slice() == b"fail-conversion" {
                return Err(napi::Error::from_reason("injected command conversion failure"));
            }
            if value.bytes.as_slice() == b"throw-conversion" {
                unsafe { napi::sys::napi_throw_error(env, c"InjectedException".as_ptr(), c"pending command exception".as_ptr()); }
                return Err(napi::Error::from_reason("exception was lost"));
            }
""")
    # A copying host immediately releases even an in-place external string.
    marker = "napi::check_status!(status)?;\n            Ok(result)"
    assert text.count(marker) == 1
    text = text.replace(marker, "COPIED.store(copied, std::sync::atomic::Ordering::Relaxed);\n            " + marker)
    release = "recycle(std::mem::take(&mut self.value.bytes));"
    wide = "units.extend(text[prefix..].encode_utf16());"
    start = "if ((*handle.cast::<Timer>()).uv.start)"
    assert text.count(release) == text.count(wide) == text.count(start) == 1
    text = text.replace(wide, wide + " EXPANDED.store(recycle.is_some(), std::sync::atomic::Ordering::Relaxed);")
    text = text.replace(release, release + " RELEASES.fetch_add(1, std::sync::atomic::Ordering::Relaxed);")
    text = text.replace(start, "if super::FAIL_START.swap(false, std::sync::atomic::Ordering::Relaxed) || " + start[3:])
    # Exercise the actual cleanup callback in a disposable host before the
    # launch timer fires. A pending promise in that host is never observed.
    registered = "Ok(PromiseRaw::new(e, promise))"
    drive = "let _scope = pruv_proc_output::enter();"
    assert text.count(registered) == text.count(drive) == 1
    assert "pruv_wait.wait(fds, None).await" in text
    assert "read_chunk::<4096>" in text and "read_chunk::<65536>" in text
    assert "pruv_ready_exec_file(" in text and "pruv_ready_exec_short(" in text
    text = text.replace(registered, """
            super::STARTS.set(super::STARTS.get() + 1);
            if super::STOP_EARLY.replace(false) { cleanup((*a).hook, a.cast()); }
            """ + registered)
    text = text.replace(drive, "super::READ_MASK.set(0); super::POLLED.set(true); " + drive)
    read = "if large[i] { read_chunk::<65536>"
    assert text.count(read) == 1
    text = text.replace(read, """
        let mask = super::pruv_node::READ_MASK.get();
        if mask & (1 << i) != 0 { super::pruv_node::REPEATED.set(true); }
        super::pruv_node::READ_MASK.set(mask | (1 << i));
        super::pruv_node::READS.set(super::pruv_node::READS.get() + 1);
        """ + read)
    assert "pruv_ready_exec_forward(&cx," in text
    # Observe both paths across threads. A failed poll setup must not replay a command.
    assert "pruv_ready_exec_flood(&cx," in text
    for name in ("fn pruv_proc_run<", "async fn pruv_ready_pruv_proc_run<"):
        before, body = text.split(name, 1)
        text = before + name + body.replace(
            "return Err(code);", "super::pruv_node::CAPTURE_ERROR.store(code, std::sync::atomic::Ordering::Relaxed); return Err(code);", 1)
    for old, new in [
        ("if (h.init)(h.event, raw.cast(), fd) != 0 {",
         "if super::FAIL_INIT.replace(false) || (h.init)(h.event, raw.cast(), fd) != 0 {"),
        ("napi_open_handle_scope(h.env, &mut handles)",
         "(if super::FAIL_HANDLES.get() > 0 { super::FAIL_HANDLES.set(super::FAIL_HANDLES.get()-1); napi::sys::Status::napi_generic_failure } else { napi_open_handle_scope(h.env, &mut handles) })"),
        ("napi_create_object(h.env, &mut resource)",
         "(if super::FAIL_SCOPE.replace(false) { napi::sys::Status::napi_generic_failure } else { napi_create_object(h.env, &mut resource) })"),
        ("a.drive(status < 0, false);", """
            if a.deadline.is_some() && super::STOP_RUNNING.replace(false) {
                cleanup(a.hook, (a as *mut Active).cast());
            } else { a.drive(status < 0, false); }"""),
        ("self.handles[i] = raw;", """
            #[cfg(any(target_os="macos", target_os="linux"))]
            super::remember(raw as usize, fd, false);
            self.handles[i] = raw;"""),
        ("(h.close)(raw.cast(), closed);", """
            #[cfg(any(target_os="macos", target_os="linux"))]
            if (*raw).fd >= 0 { super::remember(raw as usize, (*raw).fd, true); }
            (h.close)(raw.cast(), closed);"""),
    ]:
        assert text.count(old) == 1, old
        text = text.replace(old, new)
    text = text.replace("mod pruv_node {", """mod pruv_node {
    thread_local! {
        static FAIL_INIT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
        static FAIL_HANDLES: std::cell::Cell<u8> = const { std::cell::Cell::new(0) };
        static FAIL_SCOPE: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
        static STOP_RUNNING: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
        pub(super) static READ_MASK: std::cell::Cell<u8> = const { std::cell::Cell::new(0) };
        pub(super) static READS: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
        pub(super) static REPEATED: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
        static STALE: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
        static CHECKS: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
        static STARTS: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
        static STOP_EARLY: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
        static POLLED: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
        static FAIL_SUBMIT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
        static RELEASED_DEFERRED: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
    }
    pub(super) static CAPTURE_ERROR: std::sync::atomic::AtomicI64 = std::sync::atomic::AtomicI64::new(0);
    #[napi]
    pub fn fail_poll() { CAPTURE_ERROR.store(0, std::sync::atomic::Ordering::Relaxed); FAIL_INIT.set(true); }
    #[napi]
    pub fn capture_error() -> i32 { CAPTURE_ERROR.load(std::sync::atomic::Ordering::Relaxed) as i32 }
    #[napi]
    pub fn fail_handles() { FAIL_HANDLES.set(2); }
    #[napi]
    pub fn fail_scope() { FAIL_SCOPE.set(true); }
    #[napi]
    pub fn stop_running() { STOP_RUNNING.set(true); }
    #[napi]
    pub fn loop_reads() -> u32 { READS.get() }
    #[napi]
    pub fn repeated_read() -> bool { REPEATED.get() }
    #[napi]
    pub fn stale_count() -> u32 { STALE.get() }
    #[napi]
    pub fn checked_handles() -> u32 { CHECKS.get() }
    #[napi]
    pub fn pidfd_available() -> bool {
        #[cfg(all(target_os="linux", any(target_arch="x86_64", target_arch="aarch64")))]
        unsafe {
            let fd = libc::syscall(libc::SYS_pidfd_open, std::process::id(), 0u32);
            if fd >= 0 { libc::close(fd as i32); return true; }
        }
        false
    }
    #[cfg(target_os="macos")]
    fn remember(key: usize, fd: i32, closing: bool) {
        // A disabled marker belongs to this queue even if another queue reuses its fd.
        let mut marker: libc::kevent64_s = unsafe { std::mem::zeroed() };
        marker.ident = key as u64;
        marker.filter = libc::EVFILT_USER;
        marker.flags = if closing { libc::EV_DELETE } else { libc::EV_ADD | libc::EV_DISABLE };
        let zero = libc::timespec { tv_sec: 0, tv_nsec: 0 };
        let ok = unsafe { libc::kevent64(fd, &marker, 1, std::ptr::null_mut(), 0, 0, &zero) == 0 };
        if closing { CHECKS.set(CHECKS.get() + 1); }
        if !ok { STALE.set(STALE.get() + 1); }
    }
    #[cfg(target_os="linux")]
    fn remember(key: usize, fd: i32, closing: bool) {
        thread_local! {
            static IDS: std::cell::RefCell<std::collections::HashMap<usize, (i32, libc::dev_t, libc::ino_t)>> = Default::default();
        }
        let mut st = std::mem::MaybeUninit::<libc::stat>::uninit();
        let ok = unsafe { libc::fstat(fd, st.as_mut_ptr()) == 0 };
        IDS.with_borrow_mut(|ids| {
            let id = ok.then(|| {
                let st = unsafe { st.assume_init() };
                (fd, st.st_dev, st.st_ino)
            });
            if closing {
                CHECKS.set(CHECKS.get() + 1);
                if ids.remove(&key) != id || !ok { STALE.set(STALE.get() + 1); }
            } else if let Some(id) = id { ids.insert(key, id); }
            else { STALE.set(STALE.get() + 1); }
        });
    }
    #[napi]
    pub fn stop_early() { STOP_EARLY.set(true); }
    #[napi]
    pub fn loop_starts() -> u32 { STARTS.get() }
    #[napi]
    pub fn loop_polled() -> bool { POLLED.get() }
    #[napi]
    pub fn fail_next_submit() { FAIL_SUBMIT.set(true); }
    #[napi]
    pub fn released_deferred() -> u32 { RELEASED_DEFERRED.get() }
    static FAIL_START: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    static EXPANDED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    static RELEASES: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    #[napi]
    pub fn expanded_output() -> bool { EXPANDED.load(std::sync::atomic::Ordering::Relaxed) }
    #[napi]
    pub fn fail_next_timer() { FAIL_START.store(true, std::sync::atomic::Ordering::Relaxed); }
    #[napi]
    pub fn spare_releases() -> u32 { RELEASES.load(std::sync::atomic::Ordering::Relaxed) }
    static COPIED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    static RECYCLABLE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    #[napi]
    pub fn last_recyclable() -> bool { RECYCLABLE.load(std::sync::atomic::Ordering::Relaxed) }
    #[napi]
    pub fn last_copied() -> bool { COPIED.load(std::sync::atomic::Ordering::Relaxed) }
""", 1)
    out.write_text(text.replace(take, take + " TAKES.fetch_add(1, Relaxed);").replace(
        "pub(crate) mod pruv_proc_output {", """pub(crate) mod pruv_proc_output {
    use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
    static TAKES: AtomicU32 = AtomicU32::new(0);
    #[napi_derive::napi]
    pub fn spare_takes() -> u32 { TAKES.load(Relaxed) }
    // Observe storage without entering a scope or triggering lazy expiry.
    #[napi_derive::napi]
    pub fn spare_present() -> bool { SPARE.lock().unwrap().is_some() }
    #[napi_derive::napi]
    pub fn spare_armed() -> bool { WATCH.load(Ordering::Acquire) == ARMED }
"""), encoding="utf-8")
    src.write_text(entry, encoding="utf-8")
    direct = out.with_name("direct.rs")
    result = compile_entry(src, "--napi-external-string", "--napi-sync", "exec_file", dest=direct)
    assert result.returncode == 0, result
    text = direct.read_text(encoding="utf-8")
    assert "output_alarm::schedule(env)" in text and "submit_output" not in text
    src.write_text(entry.replace("exec_file(", "exec_mixed(") + """
pub fn ordinary(n: i64) -> i64 ! proc { return n; }
""", encoding="utf-8")
    mixed = out.with_name("mixed.rs")
    result = compile_entry(src, "--napi-external-string", dest=mixed)
    assert result.returncode == 0, result
    text = mixed.read_text(encoding="utf-8")
    assert "Box::new(run)" in text and "submit_output(env, queue, move" in text
    # Both generated modules must initialize independently in one addon.
    assert text.count(registered) == 1
    mixed.write_text(text.replace(registered, "super::MIXED.set(true); " + registered).replace(
        "mod pruv_node {", """mod pruv_node {
    thread_local! { static MIXED: std::cell::Cell<bool> = const { std::cell::Cell::new(false) }; }
    #[napi]
    pub fn mixed_started() -> bool { MIXED.get() }
""", 1), encoding="utf-8")
    # A proc effect alone must not install command settlement or a recycler.
    src.write_text("pub fn label(s: str) -> String ! proc, alloc { return string_from(s); }\n", encoding="utf-8")
    probe = out.with_name("no_capture.rs")
    result = compile_entry(src, "--napi-external-string", dest=probe)
    assert result.returncode == 0, result
    text = probe.read_text(encoding="utf-8")
    assert "PruvExternalString::new(None," in text
    assert "pruv_proc_output" not in text and "submit_output" not in text
    assert "output_alarm" not in text and "uv_timer" not in text and "napi_add_async_cleanup_hook" not in text


def check_columns(work, compile_entry):
    check_command_strings(work, compile_entry)
    src = HERE / "columns.pruv"
    out = work / "src/columns.rs"
    flags = ("--napi-async", "queued", "--napi-async", "queued_count", "--napi-state", "Feed16")
    result = compile_entry(src, *flags, dest=out)
    assert result.returncode == 0, result
    text = out.read_text(encoding="utf-8")
    assert 'fn export_echo(#[napi(ts_arg_type = "string")] a0: InputText) -> napi::Result<String>' in text
    assert 'fn export_units_digest(#[napi(ts_arg_type = "string | number[] | Uint16Array")] a0: Units<\'_>)' in text
    assert "pub values: Vec<f64>" in text
    assert 'fn export_fill_column(#[napi(ts_arg_type = "Float64Array")] a0: napi::bindgen_prelude::Unknown' in text
    assert "fill_column(unsafe { std::slice::from_raw_parts_mut(a0.0, a0.1) }" in text
    assert "fn read_column(values: &[f64])" in text
    assert "assert!(std::mem::size_of::<usize>() == 8)" in text
    assert "fn choose(items: &super::pruv_node::Rows" in text
    assert "pub name: Text<'a>" in text and "pub text: RowString<'a>" in text
    assert "fn repeat_read(items: &super::pruv_node::Rows" in text
    assert "fn compare_text(items: &super::pruv_node::Rows" in text
    assert "fn repeat_name(items: &super::pruv_node::Rows" in text
    assert "fn export_queued_count(env: napi::Env, a0: Vec<PruvIn_Item>" in text
    assert "fn export_keep_items(a0: Vec<PruvIn_Item>" in text
    for extra in (("--no-verify",), ("--foreign-checks", "all")):
        result = compile_entry(src, *flags, *extra, dest=out)
        assert result.returncode == 0, result
        assert "struct Rows<" not in out.read_text(encoding="utf-8")
    result = compile_entry(src, *flags, "--napi-owned-output", "--napi-external-string", dest=out)
    assert result.returncode == 0, result
    text = out.read_text(encoding="utf-8")
    assert "pub values: Float64Array" in text and "PruvExternalString" in text
    for name in ("checked_count", "called_count", "forward_count", "whole_row"):
        assert f"fn export_{name}(a0: Vec<PruvIn_Item>" in text
    probe = work / "trusted.pruv"
    # R-6d-2a: an `ensures true` scalar trusted fn would keep the rows; this one assumes a bound.
    probe.write_text(src.read_text(encoding="utf-8") + """
trusted rust fn read(n: i64) -> i64 ! io ensures result >= 0 = "::host::read";
pub fn fetch(n: i64) -> i64 ! io { return read(n); }
""", encoding="utf-8")
    result = compile_entry(probe, "--rust-extern", "host=adapter", "--napi-state", "Feed16", dest=out.with_name("trusted.rs"))
    assert result.returncode == 0, result
    assert "struct Rows<" not in out.with_name("trusted.rs").read_text(encoding="utf-8")
    for flag in ("--napi-owned-output", "--napi-external-string"):
        result = subprocess.run([sys.argv[1], str(src), "-o", str(out), flag], capture_output=True)
        assert result.returncode == 2, result
        result = compile_entry(src, flag, "--also-llvm", str(work / "a.ll"), str(work / "a.rs"), dest=out)
        assert result.returncode == 2, result
    for label, opts in [("plain", ()), ("owned", ("--napi-owned-output",)), ("external", ("--napi-external-string",))]:
        probe = work / f"{label}.pruv"
        probe.write_text(f"""
pub fn {label}_text(s: str, keep: bool) -> Option<String> ! alloc {{
  if keep {{ return Some::<String>(string_from(s)); }}
  return None::<String>;
}}
pub fn {label}_values(take v: Vec<f64>) -> Vec<f64> ! alloc {{ return move v; }}
""", encoding="utf-8")
        result = compile_entry(probe, *opts, dest=out.with_name(f"{label}.rs"))
        assert result.returncode == 0, result
    if "--node" not in sys.argv:
        return
    # Lower only the Option<String> fixture's limit. Test the real constant
    # independently in columns, against the Node host loading the addon.
    external = out.with_name("external.rs")
    source = external.read_text(encoding="utf-8")
    limit = next(line for line in source.splitlines() if "const MAX_STRING_UNITS:" in line)
    external.write_text(source.replace(limit, "    const MAX_STRING_UNITS: usize = 65536;"), encoding="utf-8")

    # Shrinking may legitimately move the allocation. Check before it does,
    # and simulate a misaligned result without manufacturing an invalid Vec.
    for old, new in [
        ("let len = text.len();\n            if len < 64 * 1024", """let original = text.as_ptr();
            let force_unaligned = text.starts_with('!');
            let len = text.len();
            if len < 64 * 1024"""),
        ("bytes.shrink_to_fit();\n                if !bytes.as_ptr()", """assert_eq!(bytes.as_ptr(), original);
                bytes.shrink_to_fit();
                if force_unaligned || !bytes.as_ptr()"""),
    ]:
        assert text.count(old) == 1, old
        text = text.replace(old, new)
    # Equality alone cannot distinguish an in-place transcode from a fallback.
    probe = r"""
    #[napi]
    pub fn max_string_units() -> u32 { MAX_STRING_UNITS as u32 }
    #[napi]
    pub fn oversized(units: u32) -> PruvExternalString { PruvExternalString::too_long(units as usize) }
    #[napi]
    pub fn is_inline(text: InputText) -> bool { matches!(text.0, TextStorage::Short(..)) }
    #[napi]
    pub fn units_kept() -> u32 { UNITS.with(|u| { let v = u.take(); let n = v.capacity(); u.set(v); n as u32 }) }
    #[napi]
    pub fn check_encoding(text: String, spare: u32, expected: String) -> napi::Result<PruvExternalString> {
        let mut text = text.into_boxed_str().into_string();
        text.reserve_exact(spare as usize);
        let addr = text.as_ptr();
        let len = text.len();
        let result = PruvExternalString::new(None, text);
        let kind = match &result.encoding {
            Encoding::Utf8 => "copy",
            Encoding::Latin1 => "latin1",
            Encoding::Utf16 if result.bytes.len() < len => "shorter",
            Encoding::Utf16 if result.bytes.as_ptr() == addr => "in-place",
            Encoding::Utf16 => "moved",
            Encoding::Wide(_) => "wide",
            Encoding::TooLong(_) => "too long",
        };
        if kind != expected { return Err(napi::Error::from_reason(kind)); }
        Ok(result)
    }
"""
    out.write_text(text.rstrip().removesuffix("}") + probe + "}\n", encoding="utf-8")
    (work / "src/lib.rs").write_text("mod columns; mod plain; mod owned; mod external; mod commands; mod mixed;", encoding="utf-8")
    manifest = work / "Cargo.toml"
    manifest.write_text(manifest.read_text(encoding="utf-8").replace('"napi8"', '"napi10"').replace('[dependencies]', '[dependencies]\nlibc = "0.2"'), encoding="utf-8")
    target = Path(os.environ.get("CARGO_TARGET_DIR", work / "target")).resolve()
    subprocess.run(["cargo", "build", "--release", "--lib", "--target-dir", target], cwd=work, check=True)
    lib = {"win32": "pruv_async_check.dll", "darwin": "libpruv_async_check.dylib", "linux": "libpruv_async_check.so"}[sys.platform]
    shutil.copy(target / "release" / lib, work / "columns.node")
    result = subprocess.run(["node", "--expose-gc", HERE / "idle.cjs", work / "columns.node"],
                            check=True, timeout=45, stdout=subprocess.PIPE)
    assert b"PASS idle" in result.stdout.splitlines(), result.stdout
    result = subprocess.run(["node", "--expose-gc", HERE / "columns.cjs", work / "columns.node"],
                            check=True, timeout=60, stdout=subprocess.PIPE)
    if b"PASS columns" not in result.stdout.splitlines():
        raise AssertionError(f"columns check exited without completing: {result.stdout!r}")


def compile_napi(src, *flags, dest):
    return subprocess.run([sys.argv[1], str(src), "-o", str(dest), "--emit", "napi", *flags],
                          capture_output=True, text=True)


def check_live_only(work):
    # macOS CI runs only the LiveProcess addon; the whole file runs on Linux and Windows.
    crate = work / "async"
    (crate / "src").mkdir(parents=True)
    write_crate(crate)
    runpy.run_path(str(HERE / "lanes.py"))["check_live"](crate, functools.partial(compile_napi, dest=crate / "src/lib.rs"), GATE)


def check(work):
    out = work / "src/lib.rs"
    out.parent.mkdir()

    compile_entry = functools.partial(compile_napi, dest=out)

    src = HERE / "entries.pruv"
    sync = ("--napi-sync", "launch_now", "--napi-sync", "start_marker", "--napi-sync", "raw_signal",
            "--napi-sync", "write_now")
    result = compile_entry(src, *sync)
    assert result.returncode == 0, result
    text = out.read_text(encoding="utf-8")
    for marker in ('#[napi(object)]', 'js_name = "leftX"', 'js_name = "tryValues"',
                   'checked(|| super::pruv_impl::next_value(', 'napi::Result<PruvNodeBytes>', 'napi::Result<Vec<String>>',
                   'napi::Result<Option<f64>>', 'napi::Status::GenericFailure'):
        assert marker in text, marker
    assert ('fn export_launch_now(#[napi(ts_arg_type = "string")] a0: PruvText, '
            '#[napi(ts_arg_type = "string")] a1: PruvText) -> napi::Result<ProcessHandle>') in text
    assert "fn export_raw_signal(a0: f64, a1: bool, a2: f64) -> napi::Result<f64>" in text
    assert "fn export_spawn_detached(env: napi::Env" in text
    assert all("pub fn " + method + "(" in text for method in ("try_read", "try_write", "close_stdin", "resize"))
    assert "Box::new(run)" in text  # Share task code across worker entries.
    assert "fn export_write_now(#[napi(ts_arg_type = \"string\")] a0: InputText, #[napi(ts_arg_type = \"Uint8Array\")] a1: napi::bindgen_prelude::Unknown<'_>) -> napi::Result<f64>" in text
    assert "fn export_write_bytes(env: napi::Env" in text
    capture = text.split("fn pruv_proc_run<", 1)[1].split("\n}", 1)[0]
    assert "pruv_proc_output::enter()" not in text and "submit_output" not in text
    assert "output_alarm" not in text and "uv_timer" not in text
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
    # A returned None field is a null property, and an input field also takes null.
    assert "#[napi(object, use_nullable = true)]\n    pub struct PruvOut_Visit {" in text
    assert "#[napi(object)]\n    pub struct PruvIn_Visit {" in text and "pub used: Option<Option<f64>>" in text
    assert "fn export_check_words(a0: Array<'_>)" in text
    assert "fn export_total_bytes(a0: Array<'_>)" in text
    assert "texts.read(i as u32).as_str()" in text
    assert "fn export_at_text(#[napi(ts_arg_type = \"string[]\")] a0: Vec<PruvText>" in text
    assert "fn export_names(#[napi(ts_arg_type = \"string[]\")] a0: Vec<PruvText>" in text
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
    assert f"{int.from_bytes(b'-e', 'little')}u64.to_le_bytes()[..2]" in compact
    literals = launch.replace("  args = proc_args_push(move args, script);", """  args = proc_args_push(move args, "12345678");
  args = proc_args_push(move args, "123456789");
  args = proc_args_push(move args, "");
  args = proc_args_push(move args, script);""")
    probe.write_text(literals, encoding="utf-8")
    result = compile_entry(probe, "--napi-sync", "launch", dest=generated)
    assert result.returncode == 0, result
    emitted = generated.read_text(encoding="utf-8")
    assert f"{int.from_bytes(b'12345678', 'little')}u64.to_le_bytes()[..8]" in emitted
    assert 'pruv_g6_proc_args_push(args, "123456789")' in emitted
    assert 'pruv_g6_proc_args_push(args, "")' in emitted
    # These inputs stop before emission. The Rust unit test covers the AST fallbacks.
    for source, code in ((launch.replace("{", "cost 10000 {", 1), "cost_unsupported"),
                         (literals.replace("12345678", r"\xff"), "string_escape")):
        probe.write_text(source, encoding="utf-8")
        rejected = compile_entry(probe, "--no-verify", dest=work / "rejected.rs")
        assert rejected.returncode != 0 and code in rejected.stdout + rejected.stderr, rejected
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
    check_close_direct(work, compact, mixed)
    check_state_lease(work, compile_entry)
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
            assert "fn export_scan(env: napi::Env, #[napi(ts_arg_type = \"string[]\")] a0: Vec<PruvText>) -> napi::Result<PromiseRaw" in eager
        else:
            assert "fn export_scan(#[napi(ts_arg_type = \"string[]\")] a0: Vec<PruvText>)" in eager, (body, flags)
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
    # Both tables own their input rows until JS consumes them. LLVM uses the
    # ABI element directly, including the owned PruvText field.
    usage = out.with_name("usage.rs")
    typed = work / "usage_typed.rs"
    flags = ("--also-llvm", str(work / "usage.ll"), str(typed))
    result = compile_entry(HERE / "usage.pruv", *flags, dest=usage)
    assert result.returncode == 0, result
    for file in (usage, typed):
        code = file.read_text(encoding="utf-8")
        assert "answer.map(PruvRows_Usage)" in code
        assert "collect::<napi::Result<Vec" not in code and "PruvOut_Usage" not in code
        assert "#[napi(object)]\n    pub struct PruvRow_Usage" in code
        assert '#[napi(js_name = "imageName")]' in code and "set_c_named_property" not in code
        assert "iter.by_ref().take(256)" in code and "env.run_in_scope" in code
        assert "let row = PruvRow_Usage {" in code and "pid: integer(v.pid as f64," in code
        assert "PruvRow_Usage::to_napi_value(raw, row)?" in code
        assert "napi_set_element(raw, array, i as u32, obj)" in code
    assert "pruv__adopt_vec_drop(" not in code and "v.image_name.into_string()" in code
    result = compile_entry(HERE / "usage.pruv", *flags, "--no-verify", dest=generated)
    assert result.returncode == 1 and json.loads(result.stdout)["code"] == "napi_glue", result
    check_async(work, compile_entry)
    check_columns(work / "async", compile_entry)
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
    assert "fn export_request(#[napi(ts_arg_type = \"string\")] a0: InputText" in direct and "napi::Result<PruvNodeBytes>" in direct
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
        # Test usage.cjs on both hosts. The second addon links the typed host
        # with the table object and runtime.c compiled with PRUV_RUST_ALLOCATOR.
        for loop in (False, True):
            if loop:
                tool = Path(sys.argv[1]).resolve().with_name(
                    "pruvc-ir-tool.exe" if sys.platform == "win32" else "pruvc-ir-tool")
                subprocess.run([tool, "obj", work / "usage.ll", "-o", work / "usage.o"], check=True)
                subprocess.run([tool, "runtime", "--variant", "rust", "-o", work / "runtime.o"], check=True)
                shutil.copyfile(typed, usage)
                (work / "build.rs").write_text("""fn main() {
    napi_build::setup();
    let root = std::env::var("CARGO_MANIFEST_DIR").unwrap();
    for obj in ["usage.o", "runtime.o"] {
        println!("cargo:rustc-link-arg={root}/{obj}");
    }
}
""", encoding="utf-8")
                # Also exercise the Unix lazy-reader path selected by a Loop.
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
            table = usage.read_text(encoding="utf-8")
            marker = "let len = rows.0.len();"
            assert table.count(marker) == 1
            table = table.replace(marker, marker + """
            if len == 600 {
                super::usage_drops::track(0, rows.0.as_ptr() as usize);
                for (i, item) in rows.0.iter().enumerate() {
                    super::usage_drops::track(i + 1, item.image_name.as_ptr() as usize);
                }
            }
""")
            usage.write_text(table + DROPS, encoding="utf-8")
            # Only the test addon simulates resource exhaustion and Job failure.
            closer = "std::thread::Builder::new().spawn(move || drop(rx.recv()))?;"
            kill = "self.job.terminate_settled()"
            assert text.count(closer) == 1 and text.count(kill) == 1
            tested = text.replace(closer, """
                if std::env::var_os("PRUV_TEST_NO_CLOSER").is_some() {
                    return Err(io::Error::other("no closer"));
                }
                """ + closer).replace(kill, """
                if std::env::var_os("PRUV_TEST_JOB_FAILURE").is_some() {
                    return Err(io::Error::other("job failure"));
                }
                """ + kill)
            out.write_text(tested.replace("mod pruv_node {", "mod pruv_node {" + probe, 1), encoding="utf-8")
            # A host item can shadow the Rust backend's glob re-export, but not the checked call.
            with out.open("a", encoding="utf-8") as host:
                host.write("\nfn next_value(_: i64) -> i64 { 7 }\nmod counter;\nmod record;\nmod store;\nmod usage;\n")
            subprocess.run(["node", str(work / "build.mjs")], check=True,
                           env={**os.environ, "CARGO_TARGET_DIR": str(work / "target")})
            subprocess.run(["node", "--expose-gc", str(HERE / "check.cjs"), str(work / "pruv_bridge.node"),
                            str(db), "direct" if loop else "mixed"], check=True, timeout=60)
            subprocess.run(["node", HERE / "usage.cjs", work / "pruv_bridge.node", "--check-drops"], check=True, timeout=30)

    if "--node" in sys.argv:
        runpy.run_path(str(HERE / "cancel.py"))["check_cancel"](work / "async", compile_entry, GATE)
    runpy.run_path(str(HERE / "lanes.py"))["check_lanes"](work / "async", compile_entry, GATE)


if __name__ == "__main__":
    with tempfile.TemporaryDirectory(prefix="N1_napi_") as tmp:
        (check_live_only if "--live" in sys.argv else check)(Path(tmp))
