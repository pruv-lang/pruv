#!/usr/bin/env python3
"""Compare the SetView ports with the pinned Lair oracle."""
import argparse
import json
import os
import re
from pathlib import Path
import shutil
import statistics
import subprocess
import tempfile

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
COMMIT = "8bd72631"
SOURCES = ("src/renderer/settings-view.ts", "src/shared/settings-catalog.ts")
CELLS = ("search_filter-M", "match_all-M", "match_all-L", "account_first-M", "setting_index-M")
MUTANTS = {
    "ignore_git_gate": ('if string_eq(page, "git") && !git_available', 'if false'),
    "skip_last_match": ("return matches_at(h, n, last);", "return false;"),
    "ignore_account_parent": ("!reorder || !has_detail_parent", "true || !has_detail_parent"),
    "swap_second_id": ('if i == 1 { return string_eq(s, "answer-detail"); }',
                       'if i == 1 { return string_eq(s, "wrong-id"); }'),
}


def tool(name):
    return shutil.which(name) or Path.home() / ".cargo/bin" / name


def run(command, env, payload=None, check=True):
    result = subprocess.run(list(map(str, command)), cwd=HERE, env=env, input=payload,
                            capture_output=True, text=True, timeout=900)
    if check and result.returncode:
        raise RuntimeError(result.stdout + result.stderr)
    return result


def make_harness(out, binding, env, link=(), hand_only=False):
    main = out / "main.rs"
    source = (HERE / "harness.rs").read_text()
    main.write_text(source.replace("@SOL@", str(binding))
                    .replace("@HAND@", str(HERE / "hand/setview.rs")))
    exe = out / "runner"
    flags = ["--cfg", "hand_only"] if hand_only else []
    run([tool("rustc"), "--edition=2021", "-O", main, "-o", exe, *flags, *link], env)
    return exe


def build(compiler, backend, source, out, runtime, env):
    out.mkdir()
    root = out / "root.pruv"
    root.write_text(source)
    manifest = out / "pruv.json"
    shutil.copyfile(HERE / "pruv.json", manifest)
    binding = out / "solution.rs"
    llvm = backend == "llvm"
    artifact = out / "solution.ll" if llvm else binding
    command = [compiler, root, "--manifest", manifest, "--backend", backend,
               "--proof-cache", out.parent / "proof", "--module-cache", out.parent / "modules",
               "--emit", "ll" if llvm else "rs", "-o", artifact]
    if llvm:
        command += ["--rust-bindings", binding]
    result = run(command, env, check=False)
    if result.returncode:
        diagnostic = result.stdout + result.stderr
        messages = []
        for line in diagnostic.splitlines():
            try:
                messages.append(json.loads(line))
            except json.JSONDecodeError:
                pass
        proof_failed = bool(messages) and all(
            isinstance(message, dict) and message.get("stage") == "verify"
            and message.get("code") != "verify_unknown" for message in messages
        )
        return None, diagnostic, proof_failed
    link = []
    if llvm:
        generated = out / "generated.o"
        run([env.get("CLANG", "clang"), "-O2", "-Wno-override-module", "-c", artifact, "-o", generated], env)
        link = ["-C", f"link-arg={generated}", "-C", f"link-arg={runtime}"]
    return make_harness(out, binding, env, link), "", False


def compare(exe, cases, env, hand_only=False):
    payload = "".join(case["input"] + "\n" for case in cases)
    output = run([exe], env, payload).stdout.splitlines()
    if len(output) != len(cases):
        raise RuntimeError(f"expected {len(cases)} rows, got {len(output)}")
    diffs = []
    known = {}
    for case, row in zip(cases, output):
        lanes = row.split("|")
        assert len(lanes) == (1 if hand_only else 2)
        for lane, value in zip(("hand", "pruv"), lanes):
            if value == case["expected"]:
                continue
            if "known" in case and value == case["normalized"]:
                reason = case["known"]
                known[reason] = known.get(reason, 0) + 1
            else:
                diffs.append((lane, case, value))
        if len(lanes) == 2 and lanes[0] != lanes[1]:
            diffs.append(("lane mismatch", case, row))
    return diffs, known


def bench(exe, backend, rounds, env):
    for cell in CELLS:
        samples = {"hand": [], "pruv": []}
        for i in range(rounds):
            for lane in ("hand", "pruv") if i % 2 == 0 else ("pruv", "hand"):
                samples[lane].append(float(run([exe, "bench", lane, cell], env).stdout))
        hand, pruv = samples["hand"], samples["pruv"]
        ratio = statistics.median(p / h for h, p in zip(hand, pruv))
        print(f"rs/{backend} {cell} hand {statistics.median(hand):.1f} ns "
              f"pruv {statistics.median(pruv):.1f} ns ratio {ratio:.3f}", flush=True)


