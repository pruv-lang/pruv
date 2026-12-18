#!/usr/bin/env python3
"""Run the delegation write shapers (LMAP-WD: writeFileOf, writeOpOf, delegationPreviewOf, delegationChangeOf, writeOf) benchmark on rs/rust and rs/llvm."""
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
LAIR_COMMIT = "3a86c2288"
BACKENDS = ("rust", "llvm")
sys.dont_write_bytecode = True

# Each edit must match one source fragment. Boundaries in judge.mjs exercise these
# even when no random cases are requested.
MUTANTS = (
    ('lit_guard', 'if len(o) + len(s) <= 549755813888 { o = string_push_str(move o, s); }', 'if len(o) + len(s) < 549755813888 { o = string_push_str(move o, s); }'),
    ('put_none', '  if let Some(t) = v {\n    o = lit(move o, key);\n    o = text_val(move o, t);', '  if let Some(t) = v {\n    o = lit(move o, key);\n    o = lit(move o, t);'),
    ('wire_len', 'units(w.key) > 200', 'units(w.key) > 199'),
    ('wire_empty', 'if len(w.key) == 0 || units', 'if units'),
    ('wire_num', 'ArgVal::Num(t) => { if !finite(t) { return false; } },', 'ArgVal::Num(t) => {},'),
    ('wire_other', 'ArgVal::Other => { return false; },', 'ArgVal::Other => {},'),
    ('wire_inf', '!string_eq(t, "-Infinity")', 'true'),
    ('arg_scrub', 'if scrub_args { o = scrubbed_val(move o, t); } else { o = text_val(move o, t); }', 'o = text_val(move o, t);'),
    ('arg_noscrub', 'if scrub_args { o = scrubbed_val(move o, t); } else { o = text_val(move o, t); }', 'o = scrubbed_val(move o, t);'),
    ('wire_noargs', '  if w.has_args {\n    o = lit(move o, ",\\"args\\":{");', '  if len(w.args) > 0 {\n    o = lit(move o, ",\\"args\\":{");'),
    ('uint_add', 'o = put_uint(move o, ",\\"added\\":", f.added);', 'o = put_uint(move o, ",\\"added\\":", f.removed);'),
    ('bin_false', 'if b { o = lit(move o, "true"); } else { o = lit(move o, "false"); }', 'if b { o = lit(move o, "true"); }'),
    ('file_reason', 'o = put_scrubbed(move o, ",\\"reason\\":", f.reason);\n  o = put_i18n(move o, ",\\"reasonI18n\\":", f.reason_i18n, true);',
     'o = put(move o, ",\\"reason\\":", f.reason);\n  o = put_i18n(move o, ",\\"reasonI18n\\":", f.reason_i18n, true);'),
    ('kind_unknown', 'FileKind::Unknown => { o = lit(move o, "unknown"); },', 'FileKind::Unknown => { o = lit(move o, "modified"); },'),
    ('merged', 'if f.merged { o = lit(move o, ",\\"merged\\":true"); }', 'o = lit(move o, ",\\"merged\\":true");'),
    ('opfile_reason', 'o = put_scrubbed(move o, ",\\"reason\\":", f.reason);\n  o = lit(move o, "}");', 'o = put(move o, ",\\"reason\\":", f.reason);\n  o = lit(move o, "}");'),
    ('op_by', 'o = put_by(move o, ",\\"by\\":\\"", op.by);', ''),
    ('op_order', '  o = put(move o, ",\\"undoOf\\":", op.undo_of);\n  o = put(move o, ",\\"completedAt\\":", op.completed_at);',
     '  o = put(move o, ",\\"completedAt\\":", op.completed_at);\n  o = put(move o, ",\\"undoOf\\":", op.undo_of);'),
    ('op_error', 'o = put_scrubbed(move o, ",\\"error\\":", op.error);', 'o = put(move o, ",\\"error\\":", op.error);'),
    ('stage_partial', 'Stage::Partial => { o = lit(move o, "partial"); },', 'Stage::Partial => { o = lit(move o, "done"); },'),
    ('result_skipped', 'FileResult::Skipped => { o = lit(move o, "skipped"); },', 'FileResult::Skipped => { o = lit(move o, "pending"); },'),
    ('item_i18n_noscrub', 'o = put_i18n(move o, ",\\"reasonI18n\\":", item.reason_i18n, true);', 'o = put_i18n(move o, ",\\"reasonI18n\\":", item.reason_i18n, false);'),
    ('pv_counts', 'out = uint_val(move out, preview.same);', 'out = uint_val(move out, preview.conflicts);'),
    ('pv_blocked', 'out = put(move out, ",\\"blocked\\":", preview.blocked);', 'out = put_scrubbed(move out, ",\\"blocked\\":", preview.blocked);'),
    ('pv_bi18n', 'out = put_i18n(move out, ",\\"blockedI18n\\":", preview.blocked_i18n, false);', 'out = put_i18n(move out, ",\\"blockedI18n\\":", preview.blocked_i18n, true);'),
    ('pv_error', 'out = put_scrubbed(move out, ",\\"error\\":", preview.error);', 'out = put(move out, ",\\"error\\":", preview.error);'),
    ('ch_message', 'out = scrubbed_val(move out, result.message);', 'out = text_val(move out, result.message);'),
    ('ch_op', '  o = lit(move o, ",\\"op\\":");\n  o = push_op(move o, op);', '  o = lit(move o, ",\\"op\\":");\n  o = lit(move o, "{}");'),
    ('outcome_sched', 'Outcome::Scheduled => { o = lit(move o, "scheduled"); },', 'Outcome::Scheduled => { o = lit(move o, "nothing"); },'),
    ('at_error_scrub', 'o = put(move o, ",\\"error\\":", a.error);', 'o = put_scrubbed(move o, ",\\"error\\":", a.error);'),
    ('at_unknown', 'if a.result_unknown { o = lit(move o, ",\\"resultUnknown\\":true"); }', ''),
    ('at_ignored', '  if a.has_ignored_new {\n    o = lit(move o, ",\\"ignoredNew\\":[");', '  if len(a.ignored_new) > 0 {\n    o = lit(move o, ",\\"ignoredNew\\":[");'),
    ('at_blocked_order', '  o = put_scrubbed(move o, ",\\"filesError\\":", a.files_error);\n  o = put_scrubbed(move o, ",\\"blocked\\":", a.blocked);',
     '  o = put_scrubbed(move o, ",\\"blocked\\":", a.blocked);\n  o = put_scrubbed(move o, ",\\"filesError\\":", a.files_error);'),
    ('at_place', 'if a.has_place { o = lit(move o, ",\\"hasPlace\\":true"); } else { o = lit(move o, ",\\"hasPlace\\":false"); }', 'if a.has_place { o = lit(move o, ",\\"hasPlace\\":true"); }'),
    ('at_files', '  if a.has_files {\n    o = lit(move o, ",\\"files\\":[");', '  if len(a.files) > 0 {\n    o = lit(move o, ",\\"files\\":[");'),
    ('status_prep', 'AStatus::Preparing => { o = lit(move o, "preparing"); },', 'AStatus::Preparing => { o = lit(move o, "running"); },'),
    ('w_ops', '  if write.has_ops {\n    out = lit(move out, ",\\"ops\\":[");', '  if len(write.ops) > 0 {\n    out = lit(move out, ",\\"ops\\":[");'),
    ('w_by', 'o = put_by(move o, ",\\"by\\":\\"", by);', ''),
    ('w_disc', 'o = lit(move o, ",\\"outcome\\":{\\"kind\\":\\"discarded\\",\\"at\\":");', 'o = lit(move o, ",\\"outcome\\":{\\"kind\\":\\"applied\\",\\"at\\":");'),
    ('esc_quote', 'if c == 34 { s = string_push_str(move s, "\\\\\\""); }', 'if c == 34 { s = string_push_str(move s, "\\""); }'),
    ('scrub_guard', '  while pass < 20\n', '  while pass < 19\n'),
    ('scrub_quote', 'if b == 40 { q = 41; } else if b == 34 || b == 39 { q = b; }', 'if b == 40 { q = 41; } else if b == 34 { q = b; }'),
    ('scrub_head', '            if h > 0 { next = string_push_str(move next, " "); }\n', ''),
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
        # No shaper here cuts text: there is no known difference, every row must agree.
        tags = [] if tag == "-" else tag.split(",")
        if spec != lair or tags:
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
    hand = signatures(HERE / "hand/delegwrite.rs")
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
    harness.write_text(template.replace("@SOL@", str(binding)).replace("@HAND@", str(HERE / "hand/delegwrite.rs")))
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


CELLS = (("write_file_of_S", 1000000), ("write_op_of_M", 1000), ("delegation_preview_of_M", 1000), ("write_of_M", 200), ("write_of_L", 10))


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
