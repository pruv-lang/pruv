"""Check LMAP-PJ structure, run pinned Lair cases, mutations, and timing smoke."""
import argparse
import importlib.util
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys
import tempfile

sys.dont_write_bytecode = True
HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
HAND = HERE / "hand/chatfolder.rs"
PRUV = HERE / "root.pruv"
FILES = ("README.md", "hand/chatfolder.rs", "root.pruv", "pruv.json", "harness.rs",
         "judge.mjs", "run.py")
MUTANTS = (
    ("reverse timestamps", "return by_created == std::cmp::Ordering::Less;", "return by_created == std::cmp::Ordering::Greater;",
     "return by_created < 0;", "return by_created > 0;"),
    ("reverse ids", "return by_id == std::cmp::Ordering::Less;", "return by_id == std::cmp::Ordering::Greater;",
     "return by_id < 0;", "return by_id > 0;"),
    ("reverse ties", "return a < b;", "return a > b;", "return a < b;", "return a > b;"),
    ("miss first folder", "if paths[at] == project_path {", "if at > 0 && paths[at] == project_path {",
     "if string_eq(", "if at > 0 && string_eq("),
    ("reject folder zero", "folder_idx[project as usize] >= 0", "folder_idx[project as usize] > 0",
     "vec_get::<i64>(folder_idx, project) >= 0", "vec_get::<i64>(folder_idx, project) > 0"),
    ("ignore history", " && any_within[project as usize] == 1", "",
     " && vec_get::<i64>(any_within, project) == 1", ""),
)


def run(command):
    result = subprocess.run(list(map(str, command)), capture_output=True, text=True, timeout=600)
    if result.returncode:
        raise RuntimeError(f"{command}: exit {result.returncode}\n{result.stdout}{result.stderr}")
    return result.stdout


def structure():
    for name in FILES:
        assert (HERE / name).stat().st_size > 0, name
    manifest = json.loads((HERE / "pruv.json").read_text())
    assert manifest == {"name": "chatfolder", "version": "0.1.0", "root": "root.pruv", "dependencies": {}}
    pruv = PRUV.read_text()
    hand = HAND.read_text()
    entries = re.findall(r"^pub fn (\w+)", pruv, re.M)
    assert entries == re.findall(r"^pub fn (\w+)", hand, re.M) == [
        "candidate_order", "folder_pick", "candidate_flags"]
    assert all("ensures " in fn for fn in pruv.split("pub fn ")[1:])
    pruv = re.sub(r"^\s*(?:requires|ensures|invariant|decreases) .*$", "", pruv, flags=re.M)
    pruv = pruv.replace(" ! alloc", "").replace("return move out;", "return out;")
    pruv = re.sub(r"let (mut )?(\w+): (?:Vec<i64>|usize|i64) =", r"let \1\2 =", pruv)
    pruv = re.sub(r"usize\(len\((\w+)\)\)", r"\1.len()", pruv)
    pruv = pruv.replace("len(folder_idx)", "folder_idx.len() as i64")
    pruv = pruv.replace("vec_new::<i64>();\n    vec_reserve::<i64>(inout out, i64(n));", "Vec::with_capacity(n);")
    pruv = pruv.replace("vec_new::<i64>()", "Vec::new()")
    pruv = re.sub(r"out = vec_push::<i64>\(move out, (i64\(at\)|project)\)", r"out.push(\1)", pruv)
    pruv = re.sub(r"let old_(?:at|best) = replace\(inout out\[(\w+)\], (\w+)\)", r"out[\1 as usize] = \2", pruv)
    pruv = re.sub(r"vec_get::<i64>\((\w+), i64\((\w+)\)\)", r"\1[\2]", pruv)
    pruv = re.sub(r"vec_get::<i64>\((\w+), (project|best_index|at_index)\)", r"\1[\2 as usize]", pruv)
    pruv = pruv.replace("i64(at)", "at as i64").replace("i64(best)", "best as i64").replace("let mut at = 0;", "let mut at = 0usize;")
    pruv = re.sub(r"str_cmp\(vec_get::<String>\((\w+), a\), vec_get::<String>\(\1, b\)\)",
                  r"\1[a as usize].as_bytes().cmp(\1[b as usize].as_bytes())", pruv)
    pruv = pruv.replace(" != 0 {", " != std::cmp::Ordering::Equal {")
    pruv = re.sub(r"(return by_(?:created|id)) < 0;", r"\1 == std::cmp::Ordering::Less;", pruv)
    pruv = pruv.replace("string_eq(vec_get::<String>(paths, at as i64), project_path)", "paths[at] == project_path")
    pruv = pruv.replace(": Vec<String>", ": &[String]").replace(": Vec<i64>", ": &[i64]").replace(": str)", ": &str)")
    tokenize = lambda code: re.findall(r"\w+|[^\w\s]", code)
    left, right = tokenize(pruv), tokenize(hand)
    if left != right:
        from difflib import unified_diff
        raise RuntimeError("Pruv and hand function shapes differ\n" + "\n".join(unified_diff(left, right)))
    print(f"structure: {len(FILES)} files, {len(entries)} matching entries, 0 differences", flush=True)


def harness(hand=HAND):
    return (HERE / "harness.rs").read_text().replace(
        '"hand/chatfolder.rs"', json.dumps(str(hand), ensure_ascii=False)
    )


def compare(exe, judge, wire, work, label, lanes):
    outputs = []
    for lane in lanes:
        output = work / f"{lane}.txt"
        output.write_text(run([exe, lane, wire]))
        outputs.append(output)
    reports = json.loads(run([*judge, "compare", wire, *outputs]))
    for lane, report in zip(lanes, reports):
        print(f"{label}/{lane}: {report['count']} cases, {report['differences']} unexplained", flush=True)
        for example in report["examples"]:
            print(json.dumps(example))
    return any(report["differences"] for report in reports)


