#!/usr/bin/env python3
"""Compare the hand port and compiler outputs with the pinned Lair oracle."""
import argparse
from difflib import unified_diff
import json
import os
from pathlib import Path
import re
import shutil
from statistics import median
import subprocess
import sys
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
HAND = HERE / "hand/handoffdraft.rs"
SMOKE_LABEL = "smoke, PC Linux" if sys.platform == "linux" else "smoke, " + sys.platform
CELLS = {"kept-L": 20, "draft-L": 20, "tokens-tiny": 1_000_000}
MUTANTS = {
    "budget-equality": ("used + toks > cap", "used + toks >= cap"),
    "line-limit": ("units > 500", "units >= 500"),
    "half-budget": ("(compact - base) / 2", "compact - base / 2"),
    "dedup": ("if !seen.contains(line)", "if true"),
    "ceil": ("return ((units + 1) / 2) as i64;", "return (units / 2) as i64;"),
    "plural": ("if n != 1", "if n > 2"),
}


def run(cmd, env, payload=None, check=True, cwd=HERE):
    result = subprocess.run([str(arg) for arg in cmd], cwd=cwd, env=env, input=payload,
                            text=True, encoding="utf-8", capture_output=True, timeout=600)
    if check and result.returncode:
        raise RuntimeError(f"{cmd[0]} exited {result.returncode}\n{result.stdout}{result.stderr}")
    return result


def structure(hand, source):
    def normalize(code):
        code = re.sub(r"^[ \t]*(?:requires|ensures|invariant|decreases|assert)\b[^\n]*",
                      "", code, flags=re.M)
        # Preserve spaces and comment markers inside strings.
        tokens = re.findall(r'"(?:\\.|[^"\\])*"|//[^\n]*|[^\s"]', code)
        return "\n".join(token for token in tokens if not token.startswith("//"))

    rust_form = "use std::collections::HashSet;\n" + source
    replacements = {
        "! alloc": "",
        "take s: String": "s: String",
        "bytes: [u8]": "bytes: &[u8]",
        "str_bytes(text)": "text.as_bytes()",
        "str_bytes(lines)": "lines.as_bytes()",
        "ref [u8]": "&[u8]",
        "HashSet<ref str> = set_new::<ref str>()": "HashSet<&str> = HashSet::new()",
        "set_contains::<ref str>(seen, line)": "seen.contains(line)",
        "let _a: bool = set_insert::<ref str>(inout seen, line);": "seen.insert(line);",
        "vec_new::<i64>();\n    vec_reserve::<i64>(inout out, len(picked) + 1);":
            "Vec::with_capacity(picked.len() + 1);",
        "vec_new::<i64>()": "Vec::new()",
        "string_with_capacity(": "String::with_capacity(",
        "i64((units + 1) / 2)": "((units + 1) / 2) as i64",
        "usize(budget)": "budget as usize",
        "subview(lines, i64(start), i64(end))": "&lines[start..end]",
        "subview(lines, s, e)": "&lines[s as usize..e as usize]",
        "is_char_boundary(lines, i64(start))": "lines.is_char_boundary(start)",
        "is_char_boundary(lines, i64(end))": "lines.is_char_boundary(end)",
        "is_char_boundary(lines, s)": "lines.is_char_boundary(s as usize)",
        "is_char_boundary(lines, e)": "lines.is_char_boundary(e as usize)",
        "e <= len(lines)": "e <= lines.len() as i64",
        "len(o) + (e - s)": "o.len() as i64 + (e - s)",
        "text: str": "text: &str",
        "lines: str": "lines: &str",
        "request: str": "request: &str",
        "line: ref str": "line: &str",
        ": str =": ": &str =",
        "-> str\n": "-> &'static str\n",
    }
    for old, new in replacements.items():
        rust_form = rust_form.replace(old, new)

    rust_form = re.sub(r"usize\(len\((\w+)\)\)", r"\1.len()", rust_form)
    rust_form = re.sub(r"len\((\w+)\)", r"\1.len()", rust_form)
    for value in ("start", "end"):
        rust_form = rust_form.replace(f"i64({value})", f"{value} as i64")
    rust_form = re.sub(r"vec_get::<i64>\((\w+), (?:i64\(([^)]+)\)|(\d+))\)",
                       r"\1[\2\3]", rust_form)
    rust_form = re.sub(r"(\w+) = vec_push::<i64>\(move \1, ([^\n]+)\);", r"\1.push(\2);", rust_form)
    rust_form = re.sub(r"(\w+) = string_push_str\(move \1, ([^\n]+?)\);", r"\1.push_str(\2);", rust_form)
    rust_form = rust_form.replace("o = string_push_int(move o, n);", "o.push_str(&n.to_string());")
    rust_form = rust_form.replace("move ", "")
    rust_form = rust_form.replace("let units: usize = units_of(bytes, 0, text.len());",
                                  "let units: usize = units_of(text.as_bytes(), 0, text.len());")
    rust_form = rust_form.replace("    let bytes: &[u8] = text.as_bytes();\n", "")
    left, right = normalize(hand), normalize(rust_form)
    if left != right:
        diff = "\n".join(unified_diff(left.splitlines(), right.splitlines(),
                                      fromfile="hand", tofile="root.pruv", lineterm=""))
        raise RuntimeError(f"Hand/Pruv structure differs (normalized tokens)\n{diff}")
    print("structure: 0 differences")


