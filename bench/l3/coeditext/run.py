#!/usr/bin/env python3
"""Check coedit text operations against pinned Lair on hand Rust and both Pruv back ends."""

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
HAND = HERE / "hand/coeditext.rs"
ROOT = HERE / "root.pruv"
MANIFEST = HERE / "pruv.json"
MUTANTS = (
    ("short-nul-window",
     ("i < 8000 {", "i < 7999 {"),
     ("i < 8000\n", "i < 7999\n")),
    ("double-crlf",
     ("i + 1 < bytes.len() && bytes[i + 1] == b'\\n'",
      "false && i + 1 < bytes.len() && bytes[i + 1] == b'\\n'"),
     ("i + 1 < n && bytes[i + 1] == 10", "false && i + 1 < n && bytes[i + 1] == 10")),
    ("continue-at-end",
     ("if end < total {", "if end <= total {"),
     ("if end < total {", "if end <= total {")),
    ("ignore-partial-prefix-budget",
     ("&& same_high(old, next, prefix) {", "&& false && same_high(old, next, prefix) {"),
     ("&& same_high(old_text, next, prefix) {", "&& false && same_high(old_text, next, prefix) {")),
)
OWNED_TEXT = (
    "impl TextBytes for sol::pruv_owned::PruvOwned<u8> {"
    " fn bytes(&self) -> &[u8] { self.as_slice() } }"
)


def run(argv, env, *, payload=None, check=True):
    result = subprocess.run(list(map(str, argv)), env=env, input=payload,
                            text=True, encoding="utf-8", capture_output=True, timeout=180)
    if check and result.returncode:
        raise RuntimeError(f"{argv[0]} exited {result.returncode}\n{result.stdout}{result.stderr}")
    return result


def compiler_path(env):
    explicit = env.get("PRUVC_RS")
    if explicit:
        return Path(explicit).resolve(strict=True)
    checkouts = [REPO]
    git = REPO / ".git"
    if git.is_file() and git.read_text().startswith("gitdir: "):
        checkouts.append(Path(git.read_text().strip()[8:]).resolve().parents[2])
    for checkout in checkouts:
        for profile in ("release", "debug"):
            binary = checkout / "pruvc-rs/target" / profile / "pruvc"
            if binary.is_file():
                return binary
    binary = shutil.which("pruvc")
    if binary:
        return Path(binary)
    raise RuntimeError("pruvc unavailable. Set PRUVC_RS to a prebuilt compiler.")


def load_cases(args, env):
    command = [env.get("NODE", "node"), HERE / "judge.mjs",
               "--seed", args.seed, "--random", args.random]
    if args.lair_copy:
        command.extend(("--lair-copy", args.lair_copy.resolve(strict=True)))
    cases = json.loads(run(command, env).stdout)
    counts = Counter(case["input"].split("\t", 1)[0] for case in cases)
    print(f"Lair 8bd72631: {len(cases)} cases ({dict(sorted(counts.items()))})", flush=True)
    return cases


def shape(path):
    source = re.sub(
        r"(?m)^\s*(?://.*|(?:requires|ensures|invariant|decreases|assert)\b.*)$",
        "", path.read_text(),
    )
    source = re.sub(r"String::with_capacity\(|string_with_capacity\(", " reserve_string ", source)
    source = re.sub(r"\.push_str\(|string_push_str\(", " append_text ", source)
    # A final branch expression in Rust can be a guard with an early return in Pruv.
    operations = re.compile(r"\b(?:if|while|for|match|loop|break|continue|reserve_string|append_text)\b")
    headers = list(re.finditer(r"^(pub )?fn (\w+)\(", source, re.M))
    ends = [header.start() for header in headers[1:]] + [len(source)]
    return [(bool(header[1]), header[2], operations.findall(source[header.end():end]))
            for header, end in zip(headers, ends)]


