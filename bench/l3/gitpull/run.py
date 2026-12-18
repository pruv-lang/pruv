#!/usr/bin/env python3
"""Run the git pull / stage gates (LMAP-UZ) benchmark on rs/rust and rs/llvm."""
import argparse
from collections import Counter
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys
import tempfile

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
WORK = HERE / "work"
LAIR_COMMIT = "eaaf5fab3"
BACKENDS = ("rust", "llvm")
sys.dont_write_bytecode = True

# Each edit must match one source fragment. Boundaries in judge.mjs exercise these
# even when no random cases are requested.
MUTANTS = (
    ('pb_attached', 'if !attached {\n    return Some(PullFail::Detached);\n  }\n  if len(upstream)', 'if attached {\n    return Some(PullFail::Detached);\n  }\n  if len(upstream)'),
    ('pb_upstream', 'if len(upstream) == 0 {', 'if len(upstream) == 1 {'),
    ('pb_merging', 'if merging {', 'if !merging {'),
    ('pb_conflict_mark', 'if mark == 117 {', 'if mark == 85 {'),
    ('pb_dirty_1', 'if mark == 49 || mark == 50 {', 'if mark == 50 {'),
    ('pb_dirty_2', 'if mark == 49 || mark == 50 {', 'if mark == 49 {'),
    ('pb_dirty_ret', 'if dirty {\n    return Some(PullFail::Dirty);', 'if !dirty {\n    return Some(PullFail::Dirty);'),
    ('pb_head_trim', 'if !string_eq(trimmed(head_out), expect_head)', 'if !string_eq(head_out, expect_head)'),
    ('pb_upstream_eq', '|| !string_eq(upstream, expect_upstream)', '|| false'),
    ('lm_space', 'if len(line) < 2 || line[1] != 32 {', 'if len(line) < 2 || line[1] != 33 {'),
    ('ic_code', 'if code != 0 {\n    return None;', 'if code == 1 {\n    return None;'),
    ('ic_trim', 'let t: ref str = trimmed(out);', 'let t: ref str = out;'),
    ('ic_digit_lo', 'if c < 48 || c > 57 ||', 'if c < 49 || c > 57 ||'),
    ('ic_digit_hi', 'if c < 48 || c > 57 ||', 'if c < 48 || c > 56 ||'),
    ('ic_cap_lo', '|| n > 99999999999999 {', '|| n > 9999999999999 {'),
    ('ic_cap_hi', '|| n > 99999999999999 {', '|| n > 999999999999999 {'),
    ('ic_base', 'n = n * 10 + u64(c - 48);', 'n = n * 16 + u64(c - 48);'),
    ('av_diverged', 'if code == 1 {\n    return Probe::Diverged;', 'if code == 2 {\n    return Probe::Diverged;'),
    ('av_problem', 'if code != 0 {\n    return Probe::Problem;', 'if code > 1 {\n    return Probe::Problem;'),
    ('mf_untracked', '"untracked working tree files would be overwritten"', '"untracked working tree file would be overwritten"'),
    ('mf_local', '"local changes to the following files would be overwritten"', '"local changes to the following file would be overwritten"'),
    ('mf_ff', '"not possible to fast-forward"', '"not possible to fast forward"'),
    ('mf_diverging', '"diverging"', '"diverged"'),
    ('mf_unmerged', '"unmerged"', '"unmerge d"'),
    ('mf_conflict', '"conflict"', '"conflicts"'),
    ('mf_other', 'return PullFail::Other;', 'return PullFail::Conflict;'),
    ('ph_empty', 'if len(after) == 0 {\n    return oid;', 'if len(after) == 1 {\n    return oid;'),
    ('ph_trim', 'let after: ref str = trimmed(after_out);', 'let after: ref str = after_out;'),
    ('ci_lower', 'if lower(t[i + k]) != lit[k] {', 'if t[i + k] != lit[k] {'),
    ('js_space_set', 'if c == 32 || (c >= 9 && c <= 13) {\n    return 1;\n  }\n  if c == 194', 'if c == 32 || (c >= 9 && c <= 12) {\n    return 1;\n  }\n  if c == 194'),
    ('js_nbsp', 'if c == 194 && k + 1 < hi && t[k + 1] == 160 {', 'if c == 194 && k + 1 < hi && t[k + 1] == 161 {'),
    ('pt_attached', 'if !attached {\n    return Some(PullFail::Detached);\n  }\n  if (len(remote)', 'if attached {\n    return Some(PullFail::Detached);\n  }\n  if (len(remote)'),
    ('pt_dash', 'remote[0] == 45) || !listed', 'remote[0] == 46) || !listed'),
    ('pt_listed', '|| !listed(names, remote) {', '{'),
    ('ls_eq', 'if string_eq(vec_get::<String>(names, i), remote) {', 'if !string_eq(vec_get::<String>(names, i), remote) {'),
    ('pt_named_code', 'if named_code != 0 ||', 'if named_code == 1 ||'),
    ('pt_named_trim', 'string_eq(trimmed(named_out), branch)', 'string_eq(named_out, branch)'),
    ('pt_named_ret', 'return Some(PullFail::Other);', 'return Some(PullFail::TargetChanged);'),
    ('pt_head', 'if !string_eq(trimmed(head_out), oid) {', 'if !string_eq(head_out, oid) {'),
    ('pt_urls', 'if !same_list(urls, shown) {', 'if same_list(urls, shown) {'),
    ('sl_item', 'if !string_eq(vec_get::<String>(a, i), vec_get::<String>(b, i)) {', 'if false {'),
    ('wi_len', 'if len(entries) != 1 || vec_get', 'if len(entries) < 1 || vec_get'),
    ('wi_stage', '.stage != 0 {\n    return IndexGate::Missing;', '.stage > 1 {\n    return IndexGate::Missing;'),
    ('wi_mode_644', 'entries, 0).mode, "100644")', 'entries, 0).mode, "100664")'),
    ('wi_mode_755', '"100755"', '"100775"'),
    ('wi_mode_and', '"100644") && !string_eq', '"100644") || !string_eq'),
    ('wi_blocked', 'if blocked {', 'if !blocked {'),
    ('wi_sha', 'if !string_eq(vec_get::<Entry>(entries, 0).sha, version) {', 'if string_eq(vec_get::<Entry>(entries, 0).sha, version) {'),
    ('ih_lo', 'len(t) < 40 ||', 'len(t) < 41 ||'),
    ('ih_hi', 'len(t) > 64 {', 'len(t) > 63 {'),
    ('ih_hex', '(c >= 97 && c <= 102)', '(c >= 97 && c <= 103)'),
    ('hg_code', 'if code != 0 || !is_hash(sha) {', 'if code == 1 || !is_hash(sha) {'),
    ('hg_trim', 'let sha: ref str = trimmed(out);', 'let sha: ref str = out;'),
    ('hg_same', 'if string_eq(sha, old_sha) {', 'if !string_eq(sha, old_sha) {'),
    ('hc_stage', 'if vec_get::<Entry>(entries, i).stage != 0 {', 'if vec_get::<Entry>(entries, i).stage > 1 {'),
    ('sg_stale', 'if !string_eq(current, v) {', 'if string_eq(current, v) {'),
    ('sp_empty', 'if len(o) > 0 && old_indexed && !old_on_disk {', 'if old_indexed && !old_on_disk {'),
    ('sp_disk', 'if len(o) > 0 && old_indexed && !old_on_disk {', 'if len(o) > 0 && old_indexed {'),
    ('up_empty', 'if len(o) > 0 {\n          paths', 'if true {\n          paths'),
    ('up_head', 'if has_head {\n    match old {', 'if true {\n    match old {'),
    ('rg_empty', 'if len(entries) == 0 {\n    if tracked_inside', 'if len(entries) <= 1 {\n    if tracked_inside'),
    ('rg_disk', 'if !on_disk {\n      return Revert::Gone;', 'if on_disk {\n      return Revert::Gone;'),
    ('fs_eq', 'if !string_eq(vec_get::<String>(versions, i), vec_get::<String>(current, i)) {', 'if string_eq(vec_get::<String>(versions, i), vec_get::<String>(current, i)) {'),
    ('fs_start', 'let mut i: usize = 0;\n  while i < len(versions)', 'let mut i: usize = 1;\n  while i < len(versions)'),
)