def compiler_path():
    override = os.environ.get("PRUVC_RS")
    if override:
        return Path(override).resolve()
    for folder in (REPO / "pruvc-rs/target", REPO / "target"):
        for profile in ("release", "debug"):
            if (folder / profile / "pruvc").is_file():
                return folder / profile / "pruvc"
    candidate = shutil.which("pruvc") or shutil.which("pruvc-rs")
    if candidate:
        return candidate
    raise RuntimeError("Set PRUVC_RS to an existing Rust Pruv compiler executable")


def build(backend, compiler, source, hand, out, env):
    out.mkdir()
    exe = out / "runner"
    shutil.copyfile(HERE / "harness.rs", out / "harness.rs")
    (out / "hand").mkdir()
    (out / "hand/handoffdraft.rs").write_text(hand, encoding="utf-8")
    flags = []
    if backend == "hand":
        flags = ["--cfg", "hand_only"]
    else:
        root, binding, ir = (out / name for name in ("root.pruv", "solution.rs", "solution.ll"))
        llvm = backend == "llvm"
        root.write_text(source, encoding="utf-8")
        shutil.copyfile(HERE / "pruv.json", out / "pruv.json")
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
            generated, runtime = out / "generated.o", out.parent / "runtime.o"
            run([clang, "-O2", "-Wno-override-module", "-c", ir, "-o", generated], env)
            if not runtime.exists():
                run([clang, "-O2", "-std=c11", "-DPRUV_RUST_ALLOCATOR", "-c",
                     REPO / "pruvc/runtime.c", "-o", runtime], env)
            flags = ["--cfg", "llvm", "-C", f"link-arg={generated}", "-C", f"link-arg={runtime}"]
    rustc = env.get("RUSTC") or shutil.which("rustc") or Path.home() / ".cargo/bin/rustc"
    link_flags = ["-C", f"linker={env['RUST_LINKER']}"] if "RUST_LINKER" in env else []
    run([rustc, "--edition=2021", "-O", out / "harness.rs", "-o", exe, *flags, *link_flags], env)
    return exe, ""


def compare(exe, lane, cases, env):
    inputs = "".join(case["input"] + "\n" for case in cases)
    lines = run([exe, lane], env, inputs).stdout.splitlines()
    if len(lines) != len(cases):
        raise RuntimeError(f"{lane}: got {len(lines)} results for {len(cases)} cases")
    return [(c["label"], c["expected"], got) for c, got in zip(cases, lines) if c["expected"] != got]


def mutants(source, hand, work, cases, env):
    killed = 0
    for name, (old, new) in MUTANTS.items():
        if hand.count(old) != 1:
            raise RuntimeError(f"Mutant site is not unique: {name}")
        changed = hand.replace(old, new, 1)
        exe, _ = build("hand", None, source, changed, work / name, env)
        outcome = "judge" if compare(exe, "hand", cases, env) else "survived"
        killed += outcome == "judge"
        print(f"hand {name}: {outcome}")
    print(f"hand: {killed}/{len(MUTANTS)} mutants killed")
    return killed != len(MUTANTS)


