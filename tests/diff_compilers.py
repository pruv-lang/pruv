#!/usr/bin/env python3
"""Golden check of the Rust compiler (b = pruvc-rs) over the whole input set (docs/M3_C4_SPEC.md section 5).

Default mode = golden: only the Rust compiler runs (one new process per input and backend, at most --jobs at once) and its
result is compared with tests/golden/diff_compilers.txt (tests/golden.py; one file for all backends, the backend is in the key).
Neither pruvc/ nor z3 is imported or run. Key: "<group>|<case name>|<backend>" (case name = repo-relative, e.g.
"examples/foo.pruv [no-verify]"; "@<kind>" is appended if --b is not rs). The hashed normalized text is: exit code, the stdout
JSON lines (counterexample VALUES removed, only their presence kept; work directory, input
path and compiler name normalized), and the generated files (name + sha256 of the bytes, sorted). stderr and elapsed times are
not part of it. A b crash (exit other than 0, 1, 2) or timeout is a failure and is not recorded. --input names are
"input/<path relative to the repo root>" (+ " [flags]"); a duplicate key fails before any case runs (also with --update-golden). A golden mismatch
is class golden_mismatch and the case is saved (replayable: --replay also works for golden-mode cases).

    python tests/diff_compilers.py [--b-path P] (default pruvc-rs/target/release/pruvc, .exe on Windows) [--backend rust|llvm|both]
        [--b rs] [--input FILE ...] [--flag F ...] [--only must_reject|examples|runtime|bench|g4|g4b|g5] [--jobs N]
        [--timeout 300] [--save-dir DIR] [--golden PATH] [--update-golden [--prune-golden]]
    python tests/diff_compilers.py --update-golden    # after an intended change: rewrites the golden, prints every CHANGED/NEW key
    python tests/diff_compilers.py --vs-py [--a py|rs] [--a-path P]   # old py-vs-rs comparison (below)
    python tests/diff_compilers.py --vs-py --update-golden            # capture: run both, write the golden from Rust, report a/b disagreements
    python tests/diff_compilers.py --replay CASE_DIR                  # replay a saved failing case (golden-mode or --vs-py)

--vs-py uses the FROZEN Python compiler (bundle PF) as reference and is NOT run by CI; the rest of this docstring describes it.
Plain --vs-py does not read or write the golden. --a/--a-path are ignored without --vs-py.

--vs-py runs both compilers on the same input, flags and backend, each in a new process per input (a, then b, in order within one worker ->
the number of concurrent processes is at most --jobs (default os.cpu_count())), and compares them.
Default inputs: tests/must_reject/*.pruv, examples/*.pruv (default/no-verify/trust-callers),
tests/runtime/*.pruv (flags_matrix, flags and contract_budget from the .json), bench/solutions/pruv_agg/*.pruv,
and --input FILE (repeatable; set flags with --flag).
G4 (group g4; A3: on both backends, rust and llvm): the project roots of tests/g4/fixtures.json (frontend, reject, proof and
runtime with the flags/budget/externs of each spec.json) plus examples/g4_*/root.pruv in the three example modes. Only the root
is the input; the compilers read the declared module files themselves.

G4b (group g4b): the manifest workspaces tests/g4b/projects/<name>/ (tests/g4b/projects.py), each with `--manifest <app/pruv.json>`
in default and --no-verify mode, on the selected backends. The saved case copies the whole workspace (workspace/) and the
manifest argument is a placeholder (@MANIFEST@) in argv.json, so --replay runs against the copied workspace.

G5 (group g5; A0): the frontend roots of tests/g5/fixtures.json (default and --no-verify) plus the g5_host_entry rejection project.
The flat tests/must_reject/g5_*.pruv rejections are part of group must_reject.
G5 (A1): the proof roots of tests/g5/fixtures.json (default, and --infer where "infer": true) and the --infer rows of the
"proof_reject" entries marked "infer"; the tests/must_reject/g5p_*.pruv default rows are part of group must_reject.

Comparison: exit code / stdout JSON lines (count and order; stage, line, col and code must match exactly, and message and fix are compared too,
normalizing only the work directory, input path and compiler executable name) / bytes of the generated files (.rs, .ll, bindings).
Cases that match only after CRLF->LF are counted as same but tallied separately.

Classification: same / diff / a_crash / b_crash / a_timeout / b_timeout / not_implemented
  crash  = exit code other than 0, 1, 2 (3 internal error, signal, 101 panic, etc.) or failure to start
  not_implemented = b exits 2 with a 'not implemented' / unknown-option style message and a does not exit 2 (not a pass)
  not_implemented verdict: looked for with NI_RE (word boundaries) in b's stderr (not stdout).
  The stdout JSON 'counterexample' is left out of the exact comparison and only its presence on both sides is compared. If the values differ, only a 'cex_differs'
  mark is left and it is not counted as diff (section 5: counterexample numbers need not be byte-identical).
Exit codes: 0 all pass / 1 diff, crash, timeout or input error present / 2 --replay case folder error /
  3 at least one not_implemented and no diff, crash or timeout (not a pass; prints 'N not implemented, not a pass').
  With --allow-unimplemented, 0 instead of 3 (the printed wording is unchanged).
"""
import argparse
import concurrent.futures as cf
import datetime
import glob
import hashlib
import json
import os
import re
import shutil
import sys
import tempfile
import threading

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(HERE)
sys.path.insert(0, HERE)
import compiler_driver as CD  # noqa: E402
import golden  # noqa: E402   (no pruvc / z3 import anywhere: the compilers are only run as processes)