def run(cmd, env, *, payload=None, check=True, timeout=600):
    result = subprocess.run(list(map(str, cmd)), cwd=HERE, env=env, input=payload,
                            capture_output=True, text=True, encoding="utf-8", timeout=timeout)
    if check and result.returncode:
        raise RuntimeError(f"{cmd[0]} exited {result.returncode}\n{result.stdout}{result.stderr}")
    return result


def source_text(copy, path, env):
    if copy:
        return (copy / path).read_text(encoding="utf-8")
    repo = env.get("LAIR_REPO", Path.home() / "Projects/lair")
    return run(["git", "-C", repo, "show", f"{LAIR_COMMIT}:{path}"], env).stdout


def judged_cases(args, scratch, env):
    judge = ["node", HERE / "judge.mjs"]
    tail = [args.lair_copy] if args.lair_copy else []
    cuts = json.loads(run([*judge, "--print-cuts", *tail], env).stdout)
    files = {}
    for path, cut in cuts:
        lines = files.setdefault(path, source_text(args.lair_copy, path, env).split("\n"))
        piece = cut.split("\n")
        if not cut or not any(lines[i:i + len(piece)] == piece for i in range(len(lines))):
            raise RuntimeError(f"Nonconsecutive Lair cut {piece[0]!r}")
    print(f"judge: {len(cuts)} consecutive cuts from Lair {LAIR_COMMIT}")

    result = run([*judge, "--seed", args.seed, "--random", args.random, *tail], env)
    expected, inputs = [], []
    kinds, known = Counter(), Counter()
    # Split only on LF. JSON strings can contain U+2028 or U+2029.
    for row in result.stdout.rstrip("\n").split("\n"):
        spec, lair, packet = row.split("\t")
        spec, lair = json.loads(spec), json.loads(lair)
        tag, kind, _ = (packet + " ").split(" ", 2)
        if (spec != lair) != (tag != "-"):
            raise RuntimeError(f"Unexplained spec/Lair difference at row {len(expected) + 1} (tag {tag})")
        if tag != "-":
            known[tag] += 1
        expected.append("x" + spec.encode("utf-8").hex())
        inputs.append(packet.split(" ", 1)[1])
        kinds[kind] += 1
    path = scratch / "cases.txt"
    path.write_text("\n".join(inputs) + "\n", encoding="ascii")
    print(f"judge: {len(expected)} cases {dict(kinds)}, known differences {dict(known)}")
    return path, expected, inputs


