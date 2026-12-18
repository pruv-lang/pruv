#!/usr/bin/env python3
"""Run the restore-judge benchmark on rs/rust and rs/llvm."""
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
LAIR_COMMIT = "b5bfc4fc3"
BACKENDS = ("rust", "llvm")
sys.dont_write_bytecode = True

# Each edit must match one source fragment. Boundaries in judge.mjs exercise these
# even when no random cases are requested.
MUTANTS = (
    ("first_units", "if units + w > 80 { over", "if units + w > 81 { over"),
    ("first_wide", "let w: usize = if b >= 240 { 2 } else { 1 };", "let w: usize = if b >= 241 { 2 } else { 1 };"),
    ("first_empty", 'return string_from("(첨부만)");', 'return string_new();'),
    ("chain_broken", "if !want || item.overflow || item.broken { unknown = true; }", "if !want || item.overflow { unknown = true; }"),
    ("chain_judge_broken", "let mut unknown: bool = judge.broken ||", "let mut unknown: bool = false ||"),
    ("chain_judge_overflow", "if judge.overflow || !last_ok { unknown = true; }", "if !last_ok { unknown = true; }"),
    ("peer_interleaved", "r.peers_overflow || r.slot_overflow || r.interleaved", "r.peers_overflow || r.slot_overflow"),
    ("peer_first", "if len(r.peers) > 0 { return Some(own(vec_get::<String>(r.peers, 0))); }", "if len(r.peers) > 1 { return Some(own(vec_get::<String>(r.peers, 0))); }"),
    ("with_me_self", "if in_list(mine, r.session_id) { return false; }", "if in_list(mine, r.session_id) { return true; }"),
    ("diff_unconfirmed", "before_unconfirmed[first] == 0 && baseline_has", "baseline_has"),
    ("others_outside", "if !outside && !string_eq(r.session_id, session_id)", "if !string_eq(r.session_id, session_id)"),
    ("base_op", "Stage::Op => match r.owner { Owner::Outside => true, _ => false }, _ => false };", "Stage::Op => true, _ => false };"),
    ("late_deleted", " && in_list(ctx.late_paths, path) && change_deleted(item, path) {", " && in_list(ctx.late_paths, path) {"),
    ("late_paths", "opt_text_is(ctx.late_snapshot, item.id) && in_list(ctx.late_paths, path) &&", "opt_text_is(ctx.late_snapshot, item.id) &&"),
    ("op_mine", "opt_text_is(item.op_id, ctx.op_id) } else", "opt_text_is(item.made_session, ctx.op_id) } else"),
    ("rewind_turn", "if ctx.has_op || !in_list(rewind_turns, item.turn_id) { return hits_add(g, 5); }", "if !in_list(rewind_turns, item.turn_id) { return hits_add(g, 5); }"),
    ("mixed_code", "if item.mixed { g = hits_add(g, 3); }", "if item.mixed { g = hits_add(g, 4); }"),
    ("unconfirmed_code", "if item.unconfirmed { g = hits_add(g, 4); }", "if item.unconfirmed { g = hits_add(g, 3); }"),
    ("session_other", "if !string_eq(item.session_id, ctx.session_id) { return add_from(", "if string_eq(item.session_id, ctx.session_id) { return add_from("),
    ("shared_first", "if shared_with_me(item, mine) { return add_from(h, 1, true,", "if false && shared_with_me(item, mine) { return add_from(h, 1, true,"),
    ("title_first", "if has_bit(h.mask, code) { return h; }\n  let h2", "if has_bit(h.mask, code) && false { return h; }\n  let h2"),
    ("disk_status", "if on_disk { return move out; }", "if !on_disk { return move out; }"),
    ("excluded_edge", "if excluded_at(ctx.excluded, path) >= 0 { return move out; }", "if excluded_at(ctx.excluded, path) > 0 { return move out; }"),
    ("truncated_status", "if status == 1 && ctx.excluded_truncated", "if status == 0 && ctx.excluded_truncated"),
    ("unknown_all", "if unknown_all { h = hits_add(h, 8); }", "if unknown_all { h = hits_add(h, 7); }"),
    ("overlap_all", "if ctx.overlap_all || in_list(ctx.overlap_abs, abs)", "if in_list(ctx.overlap_abs, abs)"),
    ("unexplained", "if !explained && !ctx.no_after {", "if !explained {"),
    ("no_after_same", "if !same { h = hits_add(h, 6); }", "if same { h = hits_add(h, 6); }"),
    ("judge_changed", "} else if in_changes(judge.changes, path) {", "} else if !in_changes(judge.changes, path) {"),
    ("title_key", "let key: i64 = if primary == 1 { h.k1 } else { h.k0 };", "let key: i64 = if primary == 1 { h.k0 } else { h.k1 };"),
    ("rewind_from", "let mut k: i64 = if at < 0 { 0 } else { at };", "let mut k: i64 = if at < 0 { 1 } else { at };"),
    ("rewind_canceled", "if at < 0 && opt_some(ctx.target_turn) && opt_both_eq", "if at < -1 && opt_some(ctx.target_turn) && opt_both_eq"),
    ("sort_order", "return str_cmp(a.path, b.path);", "return str_cmp(b.path, a.path);"),
    ("op_written", "if (!ctx.has_op || in_list(ctx.written, c.path))", "if (in_list(ctx.written, c.path))"),
    ("trash_present", "t.present && t.readable && !t.same {", "t.present && t.readable {"),
    ("peer_empty_id", "add_from(g, 1, len(vec_get::<String>(item.peers, 0)) > 0,", "add_from(g, 1, true,"),
    ("trash_missing", "if safe_parts_ok(t.path, t.host_abs) && !t.present && t.readable {", "if safe_parts_ok(t.path, t.host_abs) && !t.present {"),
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
    hand = signatures(HERE / "hand/restorejudge.rs")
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
    harness.write_text(template.replace("@SOL@", str(binding)).replace("@HAND@", str(HERE / "hand/restorejudge.rs")))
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


CELLS = (("judge_M", 2000), ("judge_tiny", 100000), ("first_M", 100000), ("first_tiny", 200000), ("peer_M", 200000),
         ("chain_M", 100000), ("diff_M", 100000))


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