CLASSES = ["same", "diff", "a_crash", "b_crash", "a_timeout", "b_timeout", "not_implemented", "golden_mismatch"]
FAILING = ("diff", "a_crash", "b_crash", "a_timeout", "b_timeout", "golden_mismatch")
REQUIRED_KEYS = ("stage", "line", "col", "code")
COMPARED_TEXT_KEYS = ("message", "fix")
# NOTE: the Korean alternative below is intentionally kept: NI_RE is matched against the compiler's stderr.
NI_RE = re.compile(r"\b(?:not (?:yet )?(?:implemented|supported)|unimplemented|미구현|unrecognized (?:arguments?|option)"
                   r"|unknown (?:option|argument|flag)|unexpected argument|no such (?:option|flag))\b", re.I)
CEX_KEY = "counterexample"  # design section 5: counterexample numbers need not be byte-identical -> only presence on both sides is compared
EXAMPLE_MODES = [("default", []), ("no-verify", ["--no-verify"]), ("trust-callers", ["--trust-callers"])]
SRC_T, OUT_T, BIND_T = "@SRC@", "@OUT@", "@BIND@"
MAN_T = "@MANIFEST@"   # G4b: placeholder of the --manifest argument (filled from spec["manifest"])


# ---------------------------------------------------------------- input list

def skip_llvm_modes(spec, labels):
    """"compilers_skip_llvm": a known LLVM gap, decided per mode (HW2-2): {"<mode label>": "<reason, queued work>"},
    where the label is the case-name suffix ("[default]", "[--no-verify]", ...; "" for a spec without flags_matrix).
    Those modes run on rust only; every other mode still runs on llvm. -> (set of labels, error text or None).
    A whole-input value (true, a string) or a label that is not one of this input's modes is an input error."""
    if "compilers_skip_llvm" not in spec:
        return set(), None
    v = spec["compilers_skip_llvm"]
    if not isinstance(v, dict) or not all(isinstance(r, str) and r for r in v.values()):
        return set(), "compilers_skip_llvm must map mode labels to reasons (per mode, not the whole input): %r" % (v,)
    bad = sorted(k for k in v if k not in labels)
    if bad:
        return set(), "compilers_skip_llvm names modes this input does not have: %s (modes: %s)" % (bad, labels)
    return set(v), None


def self_test():
    """A whole-input skip, and a skip naming a mode the input lacks, must be input errors; one mode skips only itself."""
    labels = ["[default]", "[--no-verify]"]
    got = (skip_llvm_modes({"compilers_skip_llvm": True}, labels)[1] is not None,
           skip_llvm_modes({"compilers_skip_llvm": {"[--infer]": "r"}}, labels)[1] is not None,
           skip_llvm_modes({"compilers_skip_llvm": {"[default]": "r"}}, labels) == ({"[default]"}, None),
           skip_llvm_modes({}, labels) == (set(), None),
           skip_llvm_modes({"compilers_skip_llvm": None}, labels)[1] is not None,
           skip_llvm_modes({"compilers_skip_llvm": {}}, labels) == (set(), None))
    ok = all(got)
    print("diff_compilers self-test: %s (whole input, unknown mode, one mode, none, null, empty map -> %s)" % ("PASS" if ok else "FAIL", got))
    return 0 if ok else 1


