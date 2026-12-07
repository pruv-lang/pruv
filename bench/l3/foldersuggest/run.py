#!/usr/bin/env python3
"""Compare folder suggestions with pinned Lair and run mutations or perf smoke."""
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

CELLS = ("base_name", "norm_key", "merge_suggestions", "visible_rows", "suggest_key")


def run(command, *, payload=None, check=True):
    result = subprocess.run(list(map(str, command)), cwd=HERE, input=payload,
                            text=True, capture_output=True, timeout=240)
    if check and result.returncode:
        raise RuntimeError(f"{command}\n{result.stdout[-4000:]}\n{result.stderr}")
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
                    .replace("@HAND@", str(HERE / "hand/foldersuggest.rs")), encoding="utf-8")
    executable = folder / "runner"
    cfg = ["--cfg", "pruv_llvm"] if backend == "llvm" else []
    run([rustc, "--edition=2021", "-O", *cfg, main, "-o", executable, *extra])
    return executable, ""


def mutants():
    row_branch = "    if !listed(keys, key) {\n      keys = vec_push::<String>(move keys, move key);\n      order = place(move order, all, i);"
    row_condition = "if !listed(keys, key)"
    yield from (
        ("windows_no_forward_unc", " || (a == 47 && b == 47)", ""),
        ("windows_no_back_unc", " || (a == 92 && b == 92)", ""),
        ("windows_any_drive", "(is_letter(a) && b == 58)", "(b == 58)"),
        ("windows_semicolon", "b == 58", "b == 59"),
        ("basename_no_trailing_skip", "while end > 0 && is_sep(path[end - 1])", "while false"),
        ("basename_invert_separator", "!is_sep(path[start - 1])", "is_sep(path[start - 1])"),
        ("basename_empty_fallback", "if end == 0 { return copy_of(path); }", 'if end == 0 { return copy_of(""); }'),
        ("norm_backslash_posix_only", "(win && path[end - 1] == 92)", "(!win && path[end - 1] == 92)"),
        ("norm_lowercase_range", "if b == 92 || (b >= 65 && b <= 90)", "if b == 92 || (b >= 65 && b < 90)"),
        ("norm_keep_backslash", "out = push_ascii(move out, 47);", "out = push_ascii(move out, 92);"),
        ("norm_empty_fallback", "if end == 0 { end = len(path); }", ""),
        ("norm_keep_posix_slash", "path[end - 1] == 47 || (win && path[end - 1] == 92)",
         "win && (path[end - 1] == 47 || path[end - 1] == 92)"),
        ("merge_reverse_order", "return x > y;", "return x < y;"),
        ("merge_none_first", "  match a {",
         "  match b { None => { return false; }, Some(z) => { match a { None => { return true; }, Some(w) => {} } } } match a {"),
        ("merge_no_dedup", row_branch, row_branch.replace(row_condition, "if true")),
        ("merge_folders_first", "while k < len(order) && k < i64(max)", "while k < len(order) && k < i64(max) && k < i64(split) + 0"),
        ("merge_inclusive_max", "k < i64(max)", "k <= i64(max)"),
        ("merge_unstable_ties", "if !newer(stamp_at(rows, index), stamp_at(rows, previous))",
         "if newer(stamp_at(rows, previous), stamp_at(rows, index))"),
        ("visible_raw_skip", "norm_key(vec_get::<String>(registered, r))", "copy_of(vec_get::<String>(registered, r))"),
        ("visible_invert_skip", "if !listed(skip, key)", "if listed(skip, key)"),
        ("key_invert_on", 'out, ":1:"); } else { out = push_text(move out, ":0:");',
         'out, ":0:"); } else { out = push_text(move out, ":1:");'),
        ("key_drop_error", 'push_text(move out, "x")', 'push_text(move out, "")'),
        ("key_semicolon", 'push_text(move out, ",")', 'push_text(move out, ";")'),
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
        try:
            executable, error = build(backend, scratch / backend)
        except RuntimeError as exc:
            executable, error = None, str(exc)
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
    print(f"Perf smoke: {rounds} rounds, 2k calls/round (merge), 100k (other M/S) or 1M (tiny); Pruv/hand; ns and Rust allocation count")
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
    with tempfile.TemporaryDirectory(prefix=".foldersuggest-", dir=HERE) as temp:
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
