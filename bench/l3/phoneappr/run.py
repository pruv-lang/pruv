#!/usr/bin/env python3
"""Run the phone approval (LMAP-XA: approvalOf / approvalBaseOf) benchmark on rs/rust and rs/llvm."""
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
    ('word_pending', 'AStatus::Pending => { o = lit(move o, pick(ko, "기다리는 중", "waiting")); },', 'AStatus::Pending => { o = lit(move o, pick(ko, "기다리는 중", "pending")); },'),
    ('word_declined', 'AStatus::Declined => { o = lit(move o, pick(ko, "거절함", "declined")); },', 'AStatus::Declined => { o = lit(move o, pick(ko, "거절함", "rejected")); },'),
    ('status_name', 'AStatus::Expired => { o = lit(move o, "\\"expired\\""); },', 'AStatus::Expired => { o = lit(move o, "\\"declined\\""); },'),
    ('kind_file', 'Kind::FileChange => { o = lit(move o, "\\"file-change\\""); },', 'Kind::FileChange => { o = lit(move o, "\\"command\\""); },'),
    ('kind_elicit', 'Kind::Elicitation => { o = lit(move o, "\\"elicitation\\""); },', 'Kind::Elicitation => { o = lit(move o, "\\"question\\""); },'),
    ('head_cwd', 'o = text_val(move o, item.cwd);', 'o = text_val(move o, item.id);'),
    ('head_attempt', 'o = text_val(move o, item.attempt_id);', 'o = text_val(move o, item.id);'),
    ('head_created', 'o = text_val(move o, item.created_at);', 'o = text_val(move o, item.id);'),
    ('ids_item', 'o = put(move o, ",\\"itemId\\":", item.item_id);\n  o = put(move o, ",\\"resolvedAt\\":", item.resolved_at);\n  return move o;', 'o = put(move o, ",\\"resolvedAt\\":", item.resolved_at);\n  return move o;'),
    ('answered_key', 'o = lit(move o, ",\\"answeredBy\\":");', 'o = lit(move o, ",\\"answered\\":");'),
    ('structured_lang', 'what = push_word(move what, item.status, is_ko(lang));', 'what = push_word(move what, item.status, true);'),
    ('structured_title', 'let line: String = first_line(lim(a.title), 150);', 'let line: String = first_line(lim(a.title), 149);'),
    ('structured_kind', 'push_head(move out, item, Kind::AppCall);', 'push_head(move out, item, Kind::Command);'),
    ('structured_card', 'o = lit(move o, ",\\"appAction\\":");', 'o = lit(move o, ",\\"action\\":");'),
    ('mcp_sep', 'c = lit(move c, lim(m.label));\n      c = lit(move c, " · ");', 'c = lit(move c, lim(m.label));\n      c = lit(move c, " - ");'),
    ('mcp_none', 'None => { c = lit(move c, " · "); },', 'None => { c = lit(move c, ""); },'),
    ('mcp_ko', 'what = push_word(move what, item.status, true);', 'what = push_word(move what, item.status, false);'),
    ('mcp_summary_max', 'let line: String = first_line(command, 150);\n  what = lit(move what, view(line));\n  let summary: String = cut(what, 200);\n  o = text_val(move o, summary);\n  o = lit(move o, ",\\"command\\":");\n  let shown', 'let line: String = first_line(command, 149);\n  what = lit(move what, view(line));\n  let summary: String = cut(what, 200);\n  o = text_val(move o, summary);\n  o = lit(move o, ",\\"command\\":");\n  let shown'),
    ('mcp_shown_max', 'let shown: String = first_line(command, 300);', 'let shown: String = first_line(command, 299);'),
    ('mcp_kind', 'let mut o: String = push_head(move out, item, Kind::Command);\n  let mut what', 'let mut o: String = push_head(move out, item, Kind::McpTool);\n  let mut what'),
    ('folded_reason', 'o = text_val(move o, f.reason);', 'o = text_val(move o, f.command);'),
    ('folded_details', 'o = put(move o, ",\\"details\\":", f.details);', 'o = put(move o, ",\\"detail\\":", f.details);'),
    ('line_part_max', 'Some(t) => { return first_line(lim(t), 150); },', 'Some(t) => { return first_line(lim(t), 151); },'),
    ('scrub_max', 'if len(s) <= 500000 { return first_line(s, 150); }', 'if len(s) <= 500000 { return first_line(s, 149); }'),
    ('what_elicit', '"도구 요청 "', '"도구 "'),
    ('what_origin_src', 'let line: String = line_part(item.origin);', 'let line: String = line_part(item.url);'),
    ('what_origin_tail', '" · 앱에서 답해 줘"', '" · 앱에서 답해"'),
    ('what_handoff_scrub', 'let line: String = scrubbed_line(item.reason);', 'let line: String = line_part(item.reason);'),
    ('what_question_gate', 'if item.has_questions && len(item.questions) > 0 {', 'if item.has_questions && len(item.questions) > 1 {'),
    ('what_question_max', 'first_line(lim(vec_get::<Question>(item.questions, 0).question), 150)', 'first_line(lim(vec_get::<Question>(item.questions, 0).header), 150)'),
    ('what_file', '"파일 변경 승인 "', '"명령 승인 "'),
    ('what_browser_action', 'Kind::BrowserAction => { w = command_what(move w, item); },', 'Kind::BrowserAction => { w = push_head_word(move w, "파일 변경 승인 ", item.status); },'),
    ('summary_browser_off', 'if browser {\n    match browser_summary_of', 'if false {\n    match browser_summary_of'),
    ('summary_cut', 'let what: String = generic_what(item);\n  let summary: String = cut(what, 200);', 'let what: String = generic_what(item);\n  let summary: String = cut(what, 189);'),
    ('plain_scrub', 'if handoff { o = put_scrubbed(move o, ",\\"reason\\":", item.reason); }', 'if handoff { o = put(move o, ",\\"reason\\":", item.reason); }'),
    ('plain_i18n', 'if !handoff { o = put_i18n(', 'if true { o = put_i18n('),
    ('plain_origin', 'o = put(move o, ",\\"origin\\":", item.origin);', 'o = put(move o, ",\\"origin\\":", item.url);'),
    ('option_desc', 'o = text_val(move o, v.description);', 'o = text_val(move o, v.label);'),
    ('question_header', 'o = text_val(move o, q.header);', 'o = text_val(move o, q.question);'),
    ('question_multi', 'if q.multi_select { o = lit', 'if !q.multi_select { o = lit'),
    ('option_comma', 'if i > 0 { o = lit(move o, ","); }\n    o = push_option', 'if i > 1 { o = lit(move o, ","); }\n    o = push_option'),
    ('questions_gate', 'if !item.has_questions { return move o; }', 'if len(item.questions) == 0 { return move o; }'),
    ('answers_gate', 'if !item.has_answers { return move o; }', 'if len(item.answers) == 0 { return move o; }'),
    ('answers_value', 'o = text_val(move o, vec_get::<Pair>(item.answers, i).value);', 'o = text_val(move o, vec_get::<Pair>(item.answers, i).key);'),
    ('act_cancel', 'Act::Cancel => { o = lit(move o, ",\\"action\\":\\"cancel\\""); },', 'Act::Cancel => { o = lit(move o, ",\\"action\\":\\"decline\\""); },'),
    ('repeat_structured', 'if !structured || !is_command(item.kind) || !present(item.command)', 'if !is_command(item.kind) || !present(item.command)'),
    ('repeat_kind', 'if !structured || !is_command(item.kind) || !present(item.command)', 'if !structured || !present(item.command)'),
    ('repeat_command', 'if !structured || !is_command(item.kind) || !present(item.command)', 'if !structured || !is_command(item.kind)'),
    ('repeat_tool', 'Tool::Exec => { o = lit(move o, ",\\"repeat\\":{\\"tool\\":\\"exec\\"}"); },', 'Tool::Exec => { o = lit(move o, ",\\"repeat\\":{\\"tool\\":\\"bash\\"}"); },'),
    ('generic_content', 'o = put_raw(move o, ",\\"content\\":", item.content_json);', 'o = put_raw(move o, ",\\"content\\":", item.elicitation_json);'),
    ('app_structured', 'if structured { return structured_base(move out, item, a, lang); }', 'if false { return structured_base(move out, item, a, lang); }'),
    ('parts_slice', 'piece(view(parts), 1, n - 1)', 'piece(view(parts), 1, n)'),
    ('parts_empty', 'if n > 2 {', 'if n >= 2 {'),
    ('allowed_for', 'if item.allowed_for { o = lit', 'if item.allowed_by { o = lit'),
    ('allowed_gate', 'if structured {\n    if item.allowed_for', 'if true {\n    if item.allowed_for'),
    ('can_raise', 'o = put_flag(move o, ",\\"canRaise\\":", more.can_raise);', 'o = put_flag(move o, ",\\"raise\\":", more.can_raise);'),
    ('browser_gate', 'if more.browser { o = push_browser_parts(move o, item); }', 'if true { o = push_browser_parts(move o, item); }'),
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
    hand = signatures(HERE / "hand/phoneappr.rs")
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
    harness.write_text(template.replace("@SOL@", str(binding)).replace("@HAND@", str(HERE / "hand/phoneappr.rs")))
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


CELLS = (("approval_of_S", 1000000), ("approval_of_M", 100000), ("approval_of_M2", 100000), ("approval_of_L", 100000), ("approval_of_B", 100000))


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
    parser.add_argument("--lair-copy", type=Path, help="checkout or directory containing the pinned Lair files judge.mjs reads")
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
