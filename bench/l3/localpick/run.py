#!/usr/bin/env python3
"""Compare local-picker entries with pinned Lair and run mutations or perf smoke."""
import argparse
from collections import Counter
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile

sys.dont_write_bytecode = True
HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
sys.path.insert(0, str(REPO / "tests"))
import llvm_lto

CELLS = ("selected_row", "resolve_id", "local_rows", "model_names", "row_status", "server_name")
EQUIVALENT = {"resolve_copy_matching_id"}


def run(command, *, payload=None, check=True):
    result = subprocess.run(list(map(str, command)), cwd=HERE, input=payload,
                            text=True, capture_output=True, timeout=240)
    if check and result.returncode:
        raise RuntimeError(f"{command}\n{result.stdout}\n{result.stderr}")
    return result


def diagnostics(error):
    for line in error.splitlines():
        try:
            item = json.loads(line)
        except ValueError:
            continue
        if isinstance(item, dict):
            yield item


def build(backend, folder, source=None):
    folder.mkdir()
    root = HERE / "root.pruv"
    if source is not None:
        root = folder / "root.pruv"
        root.write_text(source, encoding="utf-8")
        shutil.copyfile(HERE / "pruv.json", root.with_name("pruv.json"))
    compiler = os.environ.get("PRUVC_RS") or REPO / "pruvc-rs/target/release/pruvc"
    rustc = os.environ.get("RUSTC") or shutil.which("rustc") or Path.home() / ".cargo/bin/rustc"
    clang = os.environ.get("CLANG", "clang")
    binding = folder / "solution.rs"
    ir = folder / "solution.ll"

    def compile_pruv(path):
        command = [compiler, path, "--manifest", path.with_name("pruv.json"), "--backend", backend]
        if backend == "llvm":
            command.extend(["--emit", "ll", "-o", ir, "--rust-bindings", binding])
        else:
            command.extend(["--emit", "rs", "-o", binding])
        return run(command, check=False)

    result = compile_pruv(root)
    if result.returncode:
        return None, result.stdout + result.stderr

    extra = []
    if backend == "llvm":
        plan = llvm_lto.plan(rustc, clang)
        print("rs/llvm link: " + (f"ThinLTO ({plan['clang']})" if "clang" in plan
                                 else f"objects ({plan['reason']})"), flush=True)
        extra = llvm_lto.bench_link_args(clang, ir, REPO / "pruvc/runtime.c", rustc=rustc)
    main = folder / "main.rs"
    main.write_text((HERE / "harness.rs").read_text(encoding="utf-8")
                    .replace("@SOL@", str(binding))
                    .replace("@HAND@", str(HERE / "hand/localpick.rs")), encoding="utf-8")
    executable = folder / "runner"
    cfg = ["--cfg", "pruv_llvm"] if backend == "llvm" else []
    run([rustc, "--edition=2021", "-O", *cfg, main, "-o", executable, *extra])
    return executable, ""


