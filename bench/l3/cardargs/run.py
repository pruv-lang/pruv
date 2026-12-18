#!/usr/bin/env python3
"""Run the app action card lines / screen arg check (LMAP-VE) benchmark on rs/rust and rs/llvm."""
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
    ('sw_ideo', '|| (a == 227 && middle == 128 && c == 128)', ''),
    ('sw_bom', '|| (a == 239 && middle == 187 && c == 191) { return 3; }', ' { return 3; }'),
    ('uo_astral', 'if c >= 240 { units = units + 2; } else { units = units + 1; }\n      if units > cap', 'units = units + 1;\n      if units > cap'),
    ('uo_gt', 'if units > cap { return true; }', 'if units >= cap { return true; }'),
    ('up_gt', 'if units + w > cap { return cut; }', 'if units + w >= cap { return cut; }'),
    ('pc_ellipsis', 'done = string_push_char(move done, 8230);', 'done = string_push_char(move done, 46);'),
    ('pc_cut', 'if max > 0 { cut = max - 1; }', 'cut = max;'),
    ('ow_full', 'b[i] == 239 && b[i + 1] == 188 && b[i + 2] == 136 { return 3; }', 'b[i] == 239 && b[i + 1] == 188 && b[i + 2] == 137 { return 3; }'),
    ('cw_full', 'b[i] == 239 && b[i + 1] == 188 && b[i + 2] == 137 { return 3; }\n  return 0;\n}\n\nfn starts_at', 'b[i] == 239 && b[i + 1] == 188 && b[i + 2] == 138 { return 3; }\n  return 0;\n}\n\nfn starts_at'),
    ('sr_docs', 'if starts_at(text, inner, "docs/") { lit = 5; }', 'if starts_at(text, inner, "docs") { lit = 4; }'),
    ('sr_same', 'else if starts_at(text, inner, "같은 문서") { lit = 13; }', ''),
    ('sr_inner', 'if is_char_boundary(text, i64(inner)) { inner = trim_start(text, inner, n, false); }', ''),
    ('sr_lead', 'if is_char_boundary(text, i64(i)) { open = trim_start(text, i, n, false); }', ''),
    ('sr_noclose', 'if close == n { break; }', 'if close == n { close = n - 1; }'),
    ('sr_closew', 'let next: usize = close + close_width(text, close);', 'let next: usize = close + 1;'),
    ('sq_one', 'if run - i > w {', 'if run - i >= w {'),
    ('sq_trim', 'let start: usize = trim_start(text, 0, n, false);', 'let start: usize = 0;'),
    ('sq_end', 'let end: usize = trim_end(text, start, n, false);', 'let end: usize = n;'),
    ('sl_wire', 'if !p.wire && string_eq(p.text, "\\n")', 'if string_eq(p.text, "\\n")'),
    ('sl_next', 'starts = vec_push::<usize>(move starts, i + 1); }', 'starts = vec_push::<usize>(move starts, i); }'),
    ('id_80', 'return clip(v, 80);', 'return clip(v, 79);'),
    ('cl_primary', 'let primary: bool = len(shown) == 0;', 'let primary: bool = len(shown) == 1;'),
    ('cl_strip', 'if primary { return capture(CapKey::StripPrimary', 'if !primary { return capture(CapKey::StripPrimary'),
    ('cl_area', 'if primary { key = CapKey::AreaPrimary; }', ''),
    ('cl_whole', 'if len(shown) == 0 { return capture(CapKey::WholePrimary', 'if len(shown) == 1 { return capture(CapKey::WholePrimary'),
    ('cl_xy', 'x: num_text(rect.x), y: num_text(rect.y)', 'x: num_text(rect.y), y: num_text(rect.x)'),
    ('nt_q', 'return string_push_char(string_new(), 63);', 'return string_push_char(string_new(), 48);'),
    ('pl_120', 'value: clip(v, 120) });', 'value: clip(v, 121) });'),
    ('pp_300', 'value: clip(v, 300), labels', 'value: clip(v, 299), labels'),
    ('pp_empty', 'Some(v) => { if len(v) > 0 { return vec_push::<PathLine>', 'Some(v) => { if true { return vec_push::<PathLine>'),
    ('pc_backup', 'if action == Action::RecordsBackup { dest = PathKey::BackupFolder; }', ''),
    ('pc_given', 'if given(args.folder) {', 'if true {'),
    ('pc_inspect', 'action == Action::RecordsImport || action == Action::RecordsImportInspect', 'action == Action::RecordsImport'),
    ('pc_pdf', 'action == Action::BrowserPrint || action == Action::BrowserPdf', 'action == Action::BrowserPrint'),
    ('pc_order', 'out = push_path(move out, dest, args.destination);\n  let labels', 'let labels'),
    ('slb_conv', 'labels = push_label(move labels, LabelKey::Conversation, args.t_session_id);', ''),
    ('slb_deleg', 'labels = push_label(move labels, LabelKey::DelegationId, args.delegation_id);\n      labels = push_label(move labels, LabelKey::Conversation, args.session_id);', 'labels = push_label(move labels, LabelKey::Conversation, args.session_id);\n      labels = push_label(move labels, LabelKey::DelegationId, args.delegation_id);'),
    ('slb_diag', 'Action::SaveDiagnostics => { labels = push_label(move labels, LabelKey::DiagnosticsId, args.id); },', ''),
    ('ua_gt', 'if units > max { return true; }', 'if units >= max { return true; }'),
    ('tl_neg', 'if max < 0 { return true; }', 'if max < 0 { return false; }'),
    ('tl_fast', 'if max >= len(text) { return false; }', 'if max >= len(text) / 2 { return false; }'),
    ('oc_str', 'if !(arg.ty == Ty::Str && has_choice(spec.choices, arg.text)) { return true; }', 'if !has_choice(spec.choices, arg.text) { return true; }'),
    ('oc_low', 'if v < low { return true; }', 'if v <= low { return true; }'),
    ('oc_frac', '(v == high && arg.frac)', '(v == high && !arg.frac)'),
    ('oc_high', 'Some(high) => { if v > high ||', 'Some(high) => { if v >= high ||'),
    ('at_sep', 'if sep { done = string_push_str(move done, ", "); }', 'if sep { done = string_push_str(move done, ","); }'),
    ('at_range', 'out = string_push_str(move out, "..");', 'out = string_push_str(move out, "...");'),
    ('at_low', 'out = string_push_str(move out, ">= ");', 'out = string_push_str(move out, "> ");'),
    ('at_high', 'out = string_push_str(move out, "<= ");', 'out = string_push_str(move out, "< ");'),
    ('sa_preview', 'if preview_sent { return problem(Why::Reserved, "preview", string_new()); }', ''),
    ('sa_required', 'if !found { return problem(Why::Required, key, string_new()); }', ''),
    ('sa_numtype', '|| (arg.ty == Ty::Num && no_number(arg.num))', ''),
    ('sa_typenum', 'if spec.ty == Ty::Num { return problem(Why::TypeNumber', 'if arg.ty == Ty::Num { return problem(Why::TypeNumber'),
    ('sa_maxlen', 'if arg.ty == Ty::Str {\n            match spec.max_len', 'if true {\n            match spec.max_len'),
    ('sa_clip40', 'field: clip(arg.key, 40)', 'field: clip(arg.key, 41)'),
    ('sa_bytes', 'if args_bytes > 4096 {', 'if args_bytes >= 4096 {'),
    ('sa_dup', 'by_key = map_insert::<ref str, usize>(move by_key, vec_get::<Spec>(specs, s).key, s);\n    s = s + 1;', 'if no_number(Some(0)) { by_key = map_insert::<ref str, usize>(move by_key, vec_get::<Spec>(specs, s).key, s); }\n    s = s + 1;'),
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
        # KD-1 is a spec/Lair difference; KD-2 / KD-3 rows agree but sit outside the Pruv lane's domain.
        tags = [] if tag == "-" else tag.split(",")
        if (spec != lair) != ("KD-1" in tags) or not set(tags) <= {"KD-1", "KD-2", "KD-3"}:
            raise RuntimeError(f"Unexplained spec/Lair difference at row {len(expected) + 1} (tag {tag})")
        for t in tags:
            known[t] += 1
        expected.append("x" + spec.encode("utf-8").hex())
        inputs.append(packet.split(" ", 1)[1])
        pruv_off.append(bool({"KD-2", "KD-3"} & set(tags)))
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
    hand = signatures(HERE / "hand/cardargs.rs")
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
    harness.write_text(template.replace("@SOL@", str(binding)).replace("@HAND@", str(HERE / "hand/cardargs.rs")))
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


CELLS = (("screen_arg_problem_M", 1000), ("screen_arg_problem_L", 1000), ("without_doc_refs_M", 200), ("path_card_M", 625),
         ("capture_line_tiny", 1000000))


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
    parser.add_argument("--lair-copy", type=Path, help="checkout or directory containing the pinned src/backend/app-actions.ts and the shared files")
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
