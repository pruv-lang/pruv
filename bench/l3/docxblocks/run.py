#!/usr/bin/env python3
"""Verify and build the DOCX block port, then run its selected check."""
import argparse
from collections import Counter
import json
import os
from pathlib import Path
import shutil
import subprocess
import tempfile
import os as _os, sys as _sys
_sys.path.insert(0, _os.path.join(_os.path.dirname(_os.path.abspath(__file__)), '..', '..', '..', 'tests'))
import llvm_lto  # noqa: E402

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
LAIR = Path(os.environ.get("LAIR_REPO", str(Path.home() / "Projects/lair")))
LAIR_COMMIT = "9f9b2ef1"
DOCX = Path("src/documents/docx.ts")
BACKENDS = ("rust", "llvm")
MUTANTS = (
    ("entity_upper_hex", "lower(s[j]) == 120", "s[j] == 120"),
    ("escape_quote", 'return string_push_str(move out, "&quot;");',
     'return string_push_str(move out, "&apos;");'),
    ("anchor_prefix", 'ci_at(s, 0, len(s), "https://")', 'ci_at(s, 0, len(s), "http://")'),
)


def run(cmd, *, payload=None, check=True, env=None, timeout=240):
    return subprocess.run(list(map(str, cmd)), input=payload, text=True,
                          capture_output=True, check=check, env=env, timeout=timeout, cwd=HERE)


def pinned_source(source, scratch, env):
    if source:
        return source.resolve()
    if (HERE / "_lair" / DOCX).is_file():
        return HERE / "_lair"
    source = scratch / "lair"
    target = source / DOCX
    target.parent.mkdir(parents=True)
    target.write_text(run(["git", "-C", LAIR, "show", f"{LAIR_COMMIT}:{DOCX}"], env=env).stdout,
                      encoding="utf-8")
    return source


def build(root, backend, out, env):
    out.mkdir()
    binding = out / "sol.rs"
    llvm = backend == "llvm"
    cmd = [env.get("PRUVC_RS", REPO / "pruvc-rs/target/release/pruvc"), root,
           "--manifest", root.with_name("pruv.json"),
           "--proof-cache", out.parent / "proof", "--module-cache", out.parent / "modules",
           "--backend", backend, "--emit", "ll" if llvm else "rs",
           "-o", out / "sol.ll" if llvm else binding]
    if llvm:
        cmd += ["--rust-bindings", binding]
    verified = run(cmd, env=env, check=False)
    if verified.returncode:
        return None, (verified.stdout + verified.stderr).strip()
    link = []
    if llvm:
        clang = env.get("CLANG", "clang")
        gen, runtime = out / "gen.o", out / "runtime.o"
        llvm_link = llvm_lto.bench_link_args(clang, out / "sol.ll", REPO / "pruvc/runtime.c")
        link += ["--cfg", "llvm", *llvm_link]
    harness = out / "main.rs"
    harness.write_text((HERE / "harness.rs").read_text(encoding="utf-8")
                       .replace("@SOL@", str(binding))
                       .replace("@HAND@", str(HERE / "hand/docxblocks.rs")), encoding="utf-8")
    exe = out / "runner"
    run([env.get("RUSTC", "rustc"), "--edition=2021", "-O", harness, "-o", exe, *link], env=env)
    return exe, None


def judge(args, scratch, env):
    source = pinned_source(args.lair_copy, scratch, env)
    return json.loads(run(["node", HERE / "judge.mjs", source, args.seed, args.random], env=env).stdout)


def compare(exe, cases, env):
    payload = "".join(c["input"] + "\n" for c in cases)
    lines = run([exe], payload=payload, env=env).stdout.splitlines()
    if len(lines) != len(cases):
        raise RuntimeError(f"expected {len(cases)} runner lines, got {len(lines)}")
    diffs = []
    for i, (case, line) in enumerate(zip(cases, lines), 1):
        hand, pruv = line.split("|")
        expected = " ".join(case["expected"])
        for lane, actual in (("hand", hand), ("pruv", pruv)):
            if actual != expected:
                diffs.append((i, case["label"], lane, expected, actual, case["input"]))
    return diffs


def mutants(cases, scratch, env):
    path = scratch / "mutant"
    path.mkdir()
    shutil.copyfile(HERE / "pruv.json", path / "pruv.json")
    root = path / "root.pruv"
    source = (HERE / "root.pruv").read_text(encoding="utf-8")
    failed = False
    for name, old, new in MUTANTS:
        if source.count(old) != 1:
            raise RuntimeError(f"stale mutation: {name}")
        root.write_text(source.replace(old, new), encoding="utf-8")
        exe, error = build(root, "rust", scratch / name, env)
        if error:
            diagnostics = []
            for line in error.splitlines():
                try:
                    diagnostics.append(json.loads(line))
                except ValueError:
                    continue
            if not any(d.get("stage") == "verify" and d.get("code") not in ("verify_unknown", "verify_resource_limit", "verify_timeout")
                       for d in diagnostics if isinstance(d, dict)):
                raise RuntimeError(error)
            print(f"{name}: killed by verification", flush=True)
            continue
        diffs = compare(exe, cases, env)
        if any(d[2] == "hand" for d in diffs):
            raise RuntimeError(f"hand differs from oracle: {diffs[0]}")
        killed = bool(diffs)
        failed |= not killed
        print(f"{name}: {'killed by ' + str(len(diffs)) + ' cases' if killed else 'SURVIVED'}", flush=True)
    return failed


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--only", choices=("cases", "mutants", "perf"), default="cases")
    parser.add_argument("--lair-copy", type=Path)
    parser.add_argument("--seed", type=int, default=1)
    parser.add_argument("--random", type=int, default=500, help="number of generated tree/string pairs")
    parser.add_argument("--rounds", type=int, default=5)
    args = parser.parse_args()
    if args.rounds < 1 or args.random < 0:
        parser.error("--rounds must be positive and --random nonnegative")
    work = HERE / ".scratch"
    work.mkdir(exist_ok=True)
    with tempfile.TemporaryDirectory(prefix="run-", dir=work) as temp:
        scratch = Path(temp)
        env = dict(os.environ, TMPDIR=temp)
        cases = judge(args, scratch, env) if args.only != "perf" else []
        if args.only == "mutants":
            return mutants(cases, scratch, env)
        failed = False
        for backend in BACKENDS:
            exe, error = build(HERE / "root.pruv", backend, scratch / backend, env)
            if error:
                print(f"rs/{backend}: verify/build failed\n{error}", flush=True)
                failed = True
                continue
            if args.only == "cases":
                diffs = compare(exe, cases, env)
                kd = dict(Counter(k for c in cases for k in c["kd"]))
                print(f"rs/{backend}: verified and built, {len(cases)} cases, "
                      f"{len(diffs)} unexplained differences, spec-judged cases {kd}", flush=True)
                for diff in diffs[:8]:
                    print("DIFF", repr(diff)[:1000], flush=True)
                failed |= bool(diffs)
            else:
                print(f"rs/{backend}: smoke only, owed to REMEAS-n, {args.rounds} rounds", flush=True)
                print(run([exe, "perf", args.rounds], env=env, timeout=600).stdout, end="", flush=True)
        return failed


if __name__ == "__main__":
    try:
        raise SystemExit(main())
    except subprocess.CalledProcessError as exc:
        print(exc)
        print(exc.stdout, end="")
        print(exc.stderr, end="")
        raise SystemExit(1)
