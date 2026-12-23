"""Second-solver cross-check: re-solve a sample of the compiler's z3 queries with cvc5.

usage: python tests/cvc5_check.py [--only GROUP]... [--sample-prefix PATH] [--no-engineimport] [--compiler-path PATH]
                                  [--cvc5 PATH] [--fraction F] [--max N] [--seed S] [--timeout-ms MS] [--jobs N]
                                  [--sat] [--jobs-compare N] [--plant] [--work DIR]

Collect: the corpus of tests/pcache_check.py (tests/run_all.py --only GROUP --backend rust for each GROUP, default
must_reject and examples, plus the pkgs/engineimport bundle root) is compiled with PRUV_SMT_DUMP=DIR and
PRUV_SMT_DUMP_SAMPLE=K (--dump-sample, default 4), so the compiler writes the queries z3 checked for one obligation in K
(chosen by the obligation's text) as DIR/<hash>.<verdict>.smt2 (pruv-proof obligation.rs `dump_query`).

Sample: the z3 "unsat" queries (obligation proved), and with --sat also the "sat" ones (rejects), each ordered by
SHA-256(seed + hash); the first `fraction` of each list (at most --max) is kept, so the same corpus and seed give the
same sample. z3 "unknown" queries are not re-checked.

Re-check: the z3 set-option lines (:timeout, :rlimit, :random_seed) and comments are dropped, `(set-logic ALL)` is put
first, and cvc5 runs with --tlimit-per. Rows: agree; disagree (cvc5 decides the other way: on a z3 unsat this is a
possible z3 soundness bug); cvc5-unknown (unknown or the time limit); skipped(unsupported) (cvc5 rejects the text,
counted per error message), skipped(z3-lambda-array) (z3 reads a lambda term as an array) and skipped(printer-alias) (z3 named a shared subterm a!N while a!N is also declared, so
the text does not mean the checked query; see sys.rs `declares_printer_alias`).

--jobs-compare N (the parallel solver check): the corpus is compiled a second time with PRUV_JOBS=N (the first pass keeps
run_all's PRUV_JOBS=1), and every query both passes checked must get the same z3 verdict. A sat/unsat flip fails;
a flip to or from unknown is listed with its reason and counted, not failed (a wall-clock stop depends on load).
Canary: one real z3-sat query that cvc5 also answers sat is fed labelled unsat and must come back as a disagreement
(it is not counted as one unless --plant is given, to show the failure).

Failures: a disagreement; fewer than --min-agree (default 50%) of the sampled queries of a z3 verdict agreeing; a
missing or undetected canary; a run_all row or the engineimport compile failing with the dump on (the dump must not
change a verdict); a query with both z3 sat and unsat in one pass; with --jobs-compare, a sat/unsat flip or passes
that share no (or under 90% of their) queries."""
import argparse
import concurrent.futures
import hashlib
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys
import tempfile

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import compiler_driver as CD  # noqa: E402
import pcache_check as PC  # noqa: E402
import run_all as RA  # noqa: E402

Z3_ONLY_OPTION = re.compile(r"^\(set-option :(timeout|rlimit|random_seed) [^)]*\)$")
DECLARED_ALIAS = re.compile(r"^\((?:declare-fun|declare-const) \|?(a!\d+)[| ]")
LET_ALIAS = re.compile(r"\(\|?(a!\d+)\|? ")
ERROR = re.compile(r'\(error "(.*)"\)')


def collect(work, name, pruv_jobs, args, failures):
    """compile the corpus with PRUV_SMT_DUMP; returns {hash: {verdict: path}}. A run_all row that fails (its verdict
    differs from the expected one, or the compile hit run_all's time limit) or a failed engineimport compile is a
    failure: the dump must not change a verdict and must not drop programs from the corpus."""
    dump = work / ("dump_" + name)
    shutil.rmtree(dump, ignore_errors=True)
    dump.mkdir(parents=True)
    saved = {k: os.environ.get(k) for k in ("PRUV_SMT_DUMP", "PRUV_SMT_DUMP_SAMPLE", "PRUV_JOBS")}
    os.environ["PRUV_SMT_DUMP"] = str(dump)
    os.environ["PRUV_SMT_DUMP_SAMPLE"] = str(args.dump_sample)
    os.environ["PRUV_JOBS"] = str(pruv_jobs)
    try:
        for g in args.only or ["must_reject", "examples"]:
            for row in sorted(PC.run_group(g, None, work / ("%s.%s.jsonl" % (name, g)), args)):
                failures.append("ROW %s failed in the %s pass" % (row, name))
        if not args.no_engineimport:
            # run_all's 300 s limit is for a plain compile; rendering the kept queries makes this one slower
            r = RA.DRIVER.run(RA.DRIVER.argv(str(PC.ENGINEIMPORT / "root.pruv"), str(work / "engineimport.rs"),
                                             PC.engineimport_flags(), "rust"), timeout=3600)
            if r.timed_out or r.returncode != 0:
                failures.append("engineimport compile failed in the %s pass (%s)" % (name, r.kind))
    finally:
        for k, v in saved.items():
            if v is None:
                os.environ.pop(k, None)
            else:
                os.environ[k] = v
    out = {}
    for f in dump.glob("*.smt2"):
        h, verdict, _ = f.name.split(".")
        out.setdefault(h, {})[verdict] = f
    # z3 answering sat and unsat on the same text within one pass is a contradiction whatever cvc5 says
    for h in sorted(h for h, vs in out.items() if {"sat", "unsat"} <= set(vs)):
        failures.append("Z3 SAT AND UNSAT %s in the %s pass" % (h, name))
    mixed = sum(1 for vs in out.values() if len(vs) > 1)
    print("%s (PRUV_JOBS=%s): %d queries, %d with more than one z3 verdict (not sampled)" % (
        name, pruv_jobs, len(out), mixed), flush=True)
    return out