def build_cases(args):
    """[{name, src (absolute path), flags}] (backend is multiplied in later). Input errors come back as (cases, errors)."""
    cases, errors = [], []
    only = args.only

    def want(group):
        return only in (None, group)

    if want("must_reject"):
        for f in sorted(glob.glob(os.path.join(ROOT, "tests/must_reject/*.pruv"))):
            cases.append({"name": "must_reject/" + os.path.basename(f), "src": f, "flags": []})
    if want("examples"):
        for f in sorted(glob.glob(os.path.join(ROOT, "examples/*.pruv"))):
            for mode, flags in EXAMPLE_MODES:
                cases.append({"name": "examples/%s [%s]" % (os.path.basename(f), mode), "src": f, "flags": list(flags)})
    if want("runtime"):
        for j in sorted(glob.glob(os.path.join(ROOT, "tests/runtime/*.json"))):
            t = os.path.splitext(os.path.basename(j))[0]
            try:
                with open(j) as fh:
                    spec = json.load(fh)
                src = os.path.join(os.path.dirname(j), t + ".pruv")
                if not os.path.exists(src):
                    raise FileNotFoundError(src)
                budget = spec.get("contract_budget")
                extra = ["--contract-budget", str(budget)] if budget is not None else []
                matrix = spec.get("flags_matrix")
                rows = ([(list(fl), "[%s]" % (" ".join(fl) or "default")) for fl in matrix]
                        if matrix else [(list(spec.get("flags", [])), "")])
            except Exception as e:
                errors.append("runtime/%s: %r" % (t, e))
                continue
            skip, err = skip_llvm_modes(spec, [label for _, label in rows])
            if err:
                errors.append("runtime/%s: %s" % (t, err))
                continue
            for flags, label in rows:
                c = {"name": "runtime/" + t + (" " + label if label else ""), "src": src, "flags": flags + extra}
                if label in skip:
                    c["only_backend"] = "rust"
                cases.append(c)
    if want("bench"):
        for f in sorted(glob.glob(os.path.join(ROOT, "bench/solutions/pruv_agg/*.pruv"))):
            cases.append({"name": "bench/pruv_agg/" + os.path.basename(f), "src": f, "flags": []})
    if want("g4"):
        # G4 A0: project roots from tests/g4/fixtures.json (frontend and rejection projects; companion modules are not
        # inputs). "project": the saved case copies the whole tree (relative tree and root basename preserved).
        import importlib
        P = importlib.import_module("g4.projects")
        for e in P.all_entries():
            if e["group"] in ("frontend", "reject", "proof"):   # G4 A1: proof projects (verify, then code generation)
                cases.append({"name": "g4/" + e["name"], "src": os.path.join(ROOT, *e["root"].split("/")),
                              "flags": [], "project": True})
            elif e["group"] == "runtime":                        # G4 A2: flags / budget / externs of spec.json
                src = os.path.join(ROOT, *e["root"].split("/"))
                try:
                    with open(os.path.join(os.path.dirname(src), "spec.json")) as fh:
                        spec = json.load(fh)
                    budget = spec.get("contract_budget")
                    extra = ["--contract-budget", str(budget)] if budget is not None else []
                    for xn, xs in sorted((spec.get("rust_externs") or {}).items()):   # the crate name is what counts
                        extra += ["--rust-extern", "%s=%s" % (xn, xs)]
                    matrix = spec.get("flags_matrix")
                    rows = ([(list(fl), "[%s]" % (" ".join(fl) or "default")) for fl in matrix]
                            if matrix else [(list(spec.get("flags", [])), "")])
                except Exception as ex:
                    errors.append("g4/%s: %r" % (e["name"], ex))
                    continue
                for flags, label in rows:
                    cases.append({"name": "g4/" + e["name"] + (" " + label if label else ""), "src": src,
                                  "flags": flags + extra, "project": True})
        for root in P.example_roots():                           # G4 A2: project examples, the usual three modes
            for mode, flags in EXAMPLE_MODES:
                cases.append({"name": "g4/%s [%s]" % (root.split("/")[1], mode), "src": os.path.join(ROOT, *root.split("/")),
                              "flags": list(flags), "project": True})
    if want("g4b"):
        # G4b: manifest workspaces; "workspace" is the whole tree a saved case copies (the manifest is app/pruv.json)
        import importlib
        PB = importlib.import_module("g4b.projects")
        for pname, manifest, root in PB.all_projects():
            for mode, flags in (("default", []), ("no-verify", ["--no-verify"])):
                cases.append({"name": "g4b/%s [%s]" % (pname, mode), "src": root, "flags": list(flags) + ["--manifest", MAN_T],
                              "manifest": manifest, "workspace": os.path.dirname(os.path.dirname(manifest))})
    if want("g5"):
        # G5 A0: frontend roots and the rejection project of tests/g5/fixtures.json (flat tests/must_reject/g5_*.pruv are
        # in the must_reject group); until the Rust port, the Rust compiler is expected to differ on these inputs
        import importlib
        P = importlib.import_module("g4.projects")
        for e in P.g5_entries("frontend") + [x for x in P.g5_entries("reject") if x.get("project")]:
            for mode, flags in (("default", []), ("no-verify", ["--no-verify"])):
                cases.append({"name": "g5/%s [%s]" % (e["name"], mode), "src": os.path.join(ROOT, *e["root"].split("/")),
                              "flags": list(flags), "project": bool(e.get("project"))})
        # G5 A1: the proof roots (default, plus --infer where the entry says so) and the --infer rows of the verification
        # rejections marked "infer"; the flat tests/must_reject/g5p_*.pruv default rows are in the must_reject group
        for e in P.g5_entries("proof"):
            for mode, flags in [("default", [])] + ([("infer", ["--infer"])] if e.get("infer") else []):
                cases.append({"name": "g5/%s [%s]" % (e["name"], mode), "src": os.path.join(ROOT, *e["root"].split("/")),
                              "flags": list(flags), "project": bool(e.get("project"))})
        for e in P.g5_entries("proof_reject"):
            if e.get("infer"):
                cases.append({"name": "g5/%s [infer]" % e["name"], "src": os.path.join(ROOT, *e["root"].split("/")),
                              "flags": ["--infer"], "project": False})
        # G5 A2: runtime project roots (the flat tests/runtime/g5_r*.pruv and examples/g5_*.pruv are picked up by the
        # runtime / examples globs); flags / budget of spec.json like the G4 runtime projects
        for e in P.g5_entries("runtime"):
            src = os.path.join(ROOT, *e["root"].split("/"))
            try:
                with open(os.path.join(os.path.dirname(src), "spec.json")) as fh:
                    spec = json.load(fh)
                budget = spec.get("contract_budget")
                extra = ["--contract-budget", str(budget)] if budget is not None else []
                matrix = spec.get("flags_matrix")
                rows = ([(list(fl), "[%s]" % (" ".join(fl) or "default")) for fl in matrix]
                        if matrix else [(list(spec.get("flags", [])), "")])
            except Exception as ex:
                errors.append("g5/%s: %r" % (e["name"], ex))
                continue
            for flags, label in rows:
                cases.append({"name": "g5/" + e["name"] + (" " + label if label else ""), "src": src,
                              "flags": flags + extra, "project": True})
    for f in args.input or []:
        if not os.path.isfile(f):
            errors.append("--input: no such file: %s" % f)
            continue
        ap_ = os.path.abspath(f)
        try:   # repo-relative also outside the repo (../x.pruv), so the key does not depend on the checkout location
            rel = os.path.relpath(ap_, ROOT)
        except ValueError:   # another drive on Windows: no relative path exists
            rel = ap_
        name = "input/" + rel.replace(os.sep, "/")
        if args.flag:
            name += " [" + " ".join(args.flag) + "]"
        # a source that declares a module needs its sibling files: save/replay it as a project (whole directory copied)
        try:
            with open(ap_, encoding="utf-8", errors="replace") as fh:
                has_mod = re.search(r"^\s*(pub\s+)?mod\s+\w+\s*;", fh.read(), re.M) is not None
        except OSError:
            has_mod = False
        cases.append({"name": name, "src": ap_, "flags": list(args.flag or []), "project": has_mod})
    return cases, errors


