#!/usr/bin/env python3
"""Run the app action send/stop summary, stop-delegation detail and plan leftover line (LMAP-WQ: sendStopSummary, hadRunningTurn, explainReply, leftoverLine) benchmark on rs/rust and rs/llvm."""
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
# Equivalent, dropped: wire_guard (arg is "" or a >=5-char key), started_turn (turn id == request id),
# explain_obj/explain_timeout (string replies carry no key, so key_is fails either way).
MUTANTS = (
    ('had_running', 'if string_eq(vec_get::<Turn>(turns, i).status, "running") { return true; }', 'if string_eq(vec_get::<Turn>(turns, i).status, "runnin") { return true; }'),
    ('had_approval', '"waiting-approval"', '"waiting"'),
    ('had_stopping', 'if string_eq(vec_get::<Turn>(turns, i).status, "stopping") { return true; }', ''),
    ('count_state', 'if string_eq(vec_get::<QItem>(queue, i).state, state) { n = n + 1; }', 'if string_eq(vec_get::<QItem>(queue, i).state, state) { n = n + 2; }'),
    ('wire_args', 'o = lit(move o, ",\\"args\\":{\\"");', 'o = lit(move o, ",\\"arg\\":{\\"");'),
    ('said_wrap', 'o = push_wire(move o, "sendWithHeld", "held", held);\n    o = lit(move o, ",\\"base\\":");', 'o = push_wire(move o, "sendWithHeld", "held", 0);\n    o = lit(move o, ",\\"base\\":");'),
    ('said_base_key', 'o = lit(move o, ",\\"base\\":");', 'o = lit(move o, ",\\"baseEn\\":");'),
    ('held_count', 'o = lit(move o, ",\\"heldCount\\":");', 'o = lit(move o, ",\\"held\\":");'),
    ('held_guard', 'if held > 0 {\n    o = lit(move o, ",\\"heldCount\\":");', 'if held > 1 {\n    o = lit(move o, ",\\"heldCount\\":");'),
    ('queue_find_first', 'if string_eq(vec_get::<QItem>(queue, i).id, id) { return Some(usize(i)); }\n  }\n  return None;\n}\n\nfn turn_index', 'if string_eq(vec_get::<QItem>(queue, i).id, id) { return Some(usize(len(queue) - 1 - i)); }\n  }\n  return None;\n}\n\nfn turn_index'),
    ('turn_find', 'if string_eq(vec_get::<Turn>(turns, i).id, id) { return Some(usize(i)); }', 'if string_eq(vec_get::<Turn>(turns, i).id, id) { return Some(0); }'),
    ('steer_find', 'if string_eq(vec_get::<Steer>(steers, i).id, id) { return Some(usize(i)); }', 'if string_eq(vec_get::<Steer>(steers, i).id, id) { return Some(0); }'),
    ('steered_first', 'Some(j) => { return Some(usize(i)); },\n      None => {},\n    }\n  }\n  return None;', 'Some(j) => { return Some(usize(i)); },\n      None => {},\n    }\n  }\n  return Some(0);'),
    ('stop_flag', 'if was_running { o = lit(move o, ",\\"stopped\\":true"); } else { o = lit(move o, ",\\"stopped\\":false"); }', 'if was_running { o = lit(move o, ",\\"stopped\\":false"); } else { o = lit(move o, ",\\"stopped\\":true"); }'),
    ('stop_queue_held', 'let queue_held: bool = held > 0 || (was_running && pending > 0);', 'let queue_held: bool = held > 0 || pending > 0;'),
    ('stop_queue_held2', 'let queue_held: bool = held > 0 || (was_running && pending > 0);', 'let queue_held: bool = held > 0;'),
    ('stop_after', 'if was_running { held_after = held + pending; }', 'if was_running { held_after = held; }'),
    ('stop_waiting', 'o = lit(move o, ",\\"waiting\\":");\n  o = uint_val(move o, waiting);', 'o = lit(move o, ",\\"waiting\\":");\n  o = uint_val(move o, pending);'),
    ('stop_done_held', 'o = push_said(move o, false, 0, "stopDoneHeld", "count", held_after);', 'o = push_said(move o, false, 0, "stopDoneHeld", "count", held);'),
    ('stop_none_held', 'o = push_said(move o, false, 0, "stopNoneHeld", "count", held);', 'o = push_said(move o, false, 0, "stopNoneHeld", "count", pending);'),
    ('stop_none', 'o = push_said(move o, false, 0, "stopNone", "", 0);', 'o = push_said(move o, false, 0, "stopDone", "", 0);'),
    ('stop_done', 'else { o = push_said(move o, false, 0, "stopDone", "", 0); }', 'else { o = push_said(move o, false, 0, "stopNone", "", 0); }'),
    ('queued_state', 'o = lit(move o, ",\\"queueState\\":");\n        o = text_val(move o, vec_get::<QItem>(queue, i).state);', 'o = lit(move o, ",\\"queueState\\":");\n        o = text_val(move o, vec_get::<QItem>(queue, i).id);'),
    ('queued_length', 'o = uint_val(move o, len(queue));', 'o = uint_val(move o, len(queue) - 1);'),
    ('queued_waiting', 'if string_eq(vec_get::<QItem>(queue, i).state, "waiting") { o = push_said(move o, wrap, held, "sendWaiting", "", 0); }', 'if string_eq(vec_get::<QItem>(queue, i).state, "waiting") { o = push_said(move o, false, held, "sendWaiting", "", 0); }'),
    ('queued_held_wrap', 'else if string_eq(vec_get::<QItem>(queue, i).state, "held") { o = push_said(move o, false, held, "sendHeld", "", 0); }', 'else if string_eq(vec_get::<QItem>(queue, i).state, "held") { o = push_said(move o, wrap, held, "sendHeld", "", 0); }'),
    ('queued_place', 'o = push_said(move o, wrap, held, "sendPending", "place", i + 1);', 'o = push_said(move o, wrap, held, "sendPending", "place", i);'),
    ('queued_pending_wrap', 'o = push_said(move o, wrap, held, "sendPending", "place", i + 1);', 'o = push_said(move o, false, held, "sendPending", "place", i + 1);'),
    ('started_wrap', 'o = push_said(move o, wrap, held, "sendStarted", "", 0);', 'o = push_said(move o, false, held, "sendStarted", "", 0);'),
    ('steer_state_empty', 'if len(vec_get::<Steer>(steers, j).status) > 0 {', 'if true {'),
    ('steer_unknown', 'string_eq(vec_get::<Steer>(steers, j).status, "unknown")', 'string_eq(vec_get::<Steer>(steers, j).status, "unknow")'),
    ('steer_accepted', 'string_eq(vec_get::<Steer>(steers, j).status, "accepted") ||', 'string_eq(vec_get::<Steer>(steers, j).status, "accept") ||'),
    ('steer_delivered', '|| string_eq(vec_get::<Steer>(steers, j).status, "delivered")', '|| string_eq(vec_get::<Steer>(steers, j).status, "deliver")'),
    ('steer_sending', 'else { o = push_said(move o, wrap, held, "sendSteerSending", "", 0); }', 'else { o = push_said(move o, wrap, held, "sendSteerAdded", "", 0); }'),
    ('steer_held_count', 'o = push_held_count(move o, held);\n  if string_eq(vec_get::<Steer>', 'if string_eq(vec_get::<Steer>'),
    ('unknown_wrap', 'o = push_said(move o, wrap, held, "sendUnknown", "", 0);', 'o = push_said(move o, false, held, "sendUnknown", "", 0);'),
    ('req_guard', 'if len(request_id) > 0 {\n    match queue_index', 'if len(request_id) > 1 {\n    match queue_index'),
    ('summary_name_other', 'Name::Other => { return own("{\\"unchanged\\":true}"); },', 'Name::Other => { stop = false; },'),
    ('summary_target', 'if !has_target { return own("{\\"unchanged\\":true}"); }', ''),
    ('summary_session', 'None => { o = text_val(move o, fallback_id); },', 'None => { o = text_val(move o, ""); },'),
    ('summary_stop', 'Name::Stop => { stop = true; },', 'Name::Stop => { stop = false; },'),
    ('recv_str', 'o = uint_val(move o, units(t));', 'o = uint_val(move o, len(t));'),
    ('recv_array', 'o = lit(move o, "\\"array(");', 'o = lit(move o, "\\"list(");'),
    ('recv_null', 'Recv::Null => { o = lit(move o, "\\"null\\""); },', 'Recv::Null => { o = lit(move o, "\\"undefined\\""); },'),
    ('recv_kind', 'Recv::Kind(k) => { o = text_val(move o, k); },', 'Recv::Kind(k) => { o = text_val(move o, "object"); },'),
    ('explain_ok', 'if !obj || ok ||', 'if !obj ||'),
    ('explain_name', '!string_eq(name, "request.stop-delegation")', '!string_eq(name, "request.stop")'),
    ('explain_key', '!key_is(key, "wireWork.stop.delegationGone")', '!key_is(key, "wireWork.stop.delegation")'),
    ('explain_key_none', 'None => { return false; },\n  }\n}\n\n// explainReply', 'None => { return true; },\n  }\n}\n\n// explainReply'),
    ('explain_order', 'o = push_received(move o, session_id);\n  o = lit(move o, ",\\"delegationId\\":");\n  o = push_received(move o, delegation_id);', 'o = push_received(move o, delegation_id);\n  o = lit(move o, ",\\"delegationId\\":");\n  o = push_received(move o, session_id);'),
    ('left_partial', 'Outcome::Partial => { o = push_tx(move o, lang, "원본에 복구가 필요합니다.', 'Outcome::Conflict => { o = push_tx(move o, lang, "원본에 복구가 필요합니다.'),
    ('left_dirty', 'if dirty > 0 { o = push_tx(move o, lang, " 합치기 전', 'if dirty > 1 { o = push_tx(move o, lang, " 합치기 전'),
    ('left_en', '"The source needs recovery; see status in the result."', '"The source needs recovery."'),
    ('left_sync_conflict', 'Outcome::Conflict => { o = push_tx(move o, lang, "기준 받기 충돌이', 'Outcome::Partial => { o = push_tx(move o, lang, "기준 받기 충돌이'),
    ('left_sync_other', 'Outcome::Other => { o = push_tx(move o, lang, "그 작업트리는 기준 받기 전 상태입니다.", "That worktree is in its state before syncing."); },', 'Outcome::Other => { o = push_tx(move o, lang, "기준 받기 충돌이 그 작업트리에 남아 있습니다. 충돌을 풀고 커밋해야 합니다.", "The sync conflict remains in that worktree; resolve and commit it."); },'),
    ('left_copy_name', '!string_eq(entry_name, "request.copy-change")', '!string_eq(entry_name, "request.copy")'),
    ('left_backup_en', '" 에 있습니다.", "."', '" 에 있습니다.", ""'),
    ('left_backup_none', 'None => { return None; },\n      }\n    },\n  }\n}', 'None => { return Some(move o); },\n      }\n    },\n  }\n}'),
    ('left_lang', 'Lang::Ko => { o = lit(move o, ko); },', 'Lang::Ko => { o = lit(move o, en); },'),
    ('lit_guard', 'if len(o) + len(s) <= 549755813888 { o = string_push_str(move o, s); }', 'if len(o) + len(s) < 549755813888 { o = string_push_str(move o, s); }'),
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
    hand = signatures(HERE / "hand/stopsum.rs")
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
    harness.write_text(template.replace("@SOL@", str(binding)).replace("@HAND@", str(HERE / "hand/stopsum.rs")))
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


CELLS = (("send_stop_summary_S", 1000000), ("send_stop_summary_M", 10000), ("send_stop_summary_L", 100), ("explain_reply_S", 1000000), ("leftover_line_S", 1000000))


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
    parser.add_argument("--lair-copy", type=Path, help="checkout or directory containing the pinned src/backend/app-actions.ts, src/backend/inputs/common.ts and src/shared/i18n/wire.ts")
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