def mutants():
    label = "if text_eq(vec_get::<Item>(items, i).label, name) { return Some(copy_of(vec_get::<Item>(items, i).id)); }"
    id_check = "if text_eq(vec_get::<Item>(items, j).id, name) { return Some(copy_of(name)); }"
    picked = "same_key(rows, i, picked_engine, id)"
    own = "same_key(rows, i, own_engine, id)"
    yield from (
        ("rows_engine_order", "if k == 0 { return Engine::Codex; }", "if k == 0 { return Engine::Claude; } if k == 1 { return Engine::Codex; }"),
        ("rows_allow_remote", "a.engine == engine && a.local && a.has_base_url", "a.engine == engine && a.has_base_url"),
        ("rows_allow_no_url", "a.engine == engine && a.local && a.has_base_url", "a.engine == engine && a.local"),
        ("rows_one_based", "index: u32(i)", "index: u32(i + 1)"),
        ("status_failure_first", "if !f.has_state || !f.asked || f.pending",
         "if f.failed || f.err { return RowStatus::Failed; } if !f.has_state || !f.asked || f.pending"),
        ("status_ignore_pending", "!f.has_state || !f.asked || f.pending", "!f.has_state || !f.asked"),
        ("status_on_first", "if f.failed || f.err { return RowStatus::Failed; }",
         "if f.on { return RowStatus::On; } if f.failed || f.err { return RowStatus::Failed; }"),
        ("server_swap_unknown_host", "if !f.parsed { return ServerName::Unknown; }",
         "if !f.parsed { return ServerName::Host; } if !f.loopback { return ServerName::Unknown; }"),
        ("server_ignore_loopback", "!f.loopback { return ServerName::Host; }", "false { return ServerName::Host; }"),
        ("selected_skip_picked", picked, f"false && {picked}"),
        ("selected_skip_own", own, f"false && {own}"),
        ("selected_first_off", ".status == RowStatus::On", ".status == RowStatus::Off"),
        ("selected_last_fallback", "return SelectedRow::At(i64(0));", "return SelectedRow::At(len(rows) - 1);"),
        ("selected_picked_any_engine", picked, "text_eq(vec_get::<RowFacts>(rows, i).account, id)"),
        ("selected_own_any_account", own, "vec_get::<RowFacts>(rows, i).engine == own_engine"),
        ("resolve_id_first", label, label.replace(
            "return Some(", "let mut k: usize = 0; while k < usize(len(items)) invariant k <= len(items) "
            "decreases len(items) - i64(k) { if text_eq(vec_get::<Item>(items, k).id, name) "
            "{ return Some(copy_of(name)); } k = k + 1; } return Some(")),
        ("resolve_last_label", label, "let k: usize = usize(len(items) - 1 - i64(i)); " +
         label.replace("(items, i)", "(items, k)")),
        ("resolve_copy_matching_id", id_check, id_check.replace("copy_of(name)", "copy_of(vec_get::<Item>(items, j).id)")),
        ("models_always", "if status != RowStatus::On { return move out; }", "if false { return move out; }"),
        ("models_never", "if status != RowStatus::On { return move out; }", "if true { return move out; }"),
        ("local_ignore_id", "if !has_id { return false; }", "if false { return false; }"),
        ("local_ignore_found", "return found && local && has_base_url;", "return local && has_base_url;"),
        ("local_ignore_kind", "return found && local && has_base_url;", "return found && has_base_url;"),
        ("local_ignore_url", "return found && local && has_base_url;", "return found && local;"),
    )


def oracle(lair_copy):
    cases = [json.loads(line) for line in run(["node", HERE / "judge.mjs", lair_copy]).stdout.splitlines()]
    if not cases:
        raise RuntimeError("Lair judge returned no cases")
    return cases, "".join(case["input"] + "\n" for case in cases)


def compare(executable, data, *, mutant=False):
    cases, payload = data
    actual = run([executable, "cases"], payload=payload).stdout.splitlines()
    if len(actual) != len(cases):
        raise RuntimeError(f"Runner returned {len(actual)} results for {len(cases)} cases")
    differences = []
    for i, (case, line) in enumerate(zip(cases, actual), 1):
        hand, pruv = line.split("\t")
        for lane, result in (("hand", hand), ("pruv", pruv)):
            if result != case["expected"] and (not mutant or lane == "pruv"):
                differences.append((i, case["op"], lane, case["expected"], result))
    return differences


def cases_mode(scratch, data):
    cases, _ = data
    print(f"{len(cases)} cases by entry: {dict(sorted(Counter(c['op'] for c in cases).items()))}", flush=True)
    failed = False
    for backend in ("rust", "llvm"):
        executable, error = build(backend, scratch / backend)
        if error:
            print(f"rs/{backend} build failed: {error}", flush=True)
            failed = True
            continue
        differences = compare(executable, data)
        print(f"rs/{backend}: {len(cases)} hand + {len(cases)} Pruv vs Lair, {len(differences)} differences", flush=True)
        for item in differences[:8]:
            print(item, flush=True)
        failed |= bool(differences)
    return failed


