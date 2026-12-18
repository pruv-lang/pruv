#!/usr/bin/env python3
"""Run the reload snapshot benchmark on rs/rust and rs/llvm."""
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
LAIR_COMMIT = "6fc47362c"
LAIR_FILES = ("reload-intent", "reload-snapshot")
BACKENDS = ("rust", "llvm")
sys.dont_write_bytecode = True

# Each edit must match one source fragment. Boundaries in judge.mjs exercise these
# even when no random cases are requested.
MUTANTS = (
    ("fresh_zero", "at > 0 && age", "at >= 0 && age"),
    ("fresh_future", "age >= 0 && age <= 60000", "age >= -1 && age <= 60000"),
    ("fresh_expiry", "age <= 60000", "age < 60000"),
    ("fresh_extended", "age <= 60000", "age <= 60001"),
    ("preserved_reuse", "replace(inout used[j], true)", "replace(inout used[j], false)"),
    ("preserved_invert", "if !matched { out = vec_push::<String>(move out, string_from(text)); }",
     "if matched { out = vec_push::<String>(move out, string_from(text)); }"),
    ("preserved_ignore_equality", "!vec_get::<bool>(used, j) && string_eq(vec_get::<String>(preserved, j), text)", "!vec_get::<bool>(used, j)"),
    ("pane_empty", "len(session) != 0 && !showing_new", "!showing_new"),
    ("pane_showing", " && !showing_new && !temporary", " && !temporary"),
    ("pane_temporary", " && !showing_new && !temporary", " && !showing_new"),
    ("pane_terminal", "if terminal {", "if !terminal {"),
    ("json_commas", "if i != 0 { out = string_push_char(move out, 44); }", "out = string_push_char(move out, 44);"),
    ("json_escape_range", "if b < 32 ||", "if b < 31 ||"),
    ("json_hex_case", "return 87 + n;", "return 55 + n;"),
    ("json_omit_chat_key", "out = quote(move out, p.key);", "out = quote(move out, \"\");"),
    ("save_boundary", "if len <= 4000000", "if len < 4000000"),
    ("trim_boundary", "if trimmed_len <= 4000000", "if trimmed_len < 4000000"),
    ("save_preserve", "if must_keep {", "if !must_keep {"),
    ("read_version", "version == 3", "version == 2"),
    ("read_untyped_version", "version_is_number && version", "version"),
    ("read_untyped_time", " && saved_at_is_number\n", " \n"),
    ("read_floor", "age >= 0 && age <= 30000", "age >= -1 && age <= 30000"),
    ("read_expiry", "age <= 30000", "age < 30000"),
    ("read_ignores_panes", " && panes_is_array && layout_is_string", " && layout_is_string"),
    ("read_ignores_layout", " && panes_is_array && layout_is_string", " && panes_is_array"),
    ("present", "r.present && ", ""),
    ("session_id_str", " && r.session_id_str", ""),
    ("pane_id_str", " && r.pane_id_str", ""),
    ("top_num", " && r.top_num", ""),
    ("follow_bool", " && r.follow_bool", ""),
    ("turn_limit_num", " && r.turn_limit_num", ""),
    ("plan_changed", "if !same { return n; }", "if same { return n; }"),
    ("new_text", "s.has_text && !p.has_text", "s.has_text"),
    ("new_choice", "if s.has_choice {", "if !s.has_choice {"),
    ("draft_present", "if matched && !p.has_text", "if matched"),
    ("terminal_match", "matched = option_eq(p.terminal_id, s.id);", "matched = is_some(p.terminal_id);"),
    ("restore_empty", " || (temporary && len(value) == 0)", ""),
    ("restore_existing", "None => { return temporary; }", "None => { return true; }"),
    ("restore_widen_cap", "s.turn_limit <= 100000", "s.turn_limit < 100000"),
    ("restore_widen_equal", "s.turn_limit > p.turn_limit", "s.turn_limit >= p.turn_limit"),
    ("restore_focus", "if s.focused { focus", "if s.focused && focus == len(live) { focus"),
    ("loose_text_target", "has_saved_text && showing_new", "has_saved_text"),
    ("loose_choice_prefer_pane", " && !focused_has_own_choice", ""),
    ("loose_choice_mode", "saved_chosen || !saved_mode_execute", "saved_chosen && !saved_mode_execute"),
)


def run(cmd, env, *, payload=None, check=True, timeout=600):
    result = subprocess.run(list(map(str, cmd)), cwd=HERE, env=env, input=payload,
                            capture_output=True, text=True, encoding="utf-8", timeout=timeout)
    if check and result.returncode:
        raise RuntimeError(f"{cmd[0]} exited {result.returncode}\n{result.stdout}{result.stderr}")
    return result


def source_text(name, copy, env):
    file = Path(f"src/renderer/{name}.ts")
    if copy:
        return (copy / file).read_text(encoding="utf-8")
    repo = env.get("LAIR_REPO", Path.home() / "Projects/lair")
    return run(["git", "-C", repo, "show", f"{LAIR_COMMIT}:{file.as_posix()}"], env).stdout