def sample(queries, verdict, args):
    pool = [h for h, vs in queries.items() if set(vs) == {verdict}]
    pool.sort(key=lambda h: hashlib.sha256(("%s:%s" % (args.seed, h)).encode()).hexdigest())
    n = min(args.max, max(1, round(len(pool) * args.fraction))) if pool else 0
    return [(h, verdict, queries[h][verdict]) for h in pool[:n]]


def cvc5_text(path):
    """(text for cvc5, None) or (None, skip reason)"""
    lines = []
    declared = set()
    for line in path.read_text().splitlines():
        if line.startswith(";") or Z3_ONLY_OPTION.match(line):
            continue
        m = DECLARED_ALIAS.match(line.lstrip())
        if m:
            declared.add(m.group(1))
        lines.append(line)
    body = "\n".join(lines)
    # z3 lets a lambda stand for an array (`select` on a lambda term); cvc5 has no such reading
    if "(lambda " in body:
        return None, "z3-lambda-array"
    # z3's printer binds shared subterms as `(let ((a!N ...` without looking at the declared names
    if declared and any(m.group(1) in declared for m in LET_ALIAS.finditer(body)):
        return None, "printer-alias"
    return "(set-logic ALL)\n" + body + "\n", None


def run_cvc5(item, args):
    h, z3_verdict, path = item
    text, skip = cvc5_text(path)
    if skip:
        return h, z3_verdict, "skipped(%s)" % skip, skip
    try:
        p = subprocess.run([args.cvc5, "--lang", "smt2", "--arrays-exp", "--tlimit-per=%d" % args.timeout_ms, "-"], input=text,
                           capture_output=True, text=True, timeout=args.timeout_ms / 1000 + 60)
    except subprocess.TimeoutExpired:
        return h, z3_verdict, "cvc5-unknown", "process timeout"
    out = [line.strip() for line in p.stdout.splitlines() if line.strip()]
    err = ERROR.search(p.stdout + p.stderr)
    if err:
        # the parser's message without its position, so one kind of unsupported text is one count
        return h, z3_verdict, "skipped(unsupported)", re.sub(r"\d+", "N", err.group(1))[:120]
    got = out[-1] if out else ""
    if got not in ("sat", "unsat", "unknown"):
        return h, z3_verdict, "skipped(unsupported)", "no answer (exit %d): %s" % (p.returncode, (p.stderr or "")[-120:])
    if got == "unknown":
        return h, z3_verdict, "cvc5-unknown", ""
    return h, z3_verdict, "agree" if got == z3_verdict else "disagree", got


def disagreements(rows):
    return ["DISAGREE %s: z3 %s, cvc5 %s" % (h, v, detail) for h, v, kind, detail in rows if kind == "disagree"]


def jobs_compare(a, b):
    """[(hash, verdicts in a, verdicts in b)] for queries whose z3 verdicts differ between the passes"""
    flips = []
    for h in sorted(set(a) & set(b)):
        va, vb = set(a[h]), set(b[h])
        if va != vb:
            flips.append((h, sorted(va), sorted(vb)))
    return flips


def reason(paths):
    for p in paths:
        for line in p.read_text().splitlines()[:2]:
            if line.startswith("; pruv-reason: "):
                return line[len("; pruv-reason: "):]
    return ""


