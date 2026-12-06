"""LMAP-PH structure, pinned Lair comparisons, mutants and timing smoke."""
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
FILES = ("README.md", "hand/buildinfo.rs", "root.pruv", "pruv.json", "harness.rs",
         "judge.mjs", "run.py", "NOTES_DRAFT.md")
ENTRIES = ("root_verdict", "build_verdict", "install_split", "current_target")
MUTANTS = {
    "ignore app name": ('if string_eq(dist_name, "dist") && string_eq(app_name, "app")',
                        'if string_eq(dist_name, "dist")'),
    "allow release zero": ("if flags == 2 && release >= 1", "if flags == 2 && release >= 0"),
    "reject store zero": ("release >= 1 && store >= 0 { return 1;", "release >= 1 && store >= 1 { return 1;"),
    "accept bad field flags": ("if flags == 2 && release", "if flags >= 1 && release"),
    "wrong versions initial": ("return hi - lo == 8 && s[lo] == 118", "return hi - lo == 8 && s[lo] == 86"),
    "keep install separator": ("return i64(versions_start - 1);", "return i64(versions_start);"),
    "lose double slash": ("versions_start <= 2 && root[0]", "versions_start <= 1 && root[0]"),
    "allow third target component": ("if second == second_end || tail != len(target)", "if second == second_end"),
    "return end of second component": ("return i64(second);", "return i64(second_end);"),
    "reject prefixed target": ("let first: usize = forward(target, 0, true);", "let first: usize = 0;"),
}


def run(command):
    result = subprocess.run(list(map(str, command)), capture_output=True, text=True, timeout=600)
    if result.returncode:
        raise RuntimeError(f"{command}: exit {result.returncode}\n{result.stdout}\n{result.stderr}")
    return result.stdout


def structure():
    for name in FILES:
        assert (HERE / name).stat().st_size > 0, name
    manifest = json.loads((HERE / "pruv.json").read_text())
    assert manifest["root"] == "root.pruv"
    source = (HERE / manifest["root"]).read_text()
    assert tuple(re.findall(r"^pub fn (\w+)", source, re.M)) == ENTRIES
    assert source.count("ensures ") >= len(ENTRIES)
    for name, (before, _) in MUTANTS.items():
        assert source.count(before) == 1, name
    print(f"structure: {len(FILES)} files, {len(ENTRIES)} entries, {len(MUTANTS)} mutation anchors", flush=True)


def harness():
    return (HERE / "harness.rs").read_text().replace(
        '"hand/buildinfo.rs"', json.dumps(str(HERE / "hand/buildinfo.rs"), ensure_ascii=False)
    )


def compare(exe, judge, wire, work, label, lanes):
    outputs = []
    for lane in lanes:
        output = work / f"{lane}.txt"
        output.write_text(run([exe, lane, wire]))
        outputs.append(output)
    reports = json.loads(run([*judge, "compare", wire, *outputs]))
    for lane, report in zip(lanes, reports):
        print(f"{label}/{lane}: {report['differences']} differences", flush=True)
        for example in report["examples"]:
            print(json.dumps(example, ensure_ascii=False))
    return [report["differences"] for report in reports]


def build(work, source, backend):
    compiler = os.getenv("PRUVC_RS") or shutil.which("pruvc") or ROOT / "pruvc-rs/target/release/pruvc"
    if not Path(compiler).is_file():
        raise RuntimeError("pruvc-rs binary not found. Build it or set PRUVC_RS.")
    spec = importlib.util.spec_from_file_location("buildinfo_g2", ROOT / "bench/g2/run.py")
    g2 = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(g2)
    g2.COMPILERS = {"rs": [str(Path(compiler).resolve())]}
    g2.RUSTC = os.getenv("RUSTC", g2.RUSTC)
    spec = importlib.util.spec_from_file_location("buildinfo_common", HERE.parent / "supervisor/common.py")
    common = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(common)
    return common.build(g2, run, "rs", backend, source, work, harness(), "buildinfo",
                        ["--manifest", str(source.with_name("pruv.json"))])


def mutate(work, judge, wire):
    original = (HERE / "root.pruv").read_text()
    killed = 0
    for index, (name, (before, after)) in enumerate(MUTANTS.items()):
        directory = work / f"mutant-{index}"
        directory.mkdir()
        source = directory / "root.pruv"
        source.write_text(original.replace(before, after, 1))
        shutil.copyfile(HERE / "pruv.json", directory / "pruv.json")
        try:
            exe = build(directory, source, "rust")
        except RuntimeError as error:
            if "'stage': 'verify'" in str(error) and "timeout" not in str(error).lower():
                print(f"mutant {name}: killed by verifier", flush=True)
                killed += 1
                continue
            raise
        (differences,) = compare(exe, judge, wire, directory, f"mutant {name}", ("pruv",))
        killed += int(differences > 0)
    print(f"mutants: {killed}/{len(MUTANTS)} killed", flush=True)
    return killed == len(MUTANTS)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--lair-copy", type=Path, default=ROOT / ".lmap/lair-509849fc")
    parser.add_argument("--only", choices=("structure", "cases", "mutants", "perf"))
    parser.add_argument("--hand-only", action="store_true")
    parser.add_argument("--rounds", type=int, default=3)
    args = parser.parse_args()
    if args.rounds < 1 or (args.hand_only and args.only != "cases"):
        parser.error("positive rounds required and --hand-only requires --only cases")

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
        if args.hand_only:
            main_rs = work / "main.rs"
            main_rs.write_text(harness())
            exe = work / "runner"
            rustc = os.getenv("RUSTC") or shutil.which("rustc") or Path.home() / ".cargo/bin/rustc"
            run([rustc, "--edition", "2021", "-O", "--cfg", "hand_only", main_rs, "-o", exe])
            return int(any(compare(exe, judge, wire, work, "hand-only", ("hand",))))

        failed = False
        rust_clean = False
        for backend in (("rust",) if args.only == "mutants" else ("rust", "llvm")):
            directory = work / backend
            label = f"rs/{backend}"
            try:
                exe = build(directory, HERE / "root.pruv", backend)
                if args.only != "perf":
                    clean = not any(compare(exe, judge, wire, directory, label, ("hand", "pruv")))
                    failed |= not clean
                    if backend == "rust":
                        rust_clean = clean
                if args.only in (None, "perf"):
                    print(label, flush=True)
                    print(run([exe, "perf", args.rounds]), end="", flush=True)
            except (RuntimeError, OSError, subprocess.SubprocessError) as error:
                print(f"{label}: {error}", file=sys.stderr, flush=True)
                failed = True
        if args.only in (None, "mutants"):
            if rust_clean:
                failed |= not mutate(work, judge, wire)
            else:
                print("mutants: blocked by rs/rust baseline", file=sys.stderr)
                failed = True
        return int(failed)


if __name__ == "__main__":
    try:
        sys.exit(main())
    except (AssertionError, RuntimeError, OSError, subprocess.SubprocessError) as error:
        sys.exit(str(error))
