#!/usr/bin/env python3
"""Compare the hand port and proof-checked backends with Lair fc7754176."""
import argparse
from collections import Counter
import difflib
import json
import os
from pathlib import Path
import re
import shutil
from statistics import median
import subprocess
import sys
from tempfile import TemporaryDirectory
import os as _os
sys.path.insert(0, _os.path.join(_os.path.dirname(_os.path.abspath(__file__)), '..', '..', '..', 'tests'))
import llvm_lto  # noqa: E402

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
HAND = HERE / "hand/shownreason.rs"
CELLS = {
    "open_wait_ms-M": 100_000,
    "open_wait_ms-L": 2_000,
    "hidden_why-M": 100_000,
    "shown_notice-M": 200_000,
    "tab_list_line-M": 100_000,
}
MUTANTS = {
    "fresh-edge": ("elapsed <= remote_list_fresh_ms()", "elapsed < remote_list_fresh_ms()",
                   "wait-true-7000-0"),
    "closed-shown": ("if shown[i] { return panel_wait_ms(); }",
                     "if shown[i] && !closed[i] { return panel_wait_ms(); }", "wait-false-6999-2"),
    "count-self": ("if i != self_at && tab_shown[i]", "if tab_shown[i]", "flags-2-1"),
    "permission-colon": ('s.push_str(": ");\n        s.push_str(perm_id);',
                         's.push_str("- ");\n        s.push_str(perm_id);', "flags-16-0"),
    "unconditional-notice": ("if !visible && told { return Notice", "if false { return Notice",
                             "hidden-twice"),
    "omitted-reset": ("label: Some(ShownLabel::RemoteShown), told: false",
                      "label: Some(ShownLabel::RemoteShown), told: told", "remote-clears"),
    "mark-replacement": ("let mark: bool = !visible && !replaced;",
                         "let mark: bool = !visible;", "replaced-twice-then-normal-twice"),
    "wrong-origin": ("redacted_blocked_origin);", "redacted_permission_origin);",
                     "default-mask-distinct-origins"),
    "mask-whole-line": (None, None, "mask-before-redactor-trusted-fields"),
}

def run(cmd, env, payload=None, check=True, cwd=HERE):
    result = subprocess.run([str(arg) for arg in cmd], cwd=cwd, env=env, input=payload,
                            text=True, encoding="utf-8", capture_output=True, timeout=120)
    if check and result.returncode:
        raise RuntimeError(f"{cmd[0]} exited {result.returncode}\n{result.stdout}{result.stderr}")
    return result


def rust_shape(source):
    source = re.sub(r"^\s*(?:requires|ensures|invariant|decreases)\b[^\n]*", "", source, flags=re.M)
    source = source.replace(": [bool]", ": &[bool]").replace(": str", ": &str")
    source = source.replace(" ! alloc", "").replace("move ", "")
    source = re.sub(r"usize\(len\((\w+)\)\)", r"len(\1)", source)
    source = re.sub(r"len\((\w+)\)", r"\1.len()", source)
    source = source.replace("string_eq(owner, session)", "owner == session")
    source = source.replace("string_with_capacity(i64(base + pending + blocked))",
                            "String::with_capacity(base + pending + blocked)")
    source = re.sub(r"s = string_push_str\(s, (.*?)\);", r"s.push_str(\1);", source)
    return source.replace("s = string_push_int(s, blocked_id);",
                          'write!(&mut s, "{}", blocked_id).unwrap();')


def structure(hand, source):
    # The two hand assertions implement the Pruv equal-length preconditions.
    hand = hand.removeprefix("use std::fmt::Write;\n")
    hand = hand.replace("#[derive(PartialEq)]", "")
    hand = hand.replace("pub label: Option<ShownLabel>, pub told: bool", "label: Option<ShownLabel>, told: bool")
    hand = re.sub(r"^\s*assert!\([^;]*\);", "", hand, flags=re.M)
    def normalize(code):
        parts = re.split(r'("(?:[^"\\]|\\.)*")', code)
        return "".join(part if index % 2 else re.sub(r"\s+", "", part)
                       for index, part in enumerate(parts)).split(";")

    expected, actual = normalize(hand), normalize(rust_shape(source))
    if expected != actual:
        diff = "\n".join(difflib.unified_diff(expected, actual, fromfile="hand", tofile="Pruv"))
        raise RuntimeError("Hand/Pruv structure differs\n" + diff)
    print("structure: 0 differences after contract and builtin normalization")


