#!/usr/bin/env python3
"""Run the phone view-head benchmark (LMAP-XC: viewOf of Lair src/remote/phone-shapes.ts) on rs/rust and rs/llvm."""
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
    ('att_sep', 'if i > 0 { lit(inout out, ","); }\n    push_attachment(inout out, ', 'push_attachment(inout out, '),
    ('handoff_to', 'text_val(inout out, h.to);', 'text_val(inout out, h.by);'),
    ('handoff_omitted', 'uint_val(inout out, h.omitted);', 'uint_val(inout out, h.covered);'),
    ('handoff_source', 'CSource::Record => { lit(inout out, ",\\"source\\":\\"record\\"}"); },', 'CSource::Record => { lit(inout out, ",\\"source\\":\\"thread\\"}"); },'),
    ('custom_title', 'bool_val(inout out, b);\n  }\n  match v.row.created_at {', 'bool_val(inout out, true);\n  }\n  match v.row.created_at {'),
    ('created_at_twice', 'Some(own) => { },\n    None => {\n      lit(inout out, ",\\"createdAt\\":");', 'Some(own) => { lit(inout out, " "); },\n    None => {\n      lit(inout out, ",\\"createdAt\\":");'),
    ('seen_at', 'put(inout out, ",\\"seenAt\\":", v.seen_at);', ''),
    ('lock_reason', 'put(inout out, ",\\"lockReason\\":", v.lock_reason);', ''),
    ('relocatable', 'bool_val(inout out, v.relocatable);', 'bool_val(inout out, v.steerable);'),
    ('draft_revision', 'uint_val(inout out, d.revision);', 'uint_val(inout out, 0);'),
    ('draft_none', 'lit(inout out, "\\"\\",\\"revision\\":0");', 'lit(inout out, "\\"\\",\\"revision\\":1");'),
    ('excluded_gate', 'if len(v.excluded) > 0 {', 'if len(v.excluded) > 1 {'),
    ('approval_null', 'lit(inout out, ",\\"approvalOverride\\":null");', ''),
    ('approval_fixed', 'bool_val(inout out, !raise_to_full_allowed("command", v.settings_assistant, v.run_as, "ask"));', 'bool_val(inout out, v.run_as);'),
    ('speed_null', 'put_or_null(inout out, ",\\"speed\\":", v.speed);', 'put(inout out, ",\\"speed\\":", v.speed);'),
    ('sync_foreign', 'push_sync(inout out, s, v.foreign);', 'push_sync(inout out, s, false);'),
    ('canceled_drop', 'push_canceled(inout out, c);', 'lit(inout out, "null");'),
    ('budget_halted_drop', 'BState::Halted => {\n      if b.used.active_ms <= 281474976710656', 'BState::Halted => {\n      if b.used.active_ms <= 0'),
    ('budget_open_drop', 'BState::Open => {\n      if b.used.active_ms <= 281474976710656', 'BState::Open => {\n      if b.used.active_ms <= 0'),
    ('queue_sep', 'if i > 0 { lit(inout out, ","); }\n    push_queue(inout out, ', 'push_queue(inout out, '),
    ('compaction_sep', 'if i > 0 { lit(inout out, ","); }\n    push_compaction(inout out, ', 'push_compaction(inout out, '),
    ('relocation_sep', 'if i > 0 { lit(inout out, ","); }\n    push_relocation(inout out, ', 'push_relocation(inout out, '),
    ('delegations_text', 'lit(inout out, v.delegations_json);', 'lit(inout out, "[]");'),
    ('seen_before_never', 'if string_eq(p.id, id) { return true; }', 'if string_eq(p.id, id) { return false; }'),
    ('last_same_first', 'if string_eq(p.id, id) { found = j; }', 'if string_eq(p.id, id) { found = i; }'),
    ('progress_last', 'put(inout out, ",\\"last\\":", p.last);', ''),
    ('progress_tools', 'uint_val(inout out, p.tools);', 'uint_val(inout out, 0);'),
    ('progress_contract', 'if contract >= 2 && len(v.progress) > 0', 'if contract >= 1 && len(v.progress) > 0'),
    ('term_comma', 'if len(out) > start { lit(inout out, ","); }\n    lit(inout out, key);', 'lit(inout out, key);'),
    ('term_started_comma', 'if len(out) > start { lit(inout out, ","); }\n    lit(inout out, "\\"started\\":");', 'lit(inout out, "\\"started\\":");'),
    ('term_done_at', 'put_next(inout out, "\\"doneAt\\":", t.done_at, start);', 'put_next(inout out, "\\"doneAt\\":", t.state_at, start);'),
    ('web_off', 'if v.web_off { lit(inout out, "\\"off\\":true"); }', ''),
    ('web_comma', 'if v.web_off { lit(inout out, ","); }', ''),
    ('card_gate', 'if v.has_card {', 'if false {'),
    ('scope_swap', 'uint_val(inout out, s.compactions);', 'uint_val(inout out, s.delegations);'),
    ('usage_drop', 'lit(inout out, u);', 'lit(inout out, "null");'),
    ('sources_off', 'if v.sources_off {', 'if !v.sources_off {'),
    ('memory_off', 'if v.memory_off {', 'if !v.memory_off {'),
    ('mode_default', 'None => { lit(inout out, ",\\"mode\\":\\"execute\\""); },', 'None => { },'),
    ('mode_plan', 'RMode::Plan => { lit(inout out, ",\\"mode\\":\\"plan\\""); },', 'RMode::Plan => { lit(inout out, ",\\"mode\\":\\"execute\\""); },'),
    ('branch_from', 'text_val(inout out, b.from_session_id);', 'text_val(inout out, b.root_id);'),
    ('branch_kind', 'BranchKind::Compare => { lit(inout out, ",\\"kind\\":\\"compare\\""); },', 'BranchKind::Compare => { lit(inout out, ",\\"kind\\":\\"edit\\""); },'),
    ('branch_start_op', 'put(inout out, ",\\"startOp\\":", b.start_op);', ''),
    ('busy_stopping', 'TStatus::Stopping => { return true; },', 'TStatus::Stopping => { },'),
    ('busy_queue', 'return len(v.queue) > 0;', 'return false;'),
    ('pending', 'IState::Pending => { return true; },', 'IState::Pending => { },'),
    ('show_end_status', 'busy || v.last_status != 0', 'busy'),
    ('show_end_stored', 'if string_eq(s.turn_id, last_id) { return s.show; }', ''),
    ('show_end_found', 'if found { return true; }', ''),
    ('topic_name', 'else if code == 4 { lit(inout out, "{\\"id\\":\\"comfort\\""); }', ''),
    ('current_status', 'v.last_status == 1', 'v.last_status == 2'),
    ('session_only_gate', 'if !session_only(topic) || v.from_session {', 'if true {'),
    ('topic_done', 'bool_val(inout out, listed(v.done_topics, topic));', 'bool_val(inout out, false);'),
    ('restores_20', 'if len(v.restores) > 20 { from = usize(len(v.restores)) - 20; }', 'if len(v.restores) > 21 { from = usize(len(v.restores)) - 21; }'),
    ('start_choice', 'lit(inout out, s);\n  }\n  if let Some(b) = v.branch', 'lit(inout out, "{}");\n  }\n  if let Some(b) = v.branch'),
    ('proposals_sep', 'if i > 0 { lit(inout out, ","); }\n      push_proposal(inout out, ', 'push_proposal(inout out, '),
    ('topics_gate', 'if v.settings_assistant { push_topics(inout out, v); }', ''),
    ('turns_sep', 'if i > 0 { lit(inout out, ","); }\n    lit(inout out, vec_get::<String>(v.turns_json, i));', 'lit(inout out, vec_get::<String>(v.turns_json, i));'),
    ('shown_filter', 'if !set_contains::<ref str>(shown, t.id) {', 'if true {'),
    ('older_files_att', 'if t.attachments > 0 || t.result_files > 0 { files = true; }', 'if t.attachments > 0 { files = true; }'),
    ('older_files_start', 'let mut files: bool = v.older_files;', 'let mut files: bool = false;'),
)


