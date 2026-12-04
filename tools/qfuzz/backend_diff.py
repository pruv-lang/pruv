#!/usr/bin/env python3
"""Long backend-differential fuzzing over the bench/fuzz generator (QFUZZ).

For each (family, seed) this runs the existing harness `bench/fuzz/run.py` (which imports `bench/fuzz/generate.py`, the
same generator behind `tests/diff_rust.py --only fuzz` / `tests/diff_llvm.py`): the verifier-accepted programs are built
on BOTH backends (Rust source and LLVM), run on the same inputs, and compared with each other and with the oracle.
Nothing is copied from the harness; this tool only drives it at scale and classifies what it finds:

  backend_diff        rust-X and llvm-X (same proof mode) disagree on exit code / stdout / `pruv:` line
  proof_gap           a verified program faults, breaks a contract, or traps at run time on an input meeting `requires`
  wrong_result        a backend's output differs from the oracle (both backends agree with each other)
  backend_reject      a program builds on one backend and fails to build on the other
  compiler_crash      pruvc internal error / unexpected exit / time-out
  other               harness, oracle, repeat, twin, shortfall and run time-out entries (kept for triage)

Usage:
  backend_diff.py run    --families default,g2,g3 --seeds 1000-1009 --programs 100 --out DIR [--compiler-path P] [--emit]
  backend_diff.py gather LOG_OR_DIR... --out DIR      # merge `--emit` lines from lane logs (or run output dirs)
g2: run with `--programs 100 --rejected-sample 15`. In g2 mode run.py stops generating once enough programs verified
and never waits for rejected ones, so the rejected count is incidental (~1 reject per 3-6 verified); at `--programs 60
--rejected-sample 20` a seed gets ~19-25 rejects and the `g2_shortfall` gate (rejected built < --rejected-sample) trips
on about a fifth of the seeds. QFUZZ-2 reran the 18 former shortfall seeds at 100 programs: 17 pass with 20, seed 6059
(19 rejects in 134 candidates) needs 15.
`--emit` prints one `QFUZZ_JSON {...}` line per (family, seed) with totals and findings (sources embedded), so a lane job
that streams only stdout still returns everything.
"""
import argparse
import glob
import json
import os
import subprocess
import sys
import time

ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
RUN_PY = os.path.join(ROOT, "bench", "fuzz", "run.py")
FAMILIES = ["default", "g2", "g3", "g6", "g9", "g4", "g5", "g7", "g8", "s5"]
TOTAL_KEYS = ["candidates", "generator_invalid", "oracle_unsupported", "verified", "verified_used", "rejected",
              "rejected_built_safe_modes", "inputs_run", "executions", "incomplete"]
MAX_SRC = 40000


def parse_seeds(text):
    out = []
    for part in text.split(","):
        part = part.strip()
        if "-" in part:
            a, b = part.split("-", 1)
            out.extend(range(int(a), int(b) + 1))
        elif part:
            out.append(int(part))
    return out


def classify(f, build_errors):
    k = f.get("kind")
    if k == "mode_mismatch":
        d = f.get("detail", "")
        cross = any(("rust-%s=" % x) in d and ("llvm-%s=" % x) in d for x in ("proof", "safe"))
        return "backend_diff" if cross else "mode_diff"
    if k == "unsound":
        return "proof_gap"
    if k == "oracle_mismatch":
        return "wrong_result"
    if k == "build_error":
        backs = {m.split("-")[0] for m in (build_errors or {})} or {str(f.get("mode", "")).split("-")[0]}
        return "backend_reject" if len(backs) == 1 else "build_error_both"
    if k in ("internal_error", "timeout", "infer_failure"):
        return "compiler_crash"
    return "other"


def read_case(d):
    files = {}
    for p in sorted(glob.glob(os.path.join(d, "**", "*.pruv"), recursive=True)):
        if os.sep + "gen" + os.sep in p:
            continue
        with open(p, encoding="utf-8", errors="replace") as fh:
            files[os.path.relpath(p, d)] = fh.read()[:MAX_SRC]
    return files