def signatures(path):
    functions = {}
    for match in re.finditer(r"^(pub )?fn (\w+)(?:<[^>]*>)?\(([^)]*)\)", path.read_text(), re.M):
        public, name, params = match.groups()
        # Normalize borrowing conventions across the source languages.
        params = re.sub(r"(^|,)\s*(take|mut)\s+", r"\1", params)
        params = re.sub(r":\s*ref\s+", ":", params)
        params = re.sub(r"&'\w+\s*", "&", params)  # hand lifetimes (pulled_head borrows both inputs)
        params = re.sub(r"\s+|&", "", params)
        params = re.sub(r"Vec<([^<>]*)>", r"[\1]", params)
        params = re.sub(r"(^|,)_", r"\1", params)
        functions[name] = (bool(public), params)
    return functions


def structure():
    pruv = signatures(HERE / "root.pruv")
    hand = signatures(HERE / "hand/gitpull.rs")
    public = lambda fns: [(name, params) for name, (pub, params) in fns.items() if pub]
    pruv_public, hand_public = public(pruv), public(hand)
    shared = pruv.keys() & hand.keys()
    pruv_order = [name for name in pruv if name in shared]
    hand_order = [name for name in hand if name in shared]
    # Internal helpers are language-specific. Keep their differences visible.
    private_diffs = [name for name in dict.fromkeys([*pruv, *hand])
                     if pruv.get(name) != hand.get(name) and
                     not (pruv.get(name, (False,))[0] or hand.get(name, (False,))[0])]
    diff = int(pruv_public != hand_public or pruv_order != hand_order)
    print(f"structure: {len(pruv_public)} public signatures, diff vs hand = {diff} "
          f"(public signatures and shared function order); private differences {private_diffs}")
    if diff:
        print(f"Pruv {pruv_public} / {pruv_order}\nhand {hand_public} / {hand_order}")
    return not diff


