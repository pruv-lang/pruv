#!/usr/bin/env python3
"""Compare the Git -z parsers with the pinned Lair oracle."""
import argparse
from collections import Counter
import json
import os
from pathlib import Path
import re
import shutil
import statistics
import subprocess
import sys
import tempfile
import os as _os, sys as _sys
_sys.path.insert(0, _os.path.join(_os.path.dirname(_os.path.abspath(__file__)), '..', '..', '..', 'tests'))
import llvm_lto  # noqa: E402

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
LAIR_COMMIT = "8bd72631"
LAIR_FILE = "src/backend/checkpoints.ts"
LOCAL_COMPILER = Path.home() / "Projects/pruv/pruvc-rs/target/release/pruvc"
CELLS = ("names-L", "status_pairs-M", "status_pairs-L", "numstat-M", "tree-M", "tree-L")
MUTANTS = {
    "double_dot": ("if dot && b == 46", "if dot && b == 95"),
    "short_name": ("move out, string_from(subview(text, i64(start), i64(i)))",
                   "move out, string_from(subview(text, i64(i), i64(i)))"),
    "wrong_status_start": ("i64(status_start), i64(status_end)))", "i64(status_start), i64(status_start)))"),
    "repeat_keeps_wrong_count": ("slot.removed = row.removed;", "slot.removed = row.added;"),
    "link_as_exec": ("kind = EntryKind::Link;", "kind = EntryKind::Exec;"),
    "cap_none_overflow": ("None => {}\n                        }\n                        if is_char_boundary",
                          "None => { return Changes { changes: move changes, overflow: true }; }\n"
                          "                        }\n                        if is_char_boundary"),
    "map_first_value": ("if at < len(out) {\n                                match vec_at_mut::<NumstatEntry>",
                        "if at > len(out) {\n                                match vec_at_mut::<NumstatEntry>"),
}

def run(command, env, payload=None, check=True):
    result = subprocess.run(list(map(str, command)), cwd=env["TMPDIR"], env=env,
                            input=payload, capture_output=True, text=True, timeout=600)
    if check and result.returncode:
        raise RuntimeError(result.stdout + result.stderr)
    return result


def build(compiler, backend, source, out, runtime, env):
    out.mkdir()
    root = out / "root.pruv"
    root.write_text(source)
    manifest = out / "pruv.json"
    shutil.copyfile(HERE / "pruv.json", manifest)
    binding = out / "solution.rs"
    llvm = backend == "llvm"
    artifact = out / "solution.ll" if llvm else binding
    cmd = [compiler, root, "--manifest", manifest, "--backend", backend, "--emit",
           "ll" if llvm else "rs", "-o", artifact, "--proof-cache", out.parent / "proof",
           "--module-cache", out.parent / "modules"]
    if llvm:
        cmd += ["--rust-bindings", binding]
    result = run(cmd, env, check=False)
    if result.returncode:
        diagnostic = result.stdout + result.stderr
        errors = []
        for line in diagnostic.splitlines():
            try:
                errors.append(json.loads(line))
            except json.JSONDecodeError:
                pass
        proof = bool(errors) and all(isinstance(e, dict) and e.get("stage") == "verify"
                                    and e.get("code") not in ("verify_unknown", "verify_resource_limit", "verify_timeout") for e in errors)
        return None, diagnostic, proof
    link = []
    if llvm:
        obj = out / "generated.o"
        link = llvm_lto.bench_link_args(env["CLANG"], artifact, REPO / "pruvc/runtime.c")
    main = out / "main.rs"
    main.write_text((HERE / "harness.rs").read_text().replace("@SOL@", str(binding))
                    .replace("@HAND@", str(HERE / "hand/gitzparse.rs")))
    exe = out / "runner"
    run([env["RUSTC"], "--edition=2021", "-O", main, "-o", exe, *link], env)
    return exe, "", False


