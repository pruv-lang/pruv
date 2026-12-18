#!/usr/bin/env python3
"""Run the apply-judge benchmark on rs/rust and rs/llvm."""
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
    ("others_outside", "if !outside && !string_eq(r.session_id, origin)", "if !string_eq(r.session_id, origin)"),
    ("others_branch", "&& !string_eq(r.session_id, branch) && !in_list(out", "&& !in_list(out"),
    ("others_origin", "if !outside && !string_eq(r.session_id, origin) &&", "if !outside && string_eq(r.session_id, origin) &&"),
    ("others_dedup", "&& !in_list(out, r.session_id) {", "{"),
    ("base_op", "Stage::Op => match r.owner { Owner::Outside => true, _ => false }, _ => false };", "Stage::Op => true, _ => false };"),
    ("base_outside", "Stage::Op => match r.owner { Owner::Outside => true, _ => false }, _ => false };", "Stage::Op => false, _ => false };"),
    ("base_newest", "i = i - 1;\n    let r: ref Rec = vec_get::<Rec>(chain, i);\n    let skip", "i = i - 1;\n    let r: ref Rec = vec_get::<Rec>(chain, 0);\n    let skip"),
    ("paths_dedup", "if !same { out = vec_push", "if true { out = vec_push"),
    ("paths_order", "return str_cmp(a, b);\n}\n\n// target paths", "return str_cmp(b, a);\n}\n\n// target paths"),
    ("paths_branch_missing", "all = vec_push::<String>(move all, own(vec_get::<String>(branch, j)));", "all = all;"),
    ("limit_edge", "if count > limit { return Some(count); }", "if count >= limit { return Some(count); }"),
    ("peer_first_id", "if len(r.peers) > 0 { return Pk { yes: yes, has_id: true, id: own(vec_get::<String>(r.peers, 0)) }; }", "if len(r.peers) > 1 { return Pk { yes: yes, has_id: true, id: own(vec_get::<String>(r.peers, 0)) }; }"),
    ("peer_concurrent", "if len(r.concurrent) > 0 { return Pk { yes: yes, has_id: true, id: own(vec_get::<String>(r.concurrent, 0)) }; }", "if len(r.concurrent) > 1 { return Pk { yes: yes, has_id: true, id: own(vec_get::<String>(r.concurrent, 0)) }; }"),
    ("rec_shared_first", "if shared_with_me(item, mine) { return add_from(h, 1, true, item.session_id, ctx.sessions); }", "if false && shared_with_me(item, mine) { return add_from(h, 1, true, item.session_id, ctx.sessions); }"),
    ("rec_outside", "if is_outside { return hits_add(h, 5); }", "if is_outside { return hits_add(h, 6); }"),
    ("rec_op_none", "None => hits_add(h, 5),\n      Some(ms)", "None => h,\n      Some(ms)"),
    ("rec_op_branch", "if string_eq(ms, ctx.branch_id) { h }", "if string_eq(ms, ctx.origin_id) { h }"),
    ("rec_op_origin", "else if string_eq(ms, ctx.origin_id) { hits_add(h, 2) }", "else if string_eq(ms, ctx.origin_id) { hits_add(h, 3) }"),
    ("rec_session", "if !string_eq(item.session_id, ctx.origin_id) { return add_from(h, 0, true, item.session_id", "if string_eq(item.session_id, ctx.origin_id) { return add_from(h, 0, true, item.session_id"),
    ("rec_turn", "if !string_eq(item.turn_id, ctx.origin_turn) { return hits_add(h, 2); }", "if string_eq(item.turn_id, ctx.origin_turn) { return hits_add(h, 2); }"),
    ("rec_peer_empty", "g = add_from(g, 1, len(vec_get::<String>(item.peers, 0)) > 0,", "g = add_from(g, 1, true,"),
    ("rec_overflow", "else if item.peers_overflow || item.slot_overflow || item.interleaved {", "else if item.peers_overflow || item.interleaved {"),
    ("rec_mixed", "if item.mixed { g = hits_add(g, 3); }", "if item.mixed { g = hits_add(g, 4); }"),
    ("rec_unconfirmed", "if item.unconfirmed { g = hits_add(g, 4); }", "if item.unconfirmed { g = hits_add(g, 3); }"),
    ("rec_broken", "if item.broken { g = hits_add(g, 8); }", "if item.broken { g = hits_add(g, 7); }"),
    ("one_excluded", "if excluded_at(ctx.target_excluded, f.path) >= 0 || !safe_parts_ok(f.path, f.host_abs) { return move out; }", "if excluded_at(ctx.target_excluded, f.path) > 0 || !safe_parts_ok(f.path, f.host_abs) { return move out; }"),
    ("one_unsafe", "|| !safe_parts_ok(f.path, f.host_abs) { return move out; }", "{ return move out; }"),
    ("one_branch_trunc", "(excluded_at(ctx.branch_excluded, f.path) >= 0 || ctx.branch_truncated) {", "(excluded_at(ctx.branch_excluded, f.path) >= 0) {"),
    ("one_not_present", "if !f.present { return move out; }", "if f.present { return move out; }"),
    ("one_protect_status", "source: Some(Source::Branch), status: Some(Status::Deleted), note: hits_note(Hits { mask: 512", "source: Some(Source::Branch), status: Some(Status::Added), note: hits_note(Hits { mask: 512"),
    ("one_unwanted", "if !f.wanted { return move out; }\n      wanted = true;", "wanted = true;"),
    ("one_deleted_wanted", "if deleted { wanted = false; } else {", "if deleted { wanted = true; } else {"),
    ("one_matches", "if f.matches { return move out; }", "if false && f.matches { return move out; }"),
    ("one_unknown_all", "if ctx.unknown_all { h = hits_add(h, 8); }", "if ctx.unknown_all { h = hits_add(h, 7); }"),
    ("one_overlap", "if ctx.overlap_all || f.overlap { h = hits_add(h, 7); }", "if f.overlap { h = hits_add(h, 7); }"),
    ("one_origin_path", "let use_o: bool = f.origin_path && o.yes;", "let use_o: bool = o.yes;"),
    ("one_use_b", "let use_b: bool = !use_o && from_branch && b.yes;", "let use_b: bool = !use_o && b.yes;"),
    ("one_use_d", "let use_d: bool = !use_o && !use_b && from_branch && d.yes;", "let use_d: bool = !use_o && !use_b && d.yes;"),
    ("one_judge", "if in_list(ctx.judge_changed, f.path) { h = hits_add(h, 6); }", "if in_list(ctx.judge_changed, f.path) { h = hits_add(h, 5); }"),
    ("one_source", "let source: Source = if from_branch { Source::Branch } else { Source::Origin };", "let source: Source = if from_branch { Source::Origin } else { Source::Branch };"),
    ("one_key", "let key: i64 = if primary == 1 { h.k1 } else { h.k0 };", "let key: i64 = if primary == 1 { h.k0 } else { h.k1 };"),
    ("one_action", "let action: Act = if wanted { Act::Write } else { Act::Trash };", "let action: Act = if wanted { Act::Trash } else { Act::Write };"),
    ("one_group", "Act::Trash => Group::Trash, Act::Write => Group::Restore }", "Act::Trash => Group::Restore, Act::Write => Group::Trash }"),
    ("one_temp", "temporary: h.temp, source: Some(source)", "temporary: false, source: Some(source)"),
    ("one_chain_scan", "if string_eq(vec_get::<Change>(item.changes, c).path, f.path) { h = apply_rec(h, item, ctx, mine); }", "if string_eq(vec_get::<Change>(item.changes, c).path, f.path) && c == 0 { h = apply_rec(h, item, ctx, mine); }"),
    ("items_mine", "mine = vec_push::<String>(move mine, own(ctx.branch_id));", "mine = vec_push::<String>(move mine, own(ctx.origin_id));"),
    ("chain_first", "opt_is(item.prev, target) } else", "opt_is(item.prev, item.id) } else"),
    ("chain_broken_flag", "if !want || item.overflow || item.broken { unknown = true; }", "if !want || item.overflow { unknown = true; }"),
    ("chain_judge_broken", "let mut unknown: bool = judge.broken ||", "let mut unknown: bool = false ||"),
    ("chain_judge_overflow", "if judge.overflow || !last_ok { unknown = true; }", "if !last_ok { unknown = true; }"),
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
    hand = signatures(HERE / "hand/applyjudge.rs")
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
    harness.write_text(template.replace("@SOL@", str(binding)).replace("@HAND@", str(HERE / "hand/applyjudge.rs")))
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


CELLS = (("items_M", 2000), ("items_L", 20), ("items_tiny", 100000), ("paths_M", 2000), ("chain_M", 2000),
         ("limit_tiny", 500000))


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
    parser.add_argument("--lair-copy", type=Path, help="checkout or directory containing the pinned src/backend/file-restore.ts")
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
                    for diff in diffs[:12]:
                        print(repr(diff)[:500])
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
