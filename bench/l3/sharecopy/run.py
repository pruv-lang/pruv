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
LAIR_COMMIT = "fc7754176"
LAIR_FILES = ("src/shared/share-format.ts", "src/backend/share-build.ts", "src/backend/diagnostics.ts")
CELLS = ("pick_turns-L", "report_text-M", "report_text-L", "share_link", "file_gate")
MUTANTS = {
    "keep_trailing_slash": ("base[end - 1] == 47", "base[end - 1] == 92"),
    "jpeg_as_png": ('string_eq(ext, "jpeg") { return Some(ImageMime::Jpeg);',
                    'string_eq(ext, "jpeg") { return Some(ImageMime::Png);'),
    "early_turn_limit": ("included >= share_turn_limit()", "included >= share_turn_limit() - 1"),
    "skip_complete": ("if !turn.completed", "if turn.completed"),
    "reject_exact_image_limit": ("byte_len > share_image_bytes()", "byte_len >= share_image_bytes()"),
    "ignore_raw_total": (" || raw_size + raw_grow > share_total_bytes()", ""),
    "spot_precedes_foreign": ("if foreign { return Gate::Foreign; }",
                              "if foreign && has_spot { return Gate::Foreign; }"),
    "key_without_path": ("key = string_push_str(move key, path);", ""),
    "drop_report_separator": ("append_report(move out, u, head_u, len(v) > 0)",
                               "append_report(move out, u, head_u, false)"),
    "cookie_pass_omitted": ("replace_all(text, Rule::Cookie, home, inout c)", "string_from(text)"),
    "masked_text_without_count": ("scanned.redactions = add_counts(scanned.redactions, extra);",
                                   "scanned.redactions = extra;"),
}


def tool(name):
    return shutil.which(name) or Path.home() / ".cargo/bin" / name


def run(command, env, payload=None, check=True):
    result = subprocess.run(list(map(str, command)), cwd=env["TMPDIR"], env=env, input=payload,
                            capture_output=True, text=True, timeout=900)
    if check and result.returncode:
        raise RuntimeError(result.stdout + result.stderr)
    return result


def make_harness(out, binding, env, link=(), hand_only=False, memory=False):
    main = out / "main.rs"
    source = (HERE / "harness.rs").read_text()
    main.write_text(source.replace("@SOL@", str(binding))
                    .replace("@HAND@", str(HERE / "hand/sharecopy.rs")))
    exe = out / ("memory" if memory else "runner")
    flags = ["--cfg", "hand_only"] if hand_only else ["--cfg", "llvm"] if link else []
    if memory:
        flags += ["--cfg", "alloc_stats"]
    run([tool("rustc"), "--edition=2021", "-O", main, "-o", exe, *flags, *link], env)
    return exe


def build(compiler, backend, source, out, env, memory=False):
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
            and message.get("code") not in ("verify_unknown", "verify_resource_limit", "verify_timeout") for message in messages
        )
        return None, diagnostic, proof_failed
    link = []
    if llvm:
        link = llvm_lto.bench_link_args(env.get("CLANG", "clang"), artifact, REPO / "pruvc/runtime.c")
    if memory:
        make_harness(out, binding, env, link, memory=True)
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


def memory(exe, lane, cell, env):
    with subprocess.Popen([exe, "mem", lane, cell], cwd=env["TMPDIR"], env=env,
                          stdout=subprocess.PIPE, text=True) as process:
        output = process.stdout.read()
        _, status, usage = os.wait4(process.pid, 0)
        process.returncode = os.waitstatus_to_exitcode(status)
        if process.returncode:
            raise RuntimeError(f"memory runner failed for {lane} {cell}: {process.returncode}")
    allocations, peak, checksum = map(int, output.split())
    rss = usage.ru_maxrss // 1024 if _sys.platform == "darwin" else usage.ru_maxrss
    return (allocations, peak, rss), checksum


def bench(exe, backend, rounds, env):
    machine = os.uname()
    print(f"smoke machine {machine.sysname}/{machine.machine} {machine.nodename}, K={rounds}, "
          f"load {os.getloadavg()}", flush=True)
    for cell in CELLS:
        samples = {"hand": [], "pruv": []}
        checksums, memory_checksums = set(), set()
        for i in range(rounds):
            for lane in ("hand", "pruv") if i % 2 == 0 else ("pruv", "hand"):
                ns, checksum = run([exe, "bench", lane, cell], env).stdout.split()
                checksums.add(checksum)
                usage, memory_checksum = memory(exe.with_name("memory"), lane, cell, env)
                memory_checksums.add(memory_checksum)
                samples[lane].append((float(ns), *usage))
        if len(checksums) != 1 or len(memory_checksums) != 1:
            raise RuntimeError(f"checksum mismatch for {cell}: {checksums}, {memory_checksums}")
        for metric, hand, pruv in zip(("ns", "allocs", "peak_bytes", "rss_kib"),
                                      zip(*samples["hand"]), zip(*samples["pruv"])):
            h, p = statistics.median(hand), statistics.median(pruv)
            ratio = f"{p / h:.3f}" if h else "0/0" if not p else "inf"
            print(f"smoke rs/{backend} {cell} {metric} hand {h:.2f} pruv {p:.2f} ratio {ratio}", flush=True)