def collect(out_dir, family, seed):
    """Totals + findings of one run.py output folder."""
    rec = {"family": family, "seed": seed, "totals": {}, "findings": [], "summary_kinds": {}}
    sp = os.path.join(out_dir, "summary.json")
    gate = glob.glob(os.path.join(out_dir, "%s_*.json" % seed))   # --g8 / --s5 write <seed>_<compiler>.json
    if not os.path.exists(sp) and gate:
        sp = gate[0]
    if not os.path.exists(sp):
        rec["missing_summary"] = True
        return rec
    with open(sp) as fh:
        s = json.load(fh)
    rec["totals"] = {k: s.get(k) for k in TOTAL_KEYS if isinstance(s.get(k), int)}
    if sp != os.path.join(out_dir, "summary.json"):
        progs = s.get("programs", [])
        rec["totals"].update({"candidates": len(progs), "verified": s.get("programs_verified", 0),
                              "verified_used": s.get("programs_verified", 0),
                              "inputs_run": s.get("comparisons_completed", 0)})
        for f in s.get("failures", []):
            d = os.path.join(ROOT, f.get("reproducer", "-"))
            items = f.get("failures") or [{"kind": k} for k in f.get("kinds", [])]
            rec["findings"].append({"family": family, "seed": seed, "case": f.get("program"),
                                    "classes": sorted({classify(x, None) for x in items}),
                                    "failures": [{k: str(v)[:600] for k, v in x.items()} for x in items[:8]],
                                    "files": read_case(d) if os.path.isdir(d) else {}})
        return rec
    rec["summary_kinds"] = s.get("failures_by_kind", {})
    for d in sorted(glob.glob(os.path.join(out_dir, "failures", "*"))):
        rp = os.path.join(d, "results.json")
        if not os.path.exists(rp):
            continue
        with open(rp) as fh:
            r = json.load(fh)
        cls = sorted({classify(f, r.get("build_errors")) for f in r.get("failures", [])})
        inputs = r.get("inputs", [])
        bad_inputs = sorted({f.get("input") for f in r.get("failures", []) if isinstance(f.get("input"), int)})
        rec["findings"].append({
            "family": family, "seed": seed, "case": os.path.basename(d), "status": r.get("status"),
            "classes": cls, "failures": [{k: (str(v)[:600] if k == "detail" else v) for k, v in f.items()}
                                         for f in r.get("failures", [])[:8]],
            "build_errors": {k: str(v)[:600] for k, v in (r.get("build_errors") or {}).items()},
            "bad_inputs": [inputs[i] for i in bad_inputs[:4] if i < len(inputs)],
            "files": read_case(d)})
    # summary-level failures without a case folder (shortfall gates etc.)
    for f in s.get("failures", []) if isinstance(s.get("failures"), list) else []:
        rec["findings"].append({"family": family, "seed": seed, "case": "-", "classes": ["other"],
                                "failures": [{k: str(v)[:600] for k, v in f.items()}], "files": {}})
    return rec


def cmd_run(a):
    fams = [x.strip() for x in a.families.split(",") if x.strip()]
    bad = [f for f in fams if f not in FAMILIES]
    if bad:
        sys.exit("unknown family: %s" % bad)
    os.makedirs(a.out, exist_ok=True)
    recs = []
    for fam in fams:
        for seed in parse_seeds(a.seeds):
            od = os.path.join(a.out, fam, str(seed))
            cmd = [sys.executable, RUN_PY, "--seed", str(seed), "--programs", str(a.programs),
                   "--max-candidates", str(a.max_candidates), "--inputs", str(a.inputs), "--jobs", str(a.jobs),
                   "--out", od]
            if fam != "default":
                cmd.append("--" + fam)
            if fam in ("default", "g2"):
                cmd += ["--rejected-sample", str(a.rejected_sample)]
            if a.compiler_path:
                cmd += ["--compiler-path", a.compiler_path]
            t0 = time.time()
            with open(os.path.join(a.out, "%s_%s.log" % (fam, seed)), "w") as log:
                try:
                    rc = subprocess.call(cmd, stdout=log, stderr=subprocess.STDOUT, timeout=a.timeout)
                except subprocess.TimeoutExpired:
                    rc = "timeout"
            r = collect(od, fam, seed)
            r["rc"], r["secs"] = rc, round(time.time() - t0, 1)
            if rc != 0 and not r["findings"]:
                # a harness gate (e.g. g2_shortfall) or a time-out failed the run without a failure case folder
                r["findings"].append({"family": fam, "seed": seed, "case": "-", "classes": ["other"],
                                      "failures": [{"kind": "run_rc", "detail": "rc=%s kinds=%s" % (
                                          rc, json.dumps(r.get("summary_kinds", {})))}], "files": {}})
            recs.append(r)
            line = "%s seed %s rc=%s %.0fs totals=%s findings=%d" % (
                fam, seed, rc, r["secs"], json.dumps(r["totals"]), len(r["findings"]))
            print(line, flush=True)
            if a.emit:
                print("QFUZZ_JSON " + json.dumps(r, ensure_ascii=True), flush=True)
    report(recs, a.out)


