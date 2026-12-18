#!/usr/bin/env python3
"""Run the turnOf approval part (LMAP-XF: phone-shapes.ts 1050-1068) benchmark on rs/rust and rs/llvm."""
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
    ('mode_workspace', 'Mode::Workspace => { return "workspace"; },', 'Mode::Workspace => { return "full"; },'),
    ('mode_full', 'Mode::Full => { return "full"; },', 'Mode::Full => { return "ask"; },'),
    ('mode_none', '    None => { return "ask"; },\n  }\n}\n\nfn kind_name', '    None => { return "full"; },\n  }\n}\n\nfn kind_name'),
    ('name_command', 'Kind::Command => { return "command"; },', 'Kind::Command => { return "cmd"; },'),
    ('name_file', 'Kind::FileChange => { return "file-change"; },', 'Kind::FileChange => { return "file"; },'),
    ('name_question', 'Kind::Question => { return "question"; },', 'Kind::Question => { return "elicitation"; },'),
    ('name_elicit', 'Kind::Elicitation => { return "elicitation"; },', 'Kind::Elicitation => { return "question"; },'),
    ('name_origin', 'Kind::BrowserOrigin => { return "browser-origin"; },', 'Kind::BrowserOrigin => { return "browser"; },'),
    ('name_handoff', 'Kind::BrowserHandoff => { return "browser-handoff"; },', 'Kind::BrowserHandoff => { return "browser"; },'),
    ('name_baction', 'Kind::BrowserAction => { return "browser-action"; },', 'Kind::BrowserAction => { return "browser"; },'),
    ('lang_default', '    None => { return Lang::Ko; },', '    None => { return Lang::En; },'),
    ('manual_auto', 'if !a.auto { return true; }', 'if !a.auto { return false; }'),
    ('manual_structured', 'if !structured || !a.item.allowed_by { return false; }', 'if !a.item.allowed_by { return false; }'),
    ('manual_session', 'if !structured || !a.item.allowed_by { return false; }', 'if !structured { return false; }'),
    ('manual_accepted', 'AStatus::Accepted => { return true; },\n    AStatus::Pending => { return false; },', 'AStatus::Accepted => { return true; },\n    AStatus::Pending => { return true; },'),
    ('manual_declined', 'AStatus::Declined => { return false; },\n    AStatus::Expired => { return false; },\n  }\n}\n\n// canRaise', 'AStatus::Declined => { return true; },\n    AStatus::Expired => { return false; },\n  }\n}\n\n// canRaise'),
    ('raise_no_session', '        None => { return None; },\n      }\n    },\n    AStatus::Accepted', '        None => { return Some(false); },\n      }\n    },\n    AStatus::Accepted'),
    ('raise_accepted', '    AStatus::Accepted => { return None; },', '    AStatus::Accepted => { return Some(false); },'),
    ('raise_swap', 'raise_to_full_allowed(k, s.settings_assistant, s.run_as, m)', 'raise_to_full_allowed(k, s.settings_assistant, false, m)'),
    ('raise_assistant', 'raise_to_full_allowed(k, s.settings_assistant, s.run_as, m)', 'raise_to_full_allowed(k, false, s.run_as, m)'),
    ('auto_app_kind', '    Kind::AppCall => {\n      kind = Kind::Command;', '    Kind::AppCall => {\n      kind = Kind::AppCall;'),
    ('auto_mcp_kind', '    Kind::McpTool => {\n      kind = Kind::Command;', '    Kind::McpTool => {\n      kind = Kind::McpTool;'),
    ('auto_app_summary', 'summary = replace(inout f.summary, string_new());', 'summary = replace(inout f.reason, string_new());'),
    ('auto_app_command', 'command = Some(replace(inout f.command, string_new()));', 'command = None;'),
    ('auto_mcp_head', 'what = lit(move what, "명령 승인 ");\n      what = push_word(move what, item.status, true);\n      what = lit(move what, ": ");\n      let line: String = first_line(full, 150);', 'what = lit(move what, "승인 ");\n      what = push_word(move what, item.status, true);\n      what = lit(move what, ": ");\n      let line: String = first_line(full, 150);'),
    ('auto_mcp_line', 'let line: String = first_line(full, 150);', 'let line: String = first_line(full, 100);'),
    ('auto_mcp_command', 'command = Some(first_line(full, 300));', 'command = Some(first_line(full, 150));'),
    ('auto_command_kind', 'Kind::Command => { summary = generic_summary(item); command = copy_text(item.command); },', 'Kind::Command => { summary = generic_summary(item); command = None; },'),
    ('auto_cut', '  let what: String = generic_what(item);\n  return cut(what, 200);', '  let what: String = generic_what(item);\n  return cut(what, 100);'),
    ('base_cwd', 'cwd: string_from(item.cwd),', 'cwd: string_from(item.id),'),
    ('base_created', 'created_at: string_from(item.created_at),', 'created_at: string_from(item.id),'),
    ('appr_key', 'o = lit(move o, "\\"approvals\\":[");', 'o = lit(move o, "\\"approval\\":[");'),
    ('appr_comma', '      if any {\n        o = lit(move o, ",");\n      } else {\n        if len(o) > 1 { o = lit(move o, ","); }\n        o = lit(move o, "\\"approvals', '      if any {\n        o = lit(move o, ";");\n      } else {\n        if len(o) > 1 { o = lit(move o, ","); }\n        o = lit(move o, "\\"approvals'),
    ('appr_browser', 'browser: browser };', 'browser: false };'),
    ('appr_structured', 'approval_of(vec_get::<AItem>(items, i).item, lang, structured, more)', 'approval_of(vec_get::<AItem>(items, i).item, lang, false, more)'),
    ('appr_close', '  if any { o = lit(move o, "]"); }\n  return move o;\n}\n\n// The `browserWaits`', '  o = lit(move o, "]");\n  return move o;\n}\n\n// The `browserWaits`'),
    ('waits_flag', 'if browser && len(waits) > 0 {', 'if len(waits) > 0 {'),
    ('waits_empty', 'if browser && len(waits) > 0 {', 'if browser {'),
    ('waits_key', '"\\"browserWaits\\":"', '"\\"waits\\":"'),
    ('autos_filter', 'if vec_get::<AItem>(items, i).auto {', 'if !vec_get::<AItem>(items, i).auto {'),
    ('autos_key', '"\\"autoApprovals\\":["', '"\\"auto\\":["'),
    ('autos_rowless', 'auto_approval_of(base, vec_get::<AItem>(items, i).rowless)', 'auto_approval_of(base, false)'),
    ('autos_lang', 'o = push_autos(move o, items, lang_of(ctx.lang));', 'o = push_autos(move o, items, Lang::Ko);'),
    ('order', '  o = push_waits(move o, waits, browser);\n  o = push_autos(move o, items, lang_of(ctx.lang));', '  o = push_autos(move o, items, lang_of(ctx.lang));\n  o = push_waits(move o, waits, browser);'),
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
    hand = signatures(HERE / "hand/turnappr.rs")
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
    harness.write_text(template.replace("@SOL@", str(binding)).replace("@HAND@", str(HERE / "hand/turnappr.rs")))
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


CELLS = (("turn_approvals_S", 1000000), ("turn_approvals_M", 100000), ("turn_approvals_L", 10000))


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
