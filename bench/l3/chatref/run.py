#!/usr/bin/env python3
"""Check the hand and Pruv chat-reference implementations against pinned Lair."""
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
SOURCES = ("src/shared/chat-ref.ts", "src/shared/mcp-mention.ts")
CELLS = ("ref_candidates-L", "chat_ref_text-M", "chat_ref_plain-M")
MUTANTS = {
    "accept_uppercase_uuid": ("97 <= b && b <= 102) {", "65 <= b && b <= 102) {"),
    "accept_wrong_uuid_separator": ("if b != 45 { return -1; }", "if b != 58 { return -1; }"),
    "reverse_slash_parity": ("if (i - left) % 2 == 0 {", "if (i - left) % 2 != 0 {"),
    "ignore_marked_rejection": ("if accept[i] != 0 {", "if accept[i] != -1 {"),
    "omit_ideographic_space": ("|| (c == 227 && d == 128 && e == 128)", ""),
    "reject_minimum_mcp_id": ("if b == 41 && i - (close + 6) >= 8 {",
                              "if b == 41 && i - (close + 6) >= 9 {"),
}


def run(cmd, env, payload=None, check=True):
    result = subprocess.run(list(map(str, cmd)), cwd=HERE, env=env, input=payload,
                            capture_output=True, text=True, timeout=600)
    if check and result.returncode:
        raise RuntimeError(f"{cmd[0]} exited {result.returncode}\n{result.stdout}{result.stderr}")
    return result


def materialize(repo, copy, env):
    # Fail before writing if the destination already exists.
    copy.mkdir()
    for name in SOURCES:
        path = copy / name
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(run(["git", "-C", repo, "show", f"{COMMIT}:{name}"], env).stdout,
                        encoding="utf-8")
    for package, version in (("marked", "15.0.6"), ("typescript", "5.7.3")):
        installed = repo / "node_modules" / package
        metadata = json.loads((installed / "package.json").read_text(encoding="utf-8"))
        if metadata["version"] != version:
            raise RuntimeError(f"expected {package}@{version}, got {metadata['version']}")
        shutil.copytree(installed, copy / "node_modules" / package)


def build(compiler, backend, source, out, runtime, env):
    out.mkdir()
    root = out / "root.pruv"
    root.write_text(source, encoding="utf-8")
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
        diagnostics = result.stdout + result.stderr
        try:
            messages = [json.loads(line) for line in diagnostics.splitlines() if line]
        except json.JSONDecodeError:
            messages = []
        if messages and all(m.get("stage") == "verify" and m.get("code") != "verify_unknown"
                            for m in messages):
            return None, diagnostics
        raise RuntimeError(diagnostics)

    link = []
    if llvm:
        generated = out / "generated.o"
        run([env.get("CLANG", "clang"), "-O2", "-Wno-override-module", "-c", artifact,
             "-o", generated], env)
        link = ["--cfg", "llvm", "-C", f"link-arg={generated}", "-C", f"link-arg={runtime}"]
    main = out / "main.rs"
    harness = (HERE / "harness.rs").read_text(encoding="utf-8")
    main.write_text(harness.replace("@SOL@", str(binding))
                    .replace("@HAND@", str(HERE / "hand/chatref.rs")), encoding="utf-8")
    exe = out / "runner"
    rustc = env.get("RUSTC") or shutil.which("rustc") or Path.home() / ".cargo/bin/rustc"
    run([rustc, "--edition=2021", "-O", main, "-o", exe, *link], env)
    return exe, ""


def compare(exe, cases, payload, env):
    lines = run([exe], env, payload).stdout.splitlines()
    if len(lines) != len(cases):
        raise RuntimeError(f"expected {len(cases)} lines, received {len(lines)}")
    differences = []
    for index, (line, case) in enumerate(zip(lines, cases)):
        hand, pruv = line.split("|", 1)
        for lane, actual in (("hand", hand), ("pruv", pruv)):
            if actual != case["expected"]:
                differences.append((index, lane, case["input"][:160], case["expected"][:160], actual[:160]))
    return differences


