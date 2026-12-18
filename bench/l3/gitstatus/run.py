#!/usr/bin/env python3
"""Run the git-status benchmark on rs/rust and rs/llvm."""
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
LAIR_COMMIT = "f332d96f1"
BACKENDS = ("rust", "llvm")
sys.dont_write_bytecode = True

# Each edit must match one source fragment. Boundaries in judge.mjs exercise these
# even when no random cases are requested.
MUTANTS = (
    ("se_untracked", "Group::Unstaged, Kind::Added, Mark::Untracked, true, false", "Group::Unstaged, Kind::Added, Mark::Untracked, false, false"),
    ("se_staged_dot", "if c0 != 46 {\n            let kind: Kind = kind_of(c0);", "if c0 != 46 && c0 != 84 {\n            let kind: Kind = kind_of(c0);"),
    ("se_unstaged_dot", "if c1 != 46 {\n            let kind: Kind = kind_of(c1);\n            out = vec_push::<Entry>(move out, make(raw, s8", "if c1 != 46 && c1 != 77 {\n            let kind: Kind = kind_of(c1);\n            out = vec_push::<Entry>(move out, make(raw, s8"),
    ("se_submodule", "let sub: bool = byte_is(raw, nth(raw, a, b, 2), b, 83);\n          let s7: i64 = nth(raw, a, b, 7);\n          let c0", "let sub: bool = byte_is(raw, nth(raw, a, b, 2), b, 78);\n          let s7: i64 = nth(raw, a, b, 7);\n          let c0"),
    ("se_stamp_field", "let s7: i64 = nth(raw, a, b, 7);\n          let c0", "let s7: i64 = nth(raw, a, b, 6);\n          let c0"),
    ("se_path_field", "make(raw, s8, b, folder_rel, Group::Staged", "make(raw, s7, b, folder_rel, Group::Staged"),
    ("se_rename_peer", "let renamed: bool = byte_is(raw, s8, b, 82) && ob > oa;", "let renamed: bool = byte_is(raw, s8, b, 82);"),
    ("se_copy_kind", "let kind: Kind = if c0 == 67 { Kind::Added } else { kind_of(c0) };", "let kind: Kind = kind_of(c0);"),
    ("se_staged_mark", "let mark: Mark = if renamed && c0 == 82 { Mark::Renamed } else { mark_of(kind) };", "let mark: Mark = if renamed { Mark::Renamed } else { mark_of(kind) };"),
    ("se_unstaged_mark", "if renamed && c1 == 82 { Mark::Renamed }", "if renamed && c1 == 67 { Mark::Renamed }"),
    ("se_old_unconsumed", "ob = rec_end(raw, oa);\n          next = ob + 1;", "ob = rec_end(raw, oa);\n          next = b + 1;"),
    ("se_score_field", "let s9: i64 = nth(raw, a, b, 9);", "let s9: i64 = nth(raw, a, b, 8);"),
    ("se_unmerged_path", "let s10: i64 = nth(raw, a, b, 10);", "let s10: i64 = nth(raw, a, b, 9);"),
    ("se_unmerged_kind", "Group::Unstaged, Kind::Conflict, Mark::Conflict, false", "Group::Unstaged, Kind::Modified, Mark::Conflict, false"),
    ("se_old_rel", "old_rel = Some(rel_text(raw, oa, ob, folder_rel));", "old_rel = Some(own(subview(raw, oa, ob)));"),
    ("se_two_stamp", "let stamp: Option<String> = stamp_of(raw, s7, b);\n            let mut old_path", "let stamp: Option<String> = None;\n            let mut old_path"),
    ("se_upstream_text", "dot_plus(raw, a + 18, b)", "b > a + 18"),
    ("se_ab_sign", "if raw[i] != 32 || raw[i + 1] != 45 {", "if raw[i] != 32 {"),
    ("se_ab_tail", "if j == s1 || j != b {", "if j == s1 {"),
    ("se_ab_head", "if i == s0 || i + 2 >= b {", "if i + 2 >= b {"),
    ("se_cap", "if v > 1000000000000000 {\n    v = 1000000000000000;", "if v > 1000000000000000 {\n    v = 999999999999999;"),
    ("se_rel_slash", "raw[a + n] == 47 {\n    return own(subview(raw, a + n + 1, b));", "raw[a + n] == 46 {\n    return own(subview(raw, a + n + 1, b));"),
    ("gl_dedupe", "if k == 0 || !string_eq(vec_get::<String>(paths, k - 1), vec_get::<String>(paths, k)) {", "if true {"),
    ("cut_shown", "return Cut { shown: limit, dropped: total - limit };", "return Cut { shown: total, dropped: total - limit };"),
    ("pk_dir", "return len(p) > 0 && p[len(p) - 1] == 47;", "return len(p) > 0 && p[len(p) - 1] == 46;"),
    ("pk_count_limit", "if e.untracked && !dir && counted < 200 {", "if e.untracked && !dir && counted < 199 {"),
    ("pk_stamp_conflict", "stamp: unstaged && !conflict && !dir }", "stamp: unstaged && !dir }"),
    ("pk_stamp_group", "stamp: unstaged && !conflict && !dir }", "stamp: !conflict && !dir }"),
    ("nm_trim_start", "while i < to && js_space(raw[i])\n    invariant from <= i && i <= to && is_char_boundary(raw, i)", "while i < to && raw[i] == 32\n    invariant from <= i && i <= to && is_char_boundary(raw, i)"),
    ("nm_trim_end", "while i > from && js_space(raw[i - 1])", "while i > from && raw[i - 1] == 32"),
    ("nm_space_set", "return c == 32 || (c >= 9 && c <= 13);", "return c == 32 || (c >= 9 && c <= 12);"),
    ("nm_nonempty", "if tb > ta {\n      out = vec_push::<String>(move out, own(subview(raw, ta, tb)));", "if tb >= ta {\n      out = vec_push::<String>(move out, own(subview(raw, ta, tb)));"),
    ("os_equal_folder", "return string_eq(p, folder_rel) || (len(p) > n", "return (len(p) > n"),
    ("os_slash", "&& p[n] == 47);", "&& p[n] != 0);"),
    ("os_five", "if len(first) < 5 {", "if len(first) < 6 {"),
    ("os_root", "  if n > 0 {\n    let mut i: i64 = 0;\n    while i < len(paths)", "  if n >= 0 {\n    let mut i: i64 = 0;\n    while i < len(paths)"),
    ("up_configured", "if cb > ca {\n    return own(subview(configured", "if cb >= ca {\n    return own(subview(configured"),
    ("up_slash", "let at: i64 = slash_end(upstream, ua, ub);", "let at: i64 = ub;"),
    ("pr_origin", "string_eq(vec_get::<String>(remotes, i), \"origin\")", "string_eq(vec_get::<String>(remotes, i), \"up\")"),
    ("pr_single", "if len(remotes) == 1 {", "if len(remotes) == 2 {"),
    ("ft_dot", "Some(u) => !string_eq(u, \".\")", "Some(u) => !string_eq(u, \"..\")"),
    ("ft_same", "!(have_u && same_opt(upstream, p))", "true"),
    ("ft_name", "len(names) == 1;", "len(names) >= 1;"),
    ("ft_dash", "return len(s) > 0 && s[0] == 45;", "return len(s) > 0 && s[0] == 46;"),
    ("ft_order", "out = add_opt(move out, upstream, have_u);\n  out = add_opt(move out, push, have_p);", "out = add_opt(move out, push, have_p);\n  out = add_opt(move out, upstream, have_u);"),
    ("bd_track_gone", "!is_text(raw, ts, te, \"gone\")", "!is_text(raw, ts, te, \"gon\")"),
    ("bd_ahead_word", "ahead = usize(count_after(raw, ts, te, \"ahead \"));", "ahead = usize(count_after(raw, ts, te, \"ahead\"));"),
    ("bd_behind_word", "behind = usize(count_after(raw, ts, te, \"behind \"));", "behind = usize(count_after(raw, ts, te, \"ahead \"));"),
    ("bd_remote_prefix", "starts(raw, ps, pe, \"refs/remotes/\") && !gone", "starts(raw, ps, pe, \"refs/remote\") && !gone"),
    ("bd_push_gone", "let gone: bool = is_text(raw, qs, qe, \"gone\");", "let gone: bool = is_text(raw, qs, qe, \"gone2\");"),
    ("bd_branch_prefix", "let from: i64 = if refs_heads(raw, rs, re) { rs + 11 } else { rs };", "let from: i64 = rs;"),
    ("bd_host_push", "let has_host_push: bool = pe > ps && !gone;", "let has_host_push: bool = pe > ps;"),
    ("bd_star", "if e0 - a == 1 && raw[a] == 42 {", "if e0 - a >= 1 && raw[a] == 42 {"),
    ("bd_unpushed_word", "unpushed: usize(count_after(raw, qs, qe, \"ahead \"))", "unpushed: usize(count_after(raw, qs, qe, \"behind \"))"),
    ("rb_longest", "vec_sort_by::<String>(inout longest, longer_first);", "let sorted: bool = true;"),
    ("rb_prefix_slash", "&& name[from + m] == 47;", "&& name[from + m] != 0;"),
    ("rb_symref", "if len(item.symref) == 0 {", "if true {"),
    ("rb_refs_prefix", "if refs_remotes(raw) {\n    return 13;", "if false {\n    return 13;"),
    ("rb_no_slash", "if e >= len(name) { return own(subview(name, from, from)); }", "if e >= len(name) { return own(subview(name, from, e)); }"),
    ("rb_sort", "return str_cmp(a.name, b.name);", "return str_cmp(b.name, a.name);"),
    ("rb_cut", "vec_truncate::<RemoteBranch>(inout out, 2000);", "vec_truncate::<RemoteBranch>(inout out, 1999);"),
    ("rn_copy", "if !(raw[a] == 82 || (copy && raw[a] == 67)) {", "if !(raw[a] == 82 || raw[a] == 67) {"),
    ("rn_digits", "return digits_end(raw, a + 1, b) == b;", "return true;"),
    ("rn_seen", "&& !seen_has(seen, subview(raw, s2, e2)) {", "{"),
    ("rn_advance", "if status_word(raw, a, e0, true) {\n          a = e2 + 1;", "if status_word(raw, a, e0, false) {\n          a = e2 + 1;"),
    ("ix_sha_min", "if j - (a + 7) < 40 || j + 3 > b {", "if j - (a + 7) < 39 || j + 3 > b {"),
    ("ix_sha_max", "let lim: i64 = if b - (a + 7) > 64 { a + 7 + 64 } else { b };", "let lim: i64 = if b - (a + 7) > 65 { a + 7 + 65 } else { b };"),
    ("ix_tab", "raw[j + 2] != 9 {", "raw[j + 2] != 32 {"),
    ("ix_path_tail", "return b - from == len(path) && eq_range(raw, from, path, 0, len(path));", "return b - from >= len(path) && eq_range(raw, from, path, 0, len(path));"),
    ("ix_mode", "return digits_end(raw, a, a + 6) == a + 6 && raw[a + 6] == 32;", "return digits_end(raw, a, a + 6) == a + 6 && raw[a + 6] != 0;"),
    ("hd_type_empty", "if j == a + 7 || j >= b || raw[j] != 32 {", "if j >= b || raw[j] != 32 {"),
    ("hd_word", "|| raw[i] == 95)", "|| raw[i] == 45)"),
    ("hd_sha_min", "if k - s >= 40 && k < b && raw[k] == 9", "if k - s >= 39 && k < b && raw[k] == 9"),
    ("at_unset", "!is_text(raw, s, e, \"unset\")", "!is_text(raw, s, e, \"unsett\")"),
    ("at_binary", "binary = is_text(raw, s2, e2, \"unset\");", "binary = is_text(raw, s2, e2, \"unspecified\");"),
    ("at_blocked", "blocked: filter || ident || encoding,", "blocked: filter || ident,"),
    ("at_last_wins", "filter = attr_set(raw, s2, e2);", "filter = filter || attr_set(raw, s2, e2);"),
    ("rk_conflict", "if vec_get::<IndexEntry>(index, i).stage != 0 {", "if vec_get::<IndexEntry>(index, i).stage > 1 {"),
    ("rk_unstaged_added", "return Kind::Added;\n    }\n    if !work_exists", "return Kind::Deleted;\n    }\n    if !work_exists"),
    ("rk_head", "if !has_head {", "if has_head {"),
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
    for match in re.finditer(r"^(pub )?fn (\w+)\(([^)]*)\)", path.read_text(), re.M):
        public, name, params = match.groups()
        # Normalize borrowing conventions across the source languages.
        params = re.sub(r"\s+|&", "", params)
        params = re.sub(r"Vec<([^<>]*)>", r"[\1]", params)
        params = re.sub(r"(^|,)_", r"\1", params)
        functions[name] = (bool(public), params)
    return functions


def structure():
    pruv = signatures(HERE / "root.pruv")
    hand = signatures(HERE / "hand/gitstatus.rs")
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
    harness.write_text(template.replace("@SOL@", str(binding)).replace("@HAND@", str(HERE / "hand/gitstatus.rs")))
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


CELLS = (("status_M", 200), ("status_L", 10), ("renames_M", 500), ("index_M", 20000), ("head_M", 20000), ("badge_M", 200000),
         ("rbranches_M", 200), ("push_tiny", 500000), ("fetch_tiny", 500000))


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