def build(root, backend, out, cache, env):
    out.mkdir()
    llvm = backend == "llvm"
    binding, ir = out / "solution.rs", out / "solution.ll"
    compiler = env.get("PRUVC_RS") or shutil.which("pruvc") or REPO / "pruvc-rs/target/release/pruvc"
    rustc = env.get("RUSTC") or shutil.which("rustc") or Path.home() / ".cargo/bin/rustc"
    cmd = [compiler, root, "--manifest", root.with_name("pruv.json"), "--backend", backend,
           "--proof-cache", cache / "proof", "--module-cache", cache / "modules",
           "--emit", "ll" if llvm else "rs", "-o", ir if llvm else binding]
    if llvm:
        cmd += ["--rust-bindings", binding]
    result = run(cmd, env, check=False)
    if result.returncode:
        return None, (result.stdout + result.stderr).strip()

    link, cfg = [], []
    if llvm:
        sys.path.insert(0, str(REPO / "tests"))
        import llvm_lto
        clang = env.get("CLANG") or env.get("PRUV_CLANG") or "clang"
        link = llvm_lto.bench_link_args(clang, ir, REPO / "pruvc/runtime.c", rustc=rustc)
        cfg = ["--cfg", "llvm"]
    harness = out / "main.rs"
    template = (HERE / "harness.rs").read_text()
    harness.write_text(template.replace("@SOL@", str(binding)).replace("@HAND@", str(HERE / "hand/gitpull.rs")))
    exe = out / "runner"
    run([rustc, "--edition=2021", "-O", *cfg, harness, "-o", exe, *link], env)
    return exe, ""


def differences(exe, case_data, env, lanes=("hand", "pruv")):
    packet, expected, inputs = case_data
    answers = run([exe, "cases", packet], env).stdout.splitlines()
    if len(answers) != len(expected):
        raise RuntimeError(f"Expected {len(expected)} answers, got {len(answers)}")
    for i, (expect, answer) in enumerate(zip(expected, answers), 1):
        left, right = answer.split("|")
        for lane, value in (("hand", left), ("pruv", right)):
            if lane in lanes and value != expect:
                yield i, inputs[i - 1][:120], lane, expect, value


def unhex(text):
    return bytes.fromhex(text[1:]).decode("utf-8", "replace") if text.startswith("x") else text


def rejection(log):
    diagnostics = []
    for line in log.splitlines():
        try:
            entry = json.loads(line)
        except json.JSONDecodeError:
            continue
        if isinstance(entry, dict):
            diagnostics.append(entry)
    return next((d["code"] for d in diagnostics if d.get("code") not in (None, "verify_unknown", "verify_resource_limit", "verify_timeout")
                 and d.get("stage") in {"parse", "resolve", "type", "typecheck", "ownership", "verify"}), None)


def mutants(case_data, scratch, env):
    source = (HERE / "root.pruv").read_text()
    survivors = []
    for name, old, new in MUTANTS:
        if source.count(old) != 1:
            raise RuntimeError(f"Stale mutant {name}: expected one occurrence of {old!r}")
        directory = scratch / name
        directory.mkdir()
        root = directory / "root.pruv"
        root.write_text(source.replace(old, new, 1))
        shutil.copyfile(HERE / "pruv.json", directory / "pruv.json")
        exe, log = build(root, "rust", directory / "rust", scratch, env)
        if exe:
            hit = next(differences(exe, case_data, env, lanes=("pruv",)), None)
            status = f"killed by case {hit[0]}" if hit else "SURVIVED"
        else:
            code = rejection(log)
            status = f"killed by compiler ({code})" if code else f"UNRESOLVED compiler failure: {log[:500]}"
        if not status.startswith("killed"):
            survivors.append(name)
        print(f"mutant {name}: {status}", flush=True)
    print(f"mutants: {len(MUTANTS) - len(survivors)}/{len(MUTANTS)} killed; survivors/unresolved {survivors}")
    return not survivors


CELLS = (("pull_M", 500), ("pull_L", 5), ("merge_M", 1000000), ("merge_L", 100000), ("index_M", 1000000), ("stage_M", 1000000),
         ("push_tiny", 1000000), ("revert_tiny", 1000000), ("ancestor_tiny", 1000000))


