#!/usr/bin/env python3
"""Run the evidence shapers (LMAP-WM: evidenceOf, evidenceOpenOf, replacePreviewOf, replacedOf) benchmark on rs/rust and rs/llvm."""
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
LAIR_COMMIT = "473016308"
BACKENDS = ("rust", "llvm")
sys.dont_write_bytecode = True

# Each edit must match one source fragment. Boundaries in judge.mjs exercise these
# even when no random cases are requested.
MUTANTS = (
    ('slots_len', 'len(slots) != len(raw)', 'len(slots) > len(raw)'),
    ('slots_len_lt', 'len(slots) != len(raw)', 'len(slots) < len(raw)'),
    ('slot_bad', 'SlotKind::Bad => { return 2; },', 'SlotKind::Bad => { return 0; },'),
    ('slot_code', 'if c == 1 { some = true; }', 'if c == 0 { some = true; }'),
    ('slot_some', 'return some;', 'return true;'),
    ('slot_wire_check', 'if !is_wire_text(w) { return 2; }', 'if false { return 2; }'),
    ('list_scrub', 'if let Some(w) = s.text { o = push_wire(move o, w, true); }', 'if let Some(w) = s.text { o = push_wire(move o, w, false); }'),
    ('list_empty', 'if len(list) == 0 { return move o; }', 'if len(list) == 1 { return move o; }'),
    ('list_text', 'o = scrubbed_val(move o, vec_get::<String>(list, i));', 'o = text_val(move o, vec_get::<String>(list, i));'),
    ('web_off', 'if web.off { o', 'if !web.off { o'),
    ('web_sites', 'if web.has_sites {', 'if len(web.sites) > 0 {'),
    ('web_sites_scrub', 'o = text_val(move o, vec_get::<String>(web.sites, i));', 'o = scrubbed_val(move o, vec_get::<String>(web.sites, i));'),
    ('dropped_key', '"\\"searches\\":"', '"\\"search\\":"'),
    ('dropped_comma', 'if let Some(n) = d.cited {\n      if !first { o = lit(move o, ","); }', 'if let Some(n) = d.cited {'),
    ('dropped_first', '"\\"searches\\":");\n      o = uint_val(move o, n);\n      first = false;', '"\\"searches\\":");\n      o = uint_val(move o, n);'),
    ('search_error', 'if len(e) > 0 {', 'if len(e) >= 0 {'),
    ('reason_text', 'if len(t) > 0 {\n      o = lit(move o, ",\\"reasonText\\":");', 'if len(t) >= 0 {\n      o = lit(move o, ",\\"reasonText\\":");'),
    ('reason_text_scrub', 'o = lit(move o, ",\\"reasonText\\":");\n      o = scrubbed_val(move o, t);', 'o = lit(move o, ",\\"reasonText\\":");\n      o = text_val(move o, t);'),
    ('trunc_reason', 'if len(t) > 0 {\n      o = lit(move o, ",\\"truncatedReason\\":");', 'if len(t) >= 0 {\n      o = lit(move o, ",\\"truncatedReason\\":");'),
    ('trunc_i18n_args', 'p.truncated_reason_i18n, true);', 'p.truncated_reason_i18n, false);'),
    ('excerpt_field', '",\\"excerpt\\":", open.excerpt', '",\\"excerpt\\":", open.reason_text'),
    ('excerpt_line', '",\\"line\\":", at.line', '",\\"line\\":", Some(at.offset)'),
    ('rskip_line', '",\\"line\\":", k.line', '",\\"line\\":", None'),
    ('ref_turn', 'o = put(move o, ",\\"turnId\\":", r.turn_id);', 'o = put(move o, ",\\"turnId\\":", None);'),
    ('wcite_scope', 'if c.out_of_scope {', 'if !c.out_of_scope {'),
    ('skipped_empty', 'if len(ev.skipped) > 0 {', 'if len(ev.skipped) >= 0 {'),
    ('has_web', 'if has_web {\n    o = lit(move o, ",\\"web\\":");', 'if true {\n    o = lit(move o, ",\\"web\\":");'),
    ('cited_dropped', '",\\"citedDropped\\":", ev.cited_dropped', '",\\"citedDropped\\":", ev.items_dropped'),
    ('items_dropped', '",\\"itemsDropped\\":", ev.items_dropped', '",\\"itemsDropped\\":", ev.sources_dropped'),
    ('loc_cells_col', 'o = lit(move o, ",\\"col2\\":");\n      o = uint_val(move o, col2);', 'o = lit(move o, ",\\"col2\\":");\n      o = uint_val(move o, col1);'),
    ('loc_block', '"{\\"kind\\":\\"block\\",\\"from\\":");\n      o = uint_val(move o, from);\n      o = lit(move o, ",\\"to\\":");\n      o = uint_val(move o, to);', '"{\\"kind\\":\\"block\\",\\"from\\":");\n      o = uint_val(move o, to);\n      o = lit(move o, ",\\"to\\":");\n      o = uint_val(move o, from);'),
    ('skip_reason', 'o = scrubbed_val(move o, k.reason);\n  o = put_i18n(move o, ",\\"reasonI18n\\":", k.reason_i18n, true);\n  o = lit(move o, "}");\n  return move o;\n}\n\nfn push_skipped', 'o = text_val(move o, k.reason);\n  o = put_i18n(move o, ",\\"reasonI18n\\":", k.reason_i18n, true);\n  o = lit(move o, "}");\n  return move o;\n}\n\nfn push_skipped'),
    ('match_offset', '",\\"lineOffset\\":", m.line_offset', '",\\"lineOffset\\":", Some(m.start)'),
    ('pskip_scrub', 'o = text_val(move o, k.path);\n  o = lit(move o, ",\\"reason\\":");\n  o = scrubbed_val(move o, k.reason);', 'o = text_val(move o, k.path);\n  o = lit(move o, ",\\"reason\\":");\n  o = text_val(move o, k.reason);'),
    ('unknown_sep', 'if i > 0 { o = lit(move o, ","); }\n    o = text_val(move o, vec_get::<String>(items, i));', 'o = text_val(move o, vec_get::<String>(items, i));'),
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
    hand = signatures(HERE / "hand/evidview.rs")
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
    harness.write_text(template.replace("@SOL@", str(binding)).replace("@HAND@", str(HERE / "hand/evidview.rs")))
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


CELLS = (("evidence_of_S", 100000), ("evidence_of_M", 10000), ("evidence_of_L", 200), ("evidence_open_of_S", 1000000),
         ("replace_preview_of_M", 1000), ("replaced_of_S", 100000))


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
