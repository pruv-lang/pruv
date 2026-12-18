#!/usr/bin/env python3
"""Run the phone chat-more benchmark (LMAP-XB: phone-chat-more.ts shapes) on rs/rust and rs/llvm."""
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
    ('astate_interrupted', 'AState::Interrupted => { return lit(move out, "interrupted"); },', 'AState::Interrupted => { return lit(move out, "stopped"); },'),
    ('astate_closed', 'AState::Closed => { return lit(move out, "closed"); },', 'AState::Closed => { return lit(move out, "close"); },'),
    ('astate_unconfirmed', 'AState::Unconfirmed => { return lit(move out, "unconfirmed"); },', 'AState::Unconfirmed => { return lit(move out, "unknown"); },'),
    ('astate_starting', 'AState::Starting => { return lit(move out, "starting"); },', 'AState::Starting => { return lit(move out, "running"); },'),
    ('agent_parent', 'o = put(move o, ",\\"parentThreadId\\":", a.parent_thread_id);', 'o = put(move o, ",\\"parentThreadId\\":", a.call_id);'),
    ('agent_path', 'o = put(move o, ",\\"path\\":", a.path);', 'o = put(move o, ",\\"path\\":", a.task);'),
    ('agent_model', 'o = put(move o, ",\\"model\\":", a.model);', 'o = put(move o, ",\\"model\\":", a.configured_model);'),
    ('agent_requested', 'o = put(move o, ",\\"requestedModel\\":", a.requested_model);', 'o = put(move o, ",\\"requestedModel\\":", a.requested_effort);'),
    ('agent_error', 'o = put(move o, ",\\"error\\":", a.error);', 'o = put(move o, ",\\"error\\":", a.completed_at);'),
    ('agent_completed', 'o = put(move o, ",\\"completedAt\\":", a.completed_at);', ''),
    ('agent_hasresult_gate', 'if a.result_present { o = lit(move o, ",\\"hasResult\\":true"); }', 'if true { o = lit(move o, ",\\"hasResult\\":true"); }'),
    ('agent_hasresult_value', 'o = bool_val(move o, b);', 'o = bool_val(move o, true);'),
    ('agent_truncated', 'if a.result_truncated {', 'if !a.result_truncated {'),
    ('agents_sep', 'if i > 0 { o = lit(move o, ","); }\n    o = push_agent', 'o = push_agent'),
    ('refs_sep', 'if i > 0 { o = lit(move o, ","); }\n    o = push_ref', 'o = push_ref'),
    ('auto_command', 'o = put(move o, ",\\"command\\":", base.command);', ''),
    ('auto_rowless', 'if rowless {', 'if !rowless {'),
    ('auto_at', 'o = text_val(move o, base.created_at);', 'o = text_val(move o, base.summary);'),
    ('auto_kind', 'o = text_val(move o, base.kind);', 'o = text_val(move o, base.cwd);'),
    ('ref_trimmed', 'if r.trimmed {', 'if !r.trimmed {'),
    ('ref_excerpt', 'o = put(move o, ",\\"excerpt\\":", r.excerpt);', ''),
    ('ref_chars_key', '",\\"chars\\":"', '",\\"char\\":"'),
    ('ref_readat', 'o = text_val(move o, r.read_at);', 'o = text_val(move o, r.title);'),
    ('missing_notfound', 'Missing::NotFound => { return lit(move out, "not-found"); },', 'Missing::NotFound => { return lit(move out, "notfound"); },'),
    ('missing_temporary', 'Missing::Temporary => { return lit(move out, "temporary"); },', 'Missing::Temporary => { return lit(move out, "temp"); },'),
    ('missing_self', 'Missing::SelfRef => { return lit(move out, "self"); },', 'Missing::SelfRef => { return lit(move out, "me"); },'),
    ('missing_overlimit', 'Missing::OverLimit => { return lit(move out, "over-limit"); },', 'Missing::OverLimit => { return lit(move out, "over"); },'),
    ('missing_noroom', 'Missing::NoRoom => { return lit(move out, "no-room"); },', 'Missing::NoRoom => { return lit(move out, "noroom"); },'),
    ('sync_foreign', 'o = bool_val(move o, foreign);', 'o = bool_val(move o, false);'),
    ('sync_owner', 'o = text_val(move o, sync.owner_name);', 'o = text_val(move o, sync.owner);'),
    ('sync_origin', 'o = put(move o, ",\\"originProjectPath\\":", sync.origin_project_path);', ''),
    ('cancel_files', 'o = uint_val(move o, item.files);', 'o = uint_val(move o, item.files + 1);'),
    ('cancel_fresh', 'if item.fresh_thread {', 'if !item.fresh_thread {'),
    ('cancel_steer', 'if item.steer {', 'if !item.steer {'),
    ('cancel_title', 'o = text_val(move o, item.title);', 'o = text_val(move o, item.at);'),
    ('shown_clamp', 'if now - at > 0 {', 'if true {'),
    ('shown_running', 'running = now - at;', 'running = 0;'),
    ('shown_div', 'return usize(sum / 60000);', 'return usize(sum / 1000);'),
    ('shown_active', 'let sum: i64 = i64(active_ms) + running;', 'let sum: i64 = running;'),
    ('part_time_limit', 'limit_of(b.unlimited, b.limits.time_minutes)', 'limit_of(b.unlimited, b.limits.delegations)'),
    ('part_tools_full', 'if full { o = push_part(move o, false, PartKind::Tools', 'if !full { o = push_part(move o, false, PartKind::Tools'),
    ('part_failures', 'if b.used.failures > 0 {', 'if b.used.failures >= 0 {'),
    ('part_retries', 'if full && b.used.retries > 0 {', 'if b.used.retries > 0 {'),
    ('part_unlimited', 'if unlimited { return None; }', 'if !unlimited { return None; }'),
    ('part_checks', 'PartKind::Checks, b.used.checks', 'PartKind::Checks, b.used.reviews'),
    ('budget_closed', 'BState::Closed => { return None; },', 'BState::Closed => { },'),
    ('budget_halted', 'BState::Halted => { full = true; },', 'BState::Halted => { },'),
    ('budget_unlimited', 'if b.unlimited { o = lit(move o, ",\\"unlimited\\":true"); }', 'if !b.unlimited { o = lit(move o, ",\\"unlimited\\":true"); }'),
    ('budget_since', 'o = put(move o, ",\\"activeSince\\":", b.active_since);', ''),
    ('halt_reason', 'o = push_counter(move o, h.reason);', 'o = lit(move o, "time");'),
    ('halt_at', 'o = text_val(move o, h.at);', 'o = text_val(move o, b.opened_at);'),
    ('auto_stopped', 'if a.stopped {', 'if !a.stopped {'),
    ('auto_count', 'o = uint_val(move o, a.count);', 'o = uint_val(move o, a.count + 1);'),
    ('used_tools', 'o = uint_val(move o, b.used.tools);', 'o = uint_val(move o, b.used.retries);'),
    ('opened_at', 'o = text_val(move o, b.opened_at);', 'o = text_val(move o, b.id);'),
    ('limit_reviews', 'o = uint_val(move o, b.limits.reviews);', 'o = uint_val(move o, b.limits.checks);'),
    ('respond_raise_count', 'o = lit(move o, "\\"raiseToFull\\":true");\n    n = n + 1;', 'o = lit(move o, "\\"raiseToFull\\":true");'),
    ('respond_browser', 'if more.browser {\n    match args.scope', 'if true {\n    match args.scope'),
    ('respond_scope_empty', 'if len(s) > 0 {', 'if true {'),
    ('respond_handoff', 'if more.browser && args.handoff_agent {', 'if args.handoff_agent {'),
    ('respond_noelic', 'if !more.elicitation {', 'if more.elicitation {'),
    ('respond_scope_comma', 'if n > 0 { o = lit(move o, ","); }\n          o = lit(move o, "\\"scope\\":");', 'o = lit(move o, "\\"scope\\":");'),
    ('respond_noelic_comma', 'if n > 0 { o = lit(move o, ","); }\n    o = lit(move o, "\\"noElicitation\\":true");', 'o = lit(move o, "\\"noElicitation\\":true");'),
    ('respond_scope_count', 'o = text_val(move o, s);\n          n = n + 1;', 'o = text_val(move o, s);'),
    ('wait_browser', 'return more.browser && has_wait;', 'return has_wait;'),
    ('wait_has', 'return more.browser && has_wait;', 'return more.browser;'),
    ('escape_control', 'if c < 32 || c == 34 || c == 92 {', 'if c < 31 || c == 34 || c == 92 {'),
    ('escape_u00', 's = string_push_str(move s, "\\\\u00");', 's = string_push_str(move s, "\\\\u0");'),
    ('escape_tab', 'else if c == 9 { s = string_push_str(move s, "\\\\t"); }', 'else if c == 9 { s = string_push_str(move s, "\\\\u0009"); }'),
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
        lair, spec, packet = row.split("\t")
        spec, lair = json.loads(spec), json.loads(lair)
        tag, kind, _ = (packet + " ").split(" ", 2)
        # KD-1 (Date.parse accepts forms the ISO reader rejects): the spec lane is isoParse; every other row must agree.
        tags = [] if tag == "-" else tag.split(",")
        if (spec != lair) != bool(tags) or any(t != "KD-1" for t in tags):
            raise RuntimeError(f"Unexplained spec/Lair difference at row {len(expected) + 1} (tag {tag})")
        for t in tags:
            known[t] += 1
        expected.append("-" if spec is None else "x" + spec.encode("utf-8").hex())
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
    hand = signatures(HERE / "hand/phonemore.rs")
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
    cmd = [compiler, root, "--lib", REPO / "bench/l3/lib", "--backend", backend,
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
    harness.write_text(template.replace("@SOL@", str(binding)).replace("@HAND@", str(HERE / "hand/phonemore.rs")))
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


def mutants(case_data, scratch, env, only=None):
    source = (HERE / "root.pruv").read_text()
    survivors = []
    chosen = [m for m in MUTANTS if not only or m[0] in only]
    for name, old, new in chosen:
        if source.count(old) != 1:
            raise RuntimeError(f"Stale mutant {name}: expected one occurrence of {old!r}")
        directory = scratch / name
        directory.mkdir()
        root = directory / "root.pruv"
        root.write_text(source.replace(old, new, 1))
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
    print(f"mutants: {len(chosen) - len(survivors)}/{len(chosen)} killed; survivors/unresolved {survivors}")
    return not survivors


CELLS = (("agents-S", 1000000), ("agents-M", 100000), ("budget-S", 1000000), ("refs-M", 100000))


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
    parser.add_argument("--mutant", action="append", help="run only this mutant (repeatable)")
    parser.add_argument("--rounds", type=int, default=9)
    parser.add_argument("--cells", help="comma separated perf cells (default all)")
    parser.add_argument("--lair-copy", type=Path, help="checkout or directory containing the pinned src/remote/phone-chat-more.ts and src/shared/budget-display.ts")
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
        ok &= mutants(case_data, scratch, env, args.mutant)
    return 0 if ok else 1


if __name__ == "__main__":
    try:
        sys.exit(main())
    except (RuntimeError, OSError, subprocess.TimeoutExpired) as error:
        sys.exit(str(error))
