#!/usr/bin/env python3
"""Run the common-memory result shaper (LMAP-WK: memoryResultOf, memorySessionIds and their helpers) benchmark on rs/rust and rs/llvm."""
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
LAIR_COMMIT = "f049c81ab"
BACKENDS = ("rust", "llvm")
sys.dont_write_bytecode = True

# Each edit must match one source fragment. Boundaries in judge.mjs exercise these
# even when no random cases are requested.
MUTANTS = (
    ('owned_and', 'return is_session(scope) && is_hidden(hidden, sid);', 'return is_session(scope) || is_hidden(hidden, sid);'),
    ('session_eq', 'return string_eq(scope, "session");', 'return string_eq(scope, "global");'),
    ('is_hidden_neg', 'Some(s) => { return set_contains::<ref str>(hidden, s); },', 'Some(s) => { return !set_contains::<ref str>(hidden, s); },'),
    ('owned_opt_none', 'fn owned_opt(scope: Option<String>, sid: Option<String>, hidden: HashSet<ref str>) -> bool\n{\n  match scope {\n    Some(s) => { return owned_by_hidden(s, sid, hidden); },\n    None => { return false; },', 'fn owned_opt(scope: Option<String>, sid: Option<String>, hidden: HashSet<ref str>) -> bool\n{\n  match scope {\n    Some(s) => { return owned_by_hidden(s, sid, hidden); },\n    None => { return is_hidden(hidden, sid); },'),
    ('owner_neg', '      if !set_contains::<ref str>(hidden, s) {\n        o = lit(move o, key);', '      if set_contains::<ref str>(hidden, s) {\n        o = lit(move o, key);'),
    ('source_neg', '      if set_contains::<ref str>(hidden, s.session_id) {', '      if !set_contains::<ref str>(hidden, s.session_id) {'),
    ('source_hidden_text', '        o = lit(move o, "{}");', '        o = lit(move o, "null");'),
    ('source_turn_key', 'o = put(move o, ",\\"turnId\\":", s.turn_id);', 'o = put(move o, ",\\"turn\\":", s.turn_id);'),
    ('mem_text', 'if owned { o = lit(move o, "\\"\\""); } else { o = text_val(move o, m.text); }', 'o = text_val(move o, m.text);'),
    ('mem_text_empty', 'if owned { o = lit(move o, "\\"\\""); } else { o = text_val(move o, m.text); }', 'if owned { o = lit(move o, "\\"\\""); } else { o = lit(move o, "\\"\\""); }'),
    ('mem_hidden_flag', 'if owned { o = lit(move o, ",\\"hidden\\":true"); }', 'if !owned { o = lit(move o, ",\\"hidden\\":true"); }'),
    ('mem_created', 'o = text_val(move o, m.created_at);', 'o = text_val(move o, m.updated_at);'),
    ('mem_rev', 'o = int_val(move o, m.rev);', 'o = int_val(move o, 0);'),
    ('mem_owner_plain', 'o = put_owner(move o, ",\\"sessionId\\":", m.session_id, hidden);', 'o = put(move o, ",\\"sessionId\\":", m.session_id);'),
    ('mem_expired', 'o = put_bool(move o, ",\\"expired\\":", m.expired);', ''),
    ('mem_project', 'o = put(move o, ",\\"projectId\\":", m.project_id);', 'o = put(move o, ",\\"projectId\\":", m.expires_at);'),
    ('mems_comma', 'if i > 0 { o = lit(move o, ","); }\n    o = push_mem(', 'if i > 1 { o = lit(move o, ","); }\n    o = push_mem('),
    ('projects_comma', 'if i > 0 { o = lit(move o, ","); }\n    let p: ref ProjInfo', 'if i > 1 { o = lit(move o, ","); }\n    let p: ref ProjInfo'),
    ('projects_registered', 'if p.registered { o = lit(move o, "true"); }', 'if !p.registered { o = lit(move o, "true"); }'),
    ('usage_comma', 'if i > 0 { o = lit(move o, ","); }\n    let p: ref ProjUse', 'if i > 1 { o = lit(move o, ","); }\n    let p: ref ProjUse'),
    ('usage_colon', 'o = lit(move o, ":");\n    o = int_val(move o, p.bytes);', 'o = lit(move o, ",");\n    o = int_val(move o, p.bytes);'),
    ('usage_bytes', 'o = int_val(move o, p.bytes);', 'o = int_val(move o, 0);'),
    ('list_global', 'o = int_val(move o, list.usage_global);', 'o = int_val(move o, list.limit_item);'),
    ('list_limit_scope', 'o = int_val(move o, list.limit_scope);', 'o = int_val(move o, list.limit_item);'),
    ('list_autosave', 'if list.auto_save { o = lit(move o, "true"); }', 'if !list.auto_save { o = lit(move o, "true"); }'),
    ('list_current', 'o = put(move o, ",\\"currentProjectId\\":", list.current_project_id);', ''),
    ('list_session_usage', 'o = int_val(move o, s.usage);', 'o = int_val(move o, 0);'),
    ('list_session_id', 'o = lit(move o, ",\\"session\\":{\\"id\\":");', 'o = lit(move o, ",\\"session\\":{\\"sid\\":");'),
    ('log_filter', 'if !owned_by_hidden(e.scope, e.session_id, set) {', 'if owned_by_hidden(e.scope, e.session_id, set) {'),
    ('log_comma', 'if wrote { o = lit(move o, ","); }', 'if !wrote { o = lit(move o, ","); }'),
    ('log_text', 'o = put(move o, ",\\"text\\":", e.text);', 'o = put(move o, ",\\"text\\":", e.project_id);'),
    ('log_owner_plain', 'o = put_owner(move o, ",\\"sessionId\\":", e.session_id, hidden);', 'o = put(move o, ",\\"sessionId\\":", e.session_id);'),
    ('log_source', 'o = put_source(move o, ",\\"source\\":", e.source, hidden);', ''),
    ('log_seq', 'o = int_val(move o, e.seq);', 'o = int_val(move o, e.rev);'),
    ('log_how', 'o = text_val(move o, e.how);', 'o = text_val(move o, e.action);'),
    ('log_expires', 'o = put(move o, ",\\"expiresAt\\":", e.expires_at);', ''),
    ('rev_owned', 'if !owned_opt(r.scope, r.session_id, hidden) {', 'if owned_opt(r.scope, r.session_id, hidden) {'),
    ('rev_deleted', 'if r.deleted { o = lit(move o, ",\\"deleted\\":true"); }', 'if !r.deleted { o = lit(move o, ",\\"deleted\\":true"); }'),
    ('rev_expires', 'o = put(move o, ",\\"expiresAt\\":", r.expires_at);', 'o = put(move o, ",\\"expiresAt\\":", r.text);'),
    ('rev_scope', 'o = put(move o, ",\\"scope\\":", r.scope);', ''),
    ('revs_comma', 'if i > 0 { o = lit(move o, ","); }\n    o = push_rev(', 'if i > 1 { o = lit(move o, ","); }\n    o = push_rev('),
    ('cand_owned', 'let owned: bool = is_hidden(hidden, c.owner_session_id);', 'let owned: bool = false;'),
    ('cand_memory', 'if !owned { o = put(move o, ",\\"memoryId\\":", c.memory_id); }', 'o = put(move o, ",\\"memoryId\\":", c.memory_id);'),
    ('cand_rev', 'if !owned { o = put_int(move o, ",\\"rev\\":", c.rev); }', 'o = put_int(move o, ",\\"rev\\":", c.rev);'),
    ('cand_undoable', 'if !owned { o = put_bool(move o, ",\\"undoable\\":", c.undoable); }', 'o = put_bool(move o, ",\\"undoable\\":", c.undoable);'),
    ('cand_shown', 'if !owned { o = put(move o, ",\\"shownText\\":", c.shown_text); }', 'o = put(move o, ",\\"shownText\\":", c.shown_text);'),
    ('cand_how_hidden', 'o = put(move o, ",\\"how\\":", c.how);', 'if !owned { o = put(move o, ",\\"how\\":", c.how); }'),
    ('cand_blocked_hidden', 'o = put(move o, ",\\"blocked\\":", c.blocked);', 'if !owned { o = put(move o, ",\\"blocked\\":", c.blocked); }'),
    ('cand_auto_hidden', 'o = put(move o, ",\\"autoSkipped\\":", c.auto_skipped);', 'if !owned { o = put(move o, ",\\"autoSkipped\\":", c.auto_skipped); }'),
    ('cand_edited_hidden', 'o = put(move o, ",\\"edited\\":", c.edited);', 'if !owned { o = put(move o, ",\\"edited\\":", c.edited); }'),
    ('cand_removed', 'if c.removed { o = lit(move o, ",\\"removed\\":true"); }', 'if !c.removed { o = lit(move o, ",\\"removed\\":true"); }'),
    ('cand_expired', 'o = put_bool(move o, ",\\"expired\\":", c.expired);\n  o = lit(move o, "}");', 'o = lit(move o, "}");'),
    ('cands_comma', 'if i > 0 { o = lit(move o, ","); }\n    o = push_cand(', 'if i > 1 { o = lit(move o, ","); }\n    o = push_cand('),
    ('changed_removed', 'o = put(move o, ",\\"removedId\\":", changed.removed_id);', ''),
    ('changed_memory', 'o = lit(move o, ",\\"memory\\":");', 'o = lit(move o, ",\\"mem\\":");'),
    ('fail_i18n', 'o = put_i18n(move o, ",\\"errorI18n\\":", fail.error_i18n);', ''),
    ('fail_current', 'o = lit(move o, ",\\"current\\":");', 'o = lit(move o, ",\\"cur\\":");'),
    ('fail_usage', 'o = put_int(move o, ",\\"usage\\":", fail.usage);', ''),
    ('fail_sensitive', 'o = put(move o, ",\\"sensitive\\":", fail.sensitive);', ''),
    ('fail_code', 'o = text_val(move o, fail.code);', 'o = text_val(move o, fail.error);'),
    ('ids_order', '  match src {\n    Some(s) => { o = vec_push::<String>(move o, string_from(s.session_id)); },\n    None => {},\n  }\n  match sid {\n    Some(s) => { o = vec_push::<String>(move o, string_from(s)); },\n    None => {},\n  }', '  match sid {\n    Some(s) => { o = vec_push::<String>(move o, string_from(s)); },\n    None => {},\n  }\n  match src {\n    Some(s) => { o = vec_push::<String>(move o, string_from(s.session_id)); },\n    None => {},\n  }'),
    ('ids_no_source', 'Some(s) => { o = vec_push::<String>(move o, string_from(s.session_id)); },', 'Some(s) => {},'),
    ('ids_revisions', 'match vec_get::<Rev>(items, i).session_id {', 'match vec_get::<Rev>(items, i).scope {'),
    ('ids_candidates', 'match vec_get::<Cand>(items, i).owner_session_id {', 'match vec_get::<Cand>(items, i).memory_id {'),
    ('ids_list', "o = push_ids(move o, m.source, m.session_id);\n  }\n  return move o;\n}\n\n// memorySessionIds, kind 'list-log'", "  }\n  return move o;\n}\n\n// memorySessionIds, kind 'list-log'"),
    ('ids_log', 'o = push_ids(move o, e.source, e.session_id);', 'o = push_ids(move o, e.source, e.text);'),
    ('lit_guard', 'if len(o) + len(s) <= 549755813888 { o = string_push_str(move o, s); }', 'if len(o) + len(s) < 549755813888 { o = string_push_str(move o, s); }'),
    ('put_none', '  if let Some(t) = v {\n    o = lit(move o, key);\n    o = text_val(move o, t);', '  if let Some(t) = v {\n    o = lit(move o, key);\n    o = lit(move o, t);'),
    ('wire_len', 'units(w.key) > 200', 'units(w.key) > 199'),
    ('wire_empty', 'if len(w.key) == 0 || units', 'if units'),
    ('wire_num', 'ArgVal::Num(t) => { if !finite(t) { return false; } },', 'ArgVal::Num(t) => {},'),
    ('wire_other', 'ArgVal::Other => { return false; },', 'ArgVal::Other => {},'),
    ('wire_noargs', '  if w.has_args {\n    o = lit(move o, ",\\"args\\":{");', '  if len(w.args) > 0 {\n    o = lit(move o, ",\\"args\\":{");'),
    ('bin_false', 'if b { o = lit(move o, "true"); } else { o = lit(move o, "false"); }', 'if b { o = lit(move o, "true"); }'),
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
    hand = signatures(HERE / "hand/memresult.rs")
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
    harness.write_text(template.replace("@SOL@", str(binding)).replace("@HAND@", str(HERE / "hand/memresult.rs")))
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


CELLS = (("memory_list_M", 10000), ("memory_list_L", 50), ("memory_log_M", 1000), ("memory_candidates_S", 1000000), ("memory_ids_list_M", 10000))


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