def bench(exe, backend, rounds, env):
    for cell in CELLS:
        samples = {"hand": [], "pruv": []}
        for i in range(rounds):
            for lane in ("hand", "pruv") if i % 2 == 0 else ("pruv", "hand"):
                samples[lane].append(float(run([exe, "bench", lane, cell], env).stdout))
        hand, pruv = samples["hand"], samples["pruv"]
        ratio = statistics.median(p / h for h, p in zip(hand, pruv))
        print(f"rs/{backend} {cell}: hand {statistics.median(hand):.1f} ns, "
              f"Pruv {statistics.median(pruv):.1f} ns, ratio {ratio:.3f} (smoke)", flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    copies = parser.add_mutually_exclusive_group(required=True)
    copies.add_argument("--lair-copy", type=Path)
    copies.add_argument("--materialize-lair-copy", type=Path, metavar="NEW_FOLDER")
    parser.add_argument("--seed", type=int, default=1)
    parser.add_argument("--random", type=int, default=600)
    parser.add_argument("--backend", choices=("rust", "llvm"), action="append")
    parser.add_argument("--bench", type=int, default=0, metavar="N")
    args = parser.parse_args()
    if min(args.random, args.bench) < 0:
        parser.error("--random and --bench must be non-negative")
    with tempfile.TemporaryDirectory(prefix=".chatref-", dir=HERE) as temp:
        work = Path(temp)
        env = dict(os.environ, TMPDIR=temp)
        if args.materialize_lair_copy:
            repo = Path(env.get("LAIR_REPO", Path.home() / "Projects/lair"))
            materialize(repo, args.materialize_lair_copy.resolve(), env)
            return 0
        cases = json.loads(run(["node", HERE / "judge.mjs", args.lair_copy.resolve(),
                                args.seed, args.random], env).stdout)
        payload = "".join(case["input"] + "\n" for case in cases)
        print(f"Real marked oracle generated {len(cases)} cases", flush=True)
        compiler = Path(env.get("PRUVC_RS", REPO / "pruvc-rs/target/release/pruvc"))
        backends = tuple(dict.fromkeys(args.backend or ("rust", "llvm")))
        failed = False
        source = (HERE / "root.pruv").read_text(encoding="utf-8")
        runtime = work / "runtime.o"
        for backend in backends:
            try:
                if backend == "llvm":
                    run([env.get("CLANG", "clang"), "-O2", "-std=c11", "-DPRUV_RUST_ALLOCATOR",
                         "-c", REPO / "pruvc/runtime.c", "-o", runtime], env)
                exe, diagnostic = build(compiler, backend, source, work / backend, runtime, env)
                if exe is None:
                    raise RuntimeError(diagnostic)
                differences = compare(exe, cases, payload, env)
                killed = 0
                for name, (old, new) in MUTANTS.items():
                    if source.count(old) != 1:
                        raise RuntimeError(f"expected a unique mutation site: {name}")
                    mutant, _ = build(compiler, backend, source.replace(old, new),
                                      work / f"{backend}-{name}", runtime, env)
                    target = {
                        "accept_uppercase_uuid": "ref_at",
                        "accept_wrong_uuid_separator": "ref_at",
                        "reverse_slash_parity": "ref_candidates",
                        "ignore_marked_rejection": "split_pieces",
                        "omit_ideographic_space": "chat_ref_text",
                        "reject_minimum_mcp_id": "chat_ref_plain",
                    }[name]
                    probes = [case for case in cases if case["input"].startswith(target + " ")]
                    probe_input = "".join(case["input"] + "\n" for case in probes)
                    verdict = ("proof" if mutant is None else "oracle"
                               if any(diff[1] == "pruv" for diff in compare(mutant, probes, probe_input, env))
                               else "survived")
                    killed += verdict != "survived"
                    print(f"rs/{backend} {name}: {verdict}", flush=True)
                print(f"rs/{backend} (verified): {len(cases)} cases per lane, {len(differences)} unexplained diffs, "
                      f"{killed}/{len(MUTANTS)} mutants killed", flush=True)
                for diff in differences[:10]:
                    print(diff)
                failed |= bool(differences) or killed != len(MUTANTS)
                if args.bench and not differences:
                    bench(exe, backend, args.bench, env)
            except RuntimeError as error:
                print(f"rs/{backend}: {error}", flush=True)
                failed = True
        return int(failed)


if __name__ == "__main__":
    raise SystemExit(main())
