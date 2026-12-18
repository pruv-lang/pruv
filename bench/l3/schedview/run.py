#!/usr/bin/env python3
"""Run the schedule view shaper (LMAP-WL: scheduleRunOf and scheduleOf) benchmark on rs/rust and rs/llvm."""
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
LAIR_COMMIT = "473016308"
BACKENDS = ("rust", "llvm")
sys.dont_write_bytecode = True

# Each edit must match one source fragment. Boundaries in judge.mjs exercise these
# even when no random cases are requested.
MUTANTS = (
    ('cut_prompt', 'o = cut_val(move o, view.prompt, 200);', 'o = cut_val(move o, view.prompt, 199);'),
    ('cut_summary', 'o = cut_val(move o, view.name, 200);', 'o = cut_val(move o, view.name, 199);'),
    ('summary_prompt', 'o = cut_val(move o, view.name, 200);', 'o = cut_val(move o, view.prompt, 200);'),
    ('cut_event', 'o = cut_val(move o, e.title, 200);', 'o = cut_val(move o, e.title, 199);'),
    ('cut_runevent', 'o = cut_val(move o, p.title, 200);', 'o = cut_val(move o, p.title, 199);'),
    ('cut_error', 'o = cut_val(move o, e, 200);', 'o = cut_val(move o, e, 199);'),
    ('cut_reason_ko', 'o = cut_val(move o, ko, 200);', 'o = cut_val(move o, ko, 199);'),
    ('cut_reason_en', 'o = cut_val(move o, en, 200);', 'o = cut_val(move o, en, 199);'),
    ('cut_split', 'if used + 1 == end { split = true; break; }', 'if used + 1 == end { break; }'),
    ('cut_split_pair', 'used = used + 2;', 'used = used + 1;'),
    ('cut_end', 'if used == end { break; }', 'if used == end + 1 { break; }'),
    ('cut_ellipsis', 'o = lit(move o, "…");', 'o = lit(move o, "...");'),
    ('cut_fffd', 'if split { o = lit(move o, "�"); }', 'if split { o = lit(move o, "?"); }'),
    ('cut_le', 'units(text) <= max', 'units(text) < max'),
    ('phase_failed', 'if is_failed(run.phase) { o = push_run_failed', 'if true { o = push_run_failed'),
    ('turn_started', 'if has_text(run.session_id) && is_started(run.phase) {', 'if has_text(run.session_id) {'),
    ('turn_session', 'if has_text(run.session_id) && is_started(run.phase) {', 'if some_str(run.session_id) && is_started(run.phase) {'),
    ('session_put', 'o = put(move o, ",\\"sessionId\\":", run.session_id);', 'o = put(move o, ",\\"sessionId\\":", run.turn_id);'),
    ('error_empty', 'if len(e) > 0 {\n      o = lit(move o, ",\\"error\\":");', 'if true {\n      o = lit(move o, ",\\"error\\":");'),
    ('label_kind', 'if is_issue_labeled(e.kind) {', 'if true {'),
    ('event_ready', 'if e.ready { o = lit(move o, ",\\"ready\\":true"); }', ''),
    ('event_number', 'o = uint_val(move o, e.number);', 'o = uint_val(move o, 0);'),
    ('precheck_wire', 'if is_wire_text(w) {\n          if let Some(t) = run.precheck_text', 'if true {\n          if let Some(t) = run.precheck_text'),
    ('precheck_key', 'wireWork.schedule.failureDetail', 'wireWork.schedule.failure'),
    ('precheck_en_key', '\\"reasonEn\\"', '\\"reason_en\\"'),
    ('precheck_space', 'ko = string_push_str(move ko, " ");', 'ko = string_push_str(move ko, "");'),
    ('precheck_en_space', 'en = string_push_str(move en, " ");', 'en = string_push_str(move en, "");'),
    ('precheck_err_ko', 'ko = string_push_str(move ko, t.err_ko);', 'ko = string_push_str(move ko, t.err_en);'),
    ('precheck_tail_en', 'en = string_push_str(move en, t.tail_en);', 'en = string_push_str(move en, t.tail_ko);'),
    ('precheck_done', 'o = push_precheck_i18n(move o, t); done = true;', 'o = push_precheck_i18n(move o, t);'),
    ('precheck_plain', 'if !done { o = put_i18n(', 'if true { o = put_i18n('),
    ('precheck_fail_key', 'o = lit(move o, ",\\"precheckFail\\":");', 'o = lit(move o, ",\\"precheck\\":");'),
    ('start_key', 'o = lit(move o, ",\\"start\\":");', 'o = lit(move o, ",\\"begin\\":");'),
    ('count_key', 'o = put_uint(move o, ",\\"count\\":", run.count);', 'o = put_uint(move o, ",\\"cnt\\":", run.count);'),
    ('error_code_key', 'o = lit(move o, ",\\"errorCode\\":");', 'o = lit(move o, ",\\"code\\":");'),
    ('skip_key', 'o = lit(move o, ",\\"skip\\":");', 'o = lit(move o, ",\\"skipped\\":");'),
    ('repeat_hourly', '{\\"kind\\":\\"hourly\\",\\"minute\\":', '{\\"kind\\":\\"hourly\\",\\"min\\":'),
    ('repeat_weekly', 'o = uint_val(move o, day);\n      o = lit(move o, ",\\"time\\":");\n      o = text_val(move o, time);', 'o = text_val(move o, time);\n      o = lit(move o, ",\\"day\\":");\n      o = uint_val(move o, day);'),
    ('repeat_weekdays', '{\\"kind\\":\\"weekdays\\",\\"time\\":', '{\\"kind\\":\\"daily\\",\\"time\\":'),
    ('repeat_every', '{\\"kind\\":\\"every\\",\\"seconds\\":', '{\\"kind\\":\\"every\\",\\"secs\\":'),
    ('repeat_once', '{\\"kind\\":\\"once\\",\\"at\\":', '{\\"kind\\":\\"once\\",\\"time\\":'),
    ('gh_branch', 'o = put(move o, ",\\"branch\\":", view.gh_branch);', ''),
    ('gh_labels_flag', 'if view.gh_has_labels {', 'if len(view.gh_labels) > 0 {'),
    ('gh_event', 'o = push_gh_event(move o, event);', 'o = push_gh_event(move o, GhEvent::PrOpened);'),
    ('started_default', 'None => { o = lit(move o, "0"); },', 'None => { o = lit(move o, "1"); },'),
    ('paused_key', 'o = bool_val(move o, ",\\"paused\\":", view.paused);', 'o = bool_val(move o, ",\\"paused\\":", view.done);'),
    ('done_key', 'o = bool_val(move o, ",\\"done\\":", view.done);', 'o = bool_val(move o, ",\\"done\\":", view.paused);'),
    ('running_key', 'o = bool_val(move o, ",\\"running\\":", view.running);', 'o = bool_val(move o, ",\\"running\\":", view.paused);'),
    ('matches_key', 'o = bool_val(move o, ",\\"matchesFailureFilter\\":", view.failure_unseen);', 'o = bool_val(move o, ",\\"matchesFailureFilter\\":", view.running);'),
    ('pending', 'o = bool_val(move o, ",\\"pending\\":", p.pending);', 'o = bool_val(move o, ",\\"pending\\":", view.running);'),
    ('runevent_at', 'o = text_val(move o, p.at);', 'o = text_val(move o, p.key);'),
    ('engine_any', '",\\"engineAny\\":{\\"tier\\":"', '",\\"engineAny\\":{\\"model\\":"'),
    ('start_fallback', 'o = put_bool(move o, ",\\"startFallback\\":", view.start_fallback);', ''),
    ('done_reason_count', 'DoneReason::Count => { o = lit(move o, "\\"count\\""); },', 'DoneReason::Count => { o = lit(move o, "\\"once\\""); },'),
    ('done_note', 'o = put(move o, ",\\"doneNote\\":", view.done_note);', 'o = put(move o, ",\\"doneNote\\":", view.done_at);'),
    ('next_at', 'o = put(move o, ",\\"nextAt\\":", view.next_at);', 'o = put(move o, ",\\"nextAt\\":", view.done_at);'),
    ('account', 'o = put(move o, ",\\"account\\":", view.account);', 'o = put(move o, ",\\"account\\":", view.done_note);'),
    ('state_last_at', 'if has_text(s.last_at) {', 'if some_str(s.last_at) {'),
    ('state_gap_count', 'o = uint_val(move o, s.gap_count);', 'o = uint_val(move o, 0);'),
    ('state_gap_to', 'o = lit(move o, ",\\"to\\":");\n    o = text_val(move o, g.to);', 'o = lit(move o, ",\\"to\\":");\n    o = text_val(move o, g.from);'),
    ('state_cause', 'GapCause::Stall => { o = lit(move o, "\\"stall\\""); },', 'GapCause::Stall => { o = lit(move o, "\\"busy\\""); },'),
    ('state_result', 'AutoResult::Fine => { o = lit(move o, "\\"ok\\""); },', 'AutoResult::Fine => { o = lit(move o, "\\"fine\\""); },'),
    ('stop_until', 'first = first && !some_str(s.until);', ''),
    ('stop_max', 'first = first && !some_uint(s.max_runs);', ''),
    ('stop_when', 'o = pick_str(move o, first, "\\"when\\":", s.when);', 'o = pick_str(move o, first, "\\"when\\":", s.until);'),
    ('script_waiting', 'if s.waiting { o = lit(move o, ",\\"script\\":{\\"waiting\\":true}"); }', 'if true { o = lit(move o, ",\\"script\\":{\\"waiting\\":true}"); }'),
    ('local_key', '\\"local\\":{\\"timeoutSeconds\\":', '\\"local\\":{\\"timeout\\":'),
    ('skip_too_old', 'Skip::TooOld => { o = lit(move o, "\\"too-old\\""); },', 'Skip::TooOld => { o = lit(move o, "\\"too-many\\""); },'),
    ('skip_precheck', 'Skip::PrecheckEmpty => { o = lit(move o, "\\"precheck-empty\\""); },', 'Skip::PrecheckEmpty => { o = lit(move o, "\\"partial\\""); },'),
    ('prefail_no_folder', 'PreFail::NoFolder => { o = lit(move o, "\\"no-folder\\""); },', 'PreFail::NoFolder => { o = lit(move o, "\\"spawn\\""); },'),
    ('gherr_old', 'GhError::GhOld => { o = lit(move o, "\\"gh-old\\""); },', 'GhError::GhOld => { o = lit(move o, "\\"gh-missing\\""); },'),
    ('phase_skipped', 'Phase::Skipped => { o = lit(move o, "\\"skipped\\""); },', 'Phase::Skipped => { o = lit(move o, "\\"started\\""); },'),
    ('trigger_catch', 'Trigger::CatchUp => { o = lit(move o, "\\"catch-up\\""); },', 'Trigger::CatchUp => { o = lit(move o, "\\"manual\\""); },'),
    ('gh_event_checks', 'GhEvent::ChecksFailed => { o = lit(move o, "\\"checks-failed\\""); },', 'GhEvent::ChecksFailed => { o = lit(move o, "\\"pr-opened\\""); },'),
    ('wire_len', 'units(w.key) > 200', 'units(w.key) > 199'),
    ('wire_empty', 'if len(w.key) == 0 || units', 'if units'),
    ('wire_num', 'ArgVal::Num(t) => { if !finite(t) { return false; } },', 'ArgVal::Num(t) => {},'),
    ('wire_other', 'ArgVal::Other => { return false; },', 'ArgVal::Other => {},'),
    ('wire_inf', '!string_eq(t, "-Infinity")', 'true'),
    ('wire_noargs', '  if w.has_args {\n    o = lit(move o, ",\\"args\\":{");', '  if len(w.args) > 0 {\n    o = lit(move o, ",\\"args\\":{");'),
    ('bin_false', 'if b { o = lit(move o, "true"); } else { o = lit(move o, "false"); }\n  }', 'if b { o = lit(move o, "true"); }\n  }'),
    ('pick_first', 'if first { o = lit(move o, "{"); } else { o = lit(move o, ","); }', 'if first { o = lit(move o, ","); } else { o = lit(move o, "{"); }'),
    ('pick_end', 'if first { o = lit(move o, "{}"); } else { o = lit(move o, "}"); }', 'o = lit(move o, "}");'),
    ('lit_guard', 'if len(o) + len(s) <= 549755813888 { o = string_push_str(move o, s); }', 'if len(o) + len(s) < 549755813888 { o = string_push_str(move o, s); }'),
    ('put_none', '  if let Some(t) = v {\n    o = lit(move o, key);\n    o = text_val(move o, t);', '  if let Some(t) = v {\n    o = lit(move o, key);\n    o = lit(move o, t);'),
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
    hand = signatures(HERE / "hand/schedview.rs")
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
    harness.write_text(template.replace("@SOL@", str(binding)).replace("@HAND@", str(HERE / "hand/schedview.rs")))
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


CELLS = (("schedule_run_of_S", 1000000), ("schedule_of_S", 100000), ("schedule_of_M", 10000), ("schedule_of_L", 100))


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
    parser.add_argument("--lair-copy", type=Path, help="checkout or directory containing the pinned src/remote/phone-shapes.ts and src/shared/i18n/wire.ts")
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
