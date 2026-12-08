#!/usr/bin/env python3
"""Compare local-account entries with pinned Lair and run mutations or perf smoke."""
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

CELLS = ("parse_names", "toggle_model_text", "default_name_index", "account_urls",
         "scan_batch", "product_of", "row_status", "name_suffixes")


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
                    .replace("@HAND@", str(HERE / "hand/localacct.rs")), encoding="utf-8")
    executable = folder / "runner"
    cfg = ["--cfg", "pruv_llvm"] if backend == "llvm" else []
    run([rustc, "--edition=2021", "-O", *cfg, main, "-o", executable, *extra])
    return executable, ""


def mutants(source):
    products = ("Ollama", "LmStudio", "LlamaCpp", "Vllm", "Jan",
                "Sglang", "KoboldCpp", "TgWebui", "Lemonade")
    for code, product in enumerate(products, 1):
        other = products[code % len(products)]
        yield (f"product_kind_{product}", f"if code == {code} {{ return Some::<LocalProduct>(LocalProduct::{product}); }}",
               f"if code == {code} {{ return Some::<LocalProduct>(LocalProduct::{other}); }}")
    yield from (
        ("suffix_threshold", "numbered: total >= 2, n: if total >= 2", "numbered: total >= 1, n: if total >= 1"),
        ("suffix_counts_self", "if j < i { before", "if j <= i { before"),
        ("suffix_zero_based", "{ before + 1 } else", "{ before } else"),
        ("suffix_any_product", "if other.product == me.product {", "if true {"),
        ("parse_no_dedup", "if !listed(out, subview(text, lo, hi)) {", "if true {"),
        ("parse_no_trim", "out = vec_push::<String>(move out, string_from(subview(text, lo, hi)));",
         "if is_char_boundary(text, start) && is_char_boundary(text, k) { out = vec_push::<String>(move out, string_from(subview(text, start, k))); }"),
        ("parse_split_skips_byte", "start = k + 1;", "start = if k < n { k + 2 } else { k + 1 };"),
        ("toggle_invert_on", "  if on {", "  if !on {"),
        ("toggle_no_separator", '\n    if kept > 0 { out = push_name(move out, "\\n"); }', '\n    if kept > 0 { out = push_name(move out, ""); }'),
        ("toggle_keep_removed", "if !string_eq(vec_get::<String>(names, i), name) {", "if true {"),
        ("choice_not_ready", "if !f.ready { return Some::<ChoiceError>(ChoiceError::PickServer); }", "if !f.ready { return Some::<ChoiceError>(ChoiceError::LoadFirst); }"),
        ("choice_manual_no_server", "if f.manual { return Some::<ChoiceError>(ChoiceError::LoadFirst); }", "if f.manual { return Some::<ChoiceError>(ChoiceError::PickServer); }"),
        ("choice_no_server_branch", "if !f.has_server {", "if f.has_server {"),
        ("choice_listed_no_server", "\n    return Some::<ChoiceError>(ChoiceError::PickServer);",
         "\n    return Some::<ChoiceError>(ChoiceError::LoadFirst);"),
        ("choice_manual_stale", "if f.manual && !f.typed_same { return Some::<ChoiceError>(ChoiceError::LoadFirst); }", "if f.manual && !f.typed_same { return Some::<ChoiceError>(ChoiceError::PickModel); }"),
        ("choice_empty_models", "if !any_picked(models, picked) { return Some::<ChoiceError>(ChoiceError::PickModel); }", "if !any_picked(models, picked) { return Some::<ChoiceError>(ChoiceError::PickServer); }"),
        ("choice_valid", "  return None::<ChoiceError>;", "  return Some::<ChoiceError>(ChoiceError::PickModel);"),
        ("candidate_digit_order", "if t[len(t) - 1 - c] != 48 + m % 10", "if t[len(t) - dl + c] != 48 + m % 10"),
        ("candidate_suffix_from_one", "if n >= 2 { tail = 1 + num_len(n); }", "if n >= 1 { tail = 1 + num_len(n); }"),
        ("candidate_no_space_check", "if t[len(t) - 1 - dl] != 32 { return false; }", "if false { return false; }"),
        ("candidate_lowercase_range", "    if b >= 65 && b <= 90 { f = b + 32; }\n    if t[i] != f", "    if b >= 65 && b <= 78 { f = b + 32; }\n    if t[i] != f"),
        ("name_bound", "return u32(len(taken) + 1);", "return u32(len(taken));"),
        ("urls_no_dedup", "if !listed(out, vec_get::<AccountUrl>(rows, i).base_url) {", "if true {"),
        ("urls_nonlocal", "if r.local && len(r.base_url) > 0 {", "if len(r.base_url) > 0 {"),
        ("batch_inclusive_limit", "len(out) < i64(max)", "len(out) <= i64(max)"),
        ("batch_ignore_asked", "if !listed(asked, vec_get::<String>(urls, i)) {", "if true {"),
        ("status_failed_before_checking", "if !f.has_state || f.pending || !f.asked { return RowStatus::Checking; }",
         "if (f.has_state && (f.failed || f.err)) { return RowStatus::Unknown; } if !f.has_state || f.pending || !f.asked { return RowStatus::Checking; }"),
        ("status_on_before_failed", "if f.failed || f.err { return RowStatus::Unknown; }",
         "if f.on { return RowStatus::On; } if f.failed || f.err { return RowStatus::Unknown; }"),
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
    killed = total = 0
    for name, old, new in mutants(source):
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
            status = f"killed by {len(differences)} cases" if differences else "SURVIVED"
            killed += bool(differences)
        print(f"{name}: {status}", flush=True)
    print(f"Mutants killed: {killed}/{total}", flush=True)
    return killed != total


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
    with tempfile.TemporaryDirectory(prefix=".localacct-", dir=HERE) as temp:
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
