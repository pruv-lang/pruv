#!/usr/bin/env python3
"""Runner for the Rust-compiler test tools (runs them one after another via sys.executable, no shell).

The Python compiler (pruvc/) is frozen. The diff_* stages no longer compare Python output with Rust output:
by default they run only the Rust binaries and check the result against saved golden files (tests/golden/*.txt,
tests/golden.py). The default run never needs the Python compiler or z3.

Usage:
    python tests/m3_all.py [--only NAME[,NAME]] [--skip NAME[,NAME]] [--quick]
                           [--rs-dir DIR] [--log-dir DIR] [--timeout SEC] [--vs-py] [--update-golden]

Stages (in order): parse, check, trace, trace_infer, llvm, rust, compilers, input_replay, standalone, abi, abi_v2, abi_bool, abi_utf8
  parse      tests/diff_parse.py --mode parse   (pruv-parse-dump; golden)
  check      tests/diff_parse.py --mode check   (pruv-check-dump; golden)
  trace      tests/diff_trace.py                (pruv-trace-dump; golden)
  trace_infer tests/diff_trace.py --flags=--infer (invariant inference search, down to the final query; golden)
  llvm       tests/diff_llvm.py                 (pruv-llvm-dump; golden)
  rust       tests/diff_rust.py                 (pruv-rust-dump; golden)
  compilers  tests/diff_compilers.py --b rs --backend both (pruvc; golden)
  input_replay tests/check_input_replay.py      (pruvc; multi-file --input save + replay self-test; no golden)
  standalone tests/standalone/run.py            (pruvc; golden)
  abi        tests/abi/check_generated.py       (pruvc)
  abi_v2     tests/abi/check_runtime_v2.py      (pruvc; runtime v2 link: 6 success/failure cases)
  abi_bool   tests/abi/check_bool_repr.py       (pruvc; [bool] raw ABI representation check pruv_check_bool)
  abi_utf8   tests/abi/check_utf8_repr.py       (pruvc; str raw ABI UTF-8 check pruv_check_utf8)

Options:
  --only/--skip  comma-separated stage names (if both are given, skip is subtracted from only)
  --quick        small inputs: --fuzz-count 20 for parse/check/llvm/rust, --fuzz-count 5 for trace/trace_infer
                 (diff_compilers, standalone, abi, abi_v2 have no such option and run unchanged)
  --vs-py        opt-in, NOT used by CI: passes --vs-py to the stages that have a frozen Python reference (parse, check,
                 trace, trace_infer, llvm, rust, compilers, standalone, abi_bool, abi_utf8), which then also run the FROZEN
                 Python compiler and compare it with Rust (the old behaviour).
  --update-golden  passes --update-golden to the golden stages (parse ... compilers, standalone): rewrite the golden files from this run's Rust output and print
                 every changed key (together with --vs-py this is the capture path: run both, report py/rs disagreements).
                 Other stages ignore it.
  --rs-dir       Rust binary directory (default pruvc-rs/target/release; relative paths are relative to the repo root)
  --log-dir      directory for the per-stage NAME.log (stdout+stderr, written as the stage runs)
                 (default tempfile.mkdtemp; relative paths are relative to the repo root)
  --timeout SEC  per-stage time limit (default 1800 s). On expiry the process is killed, reported as "timeout", and counted as a failure

Stage result status: ok / FAIL (exit code != 0) / missing (no binary) / timeout (time limit exceeded)

Exit codes: 0 = every stage that ran is ok, 1 = at least one FAIL/missing/timeout (including a tool exit code != 0;
  diff_compilers' 3 "unimplemented" also counts as a failure), 2 = usage error (unknown stage name, etc.).
"""
import argparse
import os
import subprocess
import sys
import tempfile
import time
from pathlib import Path

# The harness already distributes cases across processes.
os.environ.setdefault("PRUV_JOBS", "1")

ROOT = Path(__file__).resolve().parents[1]
EXE = ".exe" if os.name == "nt" else ""

