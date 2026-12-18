#!/usr/bin/env python3
"""Verify and compare the pure wire judgements of the Lair MCP client (LMAP-QE): hand Rust and verified Pruv on
rs/rust and rs/llvm against the pinned Lair source (judge.mjs), mutants, and a smoke bench with time and memory."""
import argparse
import json
import os
from pathlib import Path
import platform
import shutil
import statistics
import subprocess
import sys
import tempfile
import time

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
sys.path.insert(0, str(REPO / "tests"))
import llvm_lto  # noqa: E402

LAIR = Path(os.environ.get("LAIR_REPO", Path.home() / "Projects/lair"))
COMMIT = "5f14b25b"
SOURCE = Path("src/backend/mcp-client.ts")
BACKENDS = ("rust", "llvm")
# Every `old` text occurs exactly once in root.pruv.
MUTANTS = (
    ("pending_space_kept_at_cut", "if cut && pending && units < max {", "if cut && pending && units <= max {"),
    ("crlf_is_two_lines", "if c == 13 && i + 1 < n && text[i + 1] == 10 { sep = 2; }", "if c == 13 && i + 1 < n && text[i + 1] == 10 { sep = 1; }"),
    ("pair_counts_one_unit", "      if j - i == 4 { u = 2; }", "      if j - i == 5 { u = 2; }"),
    ("scope_without_parens", "if has_scope { return 2; }", "if has_scope { return 3; }"),
    ("sixth_page", "return has_cursor && page + 1 < 5 && have < 500;", "return has_cursor && page + 1 < 6 && have < 500;"),
    ("data_value_keeps_space", "if v < i && text[v] == 32 { v = v + 1; }", "if v < i && text[v] == 33 { v = v + 1; }"),
    ("name_limit_201", "if units > 200 { return false; }", "if units > 201 { return false; }"),
    ("too_big_inclusive", "return units > 8388608;", "return units >= 8388608;"),
    ("param_needs_no_separator", "(q == 0 || h[q - 1] == 44 || space_before(h, q) > 0)", "(q == 0 || h[q - 1] == 45 || space_before(h, q) > 0)"),
    ("destructive_true_bit", "if destructive_kind == 1 { flags = flags + 4; }", "if destructive_kind == 2 { flags = flags + 4; }"),
)
CELLS = ("sse_payloads-L", "challenge_param-M", "one_line-M", "usable_tool_name-S", "status_failure_code-S")


def tool(name):
    return shutil.which(name) or Path.home() / ".cargo/bin" / name


def run(cmd, env, *, payload=None, check=True, timeout=900):
    result = subprocess.run(list(map(str, cmd)), cwd=HERE, env=env, input=payload, text=True,
                            capture_output=True, timeout=timeout)
    if check and result.returncode:
        raise RuntimeError(f"{cmd[0]} exited {result.returncode}\n{result.stdout}{result.stderr}")
    return result


def pinned_source(copy, scratch, env):
    if copy is not None:
        return copy
    source = scratch / "lair"
    target = source / SOURCE
    target.parent.mkdir(parents=True, exist_ok=True)
    target.write_text(run(["git", "-C", LAIR, "show", f"{COMMIT}:{SOURCE}"], env).stdout, encoding="utf-8")
    return source


def diagnostics(text):
    found = []
    for line in text.splitlines():
        try:
            found.append(json.loads(line))
        except ValueError:
            continue
    return [d for d in found if isinstance(d, dict)]


def build(root, backend, out, env):
    """Returns (exe, error). A failed verification is an error text; any other failure raises."""
    out.mkdir()
    binding = out / "solution.rs"
    llvm = backend == "llvm"
    compiler = env.get("PRUVC_RS", REPO / "pruvc-rs/target/release/pruvc")
    cmd = [compiler, root, "--manifest", root.with_name("pruv.json"), "--backend", backend,
           "--proof-cache", out.parent / "proof", "--module-cache", out.parent / "modules",
           "--emit", "ll" if llvm else "rs", "-o", out / "solution.ll" if llvm else binding]
    if llvm:
        cmd += ["--rust-bindings", binding]
    built = run(cmd, env, check=False)
    if built.returncode:
        return None, built.stdout + built.stderr
    link = []
    if llvm:
        clang = env.get("CLANG") or env.get("PRUV_CLANG") or shutil.which("clang") or "clang"
        link = ["--cfg", "llvm", *llvm_lto.bench_link_args(clang, out / "solution.ll", REPO / "pruvc/runtime.c")]
    main = out / "main.rs"
    main.write_text((HERE / "harness.rs").read_text(encoding="utf-8")
                    .replace("@SOL@", str(binding)).replace("@HAND@", str(HERE / "hand/mcpwire.rs")), encoding="utf-8")
    exe = out / "runner"
    run([tool("rustc"), "--edition=2021", "-O", main, "-o", exe, *link], env)
    return exe, None


def compare(exe, cases, env):
    lines = run([exe], env, payload="".join(case["input"] + "\n" for case in cases)).stdout.splitlines()
    if len(lines) != len(cases):
        raise RuntimeError(f"expected {len(cases)} output lines, got {len(lines)}")
    differences = []
    for i, (case, line) in enumerate(zip(cases, lines), 1):
        hand, pruv = line.split("|")
        for lane, actual in (("hand", hand), ("pruv", pruv)):
            if actual != case["expected"]:
                differences.append((i, case["label"], lane, case["expected"], actual, case["input"][:200]))
    return differences


