# -*- coding: utf-8 -*-
"""LG-4 check for tests/llvm_lto.py: builds one tiny gen.ll + Rust host both ways and compares.

  python3 tests/llvm_lto_check.py [--rustc PATH] [--clang PATH]

1. fallback forced (PRUV_LTO=off) -> plan() gives a reason, the plain object link runs and prints the right value;
2. fallback forced by a clang of another LLVM major (PRUV_LTO_CLANG=<that clang>), when one is installed;
3. LTO path (only when plan() finds a matching clang): links, prints the same value, and the host binary has no
   call left to the gen entry (it was inlined across the object boundary).
   (Panic unwinding under LTO is covered by the run_all runtime group: rustc's ld64.lld LTO on macOS broke it there
   with "failed to initiate panic, error 5", a tiny host here did not reproduce it.)
Exit 0 = pass (step 3 prints SKIP with the reason when versions differ on this machine), 1 = fail."""
import importlib, os, platform, re, shutil, subprocess, sys, tempfile
from concurrent.futures import ThreadPoolExecutor

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)

GEN_LL = """define i64 @lg4_pruv_abi_step(i64 %a) {
  %m = mul i64 %a, 3
  %r = add i64 %m, 7
  ret i64 %r
}
"""
MAIN_RS = """extern "C" { fn lg4_pruv_abi_step(a: i64) -> i64; }
fn main() {
    let mut acc: i64 = 0;
    for i in 0..1000i64 { acc = acc.wrapping_add(unsafe { lg4_pruv_abi_step(std::hint::black_box(i)) }); }
    println!("{}", acc);
}
"""
WANT = str(sum(3 * i + 7 for i in range(1000)))


def _arg(name, default):
    return sys.argv[sys.argv.index(name) + 1] if name in sys.argv else default


def _lto(env, rustc, clang):
    """(fresh llvm_lto module, its plan()) under the given env overrides (plan() reads env and caches)."""
    old = {k: os.environ.get(k) for k in env}
    os.environ.update({k: v for k, v in env.items() if v is not None})
    for k, v in env.items():
        if v is None:
            os.environ.pop(k, None)
    try:
        import llvm_lto
        m = importlib.reload(llvm_lto)
        return m, m.plan(rustc, clang)
    finally:
        for k, v in old.items():
            if v is None:
                os.environ.pop(k, None)
            else:
                os.environ[k] = v


def _build_run(rustc, work, extra, name):
    exe = os.path.join(work, name)
    c = subprocess.run([rustc, "-O", "--edition", "2021", os.path.join(work, "main.rs"), "-o", exe] + extra,
                       capture_output=True, text=True)
    if c.returncode != 0:
        return None, "link failed: " + c.stderr[-1500:]
    r = subprocess.run([exe], capture_output=True, text=True)
    return exe, r.stdout.strip()


def _calls_entry(exe):
    """True/False = the binary does/does not call the gen entry; None = cannot disassemble (counted as a failure)."""
    tool = shutil.which("objdump") or shutil.which("llvm-objdump")
    if not tool:
        return None
    c = subprocess.run([tool, "-d", exe], capture_output=True, text=True)
    if c.returncode != 0 or not c.stdout.strip():
        return None
    return bool(re.search(r"\b(bl|call[q]?)\s+.*lg4_pruv_abi_step", c.stdout))