def rustc():
    return os.getenv("RUSTC") or shutil.which("rustc") or Path.home() / ".cargo/bin/rustc"


def hand_build(work, source):
    main = work / "main.rs"
    main.write_text(harness(source))
    exe = work / "runner"
    run([rustc(), "--edition", "2021", "-O", "--cfg", "hand_only", main, "-o", exe])
    return exe


def build(work, source, backend):
    compiler = (os.getenv("PRUVC_RS") or shutil.which("pruvc-rs") or shutil.which("pruvc")
                or ROOT / "pruvc-rs/target/release/pruvc")
    if not Path(compiler).is_file():
        raise RuntimeError("pruvc-rs binary not found. Build it or set PRUVC_RS.")

    def load(name, path):
        spec = importlib.util.spec_from_file_location(name, path)
        module = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(module)
        return module

    g2 = load("chatfolder_g2", ROOT / "bench/g2/run.py")
    g2.COMPILERS = {"rs": [str(Path(compiler).resolve())]}
    g2.RUSTC = str(rustc())
    common = load("chatfolder_common", HERE.parent / "supervisor/common.py")
    def run_host(command):
        return run(command + (["--cfg", "llvm"] if backend == "llvm" else []))

    return common.build(g2, run_host, "rs", backend, source, work, harness(), "chatfolder",
                        ["--manifest", str(source.with_name("pruv.json"))])


def mutate(work, judge, wire, hand_only):
    original = (HAND if hand_only else PRUV).read_text()
    killed = 0
    for index, mutant in enumerate(MUTANTS):
        name = mutant[0]
        before, after = mutant[1:3] if hand_only else mutant[3:5]
        assert original.count(before) == 1, name
        directory = work / f"{'hand' if hand_only else 'pruv'}-mutant-{index}"
        directory.mkdir()
        source = directory / ("chatfolder.rs" if hand_only else "root.pruv")
        source.write_text(original.replace(before, after, 1))
        try:
            if hand_only:
                exe = hand_build(directory, source)
            else:
                shutil.copyfile(HERE / "pruv.json", directory / "pruv.json")
                exe = build(directory, source, "rust")
        except RuntimeError as error:
            if not hand_only and "'stage': 'verify'" in str(error) and "timeout" not in str(error).lower():
                print(f"mutant {name}: killed by verifier", flush=True)
                killed += 1
                continue
            raise
        mismatch = compare(exe, judge, wire, directory, f"mutant {name}", ("hand" if hand_only else "pruv",))
        killed += int(mismatch)
    print(f"{'hand' if hand_only else 'Pruv'} mutants: {killed}/{len(MUTANTS)} killed", flush=True)
    return killed == len(MUTANTS)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--lair-copy", type=Path, default=ROOT / ".lmap/lair-509849fc")
    parser.add_argument("--only", choices=("structure", "oracle", "cases", "mutants", "perf"))
    parser.add_argument("--hand-only", action="store_true")
    parser.add_argument("--rounds", type=int, default=3)
    args = parser.parse_args()
    if args.rounds < 1 or (args.hand_only and args.only not in ("cases", "mutants")):
        parser.error("positive rounds required; --hand-only requires --only cases or mutants")

    structure()
    if args.only == "structure":
        return 0
    with tempfile.TemporaryDirectory(prefix=".run-", dir=HERE) as temp:
        work = Path(temp)
        os.environ["TMPDIR"] = temp
        wire = work / "cases.txt"
        judge = [os.getenv("NODE", "node"), HERE / "judge.mjs", args.lair_copy]
        if args.only != "perf":
            print(run([*judge, "prepare", wire]), end="", flush=True)
        if args.only == "oracle":
            return 0
        if args.hand_only:
            exe = hand_build(work, HAND)
            failed = compare(exe, judge, wire, work, "baseline", ("hand",))
            if args.only == "mutants" and not failed:
                failed = not mutate(work, judge, wire, hand_only=True)
            return int(failed)

        failed = False
        if args.only in (None, "mutants"):
            baseline = hand_build(work, HAND)
            if compare(baseline, judge, wire, work, "baseline", ("hand",)):
                return 1
            failed |= not mutate(work, judge, wire, hand_only=True)
        rust_clean = False
        smoke_lanes = []
        for backend in (("rust",) if args.only == "mutants" else ("rust", "llvm")):
            directory = work / backend
            label = f"rs/{backend}"
            try:
                exe = build(directory, PRUV, backend)
                if args.only != "perf":
                    clean = not compare(exe, judge, wire, directory, label, ("hand", "pruv"))
                    failed |= not clean
                    if backend == "rust":
                        rust_clean = clean
                if args.only == "perf" or (args.only is None and clean):
                    smoke_lanes.append((label, exe))
            except (RuntimeError, OSError, subprocess.SubprocessError) as error:
                print(f"{label}: {error}", file=sys.stderr, flush=True)
                failed = True
        if args.only in (None, "mutants"):
            if rust_clean:
                failed |= not mutate(work, judge, wire, hand_only=False)
            else:
                print("Pruv mutants: blocked by rs/rust baseline", file=sys.stderr, flush=True)
                failed = True
        for label, exe in smoke_lanes:
            print(label, flush=True)
            print(run([exe, "perf", args.rounds]), end="", flush=True)
        if args.only in (None, "perf") and not smoke_lanes:
            print("smoke: blocked by backend build or case gate", file=sys.stderr, flush=True)
        return int(failed)


if __name__ == "__main__":
    try:
        sys.exit(main())
    except (AssertionError, RuntimeError, OSError, subprocess.SubprocessError) as error:
        sys.exit(str(error))