def mutants(cases, scratch, env, only):
    source = (HERE / "root.pruv").read_text(encoding="utf-8")
    survived = False
    for name, old, new in MUTANTS:
        if only and name not in only:
            continue
        if source.count(old) != 1:
            raise RuntimeError(f"stale mutant {name}: {source.count(old)} sites")
        mutation = scratch / name
        mutation.mkdir()
        shutil.copyfile(HERE / "pruv.json", mutation / "pruv.json")
        root = mutation / "root.pruv"
        root.write_text(source.replace(old, new), encoding="utf-8")
        exe, error = build(root, "rust", mutation / "rust", env)
        if exe is None:
            if not any(d.get("stage") == "verify" and d.get("code") not in ("verify_unknown", "verify_resource_limit", "verify_timeout") for d in diagnostics(error)):
                raise RuntimeError(error)
            print(f"{name}: killed by verification", flush=True)
            continue
        differences = compare(exe, cases, env)
        if any(diff[2] == "hand" for diff in differences):
            raise RuntimeError("hand Rust differs from the oracle")
        survived |= not differences
        print(f"{name}: killed by {len(differences)} cases" if differences else f"{name}: SURVIVED", flush=True)
    return survived


def timed(cmd, env):
    """One bench cell in its own process: (ns per call, peak RSS KiB, allocs per call, peak heap bytes)."""
    child = subprocess.Popen(list(map(str, cmd)), cwd=HERE, env=env, stdout=subprocess.PIPE, text=True)
    out = child.stdout.read()
    _, status, usage = os.wait4(child.pid, 0)
    if os.waitstatus_to_exitcode(status):
        raise RuntimeError(f"bench exited {os.waitstatus_to_exitcode(status)}")
    ns, kib, allocs, heap = out.split()
    rss = usage.ru_maxrss // 1024 if sys.platform == "darwin" else usage.ru_maxrss
    return float(ns), int(kib) or rss, int(allocs), int(heap)


def bench(exe, backend, rounds, env):
    for cell in CELLS:
        rows = {"hand": [], "pruv": []}
        for i in range(rounds):
            for lane in ("hand", "pruv") if i % 2 == 0 else ("pruv", "hand"):
                rows[lane].append(timed([exe, "bench", lane, cell], env))
        med = {lane: [statistics.median(r[k] for r in rows[lane]) for k in range(4)] for lane in rows}
        ratio = statistics.median(p[0] / h[0] for h, p in zip(rows["hand"], rows["pruv"]))
        best = min(r[0] for r in rows["pruv"]) / min(r[0] for r in rows["hand"])
        rss = med["pruv"][1] / med["hand"][1]
        print(f"rs/{backend} {cell}: hand {med['hand'][0]:.1f} ns, Pruv {med['pruv'][0]:.1f} ns, time ratio {ratio:.3f} "
              f"(best-of {best:.3f}); max RSS hand {med['hand'][1]:.0f} KiB, Pruv {med['pruv'][1]:.0f} KiB, ratio {rss:.3f}; "
              f"allocs/call hand {med['hand'][2]:.0f}, Pruv {med['pruv'][2]:.0f}; peak heap hand {med['hand'][3]:.0f} B, "
              f"Pruv {med['pruv'][3]:.0f} B (smoke, {platform.system()}, {rounds} rounds)", flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--only", choices=("cases", "mutants", "perf"), default="cases")
    parser.add_argument("--lair-copy", type=lambda value: Path(value).resolve(),
                        help="directory holding src/backend/mcp-client.ts at the pinned commit (no Lair checkout needed)")
    parser.add_argument("--seed", type=int, default=1)
    parser.add_argument("--random", type=int, default=600)
    parser.add_argument("--rounds", type=int, default=5)
    parser.add_argument("--backend", action="append", choices=BACKENDS)
    parser.add_argument("--mutant", action="append", help="run only these mutants")
    args = parser.parse_args()
    if args.rounds < 1 or args.random < 0:
        parser.error("--rounds must be positive and --random nonnegative")
    backends = tuple(dict.fromkeys(args.backend or BACKENDS))
    work = HERE / ".scratch"
    work.mkdir(exist_ok=True)
    with tempfile.TemporaryDirectory(prefix="run-", dir=work) as temp:
        scratch = Path(temp)
        env = dict(os.environ, TMPDIR=temp)
        cases = None
        if args.only != "perf":
            source = pinned_source(args.lair_copy, scratch, env)
            judged = run(["node", "--disable-warning=ExperimentalWarning", HERE / "judge.mjs", source, args.seed, args.random], env)
            cases = json.loads(judged.stdout)
            print(f"judge: {len(cases)} cases; {judged.stderr.strip().splitlines()[-1]}", flush=True)
            if args.only == "mutants":
                return int(mutants(cases, scratch, env, set(args.mutant or ())))
        failed = False
        for backend in backends:
            exe, error = build(HERE / "root.pruv", backend, scratch / backend, env)
            if exe is None:
                print(error, end="")
                failed = True
            elif args.only == "cases":
                differences = compare(exe, cases, env)
                print(f"rs/{backend}: {len(cases)} cases, {len(differences)} unexplained differences", flush=True)
                for diff in differences[:8]:
                    print("DIFF", repr(diff)[:1000])
                failed |= bool(differences)
            else:
                bench(exe, backend, args.rounds, env)
        return int(failed)


if __name__ == "__main__":
    raise SystemExit(main())
