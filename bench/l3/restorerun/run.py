#!/usr/bin/env python3
"""Run the restore run / settle / marks (LMAP-VA) benchmark on rs/rust and rs/llvm."""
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
    ('ru_session', 'return string_eq(existing_session, session) && existing_kind == kind;', 'return existing_kind == kind;'),
    ('ru_kind', 'return string_eq(existing_session, session) && existing_kind == kind;', 'return string_eq(existing_session, session);'),
    ('pg_ok', 'if !ok {\n    return PlanGate::Refused;', 'if ok {\n    return PlanGate::Refused;'),
    ('pg_hash', 'if !string_eq(hash, plan_hash) {', 'if string_eq(hash, plan_hash) {'),
    ('rw_group', 'item.group != Group::Protect ||', 'item.group == Group::Restore ||'),
    ('rw_kept', '((!kept || has_action(item.would_do))', '((kept || has_action(item.would_do))'),
    ('rw_would', '((!kept || has_action(item.would_do))', '((!kept || true)'),
    ('rw_set', ' && set_contains::<ref str>(set, item.path));', ');'),
    ('rw_first', 'let mut j: usize = 0;\n  while j < len(overwrite)', 'let mut j: usize = 1;\n  while j < len(overwrite)'),
    ('rw_copy', 'would_do: copy_action(item.would_do) });', 'would_do: None });'),
    ('ao_group', 'if item.group == Group::Trash {\n    return Action::Trash;', 'if item.group == Group::Protect {\n    return Action::Trash;'),
    ('ao_would', 'if a == Action::Trash {\n        return Action::Trash;', 'if a == Action::Write {\n        return Action::Trash;'),
    ('pr_outcome', 'outcome: Outcome::Pending, reason: None });', 'outcome: Outcome::Unknown, reason: None });'),
    ('pr_action', 'action: action_of(item), outcome: Outcome::Pending', 'action: Action::Write, outcome: Outcome::Pending'),
    ('ro_empty', 'if n == 0 || rel[0] == 47 {', 'if n == 0 {'),
    ('ro_dot0', 'rel[0] == 46 && rel[1] == 46', 'rel[0] == 46 && rel[1] == 47'),
    ('ro_dotdot', 'return n >= 2 &&', 'return n >= 3 &&'),
    ('ro_sep', '(n == 2 || rel[2] == 47)', '(n == 2 || rel[2] == 46)'),
    ('os_outcome', 'outcome: Outcome::Skipped, reason: Some(string_from("작업 폴더', 'outcome: Outcome::Unknown, reason: Some(string_from("작업 폴더'),
    ('os_text', '"작업 폴더 밖 경로라 휴지통으로 옮기지 못했어."', '"작업 폴더 밖 경로라 휴지통으로 옮기지 못했어"'),
    ('wr_empty', 'if len(r) > 0 && len(r) <= 1099511627000 {', 'if len(r) <= 1099511627000 {'),
    ('wr_space', 's = string_push_char(move s, 32);', 's = string_push_char(move s, 33);'),
    ('se_pending', 'if item.outcome != Outcome::Pending {', 'if item.outcome == Outcome::Written {'),
    ('se_unknown', '} else if g.unknown {', '} else if !g.unknown {'),
    ('se_trash_first', 'if g.trashed {\n              out', 'if g.trashed && !g.unknown {\n              out'),
    ('se_unknown_text', '"휴지통 이동 결과를 받지 못해 옮겼는지 알 수 없어."', '"휴지통 이동 결과를 받지 못해 옮겼는지 알 수 없어"'),
    ('se_changed', '} else if set_contains::<ref str>(moved_away, rel) {', '} else if !set_contains::<ref str>(moved_away, rel) {'),
    ('se_changed_text', '"그사이 바뀌어 옮기지 않았어."', '"그사이 바뀌어 옮기지 않았어"'),
    ('se_fail_reason', 'with_reason("휴지통으로 옮기지 못했어.", g.reason)) });\n            }\n          } else {', 'with_reason("휴지통으로 옮기지 못했어.", None)) });\n            }\n          } else {'),
    ('se_timed', 'if timed_out {', 'if !timed_out {'),
    ('se_timed_text', '"화면이 휴지통 결과를 알리지 않아 옮겼는지 알 수 없어."', '"화면이 휴지통 결과를 알리지 않아 옮겼는지 알 수 없어"'),
    ('se_missing_text', '"휴지통 결과에 이 파일이 없어 옮겼는지 알 수 없어."', '"휴지통 결과에 이 파일이 없어 옮겼는지 알 수 없어"'),
    ('se_changed_set', 'let _fresh: bool = set_insert::<ref str>(inout moved_away, vec_get::<String>(changed, j));', 'let _fresh: bool = true;'),
    ('se_stride', 'g_at = g_at + 1;\n  }\n  let mut moved_away', 'g_at = g_at + 2;\n  }\n  let mut moved_away'),
    ('la_unknown', 'if item.outcome == Outcome::Unknown {', 'if item.outcome != Outcome::Written {'),
    ('la_g_unknown', 'if !g.unknown {\n              touched', 'if true {\n              touched'),
    ('la_trashed', 'if g.trashed {\n                moved = true;', 'if !g.trashed {\n                moved = true;'),
    ('la_confirmed', 'confirmed = vec_push::<String>(move confirmed, string_from(item.path));', 'let _c: bool = true;'),
    ('la_reason', 'with_reason("휴지통으로 옮기지 못했어.", g.reason)) });\n              }', 'with_reason("휴지통으로 옮기지 못했어.", None)) });\n              }'),
    ('la_stride', 'g_at = g_at + 1;\n  }\n  let mut out: Vec<FileResult> = vec_new::<FileResult>();\n  vec_reserve::<FileResult>(inout out, len(results));\n  let mut confirmed', 'g_at = g_at + 2;\n  }\n  let mut out: Vec<FileResult> = vec_new::<FileResult>();\n  vec_reserve::<FileResult>(inout out, len(results));\n  let mut confirmed'),
    ('lp_old_dedup', 'if set_insert::<ref str>(inout seen, o) {', 'let _x: bool = set_insert::<ref str>(inout seen, o);\n    if true {'),
    ('lp_deleted', 'if vec_get::<bool>(deleted, j) {', 'if !vec_get::<bool>(deleted, j) {'),
    ('lp_conf_dedup', 'if set_insert::<ref str>(inout seen, c) {', 'let _x: bool = set_insert::<ref str>(inout seen, c);\n      if true {'),
    ('vc_written', 'if o == Outcome::Written {', 'if o == Outcome::Pending {'),
    ('vc_trashed', 'trashed = trashed + 1;', 'skipped = skipped + 1;'),
    ('vc_unknown', '} else if o == Outcome::Unknown {', '} else if o == Outcome::Pending {'),
    ('rm_stage', 'if stage == Stage::Done {', 'if stage != Stage::Failed {'),
    ('rm_kind', 'if kind == Kind::Rewind && m.kind == Kind::Rewind', 'if m.kind == Kind::Rewind'),
    ('rm_mkind', 'if kind == Kind::Rewind && m.kind == Kind::Rewind', 'if kind == Kind::Rewind && m.kind != Kind::Apply'),
    ('rm_interrupted', 'm.stage == Stage::Interrupted', 'm.stage != Stage::Done'),
    ('rm_target', 'opt_same(m.target_turn, target_turn) && ', ''),
    ('os_none', 'None => { return true; },', 'None => { return false; },'),
    ('rm_self', ' && !string_eq(m.id, op_id)', ''),
    ('rm_undo_empty', 'if len(u) > 0 && string_eq(m.id, u) {', 'if string_eq(m.id, u) {'),
    ('fm_eq', 'if string_eq(vec_get::<Mark>(marks, i).id, op_id) {', 'if !string_eq(vec_get::<Mark>(marks, i).id, op_id) {'),
    ('at_find', 'if string_eq(vec_get::<String>(turn_ids, i), b) {', 'if !string_eq(vec_get::<String>(turn_ids, i), b) {'),
    ('at_last', 'return Some(usize(len(turn_ids) - 1));', 'return Some(0);'),
    ('mt_500', 'cut_units(title, 0, len(title), 500)', 'cut_units(title, 0, len(title), 499)'),
    ('cu_astral', 'if c >= 240 { return 2; }', 'if c >= 224 { return 2; }'),
    ('cu_cont', 'if c >= 128 && c < 192 { return 0; }', 'if c >= 128 && c < 160 { return 0; }'),
    ('cu_gt', 'if units > max {', 'if units >= max {'),
    ('km_20', 'if total > 20 {', 'if total > 25 {'),
    ('rs_planned', 'if stage == Stage::Planned {\n    return Stage::Failed;', 'if stage == Stage::Planned {\n    return Stage::Interrupted;'),
    ('rs_writing', 'return Stage::Interrupted;\n  }\n  return stage;', 'return Stage::Failed;\n  }\n  return stage;'),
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
        params = re.sub(r"&'\w+\s*", "&", params)  # hand lifetimes (mark_title borrows its input)
        params = re.sub(r"\s+|&", "", params)
        params = re.sub(r"Vec<([^<>]*)>", r"[\1]", params)
        params = re.sub(r"(^|,)_", r"\1", params)
        functions[name] = (bool(public), params)
    return functions


def structure():
    pruv = signatures(HERE / "root.pruv")
    hand = signatures(HERE / "hand/restorerun.rs")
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
    harness.write_text(template.replace("@SOL@", str(binding)).replace("@HAND@", str(HERE / "hand/restorerun.rs")))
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


CELLS = (("run_work_M", 10), ("settle_M", 10), ("settle_L", 1), ("late_M", 10), ("view_counts_M", 10), ("resolve_marks_M", 100000),
         ("reuse_ok_tiny", 1000000), ("recover_stage_tiny", 1000000))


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