# ---------------------------------------------------------------- normalization and comparison

def norm_replacements(workdir, src, prefix, manifest=None):
    """Normalize only the work directory, the input path (and a G4b manifest path) and the compiler executable name/path."""
    reps = []
    paths = [(workdir, "<WORK>"), (src, "<SRC>")]
    if manifest:
        paths.append((manifest, "<MANIFEST>"))
    for p, tag in paths:
        for v in {p, os.path.realpath(p)}:
            reps.append((v, tag))
    for tok in prefix:
        if os.sep in tok or tok.endswith((".py", ".exe")):
            for v in {tok, os.path.realpath(tok)}:
                reps.append((v, "<COMPILER>"))
    reps.sort(key=lambda r: -len(r[0]))
    reps = [r for r in reps if r[0]]
    if prefix and os.path.basename(prefix[-1]):
        # pruvc.py / binary name: replace only on word boundaries (so strings inside other words are untouched). Applied after the path replacements.
        reps.append((re.compile(r"\b" + re.escape(os.path.basename(prefix[-1])) + r"\b"), "<COMPILER>"))
    return reps


def norm_text(s, reps):
    for old, new in reps:
        s = old.sub(new, s) if isinstance(old, re.Pattern) else s.replace(old, new)
    return s


def parse_stdout(text, reps):
    items = []
    for ln in text.splitlines():
        ln = ln.strip()
        if not ln:
            continue
        try:
            d = json.loads(ln)
        except ValueError:
            d = None
        items.append(d if isinstance(d, dict) else norm_text(ln, reps))
    return items


def _norm_val(v, reps):
    return norm_text(v, reps) if isinstance(v, str) else v


def compare_stdout(ta, tb, reps_a, reps_b, cex_differs=None):
    """-> list of differences. 'counterexample' is compared only for presence on both sides; if the values differ, only a mark is left in cex_differs (a list)."""
    ia, ib = parse_stdout(ta, reps_a), parse_stdout(tb, reps_b)
    out = []
    if len(ia) != len(ib):
        out.append("stdout line count %d vs %d" % (len(ia), len(ib)))
    for i, (x, y) in enumerate(zip(ia, ib)):
        if isinstance(x, dict) and isinstance(y, dict):
            for k in sorted(set(x) | set(y)):
                vx, vy = x.get(k, "<absent>"), y.get(k, "<absent>")
                if k == CEX_KEY:
                    if (k in x) != (k in y):
                        out.append("stdout[%d].%s (other): %s vs %s" % (i, k, _short(vx), _short(vy)))
                    elif vx != vy and cex_differs is not None:
                        cex_differs.append(i)
                    continue
                if k not in REQUIRED_KEYS:
                    vx = _norm_val(vx, reps_a)
                    vy = _norm_val(vy, reps_b)
                if vx != vy:
                    kind = "required" if k in REQUIRED_KEYS else ("text" if k in COMPARED_TEXT_KEYS else "other")
                    out.append("stdout[%d].%s (%s): %s vs %s" % (i, k, kind, _short(vx), _short(vy)))
        elif x != y:
            out.append("stdout[%d]: %s vs %s" % (i, _short(x), _short(y)))
    return out


def _short(v, n=120):
    s = v if isinstance(v, str) else json.dumps(v, ensure_ascii=False, sort_keys=True)
    return repr(s if len(s) <= n else s[:n - 3] + "...")


def read_bytes(p):
    try:
        with open(p, "rb") as fh:
            return fh.read()
    except OSError:
        return None


def first_diff(x, y):
    la = x.decode("utf-8", "replace").splitlines()
    lb = y.decode("utf-8", "replace").splitlines()
    for i in range(max(len(la), len(lb))):
        a = la[i] if i < len(la) else "<eof>"
        b = lb[i] if i < len(lb) else "<eof>"
        if a != b:
            return "line %d: %s vs %s" % (i + 1, _short(a, 80), _short(b, 80))
    return "bytes differ (same lines)"


def compare_files(names, dir_a, dir_b):
    """-> (details, crlf_only). File present/absent, byte equality. crlf_only if equal only after CRLF->LF."""
    details, crlf = [], False
    for n in names:
        x, y = read_bytes(os.path.join(dir_a, n)), read_bytes(os.path.join(dir_b, n))
        if x is None and y is None:
            continue
        if x is None or y is None:
            details.append("file %s: only written by %s" % (n, "b" if x is None else "a"))
        elif x != y:
            if x.replace(b"\r\n", b"\n") == y.replace(b"\r\n", b"\n"):
                crlf = True
            else:
                details.append("file %s differs (%d vs %d bytes), %s" % (n, len(x), len(y), first_diff(x, y)))
    return details, crlf


def classify(ra, rb, details):
    """Results of a and b plus the comparison details -> classification."""
    if ra.timed_out:
        return "a_timeout"
    if ra.kind == "crash":
        return "a_crash"
    if rb.timed_out:
        return "b_timeout"
    if rb.returncode == 2 and ra.returncode != 2 and NI_RE.search(rb.stderr):
        return "not_implemented"
    if rb.kind == "crash":
        return "b_crash"
    return "diff" if details else "same"