def main():
    rustc = _arg("--rustc", shutil.which("rustc") or os.path.expanduser("~/.cargo/bin/rustc"))
    clang = _arg("--clang", os.environ.get("PRUV_CLANG") or shutil.which("clang") or "clang")
    work = tempfile.mkdtemp(prefix="pruv_lg4_")
    fails = []
    try:
        open(os.path.join(work, "gen.ll"), "w").write(GEN_LL)
        open(os.path.join(work, "main.rs"), "w").write(MAIN_RS)

        # 1. forced fallback: plain object, plain link
        m, p = _lto({"PRUV_LTO": "off", "PRUV_LTO_CLANG": None}, rustc, clang)
        if "reason" not in p or "PRUV_LTO" not in p["reason"]:
            fails.append("PRUV_LTO=off did not force the fallback: %r" % p)
        obj = os.path.join(work, "gen_plain.o")
        c = subprocess.run([clang, "-O2", "-Wno-override-module", "-c", os.path.join(work, "gen.ll"), "-o", obj],
                           capture_output=True, text=True)
        if c.returncode != 0:
            fails.append("fallback clang -c: " + c.stderr[-800:])
        else:
            fexe, out = _build_run(rustc, work, ["-C", "link-arg=" + obj], "fallback")
            print("fallback (PRUV_LTO=off): %s" % out)
            if out != WANT:
                fails.append("fallback output %r != %r" % (out, WANT))
            elif _calls_entry(fexe) is not True:   # the detector must see the call in the plain build
                fails.append("call detector did not find lg4_pruv_abi_step in the fallback binary")

        # 1b. plan() cache follows env changes in one process (no module reload)
        import llvm_lto as same
        saved = {k: os.environ.pop(k, None) for k in ("PRUV_LTO", "PRUV_LTO_CLANG")}
        try:
            same._plan.clear()                 # start from an empty cache
            portable = same.plan(rustc, clang)
            native = same.plan(rustc, clang, native=True)
            if "clang" in portable:
                if native is portable or native.get("cpu") != same.rustc_target_cpu(rustc, native=True):
                    fails.append("native CPU probe reused the portable plan")
                if same.plan(rustc, clang) is not portable:
                    fails.append("native CPU probe displaced the portable plan")
                args, err = same.host_objects(rustc, clang, os.path.join(work, "gen.ll"),
                                              os.path.join(HERE, "..", "pruvc", "runtime.c"),
                                              work, "native", native=True)
                if err:
                    fails.append(err)
                else:
                    exe, out = _build_run(rustc, work, ["-C", "target-cpu=native", *args], "native")
                    print("native (%s): %s" % (native.get("cpu"), out))
                    if out != WANT or _calls_entry(exe) is not False:
                        fails.append("native host failed to inline or returned the wrong value")
            os.environ["PRUV_LTO"] = "off"     # then switch env without reloading
            if "PRUV_LTO" not in same.plan(rustc, clang).get("reason", ""):
                fails.append("plan() cache ignored PRUV_LTO=off set after an earlier call")
            if same.ir_tool():
                args, err = same.host_objects(rustc, clang, os.path.join(work, "gen.ll"),
                                              os.path.join(HERE, "..", "pruvc", "runtime.c"),
                                              work, "native_plain", native=True)
                if err:
                    fails.append(err)
                else:
                    exe, out = _build_run(rustc, work, ["-C", "target-cpu=native", *args], "native_plain")
                    print("native (PRUV_LTO=off): %s" % out)
                    if out != WANT or _calls_entry(exe) is not True:
                        fails.append("native object fallback lost the call or returned the wrong value")
        finally:
            for k, v in saved.items():
                os.environ.pop(k, None)
                if v is not None:
                    os.environ[k] = v

        # 2. version mismatch forces the fallback
        major = m.rustc_llvm_major(rustc)
        other = [c for c in ("/usr/bin/clang", shutil.which("clang-%d" % (major - 1)) if major else None,
                             "/usr/lib/llvm-%d/bin/clang" % (major - 1) if major else "")
                 if c and os.path.isfile(c) and m.clang_llvm_major(c) != major]
        if other:
            _, p2 = _lto({"PRUV_LTO": None, "PRUV_LTO_CLANG": other[0]}, rustc, clang)
            print("mismatch (%s): %s" % (other[0], p2.get("reason", p2)))
            if "reason" not in p2:
                fails.append("clang %s (LLVM != %s) was accepted for LTO" % (other[0], major))
        else:
            print("mismatch: SKIP (no clang of another LLVM major installed)")

        # 3. LTO path
        m3, p3 = _lto({"PRUV_LTO": None, "PRUV_LTO_CLANG": None}, rustc, clang)
        if "clang" not in p3:
            print("lto: SKIP (%s)" % p3["reason"])
        else:
            # Concurrent cold plans in run_all share a working directory. Each probe
            # must read its own IR, even when another worker finishes first.
            with ThreadPoolExecutor(max_workers=4) as pool:
                cpus = list(pool.map(m3.rustc_target_cpu, [rustc] * 8))
            if any(cpu != p3["cpu"] for cpu in cpus):
                fails.append("parallel rustc CPU probes %r differ from %r" % (cpus, p3["cpu"]))
            bc = os.path.join(work, "gen_lto.o")
            err = m3.bitcode(p3["clang"], os.path.join(work, "gen.ll"), bc, cpu=p3.get("cpu"))
            if err:
                fails.append(err)
            else:
                exe, out = _build_run(rustc, work, m3.link_args(p3, [bc]), "lto")
                print("lto (%s, LLVM %d): %s" % (p3["clang"], p3["major"], out))
                if out != WANT:
                    fails.append("lto output %r != %r" % (out, WANT))
                else:
                    calls = _calls_entry(exe)
                    if calls is None:
                        fails.append("lto: cannot disassemble the host binary (objdump)")
                    elif calls:
                        fails.append("lto: host still calls lg4_pruv_abi_step (not inlined)")
    finally:
        shutil.rmtree(work, ignore_errors=True)
    for f in fails:
        print("FAIL: " + f)
    print("llvm_lto_check: %s" % ("FAIL" if fails else "ok"))
    return 1 if fails else 0


if __name__ == "__main__":
    sys.exit(main())