def cmd_gather(a):
    recs = []
    for src in a.inputs:
        if os.path.isdir(src):
            for sp in glob.glob(os.path.join(src, "*", "*", "summary.json")):
                od = os.path.dirname(sp)
                recs.append(collect(od, os.path.basename(os.path.dirname(od)), int(os.path.basename(od))))
            continue
        with open(src, encoding="utf-8", errors="replace") as fh:
            for line in fh:
                i = line.find("QFUZZ_JSON ")
                if i >= 0:
                    try:
                        recs.append(json.loads(line[i + 11:]))
                    except ValueError:
                        print("bad line in %s" % src, file=sys.stderr)
    os.makedirs(a.out, exist_ok=True)
    report(recs, a.out)


def report(recs, out):
    seen, uniq = set(), []
    for r in recs:
        key = (r["family"], r["seed"])
        if key not in seen:
            seen.add(key)
            uniq.append(r)
    fam_tot = {}
    for r in uniq:
        t = fam_tot.setdefault(r["family"], {"runs": 0})
        t["runs"] += 1
        for k, v in r["totals"].items():
            t[k] = t.get(k, 0) + v
    by_class = {}
    with open(os.path.join(out, "findings.jsonl"), "w") as fh:
        for r in uniq:
            for f in r["findings"]:
                fh.write(json.dumps(f, ensure_ascii=False) + "\n")
                for c in f["classes"]:
                    by_class[c] = by_class.get(c, 0) + 1
    totals = {"per_family": fam_tot, "findings_by_class": by_class,
              "runs_missing_summary": [(r["family"], r["seed"]) for r in uniq if r.get("missing_summary")]}
    with open(os.path.join(out, "totals.json"), "w") as fh:
        json.dump(totals, fh, indent=1)
    print("---- qfuzz totals ----")
    print("family    runs  candidates  verified  compared(both backends)  rejected_safe  inputs  findings")
    for fam, t in fam_tot.items():
        nf = sum(len(r["findings"]) for r in uniq if r["family"] == fam)
        print("%-8s %5d %11d %9d %24d %14d %7d %9d" % (
            fam, t["runs"], t.get("candidates", 0), t.get("verified", 0), t.get("verified_used", 0),
            t.get("rejected_built_safe_modes", 0), t.get("inputs_run", 0), nf))
    print("findings by class:", json.dumps(by_class))
    if totals["runs_missing_summary"]:
        print("runs without summary:", totals["runs_missing_summary"])


def main(argv=None):
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    sub = ap.add_subparsers(dest="cmd", required=True)
    r = sub.add_parser("run")
    r.add_argument("--families", default="default")
    r.add_argument("--seeds", required=True, help="e.g. 1000-1009,2000")
    r.add_argument("--programs", type=int, default=100, help="verified programs per (family, seed)")
    r.add_argument("--max-candidates", type=int, default=400)
    r.add_argument("--inputs", type=int, default=8)
    r.add_argument("--rejected-sample", type=int, default=20)
    r.add_argument("--jobs", type=int, default=os.cpu_count() or 4)
    r.add_argument("--timeout", type=int, default=3600, help="seconds per (family, seed)")
    r.add_argument("--compiler-path", default=None)
    r.add_argument("--out", required=True)
    r.add_argument("--emit", action="store_true")
    g = sub.add_parser("gather")
    g.add_argument("inputs", nargs="+")
    g.add_argument("--out", required=True)
    a = ap.parse_args(argv)
    return cmd_run(a) if a.cmd == "run" else cmd_gather(a)


if __name__ == "__main__":
    sys.exit(main())
