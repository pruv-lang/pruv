#!/usr/bin/env python3
"""Check the ViewGate ports against the pinned Lair functions."""
import argparse
import json
import os
from pathlib import Path
import shutil
import statistics
import subprocess
import tempfile

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
COMMIT = "8bd72631"
SOURCES = ("src/renderer/view-only.ts", "src/renderer/host-features.ts", "src/remote/shared.ts")
CELLS = ("participant_role-M", "participant_role-L", "folder_editable-M",
         "host_supports-M", "block_reason-tiny")
MUTANTS = {
    "swap_reason_variant": ("if !input { action = 1; }", "if input { action = 1; }"),
    "ignore_first_match": ("if string_eq(vec_get::<String>(items, i), key) { return i; }",
                           "if i + 1 == len(items) && string_eq(vec_get::<String>(items, i), key) { return i; }"),
    "ignore_snapshot": ("return has_participant || snapshot;", "return has_participant;"),
    "wrong_host_feature": ('host_supports(local, "host-admin", known);',
                           'host_supports(local, "admin", known);'),
}


def clang(env):
    return env.get("CLANG", "clang")


def tool(name):
    return shutil.which(name) or Path.home() / ".cargo/bin" / name


def run(command, env, payload=None, check=True):
    result = subprocess.run(list(map(str, command)), cwd=env["TMPDIR"], env=env, input=payload,
                            capture_output=True, text=True, timeout=900)
    if check and result.returncode:
        raise RuntimeError(result.stdout + result.stderr)
    return result


def make_harness(out, binding, env, link=(), hand_only=False):
    main = out / "main.rs"
    source = (HERE / "harness.rs").read_text()
    main.write_text(source.replace("@SOL@", str(binding))
                    .replace("@HAND@", str(HERE / "hand/viewgate.rs")))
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
        run([clang(env), "-O2", "-Wno-override-module", "-c", artifact, "-o", generated], env)
        link = ["--cfg", "llvm", "-C", f"link-arg={generated}", "-C", f"link-arg={runtime}"]
    return make_harness(out, binding, env, link), "", False


def compare(exe, cases, env, hand_only=False):
    payload = "".join(case["input"] + "\n" for case in cases)
    output = run([exe], env, payload).stdout.splitlines()
    if len(output) != len(cases):
        raise RuntimeError(f"expected {len(cases)} rows, got {len(output)}")
    differences = []
    for case, row in zip(cases, output):
        lanes = row.split("|")
        if len(lanes) != (1 if hand_only else 2):
            raise RuntimeError(f"invalid output row: {row}")
        for lane, actual in zip(("hand", "pruv"), lanes):
            if actual != case["expected"]:
                differences.append((lane, case, actual))
    return differences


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


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--lair-copy", type=Path)
    parser.add_argument("--seed", type=int, default=1)
    parser.add_argument("--random", type=int, default=600)
    parser.add_argument("--backend", choices=("rust", "llvm"), action="append")
    parser.add_argument("--bench", type=int, default=0, metavar="ROUNDS")
    parser.add_argument("--only", choices=("mutants", "perf"))
    parser.add_argument("--hand-only", action="store_true")
    args = parser.parse_args()
    if min(args.random, args.bench) < 0 or (args.hand_only and (args.only or args.bench)):
        parser.error("use nonnegative counts and run performance or mutants with both lanes")
    if args.only == "perf" and not args.bench:
        args.bench = 3

    with tempfile.TemporaryDirectory(prefix=".viewgate-", dir=HERE) as temp:
        work = Path(temp)
        env = dict(os.environ, TMPDIR=str(work))
        cases = []
        if args.only != "perf":
            copy = args.lair_copy.resolve() if args.lair_copy else work / "lair"
            if not args.lair_copy:
                for source_path in SOURCES:
                    path = copy / source_path
                    path.parent.mkdir(parents=True, exist_ok=True)
                    path.write_text(run(["git", "-C", env.get("LAIR_REPO", str(Path.home() / "Projects/lair")),
                                         "show", f"{COMMIT}:{source_path}"], env).stdout)
            cases = json.loads(run(["node", HERE / "judge.mjs", copy, args.seed, args.random], env).stdout)
        if args.hand_only:
            exe = make_harness(work, "", env, hand_only=True)
            differences = compare(exe, cases, env, hand_only=True)
            print(f"hand: {len(cases)} cases, {len(differences)} differences")
            for diff in differences[:10]:
                print(diff)
            return int(bool(differences))

        compiler = env.get("PRUVC_RS")
        if compiler:
            compiler = Path(compiler).expanduser().resolve()
        else:
            target = work / "target"
            run([tool("cargo"), "build", "--locked", "--offline", "--manifest-path",
                 REPO / "pruvc-rs/Cargo.toml", "--target-dir", target, "--bin", "pruvc"], env)
            compiler = target / "debug/pruvc"

        runtime = work / "runtime.o"
        backends = tuple(dict.fromkeys(args.backend or ("rust", "llvm")))
        if "llvm" in backends:
            run([clang(env), "-O2", "-std=c11", "-DPRUV_RUST_ALLOCATOR",
                 "-c", REPO / "pruvc/runtime.c", "-o", runtime], env)

        failed = False
        source = (HERE / "root.pruv").read_text()
        for backend in backends:
            exe, diagnostic, _ = build(compiler, backend, source, work / backend, runtime, env)
            if exe is None:
                print(f"rs/{backend}: baseline blocked (0/{len(cases)} cases)\n{diagnostic}", flush=True)
                failed = True
                continue
            differences = compare(exe, cases, env) if cases else []
            if cases:
                print(f"rs/{backend}: {len(cases)} cases per lane, {len(differences)} differences", flush=True)
                for diff in differences[:10]:
                    print(diff)
            if differences:
                failed = True
                continue
            if args.only != "perf":
                killed = 0
                for name, (old, new) in MUTANTS.items():
                    if source.count(old) != 1:
                        raise RuntimeError(f"expected a unique mutation site: {name}")
                    mutant, error, proof = build(compiler, backend, source.replace(old, new),
                                                 work / f"{backend}-{name}", runtime, env)
                    changed = bool(mutant and any(diff[0] == "pruv" for diff in compare(mutant, cases, env)))
                    killed += bool(proof or changed)
                    status = "proof" if proof else "oracle" if changed else "survived" if mutant else "blocked"
                    print(f"rs/{backend} {name}: {status}", flush=True)
                    if status == "blocked":
                        print(error)
                print(f"rs/{backend}: {killed}/{len(MUTANTS)} mutants killed", flush=True)
                failed |= killed != len(MUTANTS)
            if args.bench and args.only != "mutants":
                bench(exe, backend, args.bench, env)
        return int(failed)


if __name__ == "__main__":
    raise SystemExit(main())
