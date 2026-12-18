#!/usr/bin/env python3
"""Run the folded app-action approval (LMAP-WZ: approvalBaseOf app-action branch) benchmark on rs/rust and rs/llvm."""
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
LAIR_COMMIT = "dc75b4738"
BACKENDS = ("rust", "llvm")
sys.dont_write_bytecode = True

# Each edit must match one source fragment. Boundaries in judge.mjs exercise these
# even when no random cases are requested.
MUTANTS = (
    ('width_off', 'let w: i64 = div_euclid(1420 - i64(reserved), sh) - 1;', 'let w: i64 = div_euclid(1420 - i64(reserved), sh) - 2;'),
    ('width_budget', 'let w: i64 = div_euclid(1420 - i64(reserved), sh)', 'let w: i64 = div_euclid(1500 - i64(reserved), sh)'),
    ('width_max', 'if w > 200 { return 200; }', 'if w > 200 { return 199; }'),
    ('width_min', 'return 16;\n}', 'return 17;\n}'),
    ('width_edge', 'if w > 16 { return usize(w); }', 'if w > 17 { return usize(w); }'),
    ('shown_max', 'if shown > 30 { shown = 30; }', 'if shown > 31 { shown = 31; }'),
    ('budget_total', '9000 - i64(base_size) - i64(keeps), view(more), ko);', '8999 - i64(base_size) - i64(keeps), view(more), ko);'),
    ('budget_keeps', '9000 - i64(base_size) - i64(keeps), view(more), ko);', '9000 - i64(base_size), view(more), ko);'),
    ('budget_used', 'budget = budget - i64(pv.used);', 'budget = budget - 0;'),
    ('reserved_keeps', 'reserved = reserved + ucap(more) + 1 + keeps;', 'reserved = reserved + ucap(more) + 1;'),
    ('reserved_more', 'reserved = reserved + ucap(more) + 1 + keeps;', 'reserved = reserved + 1 + keeps;'),
    ('reserved_nl', 'reserved = reserved + ucap(vec_get::<String>(lines, r)) + 1;', 'reserved = reserved + ucap(vec_get::<String>(lines, r));'),
    ('base_size_nl', 'base_size = base_size + ucap(line) + 1;', 'base_size = base_size + ucap(line);'),
    ('keeps_sum', 'keeps = keeps + plan_preview_keep_size(vec_get::<Step>(p.steps, i));', 'keeps = keeps + 0;'),
    ('keep_size_120', 'if len(raw) <= 1000000 && keeps_line(step.action, raw) { acc = acc + preview_size(raw, true); }', 'if len(raw) <= 1000000 && keeps_line(step.action, raw) { acc = acc + preview_size(raw, false); }'),
    ('state_waiting', 'pick(ko, "허용 기다리는 중", "Waiting for approval")', 'pick(ko, "허용 기다리는 중", "Waiting")'),
    ('state_running', 'running = true; state = string_push_str(move state, pick(ko, "실행 중", "Running"));', 'running = true; state = string_push_str(move state, pick(ko, "멈춤", "Running"));'),
    ('state_finished', 'pick(ko, "끝남", "Finished")', 'pick(ko, "끝남", "Done")'),
    ('state_stopped', 'PState::Stopped => { state = string_push_str(move state, pick(ko, "멈춤", "Stopped")); },', 'PState::Stopped => { state = string_push_str(move state, pick(ko, "끝남", "Stopped")); },'),
    ('state_rejected', 'pick(ko, "거절·취소됨", "Declined or cancelled")', 'pick(ko, "거절·취소됨", "Declined")'),
    ('stop_running', 'if is_true(p.stop_requested) && running {', 'if is_true(p.stop_requested) {'),
    ('stop_flag', 'if is_true(p.stop_requested) && running {', 'if running {'),
    ('summary_gate', 'if len(line) > 0 { out = vec_push::<String>(move out, move line); }', 'if len(line) >= 0 { out = vec_push::<String>(move out, move line); }'),
    ('summary_max', 'let line: String = first_line(s, 300);\n        if len(line) > 0', 'let line: String = first_line(s, 299);\n        if len(line) > 0'),
    ('irreversible_info', 'if is_true(a.irreversible) || any_irreversible_step(p) {', 'if any_irreversible_step(p) {'),
    ('irreversible_step', 'if is_true(a.irreversible) || any_irreversible_step(p) {', 'if is_true(a.irreversible) {'),
    ('problem_gate', 'if has_text(vec_get::<Step>(p.steps, k).problem) { return true; }', 'if k < 30 && has_text(vec_get::<Step>(p.steps, k).problem) { return true; }'),
    ('details_nl', 'o = lit(move o, "\\n");\n        let line: String = first_line(d, 300);', 'o = lit(move o, " ");\n        let line: String = first_line(d, 300);'),
    ('details_max', 'let line: String = first_line(d, 300);\n        o = lit(move o, view(line));', 'let line: String = first_line(d, 299);\n        o = lit(move o, view(line));'),
    ('more_gate', 'if len(p.steps) > shown { more = more_line(len(p.steps) - shown, ko); }', 'if len(p.steps) >= shown { more = more_line(len(p.steps) - shown, ko); }'),
    ('more_en', '" more steps"', '" more step"'),
    ('more_ko', 'o = string_push_str(move o, "단계");', 'o = string_push_str(move o, "개");'),
    ('plan_count', 'command = uint_val(move command, steps);', 'command = uint_val(move command, 3);'),
    ('plan_label', 'pick(ko, "앱 기능 계획", "App action plan")', 'pick(ko, "앱 기능 계획", "App action")'),
    ('keep_line_max', 'let body: String = first_line(raw, 120);\n  let mut line: String = string_new();\n  line = string_push_str(move line, "   ");', 'let body: String = first_line(raw, 119);\n  let mut line: String = string_new();\n  line = string_push_str(move line, "   ");'),
    ('phone_cut', 'out = vec_push::<String>(move out, cut(l, width));', 'out = vec_push::<String>(move out, cut(l, width + 1));'),
    ('phone_more', 'if len(more) > 0 { out = vec_push::<String>(move out, string_from(more)); }', 'if len(more) > 1000 { out = vec_push::<String>(move out, string_from(more)); }'),
    ('preview_room', 'if budget > 0 { room = 600; if budget < 600 { room = usize(budget); } }', 'if budget > 0 { room = 599; if budget < 599 { room = usize(budget); } }'),
    ('preview_fit', '} else if size <= room - used {', '} else if size < room - used {'),
    ('preview_note', 'pick(ko, "   … (미리보기 줄임)", "   … (preview shortened)")', 'pick(ko, "   … (미리보기 줄임)", "   … (preview short)")'),
    ('preview_max', 'if keep { max = 120; }\n      let body: String = first_line(raw, max);', 'if keep { max = 121; }\n      let body: String = first_line(raw, max);'),
    ('step_number', 'let line: String = plan_step_line(vec_get::<Step>(p.steps, i), i + 1, ko);', 'let line: String = plan_step_line(vec_get::<Step>(p.steps, i), i, ko);'),
    ('step_cut', 'return cut(out, 300);', 'return cut(out, 299);'),
    ('step_problem', 'let line: String = first_line(problem, 160);', 'let line: String = first_line(problem, 159);'),
    ('step_result', 'let line: String = first_line(result, 160);', 'let line: String = first_line(result, 161);'),
    ('step_irrev', 'pick(ko, "되돌릴 수 없음", "cannot be undone")', 'pick(ko, "되돌릴 수 없음", "cannot undo")'),
    ('step_target_gate', 'if len(target) > 0 && len(target) <= 100000 {', 'if len(target) >= 0 && len(target) <= 100000 {'),
    ('step_skipped', 'SStatus::Skipped => { out = string_push_str(move out, pick(ko, "건너뜀", "skipped")); },', 'SStatus::Skipped => { out = string_push_str(move out, pick(ko, "실패", "skipped")); },'),
    ('step_notrun', 'pick(ko, "실행 안 함", "not run")', 'pick(ko, "실행 안 함", "not-run")'),
    ('chain_sep', 'if i > 0 { line = lit(move line, " → "); }', 'if i > 0 { line = lit(move line, ", "); }'),
    ('chain_name_max', 'let short: String = cut(name, 80);', 'let short: String = cut(name, 79);'),
    ('chain_next_max', 'let body: String = first_line(next, 300);', 'let body: String = first_line(next, 299);'),
    ('chain_path_gate', 'if len(c.path) > 0 {', 'if len(c.path) > 1 {'),
    ('chain_count', 'count = uint_val(move count, c.count);\n  count = string_push_str(move count, "/");', 'count = uint_val(move count, c.limit);\n  count = string_push_str(move count, "/");'),
    ('chain_extend', 'extend = uint_val(move extend, c.extend);', 'extend = uint_val(move extend, c.count);'),
    ('single_targets_sep', 'if i > 0 { line = lit(move line, ", "); }', 'if i > 0 { line = lit(move line, ","); }'),
    ('single_change_arrow', 'line = string_push_str(move line, " → ");\n    line = string_push_str(move line, lim(c.to));', 'line = string_push_str(move line, "→");\n    line = string_push_str(move line, lim(c.to));'),
    ('single_undo_gate', 'if is_true(a.irreversible) || !has_text(a.undo) {', 'if !has_text(a.undo) {'),
    ('single_undo_irrev', 'if is_true(a.irreversible) || !has_text(a.undo) {', 'if is_true(a.irreversible) {'),
    ('single_details_cut', 'details = Some(cut(d, 2000));', 'details = Some(cut(d, 1999));'),
    ('single_pieces', 'while i <= n && cnt < 6\n', 'while i <= n && cnt < 7\n'),
    ('single_piece_max', 'first_line(piece(d, s, i), 200)', 'first_line(piece(d, s, i), 199)'),
    ('single_newline', 'if i == n || d[i] == 10 {', 'if i == n || d[i] == 13 {'),
    ('single_action', 'command = string_push_str(move command, " (");', 'command = string_push_str(move command, " [");'),
    ('summary_first', 'let line: String = first_line(command, 150);', 'let line: String = first_line(command, 149);'),
    ('summary_line', 'let line: String = first_line(command, 150);', 'let line: String = first_line(command, 149);'),
    ('summary_label', 'pick(ko, "명령 승인", "Command approval")', 'pick(ko, "명령 승인", "Command")'),
    ('reason_start', 'out = push_line(move out, k == 1, vec_get::<String>(lines, k));', 'out = push_line(move out, k == 2, vec_get::<String>(lines, k));'),
    ('reason_end', 'while k <= n_reasons\n', 'while k < n_reasons\n'),
    ('word_accepted', '"허용함", "allowed"', '"거절함", "allowed"'),
    ('word_expired', '"만료됨", "expired"', '"만료됨", "declined"'),
    ('lang_ko', 'Lang::Ko => { ko = true; },', 'Lang::Ko => { ko = false; },'),
    ('plan_first', 'if let Some(p) = a.plan { return plan_fold(a, p, status, ko); }', 'if let Some(c) = a.chain { return chain_fold(a, c, status, ko); }\n  if let Some(p) = a.plan { return plan_fold(a, p, status, ko); }'),
    ('push_nl', 'if !first { o = lit(move o, "\\n"); }', 'if !first { o = lit(move o, "\\r"); }'),
    ('phone_limit', 'size + u + 1 > 1420', 'size + u + 1 >= 1420'),
    ('lit_guard', 'if len(o) + len(s) <= 549755813888 { o = string_push_str(move o, s); }', 'if len(o) + len(s) < 549755813888 { o = string_push_str(move o, s); }'),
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
    expected, inputs, pruv_off = [], [], []
    kinds, known = Counter(), Counter()
    # Split only on LF. JSON strings can contain U+2028 or U+2029.
    for row in result.stdout.rstrip("\n").split("\n"):
        spec, lair, packet = row.split("\t")
        spec, lair = json.loads(spec), json.loads(lair)
        tag, kind, _ = (packet + " ").split(" ", 2)
        # KD-TN1 (a cut inside a surrogate pair: Lair keeps a lone surrogate, UTF-8 text writes U+FFFD): the spec lane is the
        # well-formed text; every other row must agree.
        tags = [] if tag == "-" else tag.split(",")
        if (spec != lair) != bool(tags) or any(t != "KD-TN1" for t in tags):
            raise RuntimeError(f"Unexplained spec/Lair difference at row {len(expected) + 1} (tag {tag})")
        for t in tags:
            known[t] += 1
        expected.append("x" + spec.encode("utf-8").hex())
        inputs.append(packet.split(" ", 1)[1])
        pruv_off.append(False)
        kinds[kind] += 1
    path = scratch / "cases.txt"
    path.write_text("\n".join(inputs) + "\n", encoding="ascii")
    print(f"judge: {len(expected)} cases {dict(kinds)}, known differences {dict(known)}")
    return path, expected, inputs, pruv_off


def signatures(path):
    functions = {}
    for match in re.finditer(r"^(pub )?fn (\w+)(?:<[^>]*>)?\(([^)]*)\)", path.read_text(), re.M):
        public, name, params = match.groups()
        # Normalize borrowing conventions across the source languages.
        params = re.sub(r"(^|,)\s*(take|mut)\s+", r"\1", params)
        params = re.sub(r":\s*ref\s+", ":", params)
        params = re.sub(r"\s+|&", "", params)
        params = re.sub(r"Vec<([^<>]*)>", r"[\1]", params)
        params = re.sub(r"(^|,)_", r"\1", params)
        functions[name] = (bool(public), params)
    return functions


def structure():
    pruv = signatures(HERE / "root.pruv")
    hand = signatures(HERE / "hand/phonefold.rs")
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
    harness.write_text(template.replace("@SOL@", str(binding)).replace("@HAND@", str(HERE / "hand/phonefold.rs")))
    exe = out / "runner"
    run([rustc, "--edition=2021", "-O", *cfg, harness, "-o", exe, *link], env)
    return exe, ""


def differences(exe, case_data, env, lanes=("hand", "pruv")):
    packet, expected, inputs, pruv_off = case_data
    answers = run([exe, "cases", packet], env).stdout.splitlines()
    if len(answers) != len(expected):
        raise RuntimeError(f"Expected {len(expected)} answers, got {len(answers)}")
    for i, (expect, answer) in enumerate(zip(expected, answers), 1):
        left, right = answer.split("|")
        for lane, value in (("hand", left), ("pruv", right)):
            if lane in lanes and value != expect and not (lane == "pruv" and pruv_off[i - 1]):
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


CELLS = (("fold_of_S", 100000), ("fold_of_M", 2000), ("fold_of_L", 100), ("fold_of_C", 10000))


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
    parser.add_argument("--lair-copy", type=Path, help="checkout or directory containing the pinned src/remote/phone-shapes.ts")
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
