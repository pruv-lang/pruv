#!/usr/bin/env python3
"""Run the phone approval view (LMAP-WT: appActionOf, putAnsweredBy) benchmark on rs/rust and rs/llvm."""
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
    ('status_skipped', 'SStatus::Skipped => { o = lit(move o, "\\"skipped\\""); },', 'SStatus::Skipped => { o = lit(move o, "\\"not-run\\""); },'),
    ('status_notrun', 'SStatus::NotRun => { o = lit(move o, "\\"not-run\\""); },', 'SStatus::NotRun => { o = lit(move o, "\\"skipped\\""); },'),
    ('pstate_stopped', 'PState::Stopped => { o = lit(move o, "\\"stopped\\""); },', 'PState::Stopped => { o = lit(move o, "\\"running\\""); },'),
    ('pstate_rejected', 'PState::Rejected => { o = lit(move o, "\\"rejected\\""); },', 'PState::Rejected => { o = lit(move o, "\\"finished\\""); },'),
    ('over_edge', 'return units(text) > max;', 'return units(text) >= max;'),
    ('flag_false', 'if b { o = lit(move o, "true"); } else { o = lit(move o, "false"); }', 'if b { o = lit(move o, "true"); }'),
    ('raw_key', 'o = lit(move o, key);\n    o = lit(move o, t);', 'o = lit(move o, t);'),
    ('fit_clipped_flag', 'if clip { st.truncated = true; st.clipped = true; }', 'if clip { st.truncated = true; }'),
    ('fit_truncated_flag', 'if clip { st.truncated = true; st.clipped = true; }', 'if clip { st.clipped = true; }'),
    ('fit_reset', 'st.clipped = false;\n  if let Some(t) = v {', 'if let Some(t) = v {'),
    ('keep_merge', 'string_eq(action, "request.worktree-merge") ||', 'string_eq(action, "request.worktree-mergee") ||'),
    ('keep_add', '|| string_eq(action, "request.add-project")', '|| string_eq(action, "request.add-projects")'),
    ('preview_room', 'let mut room: usize = 600;', 'let mut room: usize = 599;'),
    ('preview_edge', 'if keep || line_units + 1 <= room {', 'if keep || line_units + 1 < room {'),
    ('preview_keep_room', 'if !keep { room = room - (line_units + 1); }', 'room = room - (line_units + 1);'),
    ('preview_clip_trunc', 'if clip { st.truncated = true; }\n    let mut line_units', 'let mut line_units'),
    ('preview_drop_trunc', '} else {\n      st.truncated = true;\n    }\n  }\n  if any', '} else {\n    }\n  }\n  if any'),
    ('preview_line_max', 'st.out = fit_val(move st.out, raw, 200, clip);', 'st.out = fit_val(move st.out, raw, 199, clip);'),
    ('preview_clip_len', 'if clip { line_units = 200; }', 'if clip { line_units = 199; }'),
    ('preview_clip_test', 'let clip: bool = u > 200;', 'let clip: bool = u > 201;'),
    ('preview_open', '",\\"preview\\":["', '",\\"previews\\":["'),
    ('step_problem_gate', 'if !problem_clip { st.out = put_i18n(move st.out, ",\\"problemI18n\\":", s.problem_i18n); }', 'st.out = put_i18n(move st.out, ",\\"problemI18n\\":", s.problem_i18n);'),
    ('step_result_gate', 'if !result_clip { st.out = put_i18n(move st.out, ",\\"resultI18n\\":", s.result_i18n); }', 'st.out = put_i18n(move st.out, ",\\"resultI18n\\":", s.result_i18n);'),
    ('step_gate_swap', 'if !result_clip { st.out = put_i18n(move st.out, ",\\"resultI18n\\":"', 'if !problem_clip { st.out = put_i18n(move st.out, ",\\"resultI18n\\":"'),
    ('step_problem_max', 'st = put_fit(move st, ",\\"problem\\":", s.problem, 300);', 'st = put_fit(move st, ",\\"problem\\":", s.problem, 299);'),
    ('step_result_max', 'st = put_fit(move st, ",\\"result\\":", s.result, 300);', 'st = put_fit(move st, ",\\"result\\":", s.result, 301);'),
    ('step_target', 'st.out = put(move st.out, ",\\"target\\":", s.target);', 'st.out = put(move st.out, ",\\"target\\":", s.problem);'),
    ('step_irrev', 'st.out = put_flag(move st.out, ",\\"irreversible\\":", s.irreversible);', 'st.out = lit(move st.out, "");'),
    ('plan_steps_max', 'if shown > 30 { shown = 30; st.truncated = true; }', 'if shown > 31 { shown = 31; st.truncated = true; }'),
    ('plan_steps_trunc', 'if shown > 30 { shown = 30; st.truncated = true; }', 'if shown > 30 { shown = 30; }'),
    ('plan_stop', 'st.out = put_flag(move st.out, ",\\"stopRequested\\":", p.stop_requested);', 'st.out = lit(move st.out, "");'),
    ('plan_summary_max', 'st = put_fit(move st, ",\\"summary\\":", p.summary, 300);', 'st = put_fit(move st, ",\\"summary\\":", p.summary, 200);'),
    ('plan_title', 'st.out = lit(move st.out, ",\\"title\\":");\n  st.out = text_val(move st.out, p.title);', 'st.out = lit(move st.out, ",\\"title\\":");\n  st.out = text_val(move st.out, p.id);'),
    ('chain_limit', 'st.out = uint_val(move st.out, c.limit);', 'st.out = uint_val(move st.out, c.extend);'),
    ('chain_next_max', 'st = put_fit(move st, ",\\"next\\":", c.next, 300);', 'st = put_fit(move st, ",\\"next\\":", c.next, 200);'),
    ('chain_path_comma', 'if i > 0 { st.out = lit(move st.out, ","); }\n    st.out = text_val(move st.out, vec_get::<Line>(c.path, i).text);', 'st.out = text_val(move st.out, vec_get::<Line>(c.path, i).text);'),
    ('targets_comma', 'if i > 0 { st.out = lit(move st.out, ","); }\n      st.out = text_val(move st.out, vec_get::<Line>(t.items, i).text);', 'st.out = text_val(move st.out, vec_get::<Line>(t.items, i).text);'),
    ('change_to', 'st.out = text_val(move st.out, c.to);', 'st.out = text_val(move st.out, c.from);'),
    ('change_from_i18n', 'st.out = put_raw(move st.out, ",\\"fromI18n\\":", c.from_i18n_json);', 'st.out = put_raw(move st.out, ",\\"fromI18n\\":", c.to_i18n_json);'),
    ('undo_i18n', 'st.out = put_raw(move st.out, ",\\"undoI18n\\":", a.undo_i18n_json);', 'st.out = lit(move st.out, "");'),
    ('external', 'st.out = put_flag(move st.out, ",\\"external\\":", a.external);', 'st.out = put_flag(move st.out, ",\\"external\\":", a.irreversible);'),
    ('details_max', 'st = put_fit(move st, ",\\"details\\":", a.details, 2000);', 'st = put_fit(move st, ",\\"details\\":", a.details, 1999);'),
    ('details_gate', 'if !st.clipped { st.out = put_raw(move st.out, ",\\"detailsI18n\\":", a.details_i18n_json); }', 'st.out = put_raw(move st.out, ",\\"detailsI18n\\":", a.details_i18n_json);'),
    ('details_absent', 'if let Some(d) = a.details {\n    st = put_fit', 'if true {\n    st = put_fit'),
    ('truncated_key', '",\\"truncated\\":true"', '",\\"truncated\\":1"'),
    ('truncated_gate', 'if st.truncated { st.out', 'if !st.truncated { st.out'),
    ('device_name_empty', 'None => { o = lit(move o, "\\"\\""); },\n  }\n  o = lit(move o, "}");', 'None => {},\n  }\n  o = lit(move o, "}");'),
    ('device_key', '"{\\"by\\":\\"device\\",\\"deviceId\\":"', '"{\\"by\\":\\"device\\",\\"device\\":"'),
    ('pc_text', '"{\\"by\\":\\"pc\\"}"', '"{\\"by\\":\\"host\\"}"'),
    ('who_local', 'AFrom::Local => { return Who::Pc; },', 'AFrom::Local => { return Who::Nobody; },'),
    ('who_device_none', 'if has_device { return Who::Device; }\n          return Who::Nobody;', 'return Who::Device;'),
    ('who_old_nobody', 'if !present(by) && !has_device { return Who::Nobody; }', 'if !present(by) { return Who::Nobody; }'),
    ('who_old_device', 'if has_device { return Who::Device; }\n      if host_text(by)', 'if host_text(by) { return Who::Pc; }\n      if has_device { return Who::Device; }\n      if host_text(by)'),
    ('who_host_text', 'return string_eq(t, "호스트 창");', 'return string_eq(t, "호스트창");'),
    ('present_empty', 'Some(t) => { return len(t) > 0; },', 'Some(t) => { return true; },'),
    ('lit_guard', 'if len(o) + len(s) <= 549755813888 { o = string_push_str(move o, s); }', 'if len(o) + len(s) < 549755813888 { o = string_push_str(move o, s); }'),
    ('wire_len', 'units(w.key) > 200', 'units(w.key) > 199'),
    ('wire_empty', 'if len(w.key) == 0 || units', 'if units'),
    ('wire_num', 'ArgVal::Num(t) => { if !finite(t) { return false; } },', 'ArgVal::Num(t) => {},'),
    ('esc_quote', 'if c == 34 { s = string_push_str(move s, "\\\\\\""); }', 'if c == 34 { s = string_push_str(move s, "\\""); }'),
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
    hand = signatures(HERE / "hand/actview.rs")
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
    harness.write_text(template.replace("@SOL@", str(binding)).replace("@HAND@", str(HERE / "hand/actview.rs")))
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


CELLS = (("app_action_of_S", 100000), ("app_action_of_M", 2000), ("app_action_of_L", 100), ("answered_by_of_S", 1000000))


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
    parser.add_argument("--lair-copy", type=Path, help="checkout or directory containing the pinned src/remote/phone-shapes.ts, src/shared/i18n/wire.ts and src/logic/answered-source.ts")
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