def judged_cases(args, scratch, env):
    sources = {name: source_text(name, args.lair_copy, env).splitlines() for name in LAIR_FILES}
    judge = ["node", HERE / "judge.mjs"]
    if args.lair_copy:
        judge += ["--lair-copy", args.lair_copy]
    cuts = json.loads(run([*judge, "--print-cuts"], env).stdout)
    for cut in cuts:
        lines = sources[cut["file"]]
        lo, hi = cut["lo"], cut["hi"]
        if not cut["text"] or cut["text"].split("\n") != lines[lo - 1:hi]:
            raise RuntimeError(f"Nonconsecutive Lair cut {cut['file']}:{lo}-{hi}")
    print(f"judge: {len(cuts)} consecutive cuts from Lair {LAIR_COMMIT}")

    result = run([*judge, "--seed", args.seed, "--random", args.random], env, check=False)
    expected, inputs, kinds = [], [], Counter()
    for row in result.stdout.rstrip("\n").split("\n") if result.stdout else []:
        spec, lair, packet = row.split("\t")
        spec, lair = json.loads(spec), json.loads(lair)
        tag, kind, _ = packet.split(" ", 2)
        if spec != lair or tag not in ("-", "KD-2", "KD-3", "KD-4"):
            raise RuntimeError(f"Unexplained spec/Lair difference at row {len(expected) + 1} ({kind})")
        expected.append("x" + spec.encode("utf-8").hex())
        inputs.append(packet.split(" ", 1)[1])
        kinds[kind] += 1
    if result.returncode or len(kinds) != 12:
        raise RuntimeError(f"Judge failed ({result.returncode}): {result.stderr}")
    path = scratch / "cases.txt"
    path.write_text("\n".join(inputs) + "\n", encoding="ascii")
    print(f"judge: {len(expected)} cases {dict(kinds)}, 0 unexplained differences")
    return path, expected, inputs


def signatures(path):
    functions = {}
    for match in re.finditer(r"^(pub )?fn (\w+)\(([^)]*)\)", path.read_text(), re.M):
        public, name, params = match.groups()
        # Normalize borrowing conventions across the source languages.
        params = re.sub(r"\s+|&", "", params)
        params = re.sub(r":\[([^\]]+)\]", r":Vec<\1>", params)
        functions[name] = (bool(public), params)
    return functions


def structure():
    pruv = signatures(HERE / "root.pruv")
    hand = signatures(HERE / "hand/reloadsnap.rs")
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
    harness.write_text(template.replace("@SOL@", str(binding)).replace("@HAND@", str(HERE / "hand/reloadsnap.rs")))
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
    baseline, log = build(HERE / "root.pruv", "rust", scratch / "mutant-baseline", scratch, env)
    if baseline is None:
        raise RuntimeError(f"Baseline compiler failure: {log}")
    baseline_diff = next(differences(baseline, case_data, env), None)
    if baseline_diff:
        raise RuntimeError(f"Baseline case mismatch: {baseline_diff!r}")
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


def perf(exe, backend, rounds, env):
    # Each lane gets its own child process for a separate Linux max RSS reading.
    supervisor = (
        "import resource, subprocess, sys; "
        "child = subprocess.run(sys.argv[1:]); "
        "print(resource.getrusage(resource.RUSAGE_CHILDREN).ru_maxrss, file=sys.stderr); "
        "sys.exit(child.returncode)"
    )
    for calls in (10000, 1000000):
        metrics = {}
        for lane in ("hand", "pruv"):
            command = [exe, "perf", rounds, calls, lane]
            linux = sys.platform == "linux"
            result = run([sys.executable, "-c", supervisor, *command] if linux else command, env, timeout=1800)
            row = json.loads(result.stdout)
            rss = int(result.stderr.splitlines()[-1]) * 1024 if linux else None
            metrics[lane] = row, rss
        hand, hand_rss = metrics["hand"]
        pruv, pruv_rss = metrics["pruv"]
        for cell, h in hand.items():
            p = pruv[cell]
            print(json.dumps({"backend": f"rs/{backend}", "cell": cell, "calls": calls, "rounds": rounds,
                              "ratio_pruv_over_hand": p["median_ns"] / max(1, h["median_ns"]),
                              "hand": h, "pruv": p, "hand_max_rss_bytes": hand_rss,
                              "pruv_max_rss_bytes": pruv_rss}))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--only", choices=("structure", "cases", "mutants", "perf"))
    parser.add_argument("--seed", type=int, default=1)
    parser.add_argument("--random", type=int, default=4000)
    parser.add_argument("--rounds", type=int, default=9)
    parser.add_argument("--lair-copy", type=Path, help="checkout or directory containing both pinned renderer sources")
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
                    perf(exe, backend, args.rounds, env)
                else:
                    diffs = list(differences(exe, case_data, env))
                    print(f"rs/{backend}: {len(case_data[1])} cases, {len(diffs)} unexplained differences")
                    for diff in diffs[:12]:
                        print(repr(diff)[:500])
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