def run(cmd, env, *, payload=None, check=True, timeout=600):
    result = subprocess.run(list(map(str, cmd)), cwd=HERE, env=env, input=payload,
                            capture_output=True, text=True, encoding="utf-8", timeout=timeout)
    if check and result.returncode:
        raise RuntimeError(f"{cmd[0]} exited {result.returncode}\n{result.stdout}{result.stderr}")
    return result


def judged_cases(args, scratch, env):
    tail = [args.lair_copy] if args.lair_copy else []
    result = run(["node", HERE / "judge.mjs", "--seed", args.seed, "--random", args.random, *tail], env)
    print(f"judge: Lair {LAIR_COMMIT}, {result.stderr.strip()}")
    expected, inputs = [], []
    known = Counter()
    # Split only on LF. JSON strings can contain U+2028 or U+2029.
    for row in result.stdout.rstrip("\n").split("\n"):
        spec, lair, packet = row.split("\t")
        spec, lair = json.loads(spec), json.loads(lair)
        tag, packet = packet.split(" ", 1)
        # KD-TN1 (a Lair slice cuts a surrogate pair): the spec lane is toWellFormed; every other row must agree.
        if (spec != lair) != (tag == "KD-TN1") or tag not in ("-", "KD-TN1"):
            raise RuntimeError(f"Unexplained spec/Lair difference at row {len(expected) + 1} (tag {tag})")
        if tag != "-":
            known[tag] += 1
        expected.append("x" + spec.encode("utf-8").hex())
        inputs.append(packet)
    path = scratch / "cases.txt"
    path.write_text("\n".join(inputs) + "\n", encoding="ascii")
    print(f"judge: {len(expected)} cases, known differences {dict(known)}")
    return path, expected, inputs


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
    hand = signatures(HERE / "hand/phonehead.rs")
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


