#!/usr/bin/env python3
"""Run the schedule save check / card lines (LMAP-VD) benchmark on rs/rust and rs/llvm."""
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
LAIR_COMMIT = "afb593333"
BACKENDS = ("rust", "llvm")
sys.dont_write_bytecode = True

# Each edit must match one source fragment. Boundaries in judge.mjs exercise these
# even when no random cases are requested.
MUTANTS = (
    ('sw_tab', 'if (9 <= a && a <= 13) || a == 32 { return 1; }', 'if (10 <= a && a <= 13) || a == 32 { return 1; }'),
    ('sw_nbsp', 'a == 194 && b[i + 1] == 160 { return 2; }', 'a == 194 && b[i + 1] == 161 { return 2; }'),
    ('sw_wide', 'if a < 32 || a == 127 { return 1; }', 'if a < 31 || a == 127 { return 1; }'),
    ('uo_astral', 'if c >= 240 { units = units + 2; } else { units = units + 1; }', 'units = units + 1;'),
    ('uo_gt', 'if units > cap { return true; }', 'if units >= cap { return true; }'),
    ('up_gt', 'if units + w > cap { return cut; }', 'if units + w >= cap { return cut; }'),
    ('cv_ellipsis', 'out = string_push_char(move out, 8230);', 'out = string_push_char(move out, 46);'),
    ('js_nbsp', 'v == 32 || (9 <= v && v <= 13) || v == 160 ||', 'v == 32 || (9 <= v && v <= 13) ||'),
    ('sq_once', 'if !in_space { out = string_push_char(move out, 32); in_space = true; }', 'out = string_push_char(move out, 32); in_space = true;'),
    ('ek_cursor', '|| string_eq(id, "cursor");', ';'),
    ('to_mid', 'if string_eq(t, "mid") { return Some(Tier::Mid); }', 'if string_eq(t, "midd") { return Some(Tier::Mid); }'),
    ('nb_shape', 'NotifyVerdict::Shape => { return Some(Bad::ChatShape); },', 'NotifyVerdict::Shape => { return None; },'),
    ('cn_none', 'if string_eq(k, "none") { return ChatSeen::Off; }', 'if string_eq(k, "off") { return ChatSeen::Off; }'),
    ('cc_null', 'if raw.chat == Has::Missing || raw.chat == Has::Null { return ChatSeen::Unset; }', 'if raw.chat == Has::Missing { return ChatSeen::Unset; }'),
    ('cc_idlen', 'if units_over(id, 0, usize(len(id)), 128) { return ChatSeen::Shape; }', 'if units_over(id, 0, usize(len(id)), 127) { return ChatSeen::Shape; }'),
    ('cs_c1', 'if v < 32 || (127 <= v && v <= 159) || v == 8232', 'if v < 32 || (127 <= v && v <= 158) || v == 8232'),
    ('nm_80', 'return start == end || units_over(text, start, end, 80);', 'return start == end || units_over(text, start, end, 81);'),
    ('nm_wide', 'let start: usize = trim_start(text, 0, n, true);', 'let start: usize = trim_start(text, 0, n, false);'),
    ('ik_every', 'raw.local == Has::Other || raw.every { return Kind::Local; }', 'raw.local == Has::Other { return Kind::Local; }'),
    ('cp_set', 'return !raw.precheck_set && (raw.precheck_null', 'return (raw.precheck_null'),
    ('sb_local', 'if raw.local == Has::Value || raw.local == Has::Other { return Some(Bad::ScriptWithLocal); }', 'if raw.local == Has::Value { return Some(Bad::ScriptWithLocal); }'),
    ('sb_urlok', '!has_nul(u, start, end) && raw.url_ok;', '!has_nul(u, start, end);'),
    ('sb_url4000', '!units_over(u, start, end, 4000)', '!units_over(u, start, end, 3999)'),
    ('sb_profnul', 'ok = start < end && !units_over(p, start, end, 128) && !has_nul(p, start, end);', 'ok = start < end && !units_over(p, start, end, 128);'),
    ('sb_order', 'if raw.trigger_bad { return Some(Bad::Trigger); }\n  if raw.script_local_bad { return Some(Bad::Local); }', 'if raw.script_local_bad { return Some(Bad::Local); }\n  if raw.trigger_bad { return Some(Bad::Trigger); }'),
    ('sb_off', 'if chat == ChatSeen::Off { return Some(Bad::ScriptChatNone); }', ''),
    ('lb_new', '(chat != ChatSeen::Unset && chat != ChatSeen::New) || raw.notify_true', '(chat != ChatSeen::Unset) || raw.notify_true'),
    ('ab_prompt', '!units_over(p, 0, usize(len(p)), 20000); },', '!units_over(p, 0, usize(len(p)), 20001); },'),
    ('ab_modelgiven', 'if raw.model_given { verdict = check_model(Slot::Other, "", true); }', 'if false { verdict = check_model(Slot::Other, "", true); }'),
    ('ab_path', 'path_ok = len(p) > 0 && !units_over(p, 0, usize(len(p)), 8192); },', 'path_ok = !units_over(p, 0, usize(len(p)), 8192); },'),
    ('ab_editing', 'if (raw.account_given || !editing) && !check_engine_account', 'if !editing && !check_engine_account'),
    ('ab_clear', 'if raw.clear == ClearIn::Other { return Some(Bad::PrecheckInvalid); }', ''),
    ('ab_order', 'if raw.repeat_bad { return Some(Bad::Repeat); }\n  if raw.precheck_bad { return Some(Bad::Precheck); }', 'if raw.precheck_bad { return Some(Bad::Precheck); }\n  if raw.repeat_bad { return Some(Bad::Repeat); }'),
    ('ci_anyother', '(!tier_given(tier) || raw.any == Has::Other) { return Some(Bad::AnyShape); }', '!tier_given(tier) { return Some(Bad::AnyShape); }'),
    ('ci_fallback', 'if raw.fallback == Has::Other { return Some(Bad::FallbackShape); }', ''),
    ('cs_saved_any', '|| (raw.any == Has::Missing && saved.any);', ';'),
    ('cs_saved_acct', 'Some(a) => { auto = string_eq(a, "auto"); },\n        None => {}', 'Some(a) => { auto = false; },\n        None => {}'),
    ('cs_saved_chat', 'if chat == ChatSeen::Unset { same = saved.chat_same; }', ''),
    ('dc_creating', 'if creating { return Some(bare(Key::ChatEveryNew)); }', 'if !creating { return Some(bare(Key::ChatEveryNew)); }'),
    ('dc_off', 'if k == ChatKind::Off { return Some(bare(Key::ChatNone)); }', 'if k == ChatKind::Off { return Some(bare(Key::ChatNextNew)); }'),
    ('ct_80', 'Some(t) => { return clip_value(t, 80); },', 'Some(t) => { return clip_value(t, 79); },'),
    ('ds_here', 'if here { return Some(bare(Key::ScriptChatHere)); }', ''),
    ('ds_usable', 'if creating && caller_usable { return', 'if creating { return'),
    ('ds_next', 'if chat_given(chat) && !creating { return Some(bare(Key::ScriptChatNextNew)); }', ''),
    ('sd_name300', 'let name: String = clip_value(input.name, 300);', 'let name: String = clip_value(input.name, 299);'),
    ('sd_url_empty', 'Some(u) => { if len(u) > 0 {', 'Some(u) => { if true {'),
    ('sd_connector', 'Some(c) => { out = vec_push::<Line>(move out, shell_line(c)); },', 'Some(c) => {},'),
    ('sd_cmd2000', 'let c: String = clip_trimmed(command, 2000);', 'let c: String = clip_trimmed(command, 1999);'),
    ('sd_timeout', 'let mut seconds: u64 = 60;', 'let mut seconds: u64 = 30;'),
    ('sd_local2000', 'clip_value(input.command, 2000)', 'clip_value(input.command, 300)'),
    ('sd_stop', 'if input.has_stop { out = vec_push::<Line>(move out, bare(Key::Stop)); }', ''),
    ('sd_model', 'if len(input.model) > 0 {', 'if true {'),
    ('sd_effort', 'if len(e) > 0 {\n        engine', 'if true {\n        engine'),
    ('sd_account', 'if len(account) > 0 { out', 'if true { out'),
    ('sd_iso', 'if i == Iso::Worktree { out', 'if i == Iso::Copy { out'),
    ('sd_github', 'if !creating && (input.precheck_clear || input.github)', 'if !creating && input.precheck_clear'),
    ('sd_creating', 'let creating: bool = !text_given(card.id);', 'let creating: bool = text_given(card.id);'),
    ('pt_300', 'return clip_trimmed(string_to_str(squeezed), 300);', 'return clip_trimmed(string_to_str(squeezed), 299);'),
    ('ld_head', 'line(Key::LinkHead, short_id(head), string_new())', 'line(Key::LinkHead, string_new(), string_new())'),
    ('tl_name', 'vec_push::<String>(move out, clip_value(task.name, 300));', 'vec_push::<String>(move out, clip_value(task.name, 299));'),
    ('tl_order', 'match task.local {\n    Some(c) => { lines = push_command(move lines, c); },\n    None => {}\n  }\n  match task.precheck {', 'match task.precheck {\n    Some(c) => { lines = push_command(move lines, c); },\n    None => {}\n  }\n  match task.local {'),
    ('pc_prefix', 'text = string_push_str(move text, "$ ");\n  text = string_push_str(move text, string_to_str(clipped));', 'text = string_push_str(move text, "$");\n  text = string_push_str(move text, string_to_str(clipped));'),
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
        # task_lines: hand appends through `&mut Vec<String>`, Pruv takes and returns the Vec (the same out list).
        params = re.sub(r":\s*&mut\s+", ":", params)
        params = re.sub(r"\s+|&", "", params)
        params = re.sub(r"Vec<([^<>]*)>", r"[\1]", params)
        params = re.sub(r"(^|,)_", r"\1", params)
        functions[name] = (bool(public), params)
    return functions


def structure():
    pruv = signatures(HERE / "root.pruv")
    hand = signatures(HERE / "hand/schedsave.rs")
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
    harness.write_text(template.replace("@SOL@", str(binding)).replace("@HAND@", str(HERE / "hand/schedsave.rs")))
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


CELLS = (("check_input_M", 1000), ("save_details_M", 200), ("save_details_L", 1), ("import_lines_M", 1),
         ("describe_chat_tiny", 1000000), ("describe_script_chat_tiny", 1000000))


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
    parser.add_argument("--lair-copy", type=Path, help="checkout or directory containing the pinned src/backend/schedules.ts and the shared files")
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
