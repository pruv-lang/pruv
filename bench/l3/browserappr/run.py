#!/usr/bin/env python3
"""Run the phone browser approval and wait projection (LMAP-WS: browserSummaryOf, browserActionOf, browserApprovalOf, browserWaitsOf) benchmark on rs/rust and rs/llvm."""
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
    ('st_ko_pending', '"승인 대기"', '"승인대기"'),
    ('st_ko_accepted', '"허용함"', '"허락함"'),
    ('st_ko_declined', '"거절함"', '"거부함"'),
    ('st_ko_expired', 'AStatus::Declined => { o = lit(move o, "거절함"); },\n        AStatus::Expired => { o = lit(move o, "만료됨"); },', 'AStatus::Declined => { o = lit(move o, "거절함"); },\n        AStatus::Expired => { o = lit(move o, "만료"); },'),
    ('st_en_pending', '"Awaiting approval"', '"Awaiting"'),
    ('st_en_accepted', '"Allowed"', '"Accepted"'),
    ('st_en_declined', '"Declined"', '"Denied"'),
    ('st_en_expired', 'AStatus::Expired => { o = lit(move o, "Expired"); },\n      }\n    },\n  }\n  return move o;\n}\n\nfn push_origin_title', 'AStatus::Expired => { o = lit(move o, "expired"); },\n      }\n    },\n  }\n  return move o;\n}\n\nfn push_origin_title'),
    ('title_ko', '"에이전트가 바깥 주소를 열려고 합니다"', '"에이전트가 바깥 주소를 엽니다"'),
    ('title_en', '"The agent wants to open an external address"', '"The agent wants to open an external URL"'),
    ('hand_agent_ko', '"AI 에 맡김"', '"AI에 맡김"'),
    ('hand_agent_en', '"Handed to AI"', '"Handed to the AI"'),
    ('hand_pending_ko', '"넘겨받기 대기"', '"넘겨받기 중"'),
    ('hand_accepted_ko', '"다 했음"', '"다 함"'),
    ('hand_declined_ko', '"그만둠"', '"그만뒀음"'),
    ('hand_expired_ko', 'AStatus::Declined => { o = lit(move o, "그만둠"); },\n          AStatus::Expired => { o = lit(move o, "만료됨"); },', 'AStatus::Declined => { o = lit(move o, "그만둠"); },\n          AStatus::Expired => { o = lit(move o, "만료"); },'),
    ('hand_pending_en', '"Waiting for you"', '"Waiting"'),
    ('hand_accepted_en', '"Done"', '"Finished"'),
    ('hand_declined_en', '"Stopped"', '"Declined"'),
    ('hand_expired_en', '"Stopped"); },\n          AStatus::Expired => { o = lit(move o, "Expired"); },', '"Stopped"); },\n          AStatus::Expired => { o = lit(move o, "Timed out"); },'),
    ('agent_only_accepted', 'AStatus::Accepted => { is_agent = agent; },', 'AStatus::Accepted => { is_agent = false; },'),
    ('agent_any_status', 'AStatus::Pending => {},\n    AStatus::Declined => {},\n    AStatus::Expired => {},\n  }\n  match lang {', 'AStatus::Pending => { is_agent = agent; },\n    AStatus::Declined => {},\n    AStatus::Expired => {},\n  }\n  match lang {'),
    ('no_reason_ko', '"(이유 없음)"', '"(사유 없음)"'),
    ('no_reason_en', '"(no reason given)"', '"(no reason)"'),
    ('line_cut_150', 'return first_line(t, 150);', 'return first_line(t, 149);'),
    ('final_cut_200', 'return cut(s, 200);', 'return cut(s, 199);'),
    ('addr_empty_origin', 'if len(t) > 0 { return line_of(t); }', 'return line_of(t);'),
    ('addr_url_fallback', 'if let Some(u) = url { return line_of(u); }\n  return string_new();', 'return string_new();'),
    ('reason_scrub', 'if len(t) <= 1000000 {\n      let s: String = scrub(t);', 'if len(t) <= 1000000 {\n      let s: String = t;'),
    ('origin_sep', 'o = lit(move o, line);\n  o = lit(move o, " · ");', 'o = lit(move o, line);\n  o = lit(move o, " - ");'),
    ('origin_colon', 'o = lit(move o, ": ");\n  o = lit(move o, line);', 'o = lit(move o, ":");\n  o = lit(move o, line);'),
    ('origin_status_drop', 'o = push_status_text(move o, lang, a.status);\n  return cut_text', 'return cut_text'),
    ('handoff_colon', 'o = lit(move o, ": ");\n  if len(line) > 0', 'o = lit(move o, ":");\n  if len(line) > 0'),
    ('handoff_empty_gate', 'if len(line) > 0 { o = lit(move o, line); } else {', 'if len(line) > 1 { o = lit(move o, line); } else {'),
    ('summary_action_kind', 'AKind::BrowserAction => { return None; },', 'AKind::BrowserAction => { return Some(origin_summary(a, lang)); },'),
    ('summary_handoff_kind', 'AKind::BrowserHandoff => { return Some(handoff_summary(a, lang)); },', 'AKind::BrowserHandoff => { return Some(origin_summary(a, lang)); },'),
    ('scope_all', '"\\"project-all\\""', '"\\"projectAll\\""'),
    ('risk_unknown', '"\\"unknown\\""', '"\\"unknown_risk\\""'),
    ('risk_credential', '"\\"credential\\""', '"\\"cred\\""'),
    ('op_fill_login', '"\\"fill-login\\""', '"\\"fill_login\\""'),
    ('op_fill_profile', '"\\"fill-profile\\""', '"\\"fill\\""'),
    ('op_upload', 'Op::UploadOp => { o = lit(move o, "\\"upload\\""); },', 'Op::UploadOp => { o = lit(move o, "\\"uploads\\""); },'),
    ('prof_postal', '"\\"postal-code\\""', '"\\"postal\\""'),
    ('prof_level2', '"\\"address-level2\\""', '"\\"address-level\\""'),
    ('section_none', '"\\"none\\""', '"\\"no\\""'),
    ('part_code', 'Part::Code => { o = lit(move o, "\\"code\\""); },', 'Part::Code => { o = lit(move o, "\\"otp\\""); },'),
    ('fill_kinds_comma', 'if i > 0 { o = lit(move o, ","); }\n    o = push_prof_kind(', 'o = push_prof_kind('),
    ('fill_count', 'o = uint_val(move o, f.count);', 'o = uint_val(move o, len(f.kinds));'),
    ('fill_section', 'o = push_section(move o, s);', 'o = push_section(move o, Section::Shipping);'),
    ('fill_index', 'o = lit(move o, ",\\"index\\":");\n    o = uint_val(move o, n);', 'o = lit(move o, ",\\"index\\":");\n    o = uint_val(move o, 0);'),
    ('files_comma', 'if i > 0 { o = lit(move o, ","); }\n    o = push_file(', 'o = push_file('),
    ('file_size', 'o = uint_val(move o, f.size);', 'o = uint_val(move o, 0);'),
    ('file_name_scrub', 'o = lit(move o, "{\\"name\\":");\n  o = text_val(move o, f.name);', 'o = lit(move o, "{\\"name\\":");\n  o = scrubbed_val(move o, f.name);'),
    ('risks_comma', 'if i > 0 { o = lit(move o, ","); }\n    o = push_risk(', 'o = push_risk('),
    ('action_origin', 'o = lit(move o, ",\\"origin\\":");\n  o = text_val(move o, x.origin);', 'o = lit(move o, ",\\"origin\\":");\n  o = text_val(move o, x.url);'),
    ('action_url', 'o = lit(move o, ",\\"url\\":");\n  o = text_val(move o, x.url);', 'o = lit(move o, ",\\"url\\":");\n  o = text_val(move o, x.origin);'),
    ('target_name', 'o = lit(move o, ",\\"name\\":");\n    o = text_val(move o, t.name);', 'o = lit(move o, ",\\"name\\":");\n    o = text_val(move o, t.role);'),
    ('destination_scrub', 'o = put(move o, ",\\"destination\\":", x.destination);', 'o = put_scrubbed(move o, ",\\"destination\\":", x.destination);'),
    ('text_scrub', 'o = put(move o, ",\\"text\\":", x.text);', 'o = put_scrubbed(move o, ",\\"text\\":", x.text);'),
    ('dialog_field', 'o = put(move o, ",\\"dialog\\":", x.dialog);', 'o = put(move o, ",\\"dialog\\":", x.text);'),
    ('insecure_flag', 'if x.insecure { o = lit', 'if !x.insecure { o = lit'),
    ('remember_drop', 'if x.remember { o = lit(move o, ",\\"remember\\":true"); }', ''),
    ('image_height', 'o = lit(move o, ",\\"height\\":");\n    o = uint_val(move o, im.height);', 'o = lit(move o, ",\\"height\\":");\n    o = uint_val(move o, im.width);'),
    ('image_id_scrub', 'o = text_val(move o, im.id);', 'o = scrubbed_val(move o, im.id);'),
    ('rect_quoted', 'o = put_raw(move o, ",\\"rect\\":", x.rect_json);', 'o = put(move o, ",\\"rect\\":", x.rect_json);'),
    ('top_comma', 'if len(o) > 1 { o = lit(move o, ","); }', 'if len(o) > 0 { o = lit(move o, ","); }'),
    ('top_url', 'o = put_top(move o, "\\"url\\":", a.url);', 'o = put_top(move o, "\\"url\\":", a.tab_id);'),
    ('top_tab_key', 'o = put_top(move o, "\\"tabId\\":", a.tab_id);', 'o = put_top(move o, "\\"tab\\":", a.tab_id);'),
    ('handoff_next', '"\\"handoffNext\\":\\"agent\\""', '"\\"handoffNext\\":\\"user\\""'),
    ('remember_scopes', 'remember = x.remember;', 'remember = false;'),
    ('scopes_origin', 'o = lit(move o, "\\"scopes\\":[\\"once\\",\\"project\\"]");\n      },\n      AKind::BrowserAction', 'o = lit(move o, "\\"scopes\\":[\\"once\\"]");\n      },\n      AKind::BrowserAction'),
    ('scopes_remember', 'if remember { o = lit(move o, "\\"scopes\\":[\\"once\\",\\"project\\"]"); } else {', 'if !remember { o = lit(move o, "\\"scopes\\":[\\"once\\",\\"project\\"]"); } else {'),
    ('scopes_pending', 'if is_pending(a.status) {', 'if !is_pending(a.status) {'),
    ('pending_declined', 'AStatus::Declined => { return false; },', 'AStatus::Declined => { return true; },'),
    ('other_kind', 'AKind::OtherKind => { return move o; },', 'AKind::OtherKind => {},'),
    ('wait_id', 'o = text_val(move o, w.id);', 'o = text_val(move o, w.at);'),
    ('wait_reason_scrub', 'o = put_scrubbed(move o, ",\\"reason\\":", w.reason);', 'o = put(move o, ",\\"reason\\":", w.reason);'),
    ('wait_url_scrub', 'o = put(move o, ",\\"url\\":", w.url);', 'o = put_scrubbed(move o, ",\\"url\\":", w.url);'),
    ('wait_ended_key', '",\\"endedAt\\":"', '",\\"ended\\":"'),
    ('wait_auto_key', 'o = lit(move o, ",\\"auto\\":");', 'o = lit(move o, ",\\"autoOf\\":");'),
    ('waits_comma', 'if i > 0 { o = lit(move o, ","); }\n    o = wait_json(', 'o = wait_json('),
    ('wkind_takeover', '"\\"takeover\\""', '"\\"takeoff\\""'),
    ('wstate_returned', '"\\"returned\\""', '"\\"back\\""'),
    ('auto_untouched', '"\\"untouched\\""', '"\\"untouch\\""'),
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
    hand = signatures(HERE / "hand/browserappr.rs")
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
    harness.write_text(template.replace("@SOL@", str(binding)).replace("@HAND@", str(HERE / "hand/browserappr.rs")))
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


CELLS = (("summary_S", 1000000), ("parts_M", 100000), ("summary_M", 100000), ("waits_L", 100))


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
    parser.add_argument("--lair-copy", type=Path, help="checkout or directory containing the pinned src/remote/phone-shapes.ts, src/shared/i18n/browser.ts and src/shared/schedule-lists.ts")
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