def perf(exe, backend, rounds, env, only=None):
    """Smoke only. Hand and Pruv alternate one measured round per process; each process has its own Linux max RSS."""
    supervisor = (
        "import resource, subprocess, sys; "
        "child = subprocess.run(sys.argv[1:]); "
        "print(resource.getrusage(resource.RUSAGE_CHILDREN).ru_maxrss, file=sys.stderr); "
        "sys.exit(child.returncode)"
    )
    linux = sys.platform == "linux"
    for cell, calls in CELLS:
        if only and cell not in only:
            continue
        rows = {"hand": [], "pruv": []}
        rss = {"hand": 0, "pruv": 0}
        for _ in range(rounds):
            for lane in ("hand", "pruv"):
                command = [exe, "perf", cell, 1, calls, lane]
                result = run([sys.executable, "-c", supervisor, *command] if linux else command, env, timeout=1800)
                rows[lane].append(json.loads(result.stdout))
                if linux:
                    rss[lane] = max(rss[lane], int(result.stderr.splitlines()[-1]) * 1024)
        metrics = {}
        for lane, data in rows.items():
            times = sorted(r["median_ns"] for r in data)
            metrics[lane] = {"median_ns": times[len(times) // 2], "allocs_per_round": data[-1]["allocs_per_round"],
                             "peak_heap_bytes": max(r["peak_heap_bytes"] for r in data), "max_rss_bytes": rss[lane] or None}
        print(json.dumps({"backend": f"rs/{backend}", "cell": cell, "calls": calls, "rounds": rounds,
                          "ratio_pruv_over_hand": metrics["pruv"]["median_ns"] / max(1, metrics["hand"]["median_ns"]), **metrics}),
              flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--only", choices=("structure", "cases", "mutants", "perf"))
    parser.add_argument("--seed", type=int, default=1)
    parser.add_argument("--random", type=int, default=3000)
    parser.add_argument("--rounds", type=int, default=9)
    parser.add_argument("--cells", help="comma separated perf cells (default all)")
    parser.add_argument("--lair-copy", type=Path, help="checkout or directory containing the pinned src/backend/git-changes.ts")
    args = parser.parse_args()
    if args.random < 0 or args.rounds < 1:
        parser.error("random must be nonnegative and rounds must be positive")
    if args.lair_copy:
        args.lair_copy = args.lair_copy.resolve()

    ok = structure() if args.only in (None, "structure") else True
    if args.only == "structure":
        return 0 if ok else 1
    WORK.mkdir(exist_ok=True)
    scratch = Path(tempfile.mkdtemp(prefix="run-", dir=WORK))
    env = {**os.environ, "TMPDIR": str(scratch), "PYTHONDONTWRITEBYTECODE": "1"}
    tempfile.tempdir = str(scratch)
    case_data = judged_cases(args, scratch, env) if args.only != "perf" else None
    if args.only in (None, "cases", "perf"):
        for backend in BACKENDS:
            try:
                exe, log = build(HERE / "root.pruv", backend, scratch / backend, scratch, env)
                if exe is None:
                    raise RuntimeError(log)
                if args.only == "perf":
                    perf(exe, backend, args.rounds, env, args.cells.split(",") if args.cells else None)
                else:
                    diffs = list(differences(exe, case_data, env))
                    print(f"rs/{backend}: {len(case_data[1])} cases, {len(diffs)} unexplained differences")
                    for i, packet, lane, expect, value in diffs[:12]:
                        print(f"case {i} {lane}: {packet[:80]!r}\n  spec  {unhex(expect)[:600]!r}\n  {lane:5} {unhex(value)[:600]!r}")
                    ok &= not diffs
            except (RuntimeError, OSError, subprocess.TimeoutExpired) as exc:
                print(f"rs/{backend}: {exc}", file=sys.stderr)
                ok = False
    if args.only in (None, "mutants"):
        ok &= mutants(case_data, scratch, env)
    return 0 if ok else 1


if __name__ == "__main__":
    try:
        sys.exit(main())
    except (RuntimeError, OSError, subprocess.TimeoutExpired) as error:
        sys.exit(str(error))