def perf(exe, backend, rounds, env):
    for cell, iterations in CELLS.items():
        samples = {"hand": [], "pruv": []}
        checksums = set()
        for index in range(rounds):
            lanes = ("hand", "pruv") if index % 2 == 0 else ("pruv", "hand")
            for lane in lanes:
                ns, allocations, checksum = run([exe, lane, cell, iterations], env).stdout.split()
                samples[lane].append((float(ns), float(allocations)))
                checksums.add(checksum)
        if len(checksums) != 1:
            raise RuntimeError(f"{backend} {cell}: checksum mismatch")
        h_ns, h_alloc = (median(col) for col in zip(*samples["hand"]))
        p_ns, p_alloc = (median(col) for col in zip(*samples["pruv"]))
        print(f"{SMOKE_LABEL} | rs/{backend} {cell}: {p_ns / h_ns:.3f} pruv/hand, "
              f"{h_ns:.1f}/{p_ns:.1f} ns hand/Pruv, "
              f"{h_alloc:g}/{p_alloc:g} allocs/call, checksum {next(iter(checksums))}")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--lair-copy", type=Path)
    parser.add_argument("--only", choices=("judge", "hand", "cases", "mutants", "perf"))
    parser.add_argument("--seed", type=int, default=1)
    parser.add_argument("--random", type=int, default=100)
    parser.add_argument("--rounds", type=int, default=4)
    parser.add_argument("--smoke", action="store_true", help="include one timing round")
    args = parser.parse_args()
    if args.rounds < 1 or args.random < 0:
        parser.error("--rounds >= 1 and --random >= 0 required")
    hand, source = (p.read_text(encoding="utf-8") for p in (HAND, HERE / "root.pruv"))
    structure(hand, source)
    with TemporaryDirectory(prefix="run-", dir=HERE) as temp:
        work = Path(temp)
        env = dict(os.environ, TMPDIR=temp)
        cases = []
        if args.only != "perf":
            cmd = ["node", HERE / "judge.mjs", "--seed", args.seed, "--random", args.random]
            if args.lair_copy:
                cmd.extend(("--lair-copy", args.lair_copy.resolve()))
            cases = json.loads(run(cmd, env).stdout)
            print(f"judge: {len(cases)} cases")
        if args.only == "judge":
            return 0
        backends = ("hand",) if args.only == "hand" else ("hand", "rust", "llvm")
        failed = False
        for backend in backends:
            if args.only == "perf" and backend == "hand":
                continue
            lane = "hand" if backend == "hand" else "pruv"
            label = "hand" if lane == "hand" else f"rs/{backend}"
            try:
                compiler = None if backend == "hand" else compiler_path()
                exe, error = build(backend, compiler, source, hand, work / backend, env)
            except (OSError, RuntimeError) as exc:
                exe, error = None, str(exc)
            if not exe:
                print(f"{label}: build failed\n{error}")
                failed = True
                continue
            if cases:
                diffs = compare(exe, lane, cases, env)
                print(f"{label}: {len(cases)} cases, {len(diffs)} differences")
                for name, expected, got in diffs[:5]:
                    print(f"  {name}: expected {expected[:100]}, got {got[:100]}")
                failed |= bool(diffs)
                if backend == "hand" and args.only in (None, "hand", "mutants"):
                    failed |= mutants(source, hand, work, cases, env)
            if args.only == "hand" and args.smoke:
                for cell, iterations in CELLS.items():
                    ns, allocs, checksum = run([exe, lane, cell, iterations], env).stdout.split()
                    print(f"{SMOKE_LABEL} | hand {cell}: {ns} ns, {allocs} allocs/call, checksum {checksum}")
            if backend != "hand" and (args.only == "perf" or args.smoke):
                perf(exe, backend, 1 if args.smoke else args.rounds, env)
        return int(failed)


if __name__ == "__main__":
    raise SystemExit(main())