# (name, script, binary name, path option name, fixed options, extra options for --quick)
STAGES = [
    ("parse", "tests/diff_parse.py", "pruv-parse-dump", "--rs-path", ["--mode", "parse"], ["--fuzz-count", "20"]),
    ("check", "tests/diff_parse.py", "pruv-check-dump", "--rs-path", ["--mode", "check"], ["--fuzz-count", "20"]),
    ("trace", "tests/diff_trace.py", "pruv-trace-dump", "--rs-path", [], ["--fuzz-count", "5"]),
    ("trace_infer", "tests/diff_trace.py", "pruv-trace-dump", "--rs-path", ["--flags=--infer"], ["--fuzz-count", "5"]),
    ("llvm", "tests/diff_llvm.py", "pruv-llvm-dump", "--rs-path", [], ["--fuzz-count", "20"]),
    ("rust", "tests/diff_rust.py", "pruv-rust-dump", "--rs-path", [], ["--fuzz-count", "20"]),
    ("compilers", "tests/diff_compilers.py", "pruvc", "--b-path", ["--b", "rs", "--backend", "both"], []),
    ("input_replay", "tests/check_input_replay.py", "pruvc", "--b-path", [], []),
    ("standalone", "tests/standalone/run.py", "pruvc", "--rs-path", [], []),
    ("abi", "tests/abi/check_generated.py", "pruvc", "--pruvc", [], []),
    ("abi_v2", "tests/abi/check_runtime_v2.py", "pruvc", "--pruvc", [], []),
    ("abi_bool", "tests/abi/check_bool_repr.py", "pruvc", "--pruvc", [], []),
    ("abi_utf8", "tests/abi/check_utf8_repr.py", "pruvc", "--pruvc", [], []),
    ("abi_narrow", "tests/abi/check_narrow_host.py", "pruvc", "--pruvc", [], []),
    ("abi_owned_string", "tests/abi/check_owned_string.py", "pruvc", "--pruvc", [], []),
    ("abi_owned_struct_vec", "tests/abi/check_owned_struct_vec.py", "pruvc", "--pruvc", [], []),
    ("abi_owned_tuple", "tests/abi/check_owned_tuple.py", "pruvc", "--pruvc", [], []),
    ("abi_mixed_vec_params", "tests/abi/check_mixed_vec_params.py", "pruvc", "--pruvc", [], []),
    ("abi_entry_record_fields", "tests/abi/check_entry_record_fields.py", "pruvc", "--pruvc", [], []),
    ("abi_owned_enum", "tests/abi/check_owned_enum.py", "pruvc", "--pruvc", [], []),
    ("abi_owned_state", "tests/abi/check_owned_state.py", "pruvc", "--pruvc", [], []),
    ("abi_owned_vec", "tests/abi/check_owned_vec.py", "pruvc", "--pruvc", [], []),
    ("abi_wide_int", "tests/abi/check_wide_int.py", "pruvc", "--pruvc", [], []),
    ("abi_opt_vec_result", "tests/abi/check_opt_vec_result.py", "pruvc", "--pruvc", [], []),
    ("abi_staticlib", "tests/abi/check_staticlib.py", "pruvc", "--pruvc", [], []),
    ("abi_owned", "tests/abi/check_owned_abi.py", "pruvc", "--pruvc", [], []),
    ("abi_tuple", "tests/abi/check_tuple_host.py", "pruvc", "--pruvc", [], []),
    ("abi_vecstr_typed", "tests/abi/check_vecstr_typed_only.py", "pruvc", "--pruvc", [], []),
]
NAMES = [s[0] for s in STAGES]
# stages that compare/check against goldens (they accept --vs-py and --update-golden)
GOLDEN_STAGES = {"parse", "check", "trace", "trace_infer", "llvm", "rust", "compilers", "standalone"}
# stages with fixed expectations that accept --vs-py (also run the frozen Python compiler) but have no golden
VS_PY_STAGES = GOLDEN_STAGES | {"abi_bool", "abi_utf8"}


def split_names(text, ap, opt):
    out = [t.strip() for t in text.split(",") if t.strip()]
    bad = [t for t in out if t not in NAMES]
    if bad:
        ap.error("%s: unknown stage %s (valid: %s)" % (opt, ",".join(bad), " ".join(NAMES)))
    return out


# Start each stage in its own process group so that on timeout or Ctrl-C the grandchildren (pruvc, rustc, executables) are killed too.
if os.name == "nt":
    GROUP_KW = {"creationflags": subprocess.CREATE_NEW_PROCESS_GROUP}
else:
    GROUP_KW = {"start_new_session": True}