# ---------------------------------------------------------------- running one case

def out_names(backend):
    return ("out.ll", "bind.rs") if backend == "llvm" else ("out.rs",)


def template_argv(drv, backend, flags):
    """argv template containing the @SRC@/@OUT@/@BIND@ placeholders (for saving and replay)."""
    extra = ["--rust-bindings", BIND_T] if backend == "llvm" else []
    # Compare the same text on every host. Rustc coerces two-word C returns
    # differently on Apple arm64, SysV x64 and Windows x64.
    if backend == "llvm" and drv.kind == "rs" and "--target" not in flags:
        extra += ["--target", "x86_64-unknown-linux-gnu"]
    return drv.argv(SRC_T, OUT_T, extra + list(flags), backend)


def fill(tmpl, src, out, bind, manifest=None):
    m = {SRC_T: src, OUT_T: out, BIND_T: bind}
    if manifest is not None:
        m[MAN_T] = manifest
    return [m.get(t, t) for t in tmpl]


def run_side(spec, side, tmpl, work, timeout):
    """Run one compiler (side "a" or "b") on one case in work/<side>. -> side dict (argv, res, dir, reps)."""
    backend = spec["backend"]
    d = os.path.join(work, side)
    os.makedirs(d, exist_ok=True)
    out = os.path.join(d, "out.ll" if backend == "llvm" else "out.rs")
    bind = os.path.join(d, "bind.rs")
    argv = fill(tmpl, spec["src"], out, bind, spec.get("manifest"))
    prefix = tmpl[:tmpl.index(SRC_T)]
    res = CD.run_argv(argv, timeout=timeout)
    return {"argv": argv, "res": res, "dir": d,
            "reps": norm_replacements(d, spec["src"], prefix, spec.get("manifest"))}


def _scrub(v, reps):
    """JSON value -> value for the golden text: counterexample values reduced to presence,
    strings normalized (work directory, input path, compiler name)."""
    if isinstance(v, dict):
        out = {}
        for k, x in v.items():
            if k == CEX_KEY:
                out[k] = "<present>"
            else:
                out[k] = _scrub(x, reps)
        return out
    if isinstance(v, list):
        return [_scrub(x, reps) for x in v]
    return norm_text(v, reps) if isinstance(v, str) else v


def golden_text(side, names):
    """Normalized text of one compiler run for the golden digest: exit code, stdout JSON lines (counterexample values
    removed), generated files (name + sha256 of the bytes, sorted). stderr and elapsed time are not part of it."""
    res, reps = side["res"], side["reps"]
    lines = ["exit %d" % res.returncode]
    for item in parse_stdout(res.stdout, reps):
        if isinstance(item, dict):
            lines.append("stdout " + json.dumps(_scrub(item, reps), sort_keys=True, ensure_ascii=False))
        else:
            lines.append("stdout-text " + item)
    for n in sorted(names):
        data = read_bytes(os.path.join(side["dir"], n))
        if data is not None:
            lines.append("file %s %s" % (n, hashlib.sha256(data).hexdigest()))
    return "\n".join(lines) + "\n"


def golden_summary(res, names, side):
    n_files = sum(1 for n in names if os.path.exists(os.path.join(side["dir"], n)))
    return "exit %d, %d file%s" % (res.returncode, n_files, "" if n_files == 1 else "s")


def run_golden(spec, tmpl_b, work, timeout):
    """Golden mode: run only b. -> outcome dict (cls same / b_crash / b_timeout) with the golden text and summary."""
    names = out_names(spec["backend"])
    side = run_side(spec, "b", tmpl_b, work, timeout)
    rb = side["res"]
    if rb.timed_out:
        cls = "b_timeout"
    elif rb.returncode == 2 and NI_RE.search(rb.stderr):
        cls = "not_implemented"
    elif rb.kind == "crash":
        cls = "b_crash"
    else:
        cls = "same"
    details = []
    if cls == "not_implemented":
        details = ["b: " + (rb.stderr or rb.stdout).strip()[:200]]
    elif cls != "same":
        details = ["b: exit %s%s %s" % (rb.returncode, " (timeout)" if rb.timed_out else "",
                                        (rb.stderr or rb.stdout).strip()[-200:])]
    return {"cls": cls, "details": details, "crlf_only": False, "sides": {"b": side}, "names": names,
            "cex_differs": False, "gtext": golden_text(side, names), "gsummary": golden_summary(rb, names, side)}


def run_pair(spec, tmpl_a, tmpl_b, work, timeout):
    """Run and compare one case, a then b (--vs-py). -> outcome dict (including the result objects and work directories)."""
    backend = spec["backend"]
    names = out_names(backend)
    sides = {}
    for side, tmpl in (("a", tmpl_a), ("b", tmpl_b)):
        sides[side] = run_side(spec, side, tmpl, work, timeout)
    ra, rb = sides["a"]["res"], sides["b"]["res"]
    details = []
    if ra.returncode != rb.returncode:
        details.append("exit code %d vs %d" % (ra.returncode, rb.returncode))
    cex = []
    details += compare_stdout(ra.stdout, rb.stdout, sides["a"]["reps"], sides["b"]["reps"], cex)
    fdet, crlf = compare_files(names, sides["a"]["dir"], sides["b"]["dir"])
    details += fdet
    cls = classify(ra, rb, details)
    if cls == "not_implemented":
        details = details or ["b: " + (rb.stderr or rb.stdout).strip()[:200]]
    elif cls.endswith(("crash", "timeout")):
        bad = ra if cls.startswith("a_") else rb
        details = ["%s: exit %s%s %s" % (cls[0], bad.returncode, " (timeout)" if bad.timed_out else "",
                                          (bad.stderr or bad.stdout).strip()[-200:])] + details
    # b's golden text is computed here, while the work directory still exists (used by --vs-py --update-golden)
    return {"cls": cls, "details": details, "crlf_only": crlf and cls == "same", "sides": sides, "names": names,
            "cex_differs": bool(cex), "gtext": golden_text(sides["b"], names),
            "gsummary": golden_summary(rb, names, sides["b"])}