def main():
    p = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    p.add_argument("--only", action="append", help="run_all group (repeatable; default must_reject and examples)")
    p.add_argument("--sample-prefix")
    p.add_argument("--no-engineimport", action="store_true")
    p.add_argument("--compiler-path")
    p.add_argument("--cvc5", default=os.environ.get("CVC5", "cvc5"))
    p.add_argument("--dump-sample", type=int, default=4, metavar="K",
                   help="the compiler writes one obligation in K (PRUV_SMT_DUMP_SAMPLE)")
    p.add_argument("--fraction", type=float, default=0.25)
    p.add_argument("--max", type=int, default=3000)
    p.add_argument("--seed", default="cvc1")
    p.add_argument("--timeout-ms", type=int, default=10000)
    p.add_argument("--min-agree", type=float, default=0.5, help="least agreeing share of each sampled verdict")
    p.add_argument("--jobs", type=int, default=os.cpu_count() or 2)
    p.add_argument("--sat", action="store_true", help="also re-check a sample of the z3 sat queries")
    p.add_argument("--jobs-compare", type=int, metavar="N", help="compile again with PRUV_JOBS=N and compare verdicts")
    p.add_argument("--plant", action="store_true", help="count the canary's disagreement as a failure (must fail)")
    p.add_argument("--work", type=Path, help="keep the dumps here (default: a removed temp dir)")
    args = p.parse_args()
    RA.DRIVER = CD.make_driver("rs", args.compiler_path)
    work = args.work or Path(tempfile.mkdtemp(prefix="cvc5_check_"))
    work.mkdir(parents=True, exist_ok=True)
    failures = []
    try:
        queries = collect(work, "serial", 1, args, failures)
        items = sample(queries, "unsat", args) + (sample(queries, "sat", args) if args.sat else [])
        # canary: the first z3-sat query (seeded order) cvc5 also answers sat, relabelled unsat; the check must report
        # it as a disagreement, or a disagreement would not be seen either
        sat = sample(queries, "sat", argparse.Namespace(seed="canary", fraction=1, max=50))
        canary = next((it for it in sat if run_cvc5(it, args)[2] == "agree"), None)
        with concurrent.futures.ThreadPoolExecutor(max_workers=max(1, args.jobs)) as pool:
            rows = list(pool.map(lambda it: run_cvc5(it, args), items))
        if canary is None:
            failures.append("canary: no z3-sat query that cvc5 also answers sat")
        else:
            row = run_cvc5((canary[0], "unsat", canary[2]), args)
            print("canary %s (z3 sat) labelled unsat: %s" % (canary[0], row[2]))
            found = disagreements([row])
            if not found:
                failures.append("canary not reported as a disagreement: %s" % row[2])
            elif args.plant:
                failures.extend(found)
        kinds = ("agree", "disagree", "cvc5-unknown", "skipped(unsupported)", "skipped(printer-alias)",
                 "skipped(z3-lambda-array)")
        print("%-8s %6s " % ("z3", "total") + " ".join("%22s" % k for k in kinds))
        for v in ("unsat", "sat"):
            mine = [r for r in rows if r[1] == v]
            if mine:
                print("%-8s %6d " % (v, len(mine)) + " ".join("%22d" % sum(r[2] == k for r in mine) for k in kinds))
        notes = {}
        failures.extend(disagreements(rows))
        for h, v, kind, detail in rows:
            if kind.startswith("skipped") or (kind == "cvc5-unknown" and detail):
                notes[(kind, detail)] = notes.get((kind, detail), 0) + 1
        for (kind, detail), n in sorted(notes.items(), key=lambda kv: -kv[1]):
            print("  %s x%d: %s" % (kind, n, detail))
        # each sampled z3 verdict must be mostly re-checked, so skips and unknowns cannot hide a vacuous pass
        for v in ("unsat", "sat") if args.sat else ("unsat",):
            mine = [r for r in rows if r[1] == v]
            agreed = sum(r[2] == "agree" for r in mine)
            if not mine or agreed < args.min_agree * len(mine):
                failures.append("only %d of %d sampled z3-%s queries agreed (need %.0f%%)" % (
                    agreed, len(mine), v, 100 * args.min_agree))
        if args.jobs_compare:
            parallel = collect(work, "parallel", args.jobs_compare, args, failures)
            flips = jobs_compare(queries, parallel)
            both = len(set(queries) & set(parallel))
            only = len(set(queries) ^ set(parallel))
            # the same corpus must give (almost) the same queries; otherwise the comparison compares nothing
            if not both or only > 0.1 * (both + only):
                failures.append("jobs compare: %d queries in both passes, %d only in one" % (both, only))
            hard = 0
            for h, va, vb in flips:
                decided = {"sat", "unsat"}
                if decided <= set(va) | set(vb):
                    hard += 1
                    failures.append("Z3 FLIP %s: PRUV_JOBS=1 %s, PRUV_JOBS=%d %s" % (h, va, args.jobs_compare, vb))
                else:
                    print("  z3 unknown flip %s: PRUV_JOBS=1 %s, PRUV_JOBS=%d %s; %s" % (
                        h, va, args.jobs_compare, vb, reason(list(queries[h].values()) + list(parallel[h].values()))))
            print("z3 jobs 1 vs %d: %d queries in both, %d only in one, %d flips (%d sat/unsat)" % (
                args.jobs_compare, both, only, len(flips), hard))
    finally:
        if not args.work:
            shutil.rmtree(work, ignore_errors=True)
    for f in failures:
        print(f)
    print("cvc5: %d queries re-checked, %d failures" % (len(rows), len(failures)))
    return 1 if failures else 0


if __name__ == "__main__":
    sys.exit(main())