def kill_tree(proc):
    """Kill proc and its descendants, then wait for it."""
    try:
        if os.name == "nt":
            subprocess.run(["taskkill", "/T", "/F", "/PID", str(proc.pid)],
                           stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        else:
            import signal
            os.killpg(proc.pid, signal.SIGKILL)
    except (OSError, ProcessLookupError):
        pass
    try:
        proc.kill()
    except OSError:
        pass
    proc.wait()


def read_tail(path, limit=64 * 1024):
    """Read the tail of a log file (at most limit bytes) as a string."""
    try:
        with open(str(path), "rb") as f:
            f.seek(0, os.SEEK_END)
            size = f.tell()
            f.seek(max(0, size - limit))
            return f.read().decode("utf-8", errors="replace")
    except OSError:
        return ""


def last_line(text):
    for ln in reversed(text.splitlines()):
        if ln.strip():
            return ln.strip()
    return ""


def main(argv):
    ap = argparse.ArgumentParser(description="Run the Rust-compiler golden/check tools as a batch")
    ap.add_argument("--vs-py", action="store_true",
                    help="opt-in (not CI): these stages also compare with the frozen Python compiler: "
                         + " ".join(n for n in NAMES if n in VS_PY_STAGES))
    ap.add_argument("--update-golden", action="store_true",
                    help="golden stages rewrite their golden files from the Rust output (with --vs-py: capture path)")
    ap.add_argument("--only", default=None, help="comma-separated stage list: " + " ".join(NAMES))
    ap.add_argument("--skip", default=None, help="comma-separated list of stages to skip")
    ap.add_argument("--jobs", type=int, help="limit concurrent trace and compiler processes")
    ap.add_argument("--quick", action="store_true", help="small inputs (--fuzz-count 20, 5 for trace)")
    ap.add_argument("--rs-dir", default="pruvc-rs/target/release", help="Rust binary directory")
    ap.add_argument("--log-dir", default=None, help="per-stage log directory (relative paths are relative to the repo root; default: a temp directory)")
    ap.add_argument("--timeout", type=float, default=1800, help="per-stage time limit (seconds, default 1800)")
    try:
        args = ap.parse_args(argv)
    except SystemExit as e:
        return 2 if e.code not in (0, None) else 0

    only = split_names(args.only, ap, "--only") if args.only is not None else list(NAMES)
    skip = set(split_names(args.skip, ap, "--skip")) if args.skip else set()
    selected = [s for s in STAGES if s[0] in only and s[0] not in skip]
    if not selected:
        ap.error("no stages to run")

    rs_dir = Path(args.rs_dir)
    if not rs_dir.is_absolute():
        rs_dir = ROOT / rs_dir
    if args.log_dir:
        log_dir = Path(args.log_dir)
        if not log_dir.is_absolute():
            log_dir = ROOT / log_dir
        log_dir.mkdir(parents=True, exist_ok=True)
    else:
        log_dir = Path(tempfile.mkdtemp(prefix="m3_all_"))

    env = dict(os.environ)
    env["PYTHONIOENCODING"] = "utf-8"
    env["PYTHONUTF8"] = "1"

    results = []  # (name, status, secs, last)
    for name, script, binname, path_opt, fixed, quick in selected:
        binpath = rs_dir / (binname + EXE)
        if not binpath.is_file():
            msg = "binary not found: %s" % binpath
            print("[%s] missing - %s" % (name, msg), flush=True)
            (log_dir / (name + ".log")).write_text(msg + "\n", encoding="utf-8")
            results.append((name, "missing", 0.0, msg))
            continue
        cmd = [sys.executable, str(ROOT / script)] + fixed + [path_opt, str(binpath)]
        if args.jobs is not None and name in ("trace", "trace_infer", "compilers"):
            cmd += ["--jobs", str(args.jobs)]
        if args.quick:
            cmd += quick
        if args.vs_py and name in VS_PY_STAGES:
            cmd.append("--vs-py")
        if args.update_golden and name in GOLDEN_STAGES:
            cmd.append("--update-golden")
        print("[%s] start: %s" % (name, " ".join(cmd[1:])), flush=True)
        t0 = time.time()
        log_path = log_dir / (name + ".log")
        timed_out = False
        code = -1
        # Output is not collected in memory; it streams straight to the log file (the log survives Ctrl-C)
        with open(str(log_path), "wb") as logf:
            try:
                proc = subprocess.Popen(cmd, cwd=str(ROOT), env=env, stdout=logf, **GROUP_KW,
                                        stderr=subprocess.STDOUT)
            except OSError as e:
                proc = None
                logf.write(("failed to start: %s\n" % e).encode("utf-8"))
            if proc is not None:
                try:
                    code = proc.wait(timeout=args.timeout)
                except subprocess.TimeoutExpired:
                    timed_out = True
                    kill_tree(proc)
                    proc.wait()
                    code = -1
                    logf.flush()
                    logf.write(("\n[m3_all] timeout: exceeded %s s, process killed\n"
                                % args.timeout).encode("utf-8"))
                except BaseException:
                    kill_tree(proc)
                    proc.wait()
                    raise
        secs = time.time() - t0
        if timed_out:
            status = "timeout"
        else:
            status = "ok" if code == 0 else "FAIL"
        results.append((name, status, secs, last_line(read_tail(log_path))))
        print("[%s] done: %s (exit code %d, %.1f s)" % (name, status, code, secs), flush=True)
        if status != "ok":
            # CI keeps only stdout: show the end of the failing stage's log so the cause is visible there
            tail = read_tail(log_path, 12 * 1024).splitlines()[-120:]
            print("[%s] --- last %d log lines ---\n%s\n[%s] --- end of log ---" % (name, len(tail), "\n".join(tail), name),
                  flush=True)

    print("", flush=True)
    rows = [("stage", "result", "sec", "last line")]
    rows += [(n, st, "%.1f" % sec, ll) for n, st, sec, ll in results]
    w = [max(len(r[i]) for r in rows) for i in range(3)]
    for r in rows:
        print("%s | %s | %s | %s" % (r[0].ljust(w[0]), r[1].ljust(w[1]), r[2].rjust(w[2]), r[3]))
    print("log directory: %s" % log_dir, flush=True)
    return 0 if all(r[1] == "ok" for r in results) else 1


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