def check_structure():
    hand, pruv = shape(HAND), shape(ROOT)
    if hand != pruv:
        diffs = [(h, p) for h, p in zip(hand, pruv) if h != p]
        raise RuntimeError(f"Structure differs ({len(hand)} hand, {len(pruv)} Pruv): {diffs}")
    print(f"Structure diff: 0 ({len(hand)} functions, branches, loops and builder operations)", flush=True)


def link(folder, env, *, hand=HAND, binding=None, llvm_objects=()):
    folder.mkdir(parents=True, exist_ok=True)
    source = folder / "main.rs"
    source.write_text((HERE / "harness.rs").read_text()
                      .replace("@HAND@", str(hand))
                      .replace("@SOL@", str(binding or hand))
                      .replace("@TEXT_BYTES@", OWNED_TEXT if llvm_objects else ""))
    rustc = env.get("RUSTC") or shutil.which("rustc") or Path.home() / ".cargo/bin/rustc"
    exe = folder / "runner"
    flags = ["--cfg", "hand_only"] if binding is None else []
    for obj in llvm_objects:
        flags.extend(("-C", f"link-arg={obj}"))
    run([rustc, "-O", "--edition", "2021", source, "-o", exe, *flags], env)
    return exe


def build(compiler, backend, folder, env, root=ROOT, manifest=MANIFEST):
    folder.mkdir(parents=True, exist_ok=True)
    binding = folder / "solution.rs"
    ir = folder / "solution.ll"
    llvm = backend == "llvm"
    command = [compiler, root, "--manifest", manifest, "--backend", backend,
               "--proof-cache", env["TMPDIR"] + "/proofs",
               "--module-cache", env["TMPDIR"] + "/modules",
               "--emit", "ll" if llvm else "rs", "-o", ir if llvm else binding]
    if llvm:
        command.extend(("--rust-bindings", binding))
    result = run(command, env, check=False)
    if result.returncode:
        return None, result
    objects = ()
    if llvm:
        clang = env.get("CLANG", "clang")
        obj, runtime = folder / "solution.o", Path(env["TMPDIR"]) / "runtime.o"
        run([clang, "-O2", "-Wno-override-module", "-c", ir, "-o", obj], env)
        if not runtime.is_file():
            run([clang, "-O2", "-std=c11", "-DPRUV_RUST_ALLOCATOR",
                 "-c", REPO / "pruvc/runtime.c", "-o", runtime], env)
        objects = (obj, runtime)
    return link(folder, env, binding=binding, llvm_objects=objects), None


def compare(exe, lane, cases, payload, env):
    outputs = run([exe, lane], env, payload=payload).stdout.splitlines()
    if len(outputs) != len(cases):
        raise RuntimeError(f"{lane}: {len(outputs)} answers for {len(cases)} cases")
    return [(case["label"], case["expected"], actual)
            for case, actual in zip(cases, outputs) if case["expected"] != actual]


def report(label, diffs):
    print(f"{label}: {len(diffs)} unexplained differences", flush=True)
    for case, expected, actual in diffs[:8]:
        print(f"  {case}: expected {expected[:120]!r}, got {actual[:120]!r}", flush=True)


def mutate(path, edit):
    code = path.read_text()
    before, after = edit
    if code.count(before) != 1:
        raise RuntimeError(f"{path}: expected one mutation anchor {before!r}")
    return code.replace(before, after)


def proof_rejection(result):
    try:
        rows = [json.loads(line) for line in (result.stderr + result.stdout).splitlines() if line]
    except ValueError:
        return False
    return bool(rows) and all(
        isinstance(row, dict) and row.get("stage") == "verify"
        and not re.search(r"timeout|timed out|cancel|unknown", json.dumps(row), re.I) for row in rows
    )


