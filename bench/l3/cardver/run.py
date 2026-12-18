#!/usr/bin/env python3
"""Run the phone card / action line / file version shapers (LMAP-WO: workCardOf, appActionLineOf, fileVersionListOf, fileVersionViewOf) benchmark on rs/rust and rs/llvm."""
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
    ('pending_unknown', 'if t.unknown <= 9007199254740991 { n = t.unknown; }', 'if t.unknown <= 9007199254740991 { n = 0; }'),
    ('pending_planned', 'VStatus::Planned => { planned = planned + 1; },', 'VStatus::Planned => {},'),
    ('pending_skipped', 'VStatus::Skipped => {},\n    }\n  }\n  return n + planned;', 'VStatus::Skipped => { planned = planned + 1; },\n    }\n  }\n  return n + planned;'),
    ('targets_order', 'o = lit(move o, ",\\"candidate\\":");\n  o = uint_val(move o, t.candidate);\n  o = lit(move o, ",\\"unknown\\":");\n  o = uint_val(move o, t.unknown);', 'o = lit(move o, ",\\"unknown\\":");\n  o = uint_val(move o, t.unknown);\n  o = lit(move o, ",\\"candidate\\":");\n  o = uint_val(move o, t.candidate);'),
    ('targets_note', 'o = put(move o, ",\\"note\\":", t.note);', ''),
    ('verify_label', 'o = text_val(move o, vec_get::<Verify>(v, i).label);', 'o = text_val(move o, "");'),
    ('verify_status', 'o = push_vstatus(move o, vec_get::<Verify>(v, i).status);', 'o = push_vstatus(move o, VStatus::Done);'),
    ('verify_flag', 'if card.has_verify { o = push_verify', 'if len(card.verify) > 0 { o = push_verify'),
    ('conflicts_flag', 'if card.has_conflicts {', 'if len(card.conflicts) > 0 {'),
    ('state_name', 'CState::WaitingUser => { o = lit(move o, "\\"waiting-user\\""); },', 'CState::WaitingUser => { o = lit(move o, "\\"waiting\\""); },'),
    ('state_blocked', 'CState::Blocked => { o = lit(move o, "\\"blocked\\""); },', 'CState::Blocked => { o = lit(move o, "\\"done\\""); },'),
    ('halted_text', 'if halted { o = lit(move o, ",\\"halted\\":true"); }', 'if halted { o = lit(move o, ",\\"halted\\":false"); }'),
    ('halted_order', 'if halted { o = lit(move o, ",\\"halted\\":true"); }\n  o = put(move o, ",\\"turnId\\":", card.by_turn);', 'o = put(move o, ",\\"turnId\\":", card.by_turn);\n  if halted { o = lit(move o, ",\\"halted\\":true"); }'),
    ('auto_stopped', 'if a.stopped { o = lit(move o, ",\\"stopped\\":true"); }', ''),
    ('auto_count', 'o = lit(move o, ",\\"autoContinue\\":{\\"count\\":");\n    o = uint_val(move o, a.count);', 'o = lit(move o, ",\\"autoContinue\\":{\\"count\\":");\n    o = uint_val(move o, 0);'),
    ('card_done', 'o = push_strings(move o, card.done);', 'o = push_strings(move o, card.conflicts);'),
    ('strings_comma', 'if i > 0 { o = lit(move o, ","); }\n    o = text_val(move o, vec_get::<String>(items, i));', 'o = text_val(move o, vec_get::<String>(items, i));'),
    ('display_effect', 'match d.effect { Some(e) => { return true; }, None => {}, }', ''),
    ('display_outcome', 'match d.outcome { Some(e) => { return true; }, None => {}, }', ''),
    ('display_detail', 'match d.detail { Some(e) => { return true; }, None => {}, }', ''),
    ('display_i18n', 'Some(w) => { return is_wire_text(w); },\n    None => { return false; },', 'Some(w) => { return true; },\n    None => { return false; },'),
    ('display_first', 'if first { o = put_i18n(move o, "\\"detailI18n\\":", d.detail_i18n); }', 'if false { o = put_i18n(move o, "\\"detailI18n\\":", d.detail_i18n); }'),
    ('display_comma_outcome', 'if !first { o = lit(move o, ","); }\n    o = lit(move o, "\\"outcome\\":");', 'o = lit(move o, ",\\"outcome\\":");'),
    ('display_comma_detail', 'if !first { o = lit(move o, ","); }\n    o = lit(move o, "\\"detail\\":");', 'o = lit(move o, ",\\"detail\\":");'),
    ('effect_view', 'Effect::View => { o = lit(move o, "\\"view\\""); },', 'Effect::View => { o = lit(move o, "\\"read\\""); },'),
    ('outcome_partial', 'AOutcome::Partial => { o = lit(move o, "\\"partial\\""); },', 'AOutcome::Partial => { o = lit(move o, "\\"failed\\""); },'),
    ('outcome_accepted', 'AOutcome::Accepted => { o = lit(move o, "\\"accepted\\""); },', 'AOutcome::Accepted => { o = lit(move o, "\\"done\\""); },'),
    ('line_ok', 'o = put_bool(move o, ",\\"ok\\":", r.ok);', 'o = put_bool(move o, ",\\"ok\\":", r.auto);'),
    ('line_auto', 'o = put_bool(move o, ",\\"auto\\":", r.auto);', 'o = put_bool(move o, ",\\"auto\\":", r.ok);'),
    ('line_summary', 'o = text_val(move o, r.summary);', 'o = text_val(move o, r.action);'),
    ('line_display', 'if display_present(d) { o = push_display(move o, d); }', 'o = push_display(move o, d);'),
    ('untitled_children', 'o = lit(move o, ",\\"children\\":");\n  o = uint_val(move o, u.children);\n  o = lit(move o, ",\\"attachments\\":");\n  o = uint_val(move o, u.attachments);', 'o = lit(move o, ",\\"children\\":");\n  o = uint_val(move o, u.attachments);\n  o = lit(move o, ",\\"attachments\\":");\n  o = uint_val(move o, u.children);'),
    ('source_deleted', 'if s.deleted { o = lit(move o, ",\\"deleted\\":true"); }', ''),
    ('source_order', 'o = put(move o, ",\\"title\\":", s.title);\n  if s.deleted', 'if s.deleted { o = lit(move o, ",\\"deleted\\":true"); }\n  o = put(move o, ",\\"title\\":", s.title);\n  if false'),
    ('source_session', 'o = put(move o, ",\\"sessionId\\":", s.session_id);', 'o = put(move o, ",\\"sessionId\\":", s.turn_id);'),
    ('line_flags_pos', 'o = lit(move o, ",\\"flags\\":[");', 'o = lit(move o, ",\\"flagz\\":[");'),
    ('line_flag_comma', 'if i > 0 { o = lit(move o, ","); }\n    o = push_flag(', 'o = push_flag('),
    ('flag_unconfirmed', 'Flag::Unconfirmed => { o = lit(move o, "\\"unconfirmed\\""); },', 'Flag::Unconfirmed => { o = lit(move o, "\\"unrecorded\\""); },'),
    ('flag_incomplete', 'Flag::Incomplete => { o = lit(move o, "\\"incomplete\\""); },', 'Flag::Incomplete => { o = lit(move o, "\\"mixed\\""); },'),
    ('line_filekind', 'o = lit(move o, ",\\"fileKind\\":");', 'o = lit(move o, ",\\"kind\\":");'),
    ('line_engine', 'o = put(move o, ",\\"engine\\":", l.engine);', 'o = put(move o, ",\\"engine\\":", l.model);'),
    ('line_deleted', 'if l.deleted { o = lit(move o, ",\\"deleted\\":true"); }', ''),
    ('line_added', 'o = put_uint(move o, ",\\"added\\":", l.added);', 'o = put_uint(move o, ",\\"added\\":", l.removed);'),
    ('line_untitled', 'if let Some(u) = l.untitled { o = push_untitled(move o, u); }', ''),
    ('line_sources_flag', 'if l.has_sources {', 'if len(l.sources) > 0 {'),
    ('line_sources_order', 'o = put_uint(move o, ",\\"removed\\":", l.removed);\n  if let Some(u) = l.untitled { o = push_untitled(move o, u); }', 'if let Some(u) = l.untitled { o = push_untitled(move o, u); }\n  o = put_uint(move o, ",\\"removed\\":", l.removed);'),
    ('vkind_op', 'VKind::Op => { o = lit(move o, "\\"op\\""); },', 'VKind::Op => { o = lit(move o, "\\"app\\""); },'),
    ('vkind_overlap', 'VKind::Overlap => { o = lit(move o, "\\"overlap\\""); },', 'VKind::Overlap => { o = lit(move o, "\\"outside\\""); },'),
    ('vstate_gone', 'VState::Gone => { o = lit(move o, "\\"gone\\""); },', 'VState::Gone => { o = lit(move o, "\\"absent\\""); },'),
    ('fkind_exec', 'FKind::Exec => { o = lit(move o, "\\"exec\\""); },', 'FKind::Exec => { o = lit(move o, "\\"file\\""); },'),
    ('now_unrecorded', 'o = put_bool(move o, ",\\"unrecorded\\":", n.unrecorded);\n  o = put_bool(move o, ",\\"app\\":", n.app);', 'o = put_bool(move o, ",\\"unrecorded\\":", n.app);\n  o = put_bool(move o, ",\\"app\\":", n.unrecorded);'),
    ('now_size', 'o = put_uint(move o, ",\\"size\\":", n.size);\n  o = put(move o, ",\\"sha256\\":", n.sha256);', 'o = put(move o, ",\\"sha256\\":", n.sha256);\n  o = put_uint(move o, ",\\"size\\":", n.size);'),
    ('nstate_link', 'NState::Link => { o = lit(move o, "\\"link\\""); },', 'NState::Link => { o = lit(move o, "\\"other\\""); },'),
    ('list_more', 'if list.more { o = lit(move o, ",\\"more\\":true"); }', 'if !list.more { o = lit(move o, ",\\"more\\":true"); }'),
    ('list_now_before', 'o = lit(move o, "]");\n  o = push_now(move o, list.now);\n  if list.more { o = lit(move o, ",\\"more\\":true"); }', 'o = lit(move o, "]");\n  if list.more { o = lit(move o, ",\\"more\\":true"); }\n  o = push_now(move o, list.now);'),
    ('list_comma', 'if i > 0 { o = lit(move o, ","); }\n    o = push_line(', 'o = push_line('),
    ('view_base_id', 'o = text_val(move o, v.base_id);', 'o = text_val(move o, v.id);'),
    ('view_viewable', 'o = put_bool(move o, ",\\"viewable\\":", v.viewable);', 'o = put_bool(move o, ",\\"viewable\\":", v.image);'),
    ('view_reason_i18n', 'o = put_i18n(move o, ",\\"reasonI18n\\":", v.reason_i18n);', ''),
    ('view_base_text', 'o = put(move o, ",\\"baseText\\":", v.base_text);', 'o = put(move o, ",\\"baseText\\":", v.text);'),
    ('view_image', 'if v.image { o = lit(move o, ",\\"image\\":true"); }', 'if !v.image { o = lit(move o, ",\\"image\\":true"); }'),
    ('view_order', 'o = put(move o, ",\\"text\\":", v.text);\n  o = put(move o, ",\\"baseText\\":", v.base_text);', 'o = put(move o, ",\\"baseText\\":", v.base_text);\n  o = put(move o, ",\\"text\\":", v.text);'),
    ('lit_guard', 'if len(o) + len(s) <= 549755813888 { o = string_push_str(move o, s); }', 'if len(o) + len(s) < 549755813888 { o = string_push_str(move o, s); }'),
    ('put_none', '  if let Some(t) = v {\n    o = lit(move o, key);\n    o = text_val(move o, t);', '  if let Some(t) = v {\n    o = lit(move o, key);\n    o = lit(move o, t);'),
    ('wire_len', 'units(w.key) > 200', 'units(w.key) > 199'),
    ('wire_empty', 'if len(w.key) == 0 || units', 'if units'),
    ('wire_num', 'ArgVal::Num(t) => { if !finite(t) { return false; } },', 'ArgVal::Num(t) => {},'),
    ('wire_other', 'ArgVal::Other => { return false; },', 'ArgVal::Other => {},'),
    ('wire_inf', '!string_eq(t, "-Infinity")', 'true'),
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
    hand = signatures(HERE / "hand/cardver.rs")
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
    harness.write_text(template.replace("@SOL@", str(binding)).replace("@HAND@", str(HERE / "hand/cardver.rs")))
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


CELLS = (("work_card_of_S", 1000000), ("work_card_of_M", 10000), ("app_action_line_of_S", 1000000), ("file_version_list_of_M", 10000),
         ("file_version_list_of_L", 100), ("file_version_view_of_M", 10000))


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