def structure():
    def shapes(path, allocations, pushes, pruv=False):
        source = re.sub(r"(?m)^ *//.*$|^\s*(?:requires|ensures|invariant|decreases)\b.*$", "", path.read_text())
        sections = re.split(r"^(?:pub )?fn (\w+)\(", source, flags=re.M)[1:]
        patterns = (r"\bwhile\b", r"\bif\b", r"\belse\b", r"\bmatch\b", *allocations, *pushes)
        operations = re.compile("|".join(f"({pattern})" for pattern in patterns))
        result = []
        for name, section in zip(sections[::2], sections[1::2]):
            # Normalize the two forms in the pinned diagnostic prefix. Early-return tails
            # and an else after a value if express the same branch; retain else in the share suffix.
            if name == "space_len" and pruv:
                section = re.sub(r"if !three \{\s*return 0;\s*\}", "", section)
            if name == "replace_all" and not pruv:
                section = section.replace("let Some(hit) = match_at", "match match_at")
            if name in DIAGNOSTIC_FUNCTIONS:
                section = re.sub(r"\belse\b", "", section)
            result.append((name, tuple(match.lastindex for match in operations.finditer(section))))
        return result

    DIAGNOSTIC_FUNCTIONS = {
        name for name in re.findall(r"^(?:pub )?fn (\w+)", (HERE / "root.pruv").read_text()
                                    .split("// Share draft pieces", 1)[0], re.M)
    }
    hand = shapes(HERE / "hand/sharecopy.rs",
                  (r"Vec::new\(", r"HashSet::new\(", r"String::with_capacity\("),
                  (r"\.push\((?!'\\0')", r"\.insert\(", r"\.push_str\(", r"\.push\('\\0'\)", r"\.(?:to_string|to_owned)\("))
    pruv = shapes(HERE / "root.pruv",
                  (r"vec_new::", r"set_new::", r"string_with_capacity\("),
                  (r"vec_push::", r"set_insert::", r"string_push_str\(", r"string_push_char\(", r"string_from\("), pruv=True)
    def types(path):
        source = path.read_text()
        return [
            (kind, name, tuple(re.sub(r"^pub ", "", field.strip()) for field in body.split(",") if field.strip()))
            for kind, name, body in re.findall(r"(?:pub )?(struct|enum) (\w+) \{([^{}]*)\}", source)
        ]

    hand_types, pruv_types = types(HERE / "hand/sharecopy.rs"), types(HERE / "root.pruv")
    if hand_types != pruv_types:
        print(f"types differ: {hand_types} != {pruv_types}")
    for a, b in zip(hand, pruv):
        if a != b:
            print(f"shape mismatch: {a} != {b}")
    diffs = (hand_types != pruv_types) + abs(len(hand) - len(pruv)) + sum(a != b for a, b in zip(hand, pruv))
    # Prefix digests of the unchanged diagredact pair from Pruv f0d1bbed.
    for path, size, digest in (
        ("hand/sharecopy.rs", 21121, "0665dd59fd6f1ee947d617113c6f91908af81b0a165159c70f7762f8402cb51b"),
        ("root.pruv", 31074, "f84c2b088a68cd4523b1f73d1eab1e8603de78ecc04cbfeb8eaba36bc80b20e7"),
    ):
        if hashlib.sha256((HERE / path).read_bytes()[:size]).hexdigest() != digest:
            print(f"copied callee differs: {path}")
            diffs += 1
    print(f"structure diff vs hand: {diffs} ({len(hand)} hand functions, {len(pruv)} Pruv functions, {len(hand_types)} types)", flush=True)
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
        args.bench = 5
    if 0 < args.bench < 5:
        parser.error("use at least five alternating repetitions for smoke")

    failed = structure()
    if args.only == "structure":
        return int(failed)

    with tempfile.TemporaryDirectory(prefix=".sharecopy-", dir=HERE) as temp:
        work = Path(temp)
        env = dict(os.environ, TMPDIR=str(work))
        copy = args.lair_copy.resolve() if args.lair_copy else work / "lair"
        if not args.lair_copy:
            lair = Path(env.get("LAIR_REPO", Path.home() / "Projects/lair")).expanduser()
            for name in LAIR_FILES:
                target = copy / name
                target.parent.mkdir(parents=True, exist_ok=True)
                target.write_bytes(subprocess.check_output(["git", "-C", lair, "show", f"{LAIR_COMMIT}:{name}"]))
        judged = json.loads(run(["node", HERE / "judge.mjs", copy, args.seed, args.random], env).stdout)
        cases = judged["cases"]
        print(f"oracle: {judged['historical']} historical cases + {len(cases) - judged['historical']} fixed", flush=True)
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

        backends = tuple(dict.fromkeys(args.backend or ("rust", "llvm")))

        source = (HERE / "root.pruv").read_text()
        for backend in backends:
            exe, diagnostic, _ = build(compiler, backend, source, work / backend, env, memory=bool(args.bench))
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
                                                 work / f"{backend}-{name}", env)
                    changed = bool(mutant and any(diff[0] == "pruv" for diff in compare(mutant, cases, env)[0]))
                    killed += bool(proof or changed)
                    status = "proof" if proof else "oracle" if changed else "survived" if mutant else "blocked"
                    print(f"rs/{backend} {name}: {status}", flush=True)
                    if status == "blocked":
                        print(error)
                print(f"rs/{backend}: {killed}/{len(MUTANTS)} mutants killed", flush=True)
                failed |= killed != len(MUTANTS)
            if args.bench and args.only in (None, "perf") and not failed:
                bench(exe, backend, args.bench, env)
        return int(failed)


if __name__ == "__main__":
    raise SystemExit(main())