def compiler_path():
    if "PRUVC_RS" in os.environ:
        return Path(os.environ["PRUVC_RS"]).resolve()
    for folder in (REPO / "pruvc-rs/target", REPO / "target"):
        for profile in ("release", "debug"):
            candidate = folder / profile / "pruvc"
            if candidate.is_file():
                return candidate
    candidate = shutil.which("pruvc-rs") or shutil.which("pruvc")
    if candidate:
        return candidate
    raise RuntimeError("Set PRUVC_RS to an existing Rust Pruv compiler executable")


def build(backend, compiler, source, hand, out, env, *, mask_whole_line=False):
    out.mkdir()
    exe = out / "runner"
    shutil.copyfile(HERE / "harness.rs", out / "harness.rs")
    (out / "hand").mkdir()
    (out / "hand/shownreason.rs").write_text(hand, encoding="utf-8")
    flags = []
    if backend == "hand":
        flags = ["--cfg", "hand_only"]
    else:
        root, binding, ir = (out / name for name in ("root.pruv", "solution.rs", "solution.ll"))
        root.write_text(source, encoding="utf-8")
        shutil.copyfile(HERE / "pruv.json", out / "pruv.json")
        llvm = backend == "llvm"
        cmd = [compiler, root, "--manifest", out / "pruv.json", "--backend", backend,
               "--proof-cache", out.parent / "proof", "--module-cache", out.parent / "modules",
               "--emit", "ll" if llvm else "rs", "-o", ir if llvm else binding]
        if llvm:
            cmd.extend(("--rust-bindings", binding))
        result = run(cmd, env, check=False, cwd=out)
        if result.returncode:
            return None, result.stdout + result.stderr
        if llvm:
            clang = env.get("CLANG", "clang")
            llvm_link = llvm_lto.bench_link_args(clang, ir, env.get("PRUV_RUNTIME", REPO / "pruvc/runtime.c"))
            flags = ["--cfg", "llvm", *llvm_link]
    if mask_whole_line:
        flags.extend(("--cfg", "mask_whole_line"))
    rustc = env.get("RUSTC") or shutil.which("rustc") or Path.home() / ".cargo/bin/rustc"
    link_flags = ["-C", f"linker={env['RUST_LINKER']}"] if "RUST_LINKER" in env else []
    run([rustc, "--edition=2021", "-O", out / "harness.rs", "-o", exe, *flags, *link_flags],
        env, cwd=out)
    return exe, ""


def compare(exe, lane, cases, env):
    inputs = "".join(case["input"] + "\n" for case in cases)
    lines = run([exe, lane], env, inputs).stdout.splitlines()
    if len(lines) != len(cases):
        raise RuntimeError(f"{lane}: got {len(lines)} results for {len(cases)} cases")
    return [(c["label"], c["expected"], got)
            for c, got in zip(cases, lines) if c["expected"] != got]


def proof_rejected(error):
    stages = set()
    for line in error.splitlines():
        try:
            item = json.loads(line)
        except ValueError:
            continue
        if isinstance(item, dict) and "stage" in item:
            stages.add(item["stage"])
    return stages == {"verify"}


def mutants(backend, compiler, source, hand, work, cases, env):
    lane = "hand" if backend == "hand" else "pruv"
    original = hand if lane == "hand" else source
    killed = 0
    for name, (old, new, fixture) in MUTANTS.items():
        if lane == "pruv" and name == "permission-colon":
            old = 's = string_push_str(move s, ": ");\n        s = string_push_str(move s, perm_id);'
            new = old.replace('": "', '"- "')
        if old is not None and original.count(old) != 1:
            raise RuntimeError(f"Mutant site is not unique: {name}")
        changed = original.replace(old, new, 1) if old is not None else original
        exe, error = build(backend, compiler, changed if lane == "pruv" else source,
                           changed if lane == "hand" else hand, work / f"{backend}-{name}", env,
                           mask_whole_line=name == "mask-whole-line")
        if exe:
            selected = [case for case in cases if case["label"] == fixture]
            if not selected:
                raise RuntimeError(f"Missing fixture {fixture} for {name}")
            outcome = f"judge ({fixture})" if compare(exe, lane, selected, env) else "survived"
        elif proof_rejected(error):
            outcome = "proof"
        else:
            raise RuntimeError(f"{backend} {name}: unexpected compiler failure\n{error}")
        killed += outcome != "survived"
        print(f"{backend} {name}: {outcome}")
    print(f"{backend}: {killed}/{len(MUTANTS)} mutants killed")
    return killed != len(MUTANTS)