def write_text(path, text):
    with open(path, "w", encoding="utf-8", newline="") as fh:
        fh.write(text)


def save_case(case_dir, spec, tmpl_a, tmpl_b, outcome, versions, case_id):
    os.makedirs(case_dir, exist_ok=True)
    project_root = None
    ws_info = None
    if spec.get("workspace"):
        # G4b: the whole workspace (sibling packages); replay finds root and manifest at the same relative paths
        ws = spec["workspace"]
        shutil.copytree(ws, os.path.join(case_dir, "workspace"), dirs_exist_ok=True)
        ws_info = {"src": os.path.relpath(spec["src"], ws).replace(os.sep, "/"),
                   "manifest": os.path.relpath(spec["manifest"], ws).replace(os.sep, "/")}
    elif spec.get("project"):
        # G4: the whole project directory, so replay sees the same relative tree and the same root basename
        shutil.copytree(os.path.dirname(spec["src"]), os.path.join(case_dir, "project"))
        project_root = os.path.basename(spec["src"])
    else:
        shutil.copyfile(spec["src"], os.path.join(case_dir, "input.pruv"))
    sides = outcome["sides"]
    write_text(os.path.join(case_dir, "argv.json"), json.dumps(
        {"a": sides["a"]["argv"] if "a" in sides else None, "b": sides["b"]["argv"],
         "a_template": tmpl_a, "b_template": tmpl_b}, indent=1))
    write_text(os.path.join(case_dir, "version.json"), json.dumps(versions, indent=1))
    for s in [x for x in ("a", "b") if x in sides]:
        sd = os.path.join(case_dir, s)
        os.makedirs(sd, exist_ok=True)
        r = sides[s]["res"]
        write_text(os.path.join(sd, "stdout.txt"), r.stdout)
        write_text(os.path.join(sd, "stderr.txt"), r.stderr)
        for n in outcome["names"]:
            p = os.path.join(sides[s]["dir"], n)
            if os.path.exists(p):
                shutil.copyfile(p, os.path.join(sd, n))
    write_text(os.path.join(case_dir, "timing.json"), json.dumps(
        {"a_seconds": round(sides["a"]["res"].elapsed, 3) if "a" in sides else None,
         "b_seconds": round(sides["b"]["res"].elapsed, 3)}, indent=1))
    write_text(os.path.join(case_dir, "case.json"), json.dumps(
        {"id": case_id, "name": spec["name"], "original_src": spec["src"], "flags": spec["flags"],
         "backend": spec["backend"], "classification": outcome["cls"], "details": outcome["details"],
         "cex_differs": outcome.get("cex_differs", False), "project_root": project_root,
         "golden_key": outcome.get("golden_key"), "golden_expected": outcome.get("golden_expected"),
         "workspace": ws_info,
         "exit": {"a": sides["a"]["res"].returncode if "a" in sides else None,
                  "b": sides["b"]["res"].returncode}}, indent=1, ensure_ascii=False))


# ---------------------------------------------------------------- replay

def replay(case_dir, args):
    try:
        with open(os.path.join(case_dir, "case.json")) as fh:
            meta = json.load(fh)
        with open(os.path.join(case_dir, "argv.json")) as fh:
            argv = json.load(fh)
        with open(os.path.join(case_dir, "version.json")) as fh:
            versions = json.load(fh)
    except (OSError, ValueError) as e:
        print("replay: cannot read case folder %s: %r" % (case_dir, e))
        return 2
    pr = meta.get("project_root")   # G4: a saved project keeps its tree and its root basename
    wsi = meta.get("workspace")      # G4b: saved workspace copy; the manifest placeholder is filled with the copied manifest
    manifest = None
    if wsi:
        wsdir = os.path.join(case_dir, "workspace")
        src = os.path.abspath(os.path.join(wsdir, *wsi["src"].split("/")))
        manifest = os.path.abspath(os.path.join(wsdir, *wsi["manifest"].split("/")))
        if not (os.path.exists(src) and os.path.exists(manifest)):
            print("replay: workspace/%s or workspace/%s missing in %s" % (wsi["src"], wsi["manifest"], case_dir))
            return 2
    else:
        src = os.path.abspath(os.path.join(case_dir, "project", pr) if pr else os.path.join(case_dir, "input.pruv"))
        if not os.path.exists(src):
            print("replay: %s missing in %s" % ("project/" + pr if pr else "input.pruv", case_dir))
            return 2
    spec = {"name": meta["name"], "src": src, "flags": meta["flags"], "backend": meta["backend"]}
    if manifest:
        spec["manifest"] = manifest
    print("replay %s  (saved classification: %s)" % (meta["name"], meta["classification"]))
    if not argv.get("a_template"):   # saved by a golden-mode run: only b
        print("  b: %s" % json.dumps(versions.get("b"), ensure_ascii=False))
        work = tempfile.mkdtemp(prefix="diffc_replay_")
        try:
            oc = run_golden(spec, argv["b_template"], work, args.timeout)
            print("result: %s [%s]" % (oc["cls"], spec["backend"]))
            for d in oc["details"]:
                print("  - " + d)
            r = oc["sides"]["b"]["res"]
            print("  b: exit %s, %.2fs" % (r.returncode, r.elapsed))
            if oc["cls"] in FAILING:
                return 1
            if oc["cls"] == "not_implemented":
                print("1 not implemented, not a pass")
                return 0 if args.allow_unimplemented else 3
            # the same comparison as the run that saved the case: the golden digest recorded at save time
            got, want = golden.digest(oc["gtext"], [work]), meta.get("golden_expected")
            print("golden text digest: %s (golden: %s)" % (got, want or "missing"))
            return 0 if got == want else 1
        finally:
            shutil.rmtree(work, ignore_errors=True)
    for s in ("a", "b"):
        print("  %s: %s" % (s, json.dumps(versions.get(s), ensure_ascii=False)))
    work = tempfile.mkdtemp(prefix="diffc_replay_")
    try:
        oc = run_pair(spec, argv["a_template"], argv["b_template"], work, args.timeout)
        print("result: %s%s%s [%s]" % (oc["cls"], " (CRLF-only)" if oc["crlf_only"] else "",
                                       " (cex_differs)" if oc["cex_differs"] else "", spec["backend"]))
        for d in oc["details"]:
            print("  - " + d)
        for s in ("a", "b"):
            r = oc["sides"][s]["res"]
            print("  %s: exit %s, %.2fs" % (s, r.returncode, r.elapsed))
        if oc["cls"] in FAILING:
            return 1
        if oc["cls"] == "not_implemented":
            print("1 not implemented, not a pass")
            return 0 if args.allow_unimplemented else 3
        return 0
    finally:
        shutil.rmtree(work, ignore_errors=True)