def check_mutants(work, env, compiler, backends, cases, payload):
    killed = Counter()
    for name, hand_edit, pruv_edit in MUTANTS:
        folder = work / name
        folder.mkdir()
        hand = folder / HAND.name
        root = folder / ROOT.name
        manifest = folder / MANIFEST.name
        hand.write_text(mutate(HAND, hand_edit))
        root.write_text(mutate(ROOT, pruv_edit))
        shutil.copyfile(MANIFEST, manifest)
        hand_exe = link(folder, env, hand=hand)
        diffs = compare(hand_exe, "hand", cases, payload, env)
        killed["hand"] += bool(diffs)
        print(f"hand/{name}: {f'oracle ({diffs[0][0]})' if diffs else 'survived'}", flush=True)
        for backend in backends:
            exe, rejection = build(compiler, backend, folder / backend, env, root, manifest)
            if rejection is not None:
                if not proof_rejection(rejection):
                    raise RuntimeError(f"rs/{backend}/{name}: exit {rejection.returncode}\n"
                                       f"{rejection.stdout}{rejection.stderr}")
                outcome = "proof"
                killed[backend] += 1
            else:
                diffs = compare(exe, "pruv", cases, payload, env)
                outcome = f"oracle ({diffs[0][0]})" if diffs else "survived"
                killed[backend] += bool(diffs)
            print(f"rs/{backend}/{name}: {outcome}", flush=True)
    for lane in ("hand", *backends):
        print(f"{lane}: {killed[lane]}/{len(MUTANTS)} mutants killed", flush=True)
    return any(killed[lane] != len(MUTANTS) for lane in ("hand", *backends))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--lair-copy", type=Path)
    parser.add_argument("--seed", type=int, default=2026)
    parser.add_argument("--random", type=int, default=300)
    parser.add_argument("--only", choices=("structure", "oracle", "hand", "cases", "mutants", "perf"))
    parser.add_argument("--backend", choices=("rust", "llvm", "both"), default="both")
    parser.add_argument("--perf", action="store_true")
    parser.add_argument("--rounds", type=int, default=3)
    args = parser.parse_args()
    if args.rounds < 1 or args.random < 0:
        parser.error("rounds must be positive and random must be nonnegative")
    if args.only == "structure":
        check_structure()
        return 0

    with tempfile.TemporaryDirectory(prefix=".build-", dir=HERE) as folder:
        work = Path(folder)
        env = dict(os.environ, TMPDIR=str(work))
        cases = load_cases(args, env)
        if args.only == "oracle":
            return 0
        payload = "".join(case["input"] + "\n" for case in cases)
        if args.only == "hand":
            diffs = compare(link(work / "hand", env), "hand", cases, payload, env)
            report("hand", diffs)
            return int(bool(diffs))

        check_structure()
        compiler = compiler_path(env)
        backends = ("rust", "llvm") if args.backend == "both" else (args.backend,)
        failed = False
        for backend in backends:
            exe, rejection = build(compiler, backend, work / backend, env)
            if rejection is not None:
                print(f"rs/{backend}: exit {rejection.returncode}\n"
                      f"{rejection.stdout}{rejection.stderr}", file=sys.stderr, flush=True)
                failed = True
                continue
            hand_diffs = compare(exe, "hand", cases, payload, env)
            pruv_diffs = compare(exe, "pruv", cases, payload, env)
            report(f"rs/{backend} hand", hand_diffs)
            report(f"rs/{backend} Pruv", pruv_diffs)
            failed |= bool(hand_diffs or pruv_diffs)
            if (args.perf or args.only == "perf") and not (hand_diffs or pruv_diffs):
                print(f"rs/{backend} smoke", flush=True)
                print(run([exe, "perf", args.rounds], env).stdout, end="", flush=True)
        if not failed and args.only in (None, "mutants"):
            failed = check_mutants(work, env, compiler, backends, cases, payload)
        return int(failed)


if __name__ == "__main__":
    try:
        sys.exit(main())
    except (RuntimeError, OSError, subprocess.SubprocessError, ValueError) as exc:
        sys.exit(str(exc))