def compare(exe, cases, env):
    payload = "".join(case["input"] + "\n" for case in cases)
    output = run([exe], env, payload).stdout.splitlines()
    if len(output) != len(cases):
        raise RuntimeError(f"expected {len(cases)} results, got {len(output)}")
    diffs = []
    known = Counter()
    for case, row in zip(cases, output):
        hand, pruv = row.split("|")
        if hand != case["expected"]:
            diffs.append(("hand", case, hand))
        if pruv != case["expected"]:
            diffs.append(("pruv", case, pruv))
        if "known" in case:
            known[case["known"]] += 1
    return diffs, known


def structure():
    """root.pruv against the hand: every fn (pub and private) with its parameter names, in file order, and every type with
    its member names."""
    def shapes(file):
        src = re.sub(r'(?m)//[^\n"]*$', '', (HERE / file).read_text())
        fns = [(name, tuple(re.findall(r'(?:^|,)\s*(?:(?:mut|take|inout) )?(\w+)\s*:', params)))
               for name, params in re.findall(r'^(?:pub )?fn (\w+)(?:<[^>(]*>)?\(([^)]*)\)', src, re.M)]
        types = []
        for kind, name, body in re.findall(r'^(?:pub )?(enum|struct) (\w+)(?:<[^>]*>)?\s*\{([^}]*)}', src, re.M):
            members = (re.findall(r'(\w+)\s*:', body) if kind == 'struct'
                       else re.findall(r'(\w+)\s*(?:\([^)]*\))?\s*(?:,|$)', body.strip()))
            types.append((kind, name, tuple(members)))
        return fns, sorted(types)

    (hand_fns, hand_types), (fns, types) = shapes("hand/gitzparse.rs"), shapes("root.pruv")
    diffs = 0
    if hand_fns != fns:
        diffs += 1
        print("  fns differ: hand", hand_fns, "Pruv", fns)
    if hand_types != types:
        diffs += 1
        print("  types differ:", sorted(set(hand_types) ^ set(types)))
    print(f"structure: {len(hand_fns)} fns, {len(hand_types)} types, diff = {diffs}", flush=True)
    return bool(diffs)


def sample(exe, lane, cell, n, env):
    """One bench process: ns per call, allocations, peak heap bytes and max RSS in KB."""
    process = subprocess.Popen([str(exe), "bench", lane, cell, str(n)], cwd=env["TMPDIR"], env=env,
                               stdout=subprocess.PIPE, text=True)
    output = process.stdout.read()
    _, status, usage = os.wait4(process.pid, 0)
    process.returncode = status
    process.stdout.close()
    if status:
        raise RuntimeError(f"bench {lane} {cell}: status {status}")
    ns, allocs, peak = output.split()
    rss = usage.ru_maxrss // (1024 if sys.platform == "darwin" else 1)
    return float(ns), int(allocs), int(peak), rss


