#!/usr/bin/env python3
"""Run the plan finish values (LMAP-WU: runPlan finish block, smallSummary, completedSteps) benchmark on rs/rust and rs/llvm."""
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
    ('aborted_done', 'planLineAborted\\",\\"args\\":{");\n          o = push_title_args(move o, e.given_title, e.plan_title);\n          o = lit(move o, ",\\"done\\":");\n          o = uint_val(move o, done);', 'planLineAborted\\",\\"args\\":{");\n          o = push_title_args(move o, e.given_title, e.plan_title);\n          o = lit(move o, ",\\"done\\":");\n          o = uint_val(move o, total);'),
    ('title_given_ko', 'if given { o = text_val(move o, plan_title); } else { o = lit(move o, "\\"앱 동작 계획\\""); }', 'if !given { o = text_val(move o, plan_title); } else { o = lit(move o, "\\"앱 동작 계획\\""); }'),
    ('status_notrun', 'SStatus::NotRun => { o = lit(move o, "\\"not-run\\""); },', 'SStatus::NotRun => { o = lit(move o, "\\"skipped\\""); },'),
    ('summary_aborted_done', 'o = lit(move o, "The request stopped after ");\n                o = uint_val(move o, done);', 'o = lit(move o, "The request stopped after ");\n                o = uint_val(move o, total);'),
    ('status_pending', 'SStatus::Pending => { o = lit(move o, "\\"not-run\\""); },', 'SStatus::Pending => { o = lit(move o, "\\"pending\\""); },'),
    ('status_running', 'SStatus::Running => { o = lit(move o, "\\"not-run\\""); },', 'SStatus::Running => { o = lit(move o, "\\"running\\""); },'),
    ('status_done', 'SStatus::Done => { o = lit(move o, "\\"done\\""); },', 'SStatus::Done => { o = lit(move o, "\\"skipped\\""); },'),
    ('status_failed', 'SStatus::Failed => { o = lit(move o, "\\"failed\\""); },', 'SStatus::Failed => { o = lit(move o, "\\"not-run\\""); },'),
    ('status_skipped', 'SStatus::Skipped => { o = lit(move o, "\\"skipped\\""); },', 'SStatus::Skipped => { o = lit(move o, "\\"done\\""); },'),
    ('outcome_blocked', 'Outcome::Blocked => { o = lit(move o, "\\"blocked\\""); },', 'Outcome::Blocked => { o = lit(move o, "\\"conflict\\""); },'),
    ('outcome_conflict', 'Outcome::Conflict => { o = lit(move o, "\\"conflict\\""); },', 'Outcome::Conflict => { o = lit(move o, "\\"blocked\\""); },'),
    ('outcome_partial', 'Outcome::Partial => { o = lit(move o, "\\"partial\\""); },', 'Outcome::Partial => { o = lit(move o, "\\"failed\\""); },'),
    ('outcome_unknown', 'Outcome::Unknown => { o = lit(move o, "\\"unknown\\""); },\n  }\n  return move o;', 'Outcome::Unknown => { o = lit(move o, "\\"failed\\""); },\n  }\n  return move o;'),
    ('read_view', 'Effect::View => { return false; },', 'Effect::View => { return true; },'),
    ('read_change', 'Effect::Change => { return false; },', 'Effect::Change => { return true; },'),
    ('accepted_only', 'Outcome::Accepted => { return true; },', 'Outcome::Done => { return true; },'),
    ('outcome_at_edge', 'if at < len(steps) { return vec_get', 'if at <= len(steps) { return vec_get'),
    ('overall_ok', 'if all_ok { return lit(move o, "\\"done\\""); }', 'if all_ok { return lit(move o, "\\"partial\\""); }'),
    ('overall_done0', 'if done == 0 {', 'if done == 1 {'),
    ('overall_none0', 'None => { o = lit(move o, "\\"failed\\""); },\n        }\n      } else {', 'None => { o = lit(move o, "\\"partial\\""); },\n        }\n      } else {'),
    ('overall_unknown', 'Outcome::Unknown => { o = lit(move o, "\\"unknown\\""); },\n              _ =>', 'Outcome::Unknown => { o = lit(move o, "\\"partial\\""); },\n              _ =>'),
    ('overall_partial_found', '_ => { o = lit(move o, "\\"partial\\""); },\n            }\n          },', '_ => { o = push_outcome(move o, x); },\n            }\n          },'),
    ('overall_nofail', '    None => { o = lit(move o, "\\"partial\\""); },\n  }\n  return move o;\n}\n\n// `titleArgs`', '    None => { o = lit(move o, "\\"failed\\""); },\n  }\n  return move o;\n}\n\n// `titleArgs`'),
    ('title_ko_default', '"\\"앱 동작 계획\\""', '"\\"앱 동작\\""'),
    ('title_en_default', '"\\"App action plan\\""', '"\\"App action\\""'),
    ('title_given_en', 'o = lit(move o, ",\\"titleEn\\":");\n  if given', 'o = lit(move o, ",\\"titleEn\\":");\n  if !given'),
    ('line_all_skipped', 'if skipped > 0 { o = lit(move o, "{\\"key\\":\\"wireWork.appAction.planLineAllSkipped', 'if skipped > 1 { o = lit(move o, "{\\"key\\":\\"wireWork.appAction.planLineAllSkipped'),
    ('line_skipped_arg', 'if skipped > 0 {\n      o = lit(move o, ",\\"skipped\\":");', 'if skipped > 1 {\n      o = lit(move o, ",\\"skipped\\":");'),
    ('line_total', 'o = lit(move o, ",\\"total\\":");\n    o = uint_val(move o, total);', 'o = lit(move o, ",\\"total\\":");\n    o = uint_val(move o, done);'),
    ('line_names', 'o = lit(move o, ",\\"names\\":");\n    o = text_val(move o, names);', 'o = lit(move o, ",\\"names\\":");\n    o = text_val(move o, names_en);'),
    ('line_names_en', 'o = text_val(move o, names_en);\n    o = lit(move o, "}}");', 'o = text_val(move o, names);\n    o = lit(move o, "}}");'),
    ('line_user_done', 'planLineUser\\",\\"args\\":{");\n          o = push_title_args(move o, e.given_title, e.plan_title);\n          o = lit(move o, ",\\"done\\":");\n          o = uint_val(move o, done);', 'planLineUser\\",\\"args\\":{");\n          o = push_title_args(move o, e.given_title, e.plan_title);\n          o = lit(move o, ",\\"done\\":");\n          o = uint_val(move o, total);'),
    ('line_aborted_key', 'planLineAborted', 'planLineUser'),
    ('line_stopped_zero', 'None => { o = lit(move o, "0"); },', 'None => { o = lit(move o, "1"); },'),
    ('line_stopped_done', 'o = lit(move o, ",\\"done\\":");\n  o = uint_val(move o, done);\n  o = lit(move o, "}}");\n  return move o;', 'o = lit(move o, ",\\"done\\":");\n  o = uint_val(move o, total);\n  o = lit(move o, "}}");\n  return move o;'),
    ('line_failure_route', 'Stop::Failure => { o = push_stopped(move o, e, done, failed_step); },', 'Stop::Failure => { o = lit(move o, "{}"); },'),
    ('step_plus', 'if n < 1099511627776 { return Some(n + 1); }', 'if n < 1099511627776 { return Some(n); }'),
    ('names_sep', 'names = lit(move names, ", ");', 'names = lit(move names, ",");'),
    ('names_en_sep', 'names_en = lit(move names_en, ", ");', 'names_en = lit(move names_en, ",");'),
    ('titles_sep', 'titles = lit(move titles, ", ");', 'titles = lit(move titles, ",");'),
    ('names_number', 'names = uint_val(move names, i + 1);', 'names = uint_val(move names, i);'),
    ('titles_title', 'titles = lit(move titles, vec_get::<EndStep>(steps, i).title);', 'titles = lit(move titles, vec_get::<EndStep>(steps, i).title_en);'),
    ('names_title_ko', 'names = lit(move names, vec_get::<EndStep>(steps, i).title_ko);', 'names = lit(move names, vec_get::<EndStep>(steps, i).title_en);'),
    ('count_skipped', 'SStatus::Skipped => { skipped = skipped + 1; },', 'SStatus::Skipped => { done = done + 1; },'),
    ('all_read_init', 'let mut all_read: bool = true;', 'let mut all_read: bool = false;'),
    ('all_ok_stop', 'let all_ok: bool = no_stop(e.stop) && no_step(e.failed_at);', 'let all_ok: bool = no_step(e.failed_at);'),
    ('all_ok_step', 'let all_ok: bool = no_stop(e.stop) && no_step(e.failed_at);', 'let all_ok: bool = no_stop(e.stop);'),
    ('shown_lang', 'let shown: String = summary_text(total, done, skipped, accepted, e.stop, failed_step, e.text_language);', 'let shown: String = summary_text(total, done, skipped, accepted, e.stop, failed_step, e.language);'),
    ('summary_lang', 'let summary: String = summary_text(total, done, skipped, accepted, e.stop, failed_step, e.language);', 'let summary: String = summary_text(total, done, skipped, accepted, e.stop, failed_step, e.text_language);'),
    ('text_sep', 'text = lit(move text, " · ");', 'text = lit(move text, " - ");'),
    ('text_titles', 'if all_ok {\n    text = lit(move text, " ");\n    text = lit(move text, titles);', 'if all_ok {\n    text = lit(move text, titles);'),
    ('detail_clip', 'fit_val(move o, text, 300, over(text, 300))', 'fit_val(move o, text, 301, over(text, 301))'),
    ('detail_edge', 'fit_val(move o, text, 300, over(text, 300))', 'fit_val(move o, text, 299, over(text, 299))'),
    ('state_stopped', ',\\"allOk\\":false,\\"state\\":\\"stopped\\"', ',\\"allOk\\":false,\\"state\\":\\"finished\\"'),
    ('failed_step_key', '",\\"failedStep\\":"', '",\\"failed\\":"'),
    ('completed_first', 'if !first { o = lit(move o, ","); }', 'if first { o = lit(move o, ","); }'),
    ('completed_index', 'first = false;\n        o = uint_val(move o, i + 1);', 'first = false;\n        o = uint_val(move o, i);'),
    ('units_astral', 'if c >= 240 { n = n + 1; }', 'if c >= 248 { n = n + 1; }'),
    ('width3', 'else if c >= 224 { w = 3; }', 'else if c >= 225 { w = 3; }'),
    ('cut_split', 'if used + 1 == end { split = true; break; }', 'if used + 1 == end { break; }'),
    ('summary_skipped_ko', 'o = lit(move o, " (건너뜀 ");', 'o = lit(move o, " (건너뜀");'),
    ('summary_accepted_gate', 'if accepted > 0 {\n    o = lit(move o, " ");', 'if accepted > 1 {\n    o = lit(move o, " ");'),
    ('summary_user_done', 'o = lit(move o, "Stopped on request after ");\n                o = uint_val(move o, done);', 'o = lit(move o, "Stopped on request after ");\n                o = uint_val(move o, total);'),
    ('summary_none_stop', 'None => { o = failed_text(move o, failed_step, done, said); },\n    }\n  }', 'None => { o = lit(move o, "x"); },\n    }\n  }'),
    ('step_undefined', 'None => { o = lit(move o, "undefined"); },', 'None => { o = lit(move o, "0"); },'),
    ('small_stop', 'string_eq(action, "request.stop")', 'string_eq(action, "request.stopp")'),
    ('small_total', 'total <= 6', 'total <= 7'),
    ('small_total_lo', 'total <= 6', 'total < 6'),
    ('small_follow', '&& has_follow &&', '&& !has_follow &&'),
    ('small_result', 'if !has_result { return false; }', 'if !has_result { return true; }'),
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
    hand = signatures(HERE / "hand/planfinish.rs")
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
    harness.write_text(template.replace("@SOL@", str(binding)).replace("@HAND@", str(HERE / "hand/planfinish.rs")))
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


CELLS = (("plan_finish_S", 1000000), ("plan_finish_M", 100000), ("plan_finish_L", 10000), ("summary_in_S", 1000000), ("small_summary_S", 10000000))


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
    parser.add_argument("--lair-copy", type=Path, help="checkout or directory containing the pinned src/backend/app-actions.ts, src/backend/app-action-create-session.ts, src/shared/i18n/wire.ts and src/shared/i18n/wire-work.ts")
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
