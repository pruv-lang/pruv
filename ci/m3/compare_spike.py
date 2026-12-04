"""0B: Cross-check the obligation trace of the Rust z3 real-obligation prototype (pruv-proof-spike) against the Python reference.

  .venv/bin/python ci/m3/compare_spike.py [--spike PATH]

For each sample, runs Python (tests/diff_py_adapter.py trace) and Rust (pruv-proof-spike NAME) in fresh processes,
and compares obligation order, key (fn,line,col,code), per-attempt SMT-LIB text, and verdict. Python obligations skipped via `seen` are excluded.
Known differences (TIDY-FZ3), reported by name and counted, not skipped. Both are deliberate Rust-side design changes;
the frozen Python reference keeps the old behaviour (z3 itself answers the same):
  CI-1a     the Rust query head is `(set-option :timeout 60000)(set-option :rlimit 20000000)` where Python has
            `(set-option :timeout 8000)` (verification decided by rlimit). The head is mapped to Python's before comparing.
  L-gaps23  a goal that reads an aggregate starts at the lemma stage in Rust (obligation.rs `agg_goal`): Python's attempts
            are 0,1[,2] and Rust's are 1[,2], or Python proves at stage 0 and Rust at stage 1 (its query adds the lemmas).
            Counted when the final result is the same and Rust's attempts are Python's without its stage-0 attempt, or
            both have one unsat attempt and Rust's query has every Python line.
  SD-LANG-21 the Rust datatype symbol carries no declaration index (`m1t!Point`, model.rs `make_group`) where Python has
            `m1t0!Point`. Python's `mNtK!` is mapped to `mNt!`, and both texts are compared with whitespace collapsed
            (the shorter names change z3's line wrapping).
Exits 1 if anything else differs. The spike's fixed sample list (`--list`) must equal the samples/*.pruv found on disk (HW2-2):
a sample missing from either side fails before anything runs. Self-test: compare_spike.py --self-test
"""
import argparse, difflib, glob, json, os, re, subprocess, sys

ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
SAMPLES = os.path.join(ROOT, "pruvc-rs/crates/pruv-proof/samples")


def list_mismatch(listed, samples_dir):
    """Lines naming samples only in the spike's --list or only on disk (empty when the two sets are equal)."""
    found = set(os.path.splitext(os.path.basename(f))[0] for f in glob.glob(os.path.join(samples_dir, "*.pruv")))
    dup = sorted(set(n for n in listed if listed.count(n) > 1))
    return (["sample listed more than once in --list: %s" % n for n in dup] +
            ["sample in --list but not on disk: %s" % n for n in sorted(set(listed) - found)] +
            ["sample on disk but not in --list: %s" % n for n in sorted(found - set(listed))])


RS_HEAD = "(set-option :timeout 60000)\n(set-option :rlimit 20000000)\n"   # symbolic::TIMEOUT_MS / RLIMIT (CI-1a)
PY_HEAD = "(set-option :timeout 8000)\n"                                     # verify.py TIMEOUT_MS (frozen)


def ci1a(smt):
    """Rust query text with the CI-1a head mapped to Python's."""
    return PY_HEAD + smt[len(RS_HEAD):] if smt.startswith(RS_HEAD) else smt


def sd21(smt):
    """Python query text with the SD-LANG-21 datatype symbols (`m1t0!` -> `m1t!`) mapped to Rust's."""
    return re.sub(r"\b(m\d+t)\d+!", r"\1!", smt)


def classify(tx, vx, ty, vy):
    """py attempts (smt texts tx, SD-LANG-21 mapped; results vx) vs rs (ty, CI-1a mapped; vy): "same", "L-gaps23" or
    "diff". Texts are compared with whitespace collapsed."""
    tx, ty = [" ".join(t.split()) for t in tx], [" ".join(t.split()) for t in ty]
    if tx == ty and vx == vy:
        return "same"
    if vx and vy and vx[-1] == vy[-1] and (
            (len(tx) > 1 and vx[0] != "unsat" and tx[1:] == ty and vx[1:] == vy) or
            (vx == vy == ["unsat"] and set(tx[0].split()) <= set(ty[0].split()))):
        return "L-gaps23"
    return "diff"


