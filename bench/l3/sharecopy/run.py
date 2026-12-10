#!/usr/bin/env python3
"""Compare the ShareCopy ports with the pinned Lair oracle."""
import argparse
import hashlib
import json
import os
import re
from pathlib import Path
import shutil
import statistics
import subprocess
import tempfile
import os as _os, sys as _sys
_sys.path.insert(0, _os.path.join(_os.path.dirname(_os.path.abspath(__file__)), '..', '..', '..', 'tests'))
import llvm_lto  # noqa: E402

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
CELLS = ("pick_turns-L", "report_text-M", "report_text-L", "share_link", "file_gate")
MUTANTS = {
    "keep_trailing_slash": ("base[end - 1] == 47", "base[end - 1] == 92"),
    "jpeg_as_png": ('string_eq(ext, "jpeg") { return 2;', 'string_eq(ext, "jpeg") { return 1;'),
    "early_turn_limit": ("included >= share_turn_limit()", "included >= share_turn_limit() - 1"),
    "skip_complete": ("if !vec_get::<bool>(completed, i)", "if vec_get::<bool>(completed, i)"),
    "reject_exact_image_limit": ("byte_len > share_image_bytes()", "byte_len >= share_image_bytes()"),
    "ignore_raw_total": (" || raw_size + raw_grow > share_total_bytes()", ""),
    "spot_precedes_foreign": ("if foreign { return 3; }", "if foreign && has_spot { return 3; }"),
    "key_without_path": ("key = string_push_str(move key, path);", ""),
    "drop_report_separator": ("append_report(move out, u, head_u, len(v) > 0)", "append_report(move out, u, head_u, false)"),
}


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
                    .replace("@HAND@", str(HERE / "hand/sharecopy.rs")))
    exe = out / "runner"
    flags = ["--cfg", "hand_only"] if hand_only else ["--cfg", "llvm"] if link else []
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
        link = llvm_lto.bench_link_args(env.get("CLANG", "clang"), artifact, REPO / "pruvc/runtime.c")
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
            if value != case.get("normalized", case["expected"]):
                diffs.append((lane, case, value))
            elif "known" in case:
                reason = case["known"]
                known[reason] = known.get(reason, 0) + 1
        if len(lanes) == 2 and lanes[0] != lanes[1]:
            diffs.append(("lane mismatch", case, row))
    return diffs, known


def bench(exe, backend, rounds, env):
    for cell in CELLS:
        samples = {"hand": [], "pruv": []}
        checksums = set()
        for i in range(rounds):
            for lane in ("hand", "pruv") if i % 2 == 0 else ("pruv", "hand"):
                ns, checksum = run([exe, "bench", lane, cell], env).stdout.split()
                samples[lane].append(float(ns))
                checksums.add(checksum)
        if len(checksums) != 1:
            raise RuntimeError(f"checksum mismatch for {cell}: {checksums}")
        hand, pruv = samples["hand"], samples["pruv"]
        ratio = statistics.median(p / h for h, p in zip(hand, pruv))
        print(f"smoke, PC Linux rs/{backend} {cell} hand {statistics.median(hand):.1f} ns "
              f"pruv {statistics.median(pruv):.1f} ns ratio {ratio:.3f}", flush=True)


def structure():
    def shapes(path, allocations, pushes):
        source = re.sub(r"(?m)^ *//.*$|^\s*(?:requires|ensures|invariant|decreases)\b.*$", "", path.read_text())
        sections = re.split(r"^(?:pub )?fn (\w+)\(", source, flags=re.M)[1:]
        patterns = (r"\bwhile\b", r"\bif\b", r"\belse\b", r"\bmatch\b", *allocations, *pushes)
        operations = re.compile("|".join(f"({pattern})" for pattern in patterns))
        return [(name, tuple(match.lastindex for match in operations.finditer(section)))
                for name, section in zip(sections[::2], sections[1::2])]

    hand = shapes(HERE / "hand/sharecopy.rs",
                  (r"Vec::new\(", r"HashSet::new\(", r"String::with_capacity\("),
                  (r"\.push\((?!'\\0')", r"\.insert\(", r"\.push_str\(", r"\.push\('\\0'\)", r"\.to_owned\("))
    pruv = shapes(HERE / "root.pruv",
                  (r"vec_new::", r"set_new::", r"string_with_capacity\("),
                  (r"vec_push::", r"set_insert::", r"string_push_str\(", r"string_push_char\(", r"string_from\("))
    # The callee was copied verbatim from bench/l3/diagredact as of Pruv 396c5c76 (LMAP-AZ form, Lair 5a1b2e62);
    # diagredact moved to dc75b4738 in LMAP-AAB. Its original port had its own shape check.
    first = "share_turn_limit"
    hand = hand[next(i for i, item in enumerate(hand) if item[0] == first):]
    pruv = pruv[next(i for i, item in enumerate(pruv) if item[0] == first):]
    for a, b in zip(hand, pruv):
        if a != b:
            print(f"shape mismatch: {a} != {b}")
    diffs = abs(len(hand) - len(pruv)) + sum(a != b for a, b in zip(hand, pruv))
    # (byte length, sha256) of the copied prefix of each file
    for path, size, digest in (
        ("hand/sharecopy.rs", 19171, "8831eb91747addda09f33e3812d2a710ed2f076dbb75eed13255183f67d9f2f1"),
        ("root.pruv", 26176, "bc921ee0c004400be2abd97ed4ff5e10ddf458190c39348f46dd76744c2fd2aa"),
    ):
        if hashlib.sha256((HERE / path).read_bytes()[:size]).hexdigest() != digest:
            print(f"copied callee differs: {path}")
            diffs += 1
    print(f"structure diff vs hand: {diffs} ({len(hand)} hand functions, {len(pruv)} Pruv functions)", flush=True)
    return bool(diffs)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--lair-copy", type=Path)
    parser.add_argument("--seed", type=int, default=1)
    parser.add_argument("--random", type=int, default=360)
    parser.add_argument("--backend", choices=("rust", "llvm"), action="append")
    parser.add_argument("--bench", type=int, default=0, metavar="ROUNDS")
    parser.add_argument("--only", choices=("cases", "mutants", "perf", "structure"))
    parser.add_argument("--hand-only", action="store_true")
    args = parser.parse_args()
    if min(args.random, args.bench) < 0 or (args.hand_only and (args.only or args.bench)):
        parser.error("use nonnegative counts and run performance or mutants with both lanes")
    if args.only == "perf" and not args.bench:
        args.bench = 3
    if args.bench and args.only in (None, "perf") and os.uname().sysname != "Linux":
        parser.error("performance smoke runs through linuxrun.sh on the PC")

    failed = structure()
    if args.only == "structure":
        return int(failed)

    if not args.lair_copy:
        parser.error("--lair-copy is required except for --only structure")

    with tempfile.TemporaryDirectory(prefix=".sharecopy-", dir=HERE) as temp:
        work = Path(temp)
        env = dict(os.environ, TMPDIR=str(work))
        copy = args.lair_copy.resolve()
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
            compiler = REPO / "pruvc-rs/target/release/pruvc"
        if not compiler.is_file():
            parser.error("set PRUVC_RS to an existing release compiler or run through linuxrun.sh")

        runtime = work / "runtime.o"
        backends = tuple(dict.fromkeys(args.backend or ("rust", "llvm")))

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
            print(f"rs/{backend}: {len(cases)} cases, {len(differences)} unexplained diffs, {known}",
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
            if args.bench and args.only in (None, "perf") and not differences:
                bench(exe, backend, args.bench, env)
        return int(failed)


if __name__ == "__main__":
    raise SystemExit(main())