def decoders():
    """Rust packet decoders for every struct and enum of root.pruv, once per lane."""
    source = re.sub(r"//[^\n]*", "", (HERE / "root.pruv").read_text())

    def read(kind):
        m = re.fullmatch(r"Option<(.*)>", kind)
        if m:
            return f"opt(f, |f| {read(m[1])})"
        m = re.fullmatch(r"Vec<(.*)>", kind)
        if m:
            return f"list(f, |f| {read(m[1])})"
        return f"{kind}_(f)"

    structs = dict(re.findall(r"^pub struct (\w+) \{([^}]*)\}", source, re.M))
    enums = dict(re.findall(r"^pub enum (\w+) \{([^}]*)\}", source, re.M))
    # Only the types a packet reaches: the llvm bindings declare no others.
    seen, todo = [], ["View", "Rev"]
    while todo:
        name = todo.pop(0)
        if name in seen or name not in structs and name not in enums:
            continue
        seen.append(name)
        todo += [t for kind in re.findall(r":\s*([\w<>]+)", structs.get(name) or enums[name]) for t in re.findall(r"\w+", kind)]
    out = []
    for name in seen:
        if name in structs:
            fields = [f.split(":") for f in structs[name].split(",") if f.strip()]
            inner = ", ".join(f"{n.strip()}: {read(t.strip())}" for n, t in fields)
            out.append(f"pub fn {name}_(f: &mut It) -> m::{name} {{ m::{name} {{ {inner} }} }}")
        else:
            arms = [f'"{v}" => m::{name}::{v}({read(t)}),' if t else f'"{v}" => m::{name}::{v},'
                    for v, t in re.findall(r"(\w+)(?:\(\w+: (\w+)\))?", enums[name])]
            out.append(f'pub fn {name}_(f: &mut It) -> m::{name} {{ match take(f) {{ {" ".join(arms)} x => panic!("bad {name} {{x}}") }} }}')
    return "\n".join(f"mod dec_{lane} {{\nuse super::*;\nuse super::{lane} as m;\n" + "\n".join(out) + "\n}" for lane in ("hand", "sol"))


def build(root, backend, out, cache, env):
    out.mkdir()
    llvm = backend == "llvm"
    binding, ir = out / "solution.rs", out / "solution.ll"
    compiler = env.get("PRUVC_RS") or shutil.which("pruvc") or REPO / "pruvc-rs/target/release/pruvc"
    rustc = env.get("RUSTC") or shutil.which("rustc") or Path.home() / ".cargo/bin/rustc"
    cmd = [compiler, root, "--lib", REPO / "bench/l3/lib", "--backend", backend,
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
    harness.write_text(template.replace("@DECODERS@", decoders()).replace("@SOL@", str(binding)).replace("@HAND@", str(HERE / "hand/phonehead.rs")))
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


CELLS = (("view-S", 1000000), ("view-M", 100000), ("view-L", 10000))


def cell_packets(args, scratch, env):
    """One packet file per perf cell, from the judge (or --cells-file: the judge's --print-cells output made elsewhere)."""
    if args.cells_file:
        text = args.cells_file.read_text()
    else:
        tail = [args.lair_copy] if args.lair_copy else []
        text = run(["node", HERE / "judge.mjs", "--print-cells", *tail], env).stdout
    paths = {}
    for (cell, _), row in zip(CELLS, text.rstrip("\n").split("\n")):
        paths[cell] = scratch / f"{cell}.txt"
        paths[cell].write_text(row.split("\t")[2].split(" ", 1)[1] + "\n", encoding="ascii")
    return paths


def perf(exe, backend, rounds, env, packets, only=None):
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
                command = [exe, "perf", cell, 1, calls, lane, packets[cell]]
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
    parser.add_argument("--random", type=int, default=2500)
    parser.add_argument("--mutant", action="append", help="run only this mutant (repeatable)")
    parser.add_argument("--rounds", type=int, default=9)
    parser.add_argument("--cells", help="comma separated perf cells (default all)")
    parser.add_argument("--lair-copy", type=Path, help="directory containing the pinned Lair src/ tree")
    parser.add_argument("--cells-file", type=Path, help="perf inputs: saved output of `node judge.mjs --print-cells`")
    args = parser.parse_args()
    if args.random < 0 or args.rounds < 1:
        parser.error("random must be nonnegative and rounds must be positive")
    if args.lair_copy:
        args.lair_copy = args.lair_copy.resolve()
    if args.cells_file:
        args.cells_file = args.cells_file.resolve()

    ok = structure() if args.only in (None, "structure") else True
    if args.only == "structure":
        return 0 if ok else 1
    WORK.mkdir(exist_ok=True)
    scratch = Path(tempfile.mkdtemp(prefix="run-", dir=WORK))
    env = {**os.environ, "TMPDIR": str(scratch), "PYTHONDONTWRITEBYTECODE": "1"}
    tempfile.tempdir = str(scratch)
    case_data = judged_cases(args, scratch, env) if args.only != "perf" else None
    packets = cell_packets(args, scratch, env) if args.only == "perf" else None
    if args.only in (None, "cases", "perf"):
        for backend in BACKENDS:
            try:
                exe, log = build(HERE / "root.pruv", backend, scratch / backend, scratch, env)
                if exe is None:
                    raise RuntimeError(log)
                if args.only == "perf":
                    perf(exe, backend, args.rounds, env, packets, args.cells.split(",") if args.cells else None)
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
