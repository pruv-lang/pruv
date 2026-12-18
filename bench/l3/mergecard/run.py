#!/usr/bin/env python3
"""Run the merge card step benchmark (LMAP-WX: prepareMergeStep, recheckStep) on rs/rust and rs/llvm."""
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
    ('check_failed_ko', '"작업트리를 확인하지 못했습니다."', '"작업트리를 확인 못했습니다."'),
    ('check_failed_en', '"The worktree could not be checked."', '"The worktree cannot be checked."'),
    ('method_invalid_ko', '"method 는 squash 나 merge 여야 합니다."', '"method 는 squash 또는 merge 여야 합니다."'),
    ('method_invalid_en', '"method must be squash or merge."', '"method must be squash or merge"'),
    ('too_long_ko', '"커밋 글은 4000자 이하여야 합니다."', '"커밋 글은 4000자 이하입니다."'),
    ('too_long_en', '"The commit message must be 4000 characters or fewer."', '"The commit message must be 4000 characters or less."'),
    ('key_check', '"wireWork.appAction.worktreeCheckFailed"', '"wireWork.appAction.worktreeCheck"'),
    ('key_method', '"wireWork.appAction.mergeMethodInvalid"', '"wireWork.appAction.mergeMethod"'),
    ('key_long', '"wireWork.appAction.commitMessageTooLong"', '"wireWork.appAction.commitTooLong"'),
    ('why_path_ko', '"폴더 경로가 카드와 달라져 멈췄습니다."', '"폴더 경로가 달라져 멈췄습니다."'),
    ('why_path_en', '"The folder path changed since the card; stopped."', '"The folder path changed; stopped."'),
    ('why_noworktree_ko', '"작업트리를 찾지 못해 멈췄습니다."', '"작업트리를 못 찾아 멈췄습니다."'),
    ('why_noworktree_en', '"The worktree was not found; stopped."', '"The worktree is not found; stopped."'),
    ('why_nohead_ko', '"작업트리의 HEAD 를 읽지 못해 멈췄습니다."', '"작업트리의 HEAD 를 읽지 못했습니다."'),
    ('why_nohead_en', '"The worktree HEAD could not be read; stopped."', '"The worktree HEAD could not be read."'),
    ('why_moved_ko', '"작업트리의 HEAD 가 카드에 보인 것과 달라져 멈췄습니다. 새로 요청하세요."', '"작업트리의 HEAD 가 카드와 달라져 멈췄습니다. 새로 요청하세요."'),
    ('why_moved_en', '"The worktree HEAD differs from what the card showed; stopped. Request again."', '"The worktree HEAD differs from the card; stopped. Request again."'),
    ('why_dirty_ko', '"커밋 안 한 변경이 카드를 만든 뒤 바뀌어 멈췄습니다. 새로 요청하세요."', '"커밋 안 한 변경이 바뀌어 멈췄습니다. 새로 요청하세요."'),
    ('why_dirty_en', '"Uncommitted changes changed after the card was made; stopped. Request again."', '"Uncommitted changes changed; stopped. Request again."'),
    ('meantime_ko', '"그 사이 이미 등록돼 건너뜁니다"', '"이미 등록돼 건너뜁니다"'),
    ('meantime_en', '"Registered in the meantime; skipped"', '"Already registered; skipped"'),
    ('preview_ok_empty', 'if let Some(e) = p.error { return len(e) == 0; }\n  return true;', 'if let Some(e) = p.error { return false; }\n  return true;'),
    ('preview_err_empty', 'if let Some(e) = p.error { return len(e) > 0; }\n  return false;', 'if let Some(e) = p.error { return true; }\n  return false;'),
    ('target_both', 'if bl > 0 && dl > 0 { o = lit(move o, " · "); }', 'if bl > 0 || dl > 0 { o = lit(move o, " · "); }'),
    ('target_empty', 'if bl == 0 && dl == 0 { return None; }', 'if bl == 0 || dl == 0 { return None; }'),
    ('nul_check', '  return has_nul(given);', '  return false;'),
    ('limit_4000', 'units_over(given, 0, usize(len(given)), 4000)', 'units_over(given, 0, usize(len(given)), 4001)'),
    ('trim_message', 'if let Some(m) = message { return too_long(trimmed(m)); }', 'if let Some(m) = message { return too_long(m); }'),
    ('chosen_trim', 'if len(trimmed(m)) > 0 { return string_from(trimmed(m)); }', 'if len(trimmed(m)) > 0 { return string_from(m); }'),
    ('chosen_blank', 'if len(trimmed(m)) > 0 { return', 'if len(m) > 0 { return'),
    ('prior_falsy', 'falsy = len(p) == 0; }', 'falsy = false; }'),
    ('prior_undef', 'if let Some(p) = step.prior_problem { undef = false;', 'if let Some(p) = step.prior_problem { undef = true;'),
    ('basis_problem_empty', 'if len(p) > 0 { problem = Some(Problem::FromBasis);', 'if len(p) > 1 { problem = Some(Problem::FromBasis);'),
    ('method_merge', 'MethodArg::Merge => { method = Method::Merge; },', 'MethodArg::Merge => {},'),
    ('method_other_guard', 'if falsy { problem = Some(Problem::MethodInvalid);', 'if undef { problem = Some(Problem::MethodInvalid);'),
    ('long_guard', 'if given_too_long(step.message) && falsy {', 'if given_too_long(step.message) && undef {'),
    ('preview_head', 'expect_head = Some(string_from(p.head));', 'expect_head = Some(string_from(p.base));'),
    ('preview_fp', 'if let Some(f) = b.fingerprint { expect_fingerprint = Some(string_from(f)); }', ''),
    ('preview_err_undef', '} else if undef {\n            problem = Some(Problem::FromPreview);', '} else {\n            problem = Some(Problem::FromPreview);'),
    ('sync_err_undef', 'if preview_err(p) && undef { problem = Some(Problem::FromPreview); }', 'if preview_err(p) { problem = Some(Problem::FromPreview); }'),
    ('clean_discard', 'discard = step.discard;', 'discard = false;'),
    ('clean_delete', 'delete_branch = step.delete_branch;', 'delete_branch = step.discard;'),
    ('no_basis_problem', 'problem: Some(Problem::CheckFailed),\n    target: None', 'problem: None,\n    target: None'),
    ('line_base_ko', '"기준 "); } else { o = lit(move o, "Base ");', '"기준: "); } else { o = lit(move o, "Base ");'),
    ('line_base_source', '" · 원본 브랜치 "', '" · 원본 "'),
    ('line_base_source_en', '" · source branch "', '" · source "'),
    ('line_base_source_empty', 'if let Some(s) = p.source_branch {\n    if len(s) > 0 {', 'if let Some(s) = p.source_branch {\n    if len(s) >= 0 {'),
    ('counts_ko_head', '"커밋된 변경 중 바뀔 파일 "', '"커밋된 변경 파일 "'),
    ('counts_total', 'o = uint_text(move o, files_total(p));\n    o = lit(move o, "개(커밋 안 한 변경 제외) · 작업트리 앞섬 ");', 'o = uint_text(move o, p.files);\n    o = lit(move o, "개(커밋 안 한 변경 제외) · 작업트리 앞섬 ");'),
    ('counts_ahead', 'o = uint_text(move o, p.ahead);\n    o = lit(move o, "개 · 기준에 뒤처짐 ");', 'o = uint_text(move o, p.behind);\n    o = lit(move o, "개 · 기준에 뒤처짐 ");'),
    ('counts_behind', 'o = uint_text(move o, p.behind);\n    o = lit(move o, "개");\n  } else {', 'o = uint_text(move o, p.ahead);\n    o = lit(move o, "개");\n  } else {'),
    ('counts_en_mid', '" file(s) changed by commits (uncommitted changes excluded) · "', '" file(s) changed by commits · "'),
    ('counts_en_ahead', '" ahead · "', '" ahead, "'),
    ('counts_en_behind', '" behind"', '" behind."'),
    ('total_guard', 'if p.files > 4611686018427387903 || p.dropped > 4611686018427387903 { return 0; }', 'if p.files > 4611686018427387903 && p.dropped > 4611686018427387903 { return 0; }'),
    ('dirty_ko', '"개는 합치기 전에 같은 글로 작업트리에 자동 커밋합니다"', '"개는 합치기 전에 작업트리에 자동 커밋합니다"'),
    ('dirty_en', '" uncommitted change(s) are auto-committed in the worktree first with the same message"', '" uncommitted change(s) are auto-committed in the worktree first"'),
    ('dirty_gate', 'if p.dirty > 0 { out = vec_push::<String>(move out, line_dirty(p, ko)); }', 'if p.dirty > 1 { out = vec_push::<String>(move out, line_dirty(p, ko)); }'),
    ('method_ko_merge', '"병합 커밋(merge)"', '"병합 커밋"'),
    ('method_ko_squash', '"하나로 합치기(squash)"', '"하나로 합치기"'),
    ('method_ko_msg', '" · 커밋 글 "', '" · 커밋 "'),
    ('method_en_merge', '"merge commit"', '"merge-commit"'),
    ('method_en_msg', '" · message "', '" · msg "'),
    ('method_clip_120', 'push_clipped(move o, red_message, 120)', 'push_clipped(move o, red_message, 121)'),
    ('method_unclipped', 'return push_clipped(move o, red_message, 120); }', 'return lit(move o, red_message); }'),
    ('worktree_ko', '"작업트리 "); } else { o = lit(move o, "Worktree ");', '"작업트리: "); } else { o = lit(move o, "Worktree ");'),
    ('worktree_arrow_ko', '" → 원본 "', '" → 원본: "'),
    ('worktree_arrow_en', '" → source "', '" -> source "'),
    ('worktree_root', 'if let Some(s) = source_root { o = lit(move o, s); }', ''),
    ('pull_ko_a', '" 에서 뒤처진 커밋 "', '" 에서 뒤처진 "'),
    ('pull_ko_b', '"개를 작업트리로 받습니다 · 작업트리 앞섬 "', '"개를 작업트리로 받습니다 · 앞섬 "'),
    ('pull_swap', 'o = lit(move o, "Pulls ");\n    o = uint_text(move o, p.behind);', 'o = lit(move o, "Pulls ");\n    o = uint_text(move o, p.ahead);'),
    ('pull_en_into', '" into the worktree · "', '" into worktree · "'),
    ('head_ko', '"기대하는 작업트리 HEAD "', '"기대 작업트리 HEAD "'),
    ('head_en', '"Expected worktree HEAD "', '"Expected HEAD "'),
    ('head_12', 'units_prefix(red_head, 12)', 'units_prefix(red_head, 11)'),
    ('clean_ko', '"작업트리를 정리합니다"', '"작업트리 정리합니다"'),
    ('clean_discard_ko', '" · 합치지 않은 변경은 버립니다"', '" · 합치지 않은 변경 버립니다"'),
    ('clean_delete_ko', '" · 브랜치도 지웁니다"', '" · 브랜치를 지웁니다"'),
    ('clean_en', '"Cleans up the worktree"', '"Cleans the worktree"'),
    ('clean_discard_en', '" · discards unmerged changes"', '" · discards changes"'),
    ('clean_delete_en', '" · deletes the branch"', '" · deletes branch"'),
    ('fixed0_ko', '"충돌 여부는 실행해 봐야 알 수 있습니다. 충돌하면 원본은 합치기 전 상태로 돌려 놓고 멈춥니다."', '"충돌 여부는 실행해 봐야 압니다. 충돌하면 원본은 합치기 전 상태로 돌려 놓고 멈춥니다."'),
    ('fixed0_en', '"Conflicts are only known when it runs. On conflict the source is restored and the plan stops."', '"Conflicts are known only when it runs. On conflict the source is restored and the plan stops."'),
    ('fixed1_ko', '"앞 단계가 합친 작업트리의 HEAD 를 기대값으로 기준을 받습니다."', '"앞 단계가 합친 HEAD 를 기대값으로 기준을 받습니다."'),
    ('fixed1_en', '"Pulls the base, expecting the HEAD left by the earlier merge step."', '"Pulls the base, expecting the HEAD of the earlier merge step."'),
    ('fixed2_ko', '"충돌하면 그 작업트리에 충돌이 남고 계획이 멈춥니다."', '"충돌하면 작업트리에 충돌이 남고 계획이 멈춥니다."'),
    ('fixed2_en', '"On conflict the conflict stays in that worktree and the plan stops."', '"On conflict the conflict stays in the worktree and the plan stops."'),
    ('fixed3_ko', '"중단된 합치기의 상태를 다시 확인합니다."', '"중단된 합치기의 상태를 확인합니다."'),
    ('fixed3_en', '"Rechecks the state of an interrupted merge."', '"Checks the state of an interrupted merge."'),
    ('sync_no_preview', 'out = vec_push::<String>(move out, fixed_line(1, ko));', ''),
    ('sync_ok_gate', 'if preview_ok(p) {\n          out = vec_push::<String>(move out, line_sync_pull(p, ko));', 'if true {\n          out = vec_push::<String>(move out, line_sync_pull(p, ko));'),
    ('lines_order', 'out = vec_push::<String>(move out, line_worktree(i.dir, i.source_root, ko));\n          out = vec_push::<String>(move out, fixed_line(0, ko));', 'out = vec_push::<String>(move out, fixed_line(0, ko));\n          out = vec_push::<String>(move out, line_worktree(i.dir, i.source_root, ko));'),
    ('project_err', 'Now::Error => { return Recheck::Stop(Why::PathChanged); },', 'Now::Error => { return Recheck::Go; },'),
    ('project_eq', 'if !string_eq(path, evidence) {', 'if string_eq(path, evidence) {'),
    ('project_registered', 'if registered { return Recheck::Skip; }', 'if !registered { return Recheck::Skip; }'),
    ('some_text_empty', 'if let Some(s) = v { return len(s) > 0; }', 'if let Some(s) = v { return true; }'),
    ('head_absent', 'if let Some(h) = head { return !string_eq(h, expect); }\n  return true;', 'if let Some(h) = head { return !string_eq(h, expect); }\n  return false;'),
    ('needs_head_merge', 'MergeAct::Merge => { needs_head = true; },', 'MergeAct::Merge => {},'),
    ('needs_head_sync', 'MergeAct::SyncBase => { needs_head = true; },', 'MergeAct::SyncBase => {},'),
    ('expect_empty', 'if len(e) > 0 && head_differs(live.head, e)', 'if head_differs(live.head, e)'),
    ('dirty_fp', 'if head_differs(live.fingerprint, fp) { return Recheck::Stop(Why::DirtyChanged); }', ''),
    ('go_expect_prefer', 'if let Some(e) = expect_head { return Recheck::GoExpect(string_from(e)); }', 'if let Some(e) = expect_head { return Recheck::Go; }'),
    ('go_expect_live', 'if let Some(h) = live.head { return Recheck::GoExpect(string_from(h)); }', ''),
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
        # KD-clip (a clip / slice(0, 12) cut inside a surrogate pair: Lair keeps a lone surrogate, the port drops the char): the spec
        # lane cuts at a whole char; every other row must agree.
        tags = [] if tag == "-" else tag.split(",")
        if (spec != lair) != bool(tags) or any(t != "KD-clip" for t in tags):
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
    hand = signatures(HERE / "hand/mergecard.rs")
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
    harness.write_text(template.replace("@SOL@", str(binding)).replace("@HAND@", str(HERE / "hand/mergecard.rs")))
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


CELLS = (("args_S", 1000000), ("args_M", 1000000), ("lines_S", 1000000), ("lines_M", 100000), ("recheck_S", 1000000))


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
    parser.add_argument("--lair-copy", type=Path, help="checkout or directory containing the pinned src/backend/app-actions.ts and src/shared/i18n/wire.ts")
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
