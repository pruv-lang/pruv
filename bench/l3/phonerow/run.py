#!/usr/bin/env python3
"""Run the phone list row benchmark (LMAP-WY: rowOf) on rs/rust and rs/llvm."""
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
    # status texts and names
    ('ask_text', 'if asking { return lit(move out, "질문 기다리는 중"); }', 'if !asking { return lit(move out, "질문 기다리는 중"); }'),
    ('text_idle', '"쉬는 중"', '"쉬는중"'),
    ('text_running', '"답하는 중"', '"답하는중"'),
    ('text_waiting', '"승인 기다리는 중"', '"승인 기다림"'),
    ('text_stopping', '"멈추는 중"', '"멈춤"'),
    ('text_completed', '"끝남"', '"끝"'),
    ('text_failed', '"실패"', '"실패함"'),
    ('text_interrupted', '"중단됨"', '"중단"'),
    ('text_unknown', '"결과 불명"', '"불명"'),
    ('name_waiting', '"waiting-approval"', '"waiting"'),
    ('name_interrupted', 'Status::Interrupted => { return lit(move out, "interrupted"); },', 'Status::Interrupted => { return lit(move out, "stopping"); },'),
    ('summary_max', 'return cut(line, 200);', 'return cut(line, 199);'),
    ('summary_sep', 'line = string_push_str(move line, " · ");', 'line = string_push_str(move line, " - ");'),
    ('summary_asking', 'let summary: String = summary_text(row.title, row.status, row.asking);', 'let summary: String = summary_text(row.title, row.status, false);'),
    ('summary_status', 'let summary: String = summary_text(row.title, row.status, row.asking);', 'let summary: String = summary_text(row.title, Status::Idle, row.asking);'),
    # copied cut / units
    ('units_astral', 'if c >= 240 { n = n + 1; }', ''),
    ('cut_end', 'let end: usize = max - 1;', 'let end: usize = max;'),
    ('cut_split', 'if split { out = string_push_str(move out, "\ufffd"); }', ''),
    ('cut_ellipsis', 'out = string_push_str(move out, "…");', ''),
    ('cut_astral_step', 'used = used + 2;', 'used = used + 1;'),
    ('escape_control', 'if c < 32 || c == 34 || c == 92 {', 'if c < 31 || c == 34 || c == 92 {'),
    ('escape_u00', 's = string_push_str(move s, "\\\\u00");', 's = string_push_str(move s, "\\\\u0");'),
    # always-written flags and counts
    ('pinned_unread', 'o = bool_val(move o, row.pinned);', 'o = bool_val(move o, row.unread);'),
    ('unread_pinned', 'o = bool_val(move o, row.unread);', 'o = bool_val(move o, row.pinned);'),
    ('compacting_summarizing', 'o = bool_val(move o, row.compacting);', 'o = bool_val(move o, row.summarizing);'),
    ('asking_flag', 'o = bool_val(move o, row.asking);', 'o = bool_val(move o, false);'),
    ('open_question', 'o = bool_val(move o, row.open_question);', 'o = bool_val(move o, row.browser_wait);'),
    ('browser_wait', 'o = bool_val(move o, row.browser_wait);', 'o = bool_val(move o, row.open_question);'),
    ('queued_held', 'o = uint_val(move o, row.queued);', 'o = uint_val(move o, row.held);'),
    ('delegating_cmds', 'o = uint_val(move o, row.delegating);', 'o = uint_val(move o, row.delegating_commands);'),
    ('comment_count', 'o = uint_val(move o, row.comment_count);', 'o = uint_val(move o, row.queued);'),
    ('rev_n', 'o = uint_val(move o, rev.n);', 'o = uint_val(move o, row.queued);'),
    ('rev_epoch', 'o = text_val(move o, rev.epoch);', 'o = text_val(move o, row.id);'),
    ('title_text', 'o = text_val(move o, row.title);', 'o = text_val(move o, row.preview);'),
    ('model_text', 'o = text_val(move o, row.model);', 'o = text_val(move o, row.project_path);'),
    ('updated_text', 'o = text_val(move o, row.updated_at);', 'o = text_val(move o, row.model);'),
    # null / put slots
    ('folder_null', 'o = put(move o, ",\\"folderId\\":", row.folder_id);', 'o = put_or_null(move o, ",\\"folderId\\":", row.folder_id);'),
    ('tag_put', 'o = put_or_null(move o, ",\\"tagId\\":", row.tag_id);', 'o = put(move o, ",\\"tagId\\":", row.tag_id);'),
    ('parent_put', 'o = put_or_null(move o, ",\\"parentId\\":", row.parent_id);', 'o = put(move o, ",\\"parentId\\":", row.parent_id);'),
    ('sync_put', 'o = put_or_null(move o, ",\\"syncForeign\\":", row.sync_foreign);', 'o = put(move o, ",\\"syncForeign\\":", row.sync_foreign);'),
    ('folderpath_put', 'o = put_or_null(move o, ",\\"chatFolderPath\\":", row.chat_folder_path);', 'o = put(move o, ",\\"chatFolderPath\\":", row.chat_folder_path);'),
    ('branch_put', 'o = put_or_null(move o, ",\\"branchRootId\\":", row.branch_root);', 'o = put(move o, ",\\"branchRootId\\":", row.branch_root);'),
    ('effort_put', 'o = put_or_null(move o, ",\\"effort\\":", row.effort);', 'o = put(move o, ",\\"effort\\":", row.effort);'),
    ('engine_null', 'o = put(move o, ",\\"engine\\":", row.engine);', 'o = put_or_null(move o, ",\\"engine\\":", row.engine);'),
    ('account_engine', 'o = put(move o, ",\\"account\\":", row.account);', 'o = put(move o, ",\\"account\\":", row.engine);'),
    ('created_since', 'o = put(move o, ",\\"createdAt\\":", row.created_at);', 'o = put(move o, ",\\"createdAt\\":", row.working_since);'),
    ('since_created', 'o = put(move o, ",\\"workingSince\\":", row.working_since);', 'o = put(move o, ",\\"workingSince\\":", row.created_at);'),
    ('locked_null', 'o = put(move o, ",\\"lockedReason\\":", row.locked_reason);', 'o = put_or_null(move o, ",\\"lockedReason\\":", row.locked_reason);'),
    ('locked_i18n_gate', 'if let Some(reason) = row.locked_reason { o = put_i18n', 'if true { o = put_i18n'),
    ('locked_i18n_source', 'o = put_i18n(move o, ",\\"lockedReasonI18n\\":", row.locked_reason_i18n);', 'o = put_i18n(move o, ",\\"lockedReasonI18n\\":", row.preview_i18n);'),
    ('preview_i18n_source', 'o = put_i18n(move o, ",\\"previewI18n\\":", row.preview_i18n);', 'o = put_i18n(move o, ",\\"previewI18n\\":", row.locked_reason_i18n);'),
    # schedule marks
    ('mark_paused', 'if vec_get::<Mark>(marks, i).paused {', 'if !vec_get::<Mark>(marks, i).paused {'),
    ('mark_next_at', 'o = put(move o, ",\\"nextAt\\":", vec_get::<Mark>(marks, i).next_at);', ''),
    ('mark_next_null', 'o = put(move o, ",\\"nextAt\\":", vec_get::<Mark>(marks, i).next_at);', 'o = put_or_null(move o, ",\\"nextAt\\":", vec_get::<Mark>(marks, i).next_at);'),
    ('mark_same', 'MarkKind::Same => { return lit(move out, "same"); },', 'MarkKind::Same => { return lit(move out, "new"); },'),
    ('mark_new', 'MarkKind::New => { return lit(move out, "new"); },', 'MarkKind::New => { return lit(move out, "same"); },'),
    ('mark_sep', 'if i > 0 { o = lit(move o, ","); }\n    o = lit(move o, "{\\"id\\":");', 'o = lit(move o, "{\\"id\\":");'),
    ('mark_name', 'o = text_val(move o, vec_get::<Mark>(marks, i).name);', 'o = text_val(move o, vec_get::<Mark>(marks, i).id);'),
    # run as, worktree, project
    ('run_as_name', 'o = text_val(move o, r.name);', 'o = text_val(move o, r.person_id);'),
    ('worktree_unreg', '"{\\"projectId\\":null}"', '"null"'),
    ('worktree_name', 'o = put(move o, ",\\"projectName\\":", name);', ''),
    ('worktree_none', 'Origin::NotWorktree => { o = lit(move o, "null"); },', 'Origin::NotWorktree => { o = lit(move o, "{\\"projectId\\":null}"); },'),
    ('project_empty', 'if len(p) > 0 {', 'if true {'),
    ('project_cleared', 'if !written && cleared {', 'if cleared {'),
    ('project_cleared_name', '",\\"projectId\\":null,\\"projectName\\":null"', '",\\"projectId\\":null"'),
    ('project_nonames_flag', 'o = text_val(move o, p);\n          written = true;\n        },\n        Listed::Missing', 'o = text_val(move o, p);\n        },\n        Listed::Missing'),
    ('project_known_flag', 'o = text_val(move o, name);\n          written = true;', 'o = text_val(move o, name);'),
    ('project_known_name', 'o = lit(move o, ",\\"projectName\\":");\n          o = text_val(move o, name);', 'o = lit(move o, ",\\"projectName\\":");\n          o = text_val(move o, p);'),
    # terminal
    ('term_state', 'TermState::Waiting => { return lit(move out, "waiting"); },', 'TermState::Waiting => { return lit(move out, "working"); },'),
    ('term_started_comma', 'if let Some(b) = t.started {\n    if n > 0 { o = lit(move o, ","); }', 'if let Some(b) = t.started {'),
    ('term_done_comma', 'if let Some(d) = t.done_at {\n    if n > 0 { o = lit(move o, ","); }', 'if let Some(d) = t.done_at {'),
    ('term_started_count', 'o = bool_val(move o, b);\n    n = n + 1;', 'o = bool_val(move o, b);'),
    ('term_state_count', 'o = lit(move o, "\\"");\n    n = n + 1;\n  }\n  if let Some(b)', 'o = lit(move o, "\\"");\n  }\n  if let Some(b)'),
    ('term_started_false', 'o = bool_val(move o, b);', 'o = lit(move o, "true");'),
    # kinds and approval
    ('pkind_prompt', 'PreviewKind::Prompt => { return lit(move out, "prompt"); },', 'PreviewKind::Prompt => { return lit(move out, "reply"); },'),
    ('pkind_sub', 'PreviewKind::Sub => { return lit(move out, "sub"); },', 'PreviewKind::Sub => { return lit(move out, "tool"); },'),
    ('pkind_unknown', 'PreviewKind::Unknown => { return lit(move out, "unknown"); },', 'PreviewKind::Unknown => { return lit(move out, "interrupted"); },'),
    ('approval_ws', 'Approval::Workspace => { return lit(move out, "workspace"); },', 'Approval::Workspace => { return lit(move out, "ask"); },'),
    ('approval_full', 'Approval::Full => { return lit(move out, "full"); },', 'Approval::Full => { return lit(move out, "workspace"); },'),
    # i18n
    ('i18n_has_args', 'if w.has_args {', 'if true {'),
    ('i18n_comma', 'if i > 0 { o = lit(move o, ","); }\n      o = push_arg', 'o = push_arg'),
    ('i18n_num_text', 'ArgVal::Num(t) => { o = lit(move o, t); },', 'ArgVal::Num(t) => { o = text_val(move o, t); },'),
    ('i18n_str_raw', 'ArgVal::Str(t) => { o = text_val(move o, t); },', 'ArgVal::Str(t) => { o = lit(move o, t); },'),
    ('i18n_key', 'o = text_val(move o, w.key);', 'o = text_val(move o, key);'),
    ('arg_name', 'o = text_val(move o, a.name);', 'o = text_val(move o, "a");'),
    ('bool_false', 'return lit(move out, "false");', 'return lit(move out, "true");'),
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
        # KD-TN1 (the summary cut inside a surrogate pair: Lair keeps a lone surrogate, the port writes U+FFFD): the spec
        # lane is toWellFormed; every other row must agree.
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
    hand = signatures(HERE / "hand/phonerow.rs")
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
    harness.write_text(template.replace("@SOL@", str(binding)).replace("@HAND@", str(HERE / "hand/phonerow.rs")))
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
    print(f"mutants: {len(chosen) - len(survivors)}/{len(chosen)} killed; survivors/unresolved {survivors}")
    return not survivors


CELLS = (("S", 1000000), ("M", 100000), ("M2", 100000))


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
        ok &= mutants(case_data, scratch, env, args.mutant)
    return 0 if ok else 1


if __name__ == "__main__":
    try:
        sys.exit(main())
    except (RuntimeError, OSError, subprocess.TimeoutExpired) as error:
        sys.exit(str(error))
