#!/usr/bin/env python3
"""Run the phone turn-side shapers (LMAP-WV: settingsProposalOf, draftOf, rewindOf, delegationFileOf, turnContextOf) benchmark on rs/rust and rs/llvm."""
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
 ('risk_caution', r'''Risk::Caution => { o = lit(move o, "\"caution\""); },''', r'''Risk::Caution => { o = lit(move o, "\"normal\""); },'''),
 ('state_stale', r'''IState::Stale => { o = lit(move o, "\"stale\""); },''', r'''IState::Stale => { o = lit(move o, "\"pending\""); },'''),
 ('state_reverted', r'''IState::Reverted => { o = lit(move o, "\"reverted\""); },''', r'''IState::Reverted => { o = lit(move o, "\"declined\""); },'''),
 ('problem_target', r'''Problem::Target => { o = lit(move o, "\"target\""); },''', r'''Problem::Target => { o = lit(move o, "\"changed\""); },'''),
 ('problem_unavailable', r'''Problem::Unavailable => { o = lit(move o, "\"unavailable\""); },''', r'''Problem::Unavailable => { o = lit(move o, "\"mismatch\""); },'''),
 ('apply_request', r'''Apply::Request => { o = lit(move o, "\"request\""); },''', r'''Apply::Request => { o = lit(move o, "\"open\""); },'''),
 ('apply_unknown', r'''None => { o = lit(move o, "\"open\""); },''', r'''None => { o = lit(move o, "\"request\""); },'''),
 ('apply_open', r'''o = lit(move o, "\"open\"");
          o = push_open(move o, d);''', r'''o = lit(move o, "\"request\"");
          o = push_open(move o, d);'''),
 ('open_drop', r'''          o = push_open(move o, d);
''', ''),
 ('open_page', r'''o = text_val(move o, d.page);''', r'''o = text_val(move o, "");'''),
 ('open_row_gate', r'''if len(r) > 0 {
        o = lit(move o, ",\"row\":");''', r'''if len(r) >= 0 {
        o = lit(move o, ",\"row\":");'''),
 ('target_comma', r'''if !first { o = lit(move o, ","); }
      o = lit(move o, "\"projectId\":");''', r'''o = lit(move o, "\"projectId\":");'''),
 ('target_session_key', r'''o = lit(move o, "\"sessionId\":");''', r'''o = lit(move o, "\"session\":");'''),
 ('target_project', r'''o = text_val(move o, p);
    },
    None => {},
  }
  o = lit(move o, "}");''', r'''o = text_val(move o, "");
    },
    None => {},
  }
  o = lit(move o, "}");'''),
 ('from_swap', r'''o = put_sval(move o, ",\"from\":", it.from);''', r'''o = put_sval(move o, ",\"from\":", it.to);'''),
 ('to_swap', r'''o = put_sval(move o, ",\"to\":", it.to);''', r'''o = put_sval(move o, ",\"to\":", it.from);'''),
 ('actual_drop', r'''  o = put_sval(move o, ",\"actual\":", it.actual);
''', ''),
 ('sval_flag', r'''SVal::Flag(b) => { o = put_bool(move o, key, b); },''', r'''SVal::Flag(b) => { o = put_bool(move o, key, !b); },'''),
 ('sval_text', r'''o = lit(move o, key);
          o = text_val(move o, t);''', r'''o = lit(move o, key);
          o = text_val(move o, "");'''),
 ('needs_key', r'''",\"needs\":\"recovery-order\""''', r'''",\"needs\":\"recovery\""'''),
 ('problem_key', r'''o = lit(move o, ",\"problem\":");''', r'''o = lit(move o, ",\"issue\":");'''),
 ('at_put', r'''o = put(move o, ",\"at\":", it.at);''', r'''o = put(move o, ",\"at\":", it.detail);'''),
 ('detail_gate', r'''if len(d) > 0 {
        o = lit(move o, ",\"detail\":");''', r'''if len(d) >= 0 {
        o = lit(move o, ",\"detail\":");'''),
 ('detail_scrub', r'''o = scrubbed_val(move o, d);''', r'''o = text_val(move o, d);'''),
 ('items_comma', r'''if i > 0 { o = lit(move o, ","); }
    o = push_item(''', r'''o = push_item('''),
 ('note_swap', r'''o = put(move o, ",\"note\":", p.note);''', r'''o = put(move o, ",\"note\":", p.topic);'''),
 ('topic_swap', r'''o = put(move o, ",\"topic\":", p.topic);''', r'''o = put(move o, ",\"topic\":", p.note);'''),
 ('reverted_drop', r'''  o = put(move o, ",\"revertedAt\":", p.reverted_at);
''', ''),
 ('turn_id', r'''o = text_val(move o, p.turn_id);''', r'''o = text_val(move o, p.id);'''),
 ('draft_revision', r'''o = uint_val(move o, x.revision);''', r'''o = uint_val(move o, 0);'''),
 ('draft_none', r'''"\"\",\"revision\":0"''', r'''"\"\",\"revision\":1"'''),
 ('ctx_wt_empty', r'''Some(t) => { if len(t) > 0 { w = Some(own(t)); } },''', r'''Some(t) => { if len(t) >= 0 { w = Some(own(t)); } },'''),
 ('ctx_lang', r'''if x.instruction_en { lang = Lang::En; }''', r'''if !x.instruction_en { lang = Lang::En; }'''),
 ('ctx_assistant', r'''settings_assistant: x.settings_assistant, run_as: move run_as }''', r'''settings_assistant: false, run_as: move run_as }'''),
 ('ctx_runas_name', r'''name: own(r.name) }''', r'''name: own(r.person_id) }'''),
 ('ctx_path', r'''project_path: own(x.project_path), worktree_id: move w''', r'''project_path: own(""), worktree_id: move w'''),
 ('rewind_copied', r'''if t.copied || t.imported { return Rewind::Skip; }''', r'''if t.copied { return Rewind::Skip; }'''),
 ('rewind_imported', r'''if t.copied || t.imported { return Rewind::Skip; }''', r'''if t.imported { return Rewind::Skip; }'''),
 ('rewind_noctx', r'''None => { return Rewind::Skip; },
    Some(ctx) => {''', r'''None => { return Rewind::Unavailable; },
    Some(ctx) => {'''),
 ('rewind_nockpt', r'''None => { return Rewind::Unavailable; },
        Some(slot) => {''', r'''None => { return Rewind::Skip; },
        Some(slot) => {'''),
 ('rewind_mode', r'''EMode::Other => { other = true; },''', r'''EMode::Other => {},'''),
 ('rewind_exec', r'''if other || !t.has_execution { return Rewind::Unavailable; }''', r'''if other { return Rewind::Unavailable; }'''),
 ('before_empty', r'''Some(b) => { if len(b) > 0 { no_before = false; } },''', r'''Some(b) => { no_before = false; },'''),
 ('before_kept', r'''if no_before && slot.kept_entries == 0 {''', r'''if no_before {'''),
 ('before_missing', r'''if len(m) > 0 { return Rewind::UnavailableWhy(Why::NoBefore); }''', r'''return Rewind::UnavailableWhy(Why::NoBefore);'''),
 ('moved_dir', r'''if !string_eq(slot.dir, ctx.project_path) ||''', r'''if false ||'''),
 ('moved_wt', r'''|| !wt_eq(slot.worktree_id, ctx.worktree_id)''', r'''|| false'''),
 ('wt_eq_a', r'''None => { return len(x) == 0; },''', r'''None => { return false; },'''),
 ('wt_eq_b', r'''Some(y) => { return false; },
        None => { return true; },''', r'''Some(y) => { return true; },
        None => { return true; },'''),
 ('file_kind', r'''BKind::Deleted => { o = lit(move o, "\"deleted\""); },''', r'''BKind::Deleted => { o = lit(move o, "\"removed\""); },'''),
 ('file_viewable', r'''o = put_bool(move o, ",\"viewable\":", f.viewable);''', r'''o = put_bool(move o, ",\"viewable\":", !f.viewable);'''),
 ('file_reason', r'''  o = put(move o, ",\"reason\":", f.reason);
''', ''),
 ('file_after', r'''o = text_val(move o, f.after);''', r'''o = text_val(move o, f.before);'''),
 ('scrub_depth_inc', r'''if c == 40 { depth = depth + 1; }''', r'''if c == 40 { depth = depth; }'''),
 ('scrub_pass_limit', r'''while pass < 20
    invariant pass <= 20''', r'''while pass < 19
    invariant pass <= 20'''),
 ('esc_backslash', r'''else if c == 92 { s = string_push_str(move s, "\\\\"); }''', r'''else if c == 92 { s = string_push_str(move s, "\\"); }'''),
 ('esc_tab', r'''else if c == 9 { s = string_push_str(move s, "\\t"); }''', r'''else if c == 9 { s = string_push_str(move s, "\\n"); }'''),
 ('esc_nl', r'''else if c == 10 { s = string_push_str(move s, "\\n"); }''', r'''else if c == 10 { s = string_push_str(move s, "\\r"); }'''),
 ('esc_ctl_hex', r'''s = string_push_char(move s, hex_digit(c / 16));''', r'''s = string_push_char(move s, hex_digit(c % 16));'''),
 ('lit_guard', r'''if len(o) + len(s) <= 549755813888 { o = string_push_str(move o, s); }''', r'''if len(o) + len(s) < 549755813888 { o = string_push_str(move o, s); }'''),
 ('esc_quote', r'''if c == 34 { s = string_push_str(move s, "\\\""); }''', r'''if c == 34 { s = string_push_str(move s, "\""); }'''),
 ('scrub_text', r'''next = string_push_str(move next, "경로는 그 컴퓨터에서 확인");''', r'''next = string_push_str(move next, "경로");'''),
 ('scrub_tail', r'''next = string_push_str(move next, "(경로·주소는 그 컴퓨터에서 확인해 줘)");''', r'''next = string_push_str(move next, "(경로)");'''),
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
    hand = signatures(HERE / "hand/turnside.rs")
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
    harness.write_text(template.replace("@SOL@", str(binding)).replace("@HAND@", str(HERE / "hand/turnside.rs")))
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


CELLS = (("settings_proposal_of_S", 1000000), ("settings_proposal_of_M", 100000), ("rewind_of_S", 1000000), ("turn_context_of_S", 1000000),
         ("delegation_file_of_M", 10000), ("draft_of_S", 1000000))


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
    parser.add_argument("--lair-copy", type=Path, help="checkout or directory containing the pinned src/remote/phone-shapes.ts")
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