def perf(exe, backend, rounds, sizes, env):
    for cell in CELLS:
        samples = {"hand": [], "pruv": []}
        n = sizes[cell.endswith("-L")]
        for i in range(rounds):
            for lane in ("hand", "pruv") if i % 2 == 0 else ("pruv", "hand"):
                samples[lane].append(sample(exe, lane, cell, n, env))
        for at, metric in enumerate(("ns", "allocs", "peak_bytes", "max_rss_kb")):
            hand = [row[at] for row in samples["hand"]]
            pruv = [row[at] for row in samples["pruv"]]
            h, p = statistics.median(hand), statistics.median(pruv)
            if at == 0:
                ratio = statistics.median(b / a for a, b in zip(hand, pruv))
            else:
                ratio = p / h if h else (1.0 if not p else float("inf"))
            print(f"smoke {backend}/{cell} n={n} {metric}: {p:.0f}/{h:.0f} = {ratio:.4f}x", flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--lair-copy", type=Path)
    parser.add_argument("--backend", choices=("rust", "llvm"), action="append")
    parser.add_argument("--seed", type=int, default=1)
    parser.add_argument("--random", type=int, default=600)
    parser.add_argument("--rounds", type=int, default=3)
    parser.add_argument("--sizes", default="128,8192", metavar="M,L")
    parser.add_argument("--only", choices=("cases", "mutants", "structure", "perf"), default="cases")
    args = parser.parse_args()
    try:
        sizes = tuple(map(int, args.sizes.split(",")))
    except ValueError:
        parser.error("--sizes must be M,L with positive integers")
    if len(sizes) != 2 or min(sizes) < 1 or args.rounds < 1 or args.random < 0:
        parser.error("--sizes and --rounds must be positive, --random must be nonnegative")

    if args.only == "structure":
        return int(structure())

    repo_compiler = REPO / "pruvc-rs/target/release/pruvc"
    compiler = Path(os.environ.get("PRUVC_RS", repo_compiler if repo_compiler.is_file()
                                  else LOCAL_COMPILER)).expanduser().resolve()
    if not compiler.is_file():
        parser.error("set PRUVC_RS to an existing release compiler")
    backends = tuple(dict.fromkeys(args.backend or ["rust", "llvm"]))
    source = (HERE / "root.pruv").read_text()
    failed = False
    with tempfile.TemporaryDirectory(prefix=".gitzparse-", dir=HERE) as temp:
        work = Path(temp)
        env = dict(os.environ, TMPDIR=temp)
        env.setdefault("RUSTC", shutil.which("rustc") or str(Path.home() / ".cargo/bin/rustc"))
        env.setdefault("CLANG", shutil.which("clang") or "clang")
        cases = []
        if args.only != "perf":
            copy = args.lair_copy.resolve() if args.lair_copy else work / "lair"
            if not args.lair_copy:
                (copy / LAIR_FILE).parent.mkdir(parents=True)
                lair = Path(env.get("LAIR_REPO", "~/Projects/lair")).expanduser().resolve()
                original = run(["git", "-C", lair, "show", f"{LAIR_COMMIT}:{LAIR_FILE}"], env).stdout
                (copy / LAIR_FILE).write_text(original)
            cases = json.loads(run(["node", HERE / "judge.mjs", copy, args.seed, args.random], env).stdout)

        runtime = work / "runtime.o"

        for backend in backends:
            exe, diagnostic, _ = build(compiler, backend, source, work / backend, runtime, env)
            if not exe:
                print(f"rs/{backend}: {diagnostic}", flush=True)
                failed = True
                continue
            if args.only == "perf":
                perf(exe, backend, args.rounds, sizes, env)
                continue
            if args.only == "cases":
                differences, known = compare(exe, cases, env)
                failed |= bool(differences)
                fixed = sum("fixed" in case for case in cases)
                print(f"rs/{backend}: {len(cases)} hand and Pruv cases ({len(cases) - fixed} generated + {fixed} fixed), "
                      f"{len(differences)} unexplained diffs, {dict(known)}", flush=True)
                for diff in differences[:10]:
                    print(diff)
                continue
            killed = 0
            for name, (old, new) in MUTANTS.items():
                if source.count(old) != 1:
                    raise RuntimeError(f"expected a unique mutation site: {name}")
                mutant, error, proof = build(compiler, backend, source.replace(old, new),
                                             work / f"{backend}-{name}", runtime, env)
                oracle = bool(mutant and any(lane == "pruv" for lane, _, _ in compare(mutant, cases, env)[0]))
                killed += bool(proof or oracle)
                verdict = "proof" if proof else "oracle" if oracle else "survived" if mutant else "blocked"
                print(f"rs/{backend} {name}: {verdict}", flush=True)
                if verdict == "blocked":
                    print(error)
            print(f"rs/{backend}: {killed}/{len(MUTANTS)} mutants killed", flush=True)
            failed |= killed != len(MUTANTS)
    return int(failed)


if __name__ == "__main__":
    raise SystemExit(main())