def sample_perf(exe, lane, cell, iterations, env):
    with subprocess.Popen([str(exe), lane, cell, str(iterations)], env=env,
                          stdout=subprocess.PIPE, text=True) as child:
        output = child.stdout.read()
        _, status, usage = os.wait4(child.pid, 0)
        child.returncode = os.waitstatus_to_exitcode(status)
        if child.returncode:
            raise RuntimeError(f"{lane} {cell}: timing process exited {child.returncode}")
    ns, allocations, heap, rss, checksum = output.split()
    rss = int(rss) or (usage.ru_maxrss if sys.platform == "darwin" else usage.ru_maxrss * 1024)
    return (float(ns), float(allocations), int(heap), rss), checksum


def perf(exe, backend, rounds, env):
    for cell, iterations in CELLS.items():
        samples = {"hand": [], "pruv": []}
        checksums = set()
        for index in range(rounds):
            lanes = ("hand", "pruv") if index % 2 == 0 else ("pruv", "hand")
            for lane in lanes:
                sample, checksum = sample_perf(exe, lane, cell, iterations, env)
                samples[lane].append(sample)
                checksums.add(checksum)
        if len(checksums) != 1:
            raise RuntimeError(f"{backend} {cell}: checksum mismatch")
        hand, pruv = [tuple(median(col) for col in zip(*samples[lane])) for lane in ("hand", "pruv")]
        metrics = ", ".join(f"{h:g}/{p:g} {unit}" for h, p, unit in zip(
            hand, pruv, ("ns/call", "allocs/call", "peak heap bytes", "max RSS bytes")))
        ratios = ", ".join(f"{p / h:.3f}" if h else ("1.000" if not p else "inf")
                           for h, p in zip(hand, pruv))
        print(f"smoke rs/{backend} {cell}: {metrics} hand/Pruv, ratios {ratios}, "
              f"checksum {next(iter(checksums))}", flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--lair-copy", type=Path)
    parser.add_argument("--only", choices=("judge", "cases", "mutants", "perf"))
    parser.add_argument("--seed", type=int, default=1)
    parser.add_argument("--random", type=int, default=20_000)
    parser.add_argument("--rounds", type=int, default=5)
    args = parser.parse_args()
    if args.rounds < 1 or args.random < 0:
        parser.error("--rounds >= 1 and --random >= 0 required")
    if args.only == "perf" and args.rounds < 5:
        parser.error("performance requires at least five alternating rounds")
    if args.only != "perf" and not args.lair_copy:
        parser.error("--lair-copy is required for oracle cases")
    hand, source = (p.read_text(encoding="utf-8") for p in (HAND, HERE / "root.pruv"))
    structure(hand, source)
    with TemporaryDirectory(prefix="aekl_shownreason_", dir="/tmp" if os.name != "nt" else None) as temp:
        work = Path(temp)
        env = dict(os.environ, TMPDIR=temp, XDG_CACHE_HOME=str(work / "cache"))
        cases = []
        if args.only != "perf":
            cmd = ["node", HERE / "judge.mjs", "--seed", args.seed, "--random", args.random,
                   "--lair-copy", args.lair_copy.resolve()]
            cases = json.loads(run(cmd, env).stdout)
            counts = Counter(case["input"].split("\t", 1)[0] for case in cases)
            random = sum(case["label"].startswith("random-") for case in cases)
            print(f"judge: {len(cases) - random} fixed + {random} comparisons from {args.random} seeded cases "
                  f"({', '.join(f'{op} {n}' for op, n in counts.items())}); 0 exclusions", flush=True)
        if args.only == "judge":
            return 0

        failed = False
        try:
            compiler = compiler_path()
        except RuntimeError as exc:
            print(exc)
            compiler = None
        for backend in ("hand", "rust", "llvm"):
            if backend == "hand" and args.only == "perf":
                continue
            if backend != "hand" and compiler is None:
                failed = True
                continue
            lane = "hand" if backend == "hand" else "pruv"
            label = "hand" if lane == "hand" else f"rs/{backend}"
            try:
                exe, error = build(backend, compiler, source, hand, work / backend, env)
                if not exe:
                    raise RuntimeError(error)
                if cases:
                    diffs = compare(exe, lane, cases, env)
                    print(f"{label}: {len(cases)} cases, {len(diffs)} unexplained differences")
                    for name, expected, got in diffs[:5]:
                        print(f"  {name}: expected {expected[:160]}, got {got[:160]}")
                    failed |= bool(diffs)
                    if not diffs and args.only in (None, "mutants"):
                        failed |= mutants(backend, compiler, source, hand, work, cases, env)
                if args.only == "perf":
                    perf(exe, backend, args.rounds, env)
            except (OSError, RuntimeError, subprocess.TimeoutExpired) as exc:
                print(f"{label}: {exc}")
                failed = True
        return int(failed)


if __name__ == "__main__":
    raise SystemExit(main())