def structure():
    def shapes(path, allocations, pushes):
        sections = re.split(r"^(?:pub )?fn (\w+)\(", path.read_text(), flags=re.M)[1:]
        return [(name, tuple(len(re.findall(pattern, section)) for pattern in
                             (r"\bwhile\b", r"\bif\b", allocations, pushes)))
                for name, section in zip(sections[::2], sections[1::2])]

    hand = shapes(HERE / "hand/setview.rs", r"Vec::new\(", r"\.push\(")
    pruv = shapes(HERE / "root.pruv", r"vec_new::", r"vec_push::")
    diffs = abs(len(hand) - len(pruv)) + sum(a != b for a, b in zip(hand, pruv))
    print(f"structure diff vs hand: {diffs} ({len(hand)} hand functions, {len(pruv)} Pruv functions)", flush=True)
    return bool(diffs)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--lair-copy", type=Path)
    parser.add_argument("--seed", type=int, default=1)
    parser.add_argument("--random", type=int, default=600)
    parser.add_argument("--backend", choices=("rust", "llvm"), action="append")
    parser.add_argument("--bench", type=int, default=0, metavar="ROUNDS")
    parser.add_argument("--only", choices=("cases", "mutants", "perf", "structure"))
    parser.add_argument("--hand-only", action="store_true")
    args = parser.parse_args()
    if min(args.random, args.bench) < 0 or (args.hand_only and (args.only or args.bench)):
        parser.error("use nonnegative counts and run performance or mutants with both lanes")
    if args.only == "perf" and not args.bench:
        args.bench = 3

    failed = structure()
    if args.only == "structure":
        return int(failed)

    with tempfile.TemporaryDirectory(prefix=".setview-", dir=HERE) as temp:
        work = Path(temp)
        env = dict(os.environ, TMPDIR=str(work))
        copy = args.lair_copy.resolve() if args.lair_copy else work / "lair"
        if not args.lair_copy:
            copy.mkdir()
            for source in SOURCES:
                path = copy / Path(source).name
                path.write_text(run(["git", "-C", env.get("LAIR_REPO", str(Path.home() / "Projects/lair")),
                                     "show", f"{COMMIT}:{source}"], env).stdout)
        cases = json.loads(run(["node", HERE / "judge.mjs", copy, args.seed, args.random], env).stdout)
        if args.hand_only:
            exe = make_harness(work, "", env, hand_only=True)
            diffs, known = compare(exe, cases, env, hand_only=True)
            print(f"hand: {len(cases)} cases, {len(diffs)} unexplained diffs, {known}")
            for diff in diffs[:10]:
                print(diff)
            return int(failed or bool(diffs))
        compiler = env.get("PRUVC_RS")
        if compiler:
            compiler = Path(compiler).expanduser().resolve()
        else:
            target = work / "target"
            run([tool("cargo"), "build", "--release", "--locked", "--offline", "--manifest-path",
                 REPO / "pruvc-rs/Cargo.toml", "--target-dir", target, "--bin", "pruvc"], env)
            compiler = target / "release/pruvc"

        runtime = work / "runtime.o"
        backends = tuple(dict.fromkeys(args.backend or ("rust", "llvm")))
        if "llvm" in backends:
            run([env.get("CLANG", "clang"), "-O2", "-std=c11", "-DPRUV_RUST_ALLOCATOR",
                 "-c", REPO / "pruvc/runtime.c", "-o", runtime], env)

        source = (HERE / "root.pruv").read_text()
        for backend in backends:
            exe, diagnostic, _ = build(compiler, backend, source, work / backend, runtime, env)
            if exe is None:
                print(f"rs/{backend}: baseline blocked (0/{len(cases)} cases, mutants not run)\n"
                      f"{diagnostic}", flush=True)
                failed = True
                continue
            differences, known = compare(exe, cases, env)
            failed |= bool(differences)
            print(f"rs/{backend}: {len(cases)} cases per lane, {len(differences)} unexplained diffs, {known}",
                  flush=True)
            for diff in differences[:10]:
                print(diff)
            if args.only not in ("perf", "cases") and not differences:
                killed = 0
                for name, (old, new) in MUTANTS.items():
                    if source.count(old) != 1:
                        raise RuntimeError(f"expected a unique mutation site: {name}")
                    mutant, error, proof = build(compiler, backend, source.replace(old, new),
                                                 work / f"{backend}-{name}", runtime, env)
                    changed = bool(mutant and any(diff[0] == "pruv" for diff in compare(mutant, cases, env)[0]))
                    killed += bool(proof or changed)
                    status = "proof" if proof else "oracle" if changed else "survived" if mutant else "blocked"
                    print(f"rs/{backend} {name}: {status}", flush=True)
                    if status == "blocked":
                        print(error)
                print(f"rs/{backend}: {killed}/{len(MUTANTS)} mutants killed", flush=True)
                failed |= killed != len(MUTANTS)
            if args.bench and args.only != "mutants" and not differences:
                bench(exe, backend, args.bench, env)
        return int(failed)


if __name__ == "__main__":
    raise SystemExit(main())