# ---------------------------------------------------------------- main run

def main():
    ap = argparse.ArgumentParser(
        description="Differential cross-check of the two Pruv compiler implementations",
        epilog="Exit codes: 0 = all same (or only not-implemented cases together with --allow-unimplemented); "
               "1 = diff/crash/timeout/input error; 2 = --replay case folder error; "
               "3 = only not_implemented, with no diff/crash/timeout (not a pass).")
    ap.add_argument("--allow-unimplemented", action="store_true",
                    help="if there are only not_implemented cases, exit 0 instead of 3 (the printed 'N not implemented, not a pass' is unchanged)")
    ap.add_argument("--a", choices=["py", "rs"], default="py", help="reference compiler (only with --vs-py)")
    ap.add_argument("--a-path", default=None, help="reference compiler path (only with --vs-py)")
    ap.add_argument("--b", choices=["py", "rs"], default="rs")
    ap.add_argument("--b-path", default=None)
    ap.add_argument("--backend", choices=["rust", "llvm", "both"], default="both")
    ap.add_argument("--input", action="append", default=[], metavar="FILE", help="additional input (repeatable)")
    ap.add_argument("--flag", action="append", default=[], help="compiler flag to give the --input files (repeatable)")
    ap.add_argument("--only", choices=["must_reject", "examples", "runtime", "bench", "g4", "g4b", "g5"], default=None)
    ap.add_argument("--no-default-inputs", action="store_true", help="only --input, no default inputs")
    ap.add_argument("--jobs", type=int, default=os.cpu_count() or 4)
    ap.add_argument("--timeout", type=int, default=300, help="seconds per compiler process (default 300)")
    ap.add_argument("--save-dir", default=None, help="folder for failing cases (default tests/_diff_fail/<timestamp>/)")
    ap.add_argument("--keep-work", action="store_true")
    ap.add_argument("--replay", default=None, metavar="CASE_DIR")
    ap.add_argument("--vs-py", action="store_true",
                    help="old behaviour: also run the frozen reference compiler (a) and compare a with b (not run by CI); "
                         "with --update-golden: capture path (run both, write the golden from b, report a/b disagreements)")
    ap.add_argument("--self-test", action="store_true", help="check that a whole-input or unknown-mode skip_llvm is an input error, then exit")
    golden.add_args(ap)
    args = ap.parse_args()
    if args.self_test:
        return self_test()
    if args.replay:
        return replay(args.replay, args)

    da = CD.make_driver(args.a, args.a_path) if args.vs_py else None   # a (the frozen py compiler) only with --vs-py
    db = CD.make_driver(args.b, args.b_path)
    versions = {"b": db.version_info()}
    if da:
        versions["a"] = da.version_info()
        print("a: %s %s" % (da.name, da.path))
    print("b: %s %s" % (db.name, db.path))
    if args.no_default_inputs:
        args.only = "none"   # before from_args: the default groups were not asked for, so they are not required
    g = golden.Golden.from_args(
        args, "diff_compilers.txt",
        "diff_compilers: exit code, stdout JSON (no counterexample values) and generated files of the Rust compiler "
        "per (group, case, backend)")
    # one file holds both compilers' keys ("<backend>" for rs, "<backend>@py" for py): each run requires only its own
    g.mode_ok = (lambda m: "@" not in m) if args.b == "rs" else (lambda m: m.endswith("@" + args.b))

    cases, errors = build_cases(args)
    backends = ["rust", "llvm"] if args.backend == "both" else [args.backend]
    specs = [dict(c, backend=b) for c in cases for b in backends if c.get("only_backend", b) == b]
    save_root = args.save_dir or os.path.join(HERE, "_diff_fail", datetime.datetime.now().strftime("%Y%m%d-%H%M%S"))
    root = tempfile.mkdtemp(prefix="diffc_")
    g.add_tmp(root)   # the random work directory name must not reach the golden digest
    counts = dict((c, 0) for c in CLASSES)
    per_backend = dict((b, dict((c, 0) for c in CLASSES)) for b in backends)
    crlf_count = 0
    cex_count = 0
    lock = threading.Lock()
    failed_dirs = []

    def golden_key(spec):
        key = "%s|%s|%s" % (spec["name"].split("/", 1)[0], spec["name"], spec["backend"])
        return golden._clean(key + ("@" + args.b if args.b != "rs" else ""), 1000)   # the key as the golden stores it

    # duplicate keys (e.g. the same --input twice) fail before anything runs, so --update-golden never writes them
    seen_keys, dup_keys = set(), set()
    for spec in specs:
        k = golden_key(spec)
        (dup_keys if k in seen_keys else seen_keys).add(k)
        g.planned.add(k.rsplit("|", 1)[0])   # tried this run: a key it fails to make is kept by --update-golden
    if dup_keys:
        for k in sorted(dup_keys):
            print("golden: duplicate key " + k)
        shutil.rmtree(root, ignore_errors=True)
        return 1

    def job(idx, spec):
        tmpl_a = template_argv(da, spec["backend"], spec["flags"]) if da else None
        tmpl_b = template_argv(db, spec["backend"], spec["flags"])
        work = os.path.join(root, "%05d" % idx)
        if da:
            oc = run_pair(spec, tmpl_a, tmpl_b, work, args.timeout)
        else:
            oc = run_golden(spec, tmpl_b, work, args.timeout)
        # folder name: index + at most 80 characters of the name (the full name and flags are in case.json)
        case_id = "%05d_%s__%s" % (idx, re.sub(r"[^A-Za-z0-9._-]+", "_", spec["name"]).strip("_")[-80:], spec["backend"])
        # golden check while the work directory still exists: only cases where b ran normally (a b crash/timeout is already
        # a failure, and a not_implemented case has no usable output); plain --vs-py does not touch the golden,
        # --vs-py --update-golden captures it
        if (not da or args.update_golden) and oc["cls"] in ("same", "diff", "a_crash", "a_timeout"):
            key = golden_key(spec)
            with lock:
                ok = g.check(key, oc["gtext"], oc["gsummary"])
                oc["golden_key"] = key
                oc["golden_expected"] = (g.saved.get(key) or (None,))[0]
                if not da and not ok and not args.update_golden:
                    oc["cls"] = "golden_mismatch"
                    oc["details"] = ["golden: digest differs from (or missing in) " + g.name]
        if oc["cls"] in FAILING:
            cdir = os.path.join(save_root, oc["cls"] + "__" + case_id)
            try:
                save_case(cdir, spec, tmpl_a, tmpl_b, oc, versions, case_id)
                with lock:
                    failed_dirs.append(cdir)
            except OSError as e:
                oc["details"].append("could not save case folder: %r" % e)
        if not args.keep_work:
            shutil.rmtree(work, ignore_errors=True)
        return spec, oc

    try:
        with cf.ThreadPoolExecutor(max_workers=max(1, args.jobs)) as pool:
            futs = [pool.submit(job, i, s) for i, s in enumerate(specs)]
            for fut in futs:  # print in the original order
                try:
                    spec, oc = fut.result()
                except Exception as e:  # errors in the harness itself are never silently ignored
                    errors.append("harness: %r" % (e,))
                    continue
                counts[oc["cls"]] += 1
                per_backend[spec["backend"]][oc["cls"]] += 1
                if oc["crlf_only"]:
                    crlf_count += 1
                if oc["cex_differs"]:
                    cex_count += 1
                    if oc["cls"] == "same":
                        print("cex_differs %s [%s]  -- counterexample values differ (not counted as diff)" % (
                            spec["name"], spec["backend"]), flush=True)
                if oc["cls"] != "same":
                    print("%s %s [%s]  -- %s" % (oc["cls"].upper(), spec["name"], spec["backend"],
                                                 "; ".join(oc["details"])[:400]), flush=True)
    finally:
        if args.keep_work:
            print("work directory: " + root)
        else:
            shutil.rmtree(root, ignore_errors=True)

    if da:
        print("---- summary (a=%s, b=%s; --vs-py: frozen reference, not run by CI) ----" % (da.name, db.name))
    else:
        print("---- summary (golden mode, b=%s only; 'same' = b ran without crash/timeout) ----" % db.name)
    print("%-16s %6s" % ("class", "count") + "".join(" %8s" % b for b in backends))
    for c in CLASSES:
        print("%-16s %6d" % (c, counts[c]) + "".join(" %8d" % per_backend[b][c] for b in backends))
    print("TOTAL %d" % sum(counts.values()))
    if crlf_count:
        print("same only after CRLF->LF normalization: %d (included in same)" % crlf_count)
    if cex_count:
        print("cex_differs: %d cases differing only in counterexample values (no effect on classification)" % cex_count)
    for e in errors:
        print("input/harness error: " + e)
    if failed_dirs:
        print("%d failing cases saved: %s  (replay: --replay <folder>)" % (len(failed_dirs), save_root))
    bad = sum(counts[c] for c in FAILING) + len(errors)
    if counts["not_implemented"]:
        print("%d not implemented, not a pass" % counts["not_implemented"])
    if not da or args.update_golden:
        golden_ok = g.finish()
        if not golden_ok:
            bad += 1
    if bad:
        return 1
    if counts["not_implemented"] and not args.allow_unimplemented:
        return 3
    return 0


if __name__ == "__main__":
    sys.exit(main())