def mutants_mode(scratch, data):
    baseline, error = build("rust", scratch / "baseline")
    if error:
        raise RuntimeError(error)
    if differences := compare(baseline, data):
        raise RuntimeError(f"Baseline has {len(differences)} differences: {differences[:4]}")
    source = (HERE / "root.pruv").read_text(encoding="utf-8")
    killed = equivalent = total = 0
    for name, old, new in mutants():
        total += 1
        if source.count(old) != 1:
            raise RuntimeError(f"Stale mutation: {name}")
        executable, error = build("rust", scratch / name, source.replace(old, new, 1))
        proof_codes = [d.get("code") for d in diagnostics(error) if d.get("stage") == "verify"]
        if proof_codes:
            status = f"killed by verifier ({', '.join(map(str, proof_codes))})"
            killed += 1
        elif error:
            status = f"build failure (uncounted): {error}"
        else:
            differences = compare(executable, data, mutant=True)
            if differences:
                status = f"killed by {len(differences)} cases"
                killed += 1
            elif name in EQUIVALENT:
                status = "equivalent (see README.md)"
                equivalent += 1
            else:
                status = "SURVIVED"
        print(f"{name}: {status}", flush=True)
    print(f"Mutants: {total}, killed: {killed}, equivalent: {equivalent}, unresolved: {total - killed - equivalent}", flush=True)
    return killed + equivalent != total


def ratio(hand, pruv):
    return f"{pruv / hand:.6f}x" if hand else "1.000000x" if not pruv else "inf"


def smoke_sample(executable, cell, lane, rounds, rss_enabled):
    command = [executable, "perf", cell, lane, rounds]
    if rss_enabled:
        command = ["/usr/bin/time", "-v", *command]
    result = run(command)
    if rss_enabled:
        rss = [l.split()[-1] for l in result.stderr.splitlines() if "Maximum resident" in l]
        print(f"{cell} {lane}: max RSS {rss[0]} KB", flush=True)
    return tuple(map(int, result.stdout.split()))


def perf_mode(scratch, rounds, selected_backend, selected_cell, selected_lane, rss_enabled):
    print(f"Perf smoke: {rounds} rounds, 100k calls/round (M/S) or 1M (tiny); Pruv/hand; ns and Rust allocation count")
    for backend in (selected_backend,) if selected_backend else ("rust", "llvm"):
        executable, error = build(backend, scratch / backend)
        if error:
            raise RuntimeError(error)
        for cell in (selected_cell,) if selected_cell else CELLS:
            if selected_lane:
                ns, allocs, checksum = smoke_sample(executable, cell, selected_lane, rounds, rss_enabled)
                print(f"rs/{backend} {cell} {selected_lane}: {ns} ns/{allocs} allocs; checksum={checksum}")
                continue
            h_ns, h_alloc, h_check = smoke_sample(executable, cell, "hand", rounds, rss_enabled)
            p_ns, p_alloc, p_check = smoke_sample(executable, cell, "pruv", rounds, rss_enabled)
            if h_check != p_check:
                raise RuntimeError(f"Smoke checksum mismatch: {backend}/{cell}: {h_check} != {p_check}")
            print(f"rs/{backend} {cell}: time={ratio(h_ns, p_ns)} ({h_ns}/{p_ns} ns hand/Pruv), "
                  f"allocations={ratio(h_alloc, p_alloc)} ({h_alloc}/{p_alloc} allocs hand/Pruv)", flush=True)

def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("mode", choices=("cases", "mutants", "perf"))
    parser.add_argument("--lair-copy", type=lambda value: Path(value).resolve(), default=HERE / "_lair")
    parser.add_argument("--rounds", type=int, default=7)
    parser.add_argument("--backend", choices=("rust", "llvm"))
    parser.add_argument("--cell", choices=CELLS)
    parser.add_argument("--lane", choices=("hand", "pruv"))
    parser.add_argument("--rss", action="store_true", help="measure the harness with GNU /usr/bin/time -v")
    args = parser.parse_args()
    if args.mode != "perf" and any((args.backend, args.cell, args.lane, args.rss)):
        parser.error("--backend, --cell, --lane and --rss select perf runs")
    if args.lane and not (args.backend and args.cell):
        parser.error("--lane requires --backend and --cell")
    if args.rounds < 1:
        parser.error("--rounds must be positive")
    with tempfile.TemporaryDirectory(prefix=".localpick-", dir=HERE) as temp:
        scratch = Path(temp)
        os.environ["TMPDIR"] = temp
        os.environ["LC_ALL"] = "C"
        tempfile.tempdir = temp
        if args.mode == "perf":
            return perf_mode(scratch, args.rounds, args.backend, args.cell, args.lane, args.rss)
        data = oracle(args.lair_copy)
        return cases_mode(scratch, data) if args.mode == "cases" else mutants_mode(scratch, data)


if __name__ == "__main__":
    sys.exit(main())