def self_test():
    """A sample on disk that the fixed list drops must fail."""
    import tempfile
    with tempfile.TemporaryDirectory() as d:
        for n in ("a", "b"):
            open(os.path.join(d, n + ".pruv"), "w").close()
        got = (list_mismatch(["a", "b"], d) == [], list_mismatch(["a"], d) != [], list_mismatch(["a", "b", "c"], d) != [],
               list_mismatch(["a", "b", "b"], d) != [])
    q0, q1 = PY_HEAD + "(assert p)", PY_HEAD + "(assert p)\n(assert lemma)"
    got += (ci1a(RS_HEAD + "(assert p)") == q0, sd21("(declare-fun s () m1t0!Shape)") == "(declare-fun s () m1t!Shape)",
            classify(["(assert (a\n  b))"], ["sat"], ["(assert (a b))"], ["sat"]) == "same",
            classify([q0, q1], ["sat", "unsat"], [q1], ["unsat"]) == "L-gaps23",
            classify([q0], ["unsat"], [q1], ["unsat"]) == "L-gaps23",
            classify([q0, q1], ["sat", "unsat"], [q1], ["sat"]) == "diff",
            classify([q0], ["sat"], [q1], ["sat"]) == "diff")
    ok = all(got)
    print("compare_spike self-test: %s (equal, dropped on list, extra on list, duplicate on list, CI-1a head, SD-LANG-21 names, wrapping, L-gaps23 x2, real diffs x2 -> %s)" % ("PASS" if ok else "FAIL", got))
    return 0 if ok else 1


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--spike", default=os.path.join(ROOT, "pruvc-rs/target/release/pruv-proof-spike"))
    ap.add_argument("--self-test", action="store_true")
    a = ap.parse_args()
    if a.self_test:
        return self_test()
    names = subprocess.run([a.spike, "--list"], capture_output=True, text=True, check=True).stdout.split()
    if not names:
        print("error: sample list is empty (%s --list)" % a.spike)
        return 2
    mism = list_mismatch(names, SAMPLES)
    for m in mism:
        print("error: " + m)
    if mism:
        return 1
    total = same_smt = same_verdict = 0
    known = {"CI-1a": 0, "SD-LANG-21": 0, "L-gaps23": 0}
    bad = False
    py_z3 = None  # z3 version on the Python side: taken from the trace result if present, otherwise obtained once via a subprocess
    rs_z3 = None
    for n in names:
        r = json.loads(subprocess.run([a.spike, n], capture_output=True, text=True, check=True).stdout)
        p = json.loads(subprocess.run([sys.executable, os.path.join(ROOT, "tests/diff_py_adapter.py"), "trace",
                                       os.path.join(SAMPLES, n + ".pruv")], capture_output=True, text=True,
                                      check=True).stdout)
        if py_z3 is None:
            py_z3 = p.get("z3_version")
            if not py_z3:
                py_z3 = subprocess.run([sys.executable, "-c", "import z3; print(z3.get_full_version())"],
                                       capture_output=True, text=True, check=True).stdout.strip()
        rs_z3 = r.get("z3_version")
        # The full version string's tail (commit hash) may differ per build: only the numeric version (first token) must match.
        if (rs_z3 or "").split()[:1] != (py_z3 or "").split()[:1]:
            print("z3 version mismatch: py=%r rs=%r (sample %s)" % (py_z3, rs_z3, n))
            bad = True
        po = [o for o in p["obligations"] if not o.get("skipped")]
        ro = r["obligations"]
        s_smt = s_ver = 0
        for i in range(max(len(po), len(ro))):
            x = po[i] if i < len(po) else None
            y = ro[i] if i < len(ro) else None
            key = lambda o: (o["fn"], o["line"], o["col"], o["code"])
            if x is None or y is None or key(x) != key(y):
                print("  %s #%d key differs: py=%s rs=%s" % (n, i, x and key(x), y and key(y)))
                continue
            tx = [sd21(t["smt2"]) for t in x["attempts"]]; ty = [ci1a(t["smt2"]) for t in y["attempts"]]
            vx = [t["result"] for t in x["attempts"]]; vy = [t["result"] for t in y["attempts"]]
            known["CI-1a"] += any(t["smt2"].startswith(RS_HEAD) for t in y["attempts"])
            known["SD-LANG-21"] += any(sd21(t["smt2"]) != t["smt2"] for t in x["attempts"])
            c = classify(tx, vx, ty, vy)
            if c == "L-gaps23":
                known[c] += 1
                print("  %s #%d known difference L-gaps23: py %s rs %s" % (n, i, vx, vy))
                s_smt += 1; s_ver += 1
                continue
            s_smt += c == "same"; s_ver += vx == vy
            if c != "same":
                for u, v in zip(tx, ty):
                    if u != v:
                        print("  %s #%d SMT differs:" % (n, i))
                        print("".join(list(difflib.unified_diff(u.splitlines(1), v.splitlines(1), "py", "rs", n=0))[:20]))
                        break
        cnt = max(len(po), len(ro))
        print("%-20s obligations py=%d rs=%d  smt_same=%d verdict_same=%d" % (n, len(po), len(ro), s_smt, s_ver))
        total += cnt; same_smt += s_smt; same_verdict += s_ver
        bad |= not (len(po) == len(ro) == s_smt == s_ver)
    print("TOTAL obligations=%d smt_same=%d verdict_same=%d z3(rs)=%s z3(py)=%s" % (total, same_smt, same_verdict, rs_z3, py_z3))
    print("known differences (counted as same above): CI-1a head on %d obligations, SD-LANG-21 datatype names on %d, "
          "L-gaps23 lemma stage first on %d" % (known["CI-1a"], known["SD-LANG-21"], known["L-gaps23"]))
    return 1 if bad else 0


if __name__ == "__main__":
    sys.exit(main())
