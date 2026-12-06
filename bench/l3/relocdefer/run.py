"""Compare relocdefer with pinned Lair, kill mutants, and optionally run smoke cells."""
import argparse
import itertools
import json
import os
from pathlib import Path
import random
import re
import shutil
import subprocess
import sys
import tempfile

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
ROOT = HERE / "root.pruv"
HAND = HERE / "hand/relocdefer.rs"
LAIR = Path("/Users/spica4345/Projects/lair")
COMMIT = "33d3e35c"
SOURCE = Path("src/backend/project-relocate/deferred.ts")
Q_MUTANTS = (
    ("ignore-session-hold", "if session_holds {", "if false {"),
    ("scan-first-only", "while i < n", "while i < n && i == 0"),
    ("inverted-project-match", "if project_ids[i] == entry_project {", "if project_ids[i] != entry_project {"),
    ("deny-free-project", "  return 0;\n}\n\npub fn take_verdict", "  return 2;\n}\n\npub fn take_verdict"),
    ("take-ignore-turn", "if !has_held || !turn_matches {", "if !has_held {"),
    ("take-ignore-proceed", "if !proceed {", "if false {"),
    ("missing-project-ok", "if !project_found {", "if false {"),
    ("allow-missing-expectation", "if !expect_present || !same_path {", "if expect_present && !same_path {"),
    ("swallow-target-error", "if !target_ok {", "if false {"),
    ("inside-error-on-rename", "if !is_rename && !inside_ok {", "if !inside_ok {"),
    ("block-empty-list", "if blocks_count > 0 {", "if blocks_count >= 0 {"),
    ("ignore-plan-id", "if !plan_id_equal {", "if false {"),
)


def command(args, *, data=None, check=True):
    result = subprocess.run(list(map(str, args)), input=data, capture_output=True, timeout=120)
    if check and result.returncode:
        raise RuntimeError(f"{args[0]} exited {result.returncode}\n"
                           + (result.stdout + result.stderr).decode(errors="replace"))
    return result


def fixtures(seed, count):
    def line(kind, values):
        return " ".join((kind, *map(str, values)))

    def reserve(pairs):
        return line("R", (f"{session}:{project}" for session, project in pairs))

    defaults = (1, 1, 1, 0, 1, 1, 0, 1)
    cases = [
        reserve([(0, 0)]),
        reserve([(0, 0), (0, 1), (1, 1), (1, 1), (2, 0), (2, 1), (2, -1)]),
        reserve([(0, -9223372036854775808), (1, 9223372036854775807),
                 (2, 9223372036854775807), (3, -9223372036854775808), (4, 0)]),
        reserve([(i, i) for i in range(200)] + [(200, 199), (200, 200)]),
    ]
    cases.extend(line("T", (*flags, *defaults, 0))
                 for flags in itertools.product(range(2), repeat=3))
    cases.extend(line("T", (1, 1, 1, *defaults, mode)) for mode in (1, 2))
    cases.extend(line("K", (1, 1, 1, *flags[:6], blocks, flags[6], 0))
                 for flags in itertools.product(range(2), repeat=7)
                 for blocks in (0, 1, 2))
    rng = random.Random(seed)
    for _ in range(count):
        kind = rng.choice(("R", "T", "K"))
        if kind == "R":
            cases.append(reserve((rng.randrange(8), rng.randrange(-8, 9))
                                 for _ in range(rng.randrange(1, 30))))
        else:
            take = (1, 1, 1) if kind == "K" else tuple(rng.randrange(2) for _ in range(3))
            script = defaults if rng.randrange(3) == 0 else (
                *(rng.randrange(2) for _ in range(6)), rng.randrange(9), rng.randrange(2))
            cases.append(line(kind, (*take, *script, rng.randrange(3))))
    return cases


def build(compiler, backend, source, directory):
    directory.mkdir(parents=True, exist_ok=True)
    generated = directory / "generated.rs"
    llvm = directory / "generated.ll"
    flags = (["--emit", "rs", "-o", generated] if backend == "rust" else
             ["--backend", "llvm", "--emit", "ll", "--rust-bindings", generated, "-o", llvm])
    command_result = command([compiler, source, "--manifest", source.with_name("pruv.json"), *flags],
                             check=False)
    if command_result.returncode:
        output = (command_result.stdout + command_result.stderr).decode(errors="replace")
        errors = [json.loads(line) for line in output.splitlines() if line.startswith("{")]
        if errors and all(error.get("stage") == "verify" for error in errors):
            return None, errors
        raise RuntimeError(output)

    link = []
    if backend == "llvm":
        clang = os.getenv("CLANG", "clang")
        for path, options in ((llvm, ["-Wno-override-module"]),
                              (REPO / "pruvc/runtime.c", ["-std=c11", "-DPRUV_RUST_ALLOCATOR"])):
            obj = directory / (path.stem + ".o")
            command([clang, "-O2", *options, "-c", path, "-o", obj])
            link.extend(["-C", f"link-arg={obj}"])
    harness = directory / "main.rs"
    harness.write_text((HERE / "harness.rs").read_text()
                       .replace("@SOL@", str(generated)).replace("@HAND@", str(HAND)))
    exe = directory / "runner"
    rustc = os.getenv("RUSTC") or shutil.which("rustc") or Path.home() / ".cargo/bin/rustc"
    command([rustc, "-O", "--edition", "2021", harness, "-o", exe, *link])
    return exe, None


def compare(exe, lane, cases, data, expected, *, mutation=False):
    result = command([exe, lane], data=data, check=not mutation)
    actual = result.stdout.decode().splitlines()
    if result.returncode and len(actual) >= len(cases):
        raise RuntimeError(f"runner failed after emitting all fixtures: {result.stderr.decode()}")
    differences = [(i, want, got) for i, (want, got) in enumerate(
        itertools.zip_longest(expected, actual)) if want != got]
    print(f"{lane}: {len(cases)} fixtures, {len(differences)} unexplained differences", flush=True)
    if differences and not mutation:
        for i, want, got in differences[:5]:
            label = cases[i] if i < len(cases) else "<extra output>"
            print(f"fixture {i}: {label}\n  TS: {want}\n  {lane}: {got}", file=sys.stderr)
    return not differences


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--lair-copy", type=Path, help="directory containing the pinned src tree")
    parser.add_argument("--seed", type=int, default=2026)
    parser.add_argument("--random", type=int, default=200)
    parser.add_argument("--perf", action="store_true")
    parser.add_argument("--rounds", type=int, default=3)
    args = parser.parse_args()
    if args.rounds < 1 or args.random < 0:
        parser.error("rounds must be positive and random must be nonnegative")

    original = ROOT.read_text()
    functions = r"^((?:pub )?)fn (\w+)"
    expected_names = [("pub ", name) for name in ("reserve_verdict", "take_verdict", "recheck_verdict")]
    if any(re.findall(functions, source, re.M) != expected_names
           for source in (original, HAND.read_text())):
        raise RuntimeError("hand or Pruv function order or visibility differs from the required entries")
    anchors = {before for _, before, _ in Q_MUTANTS}
    if len(anchors) != len(Q_MUTANTS):
        raise RuntimeError("mutants must use distinct anchors")
    for name, anchor, _ in Q_MUTANTS:
        if original.count(anchor) != 1:
            raise RuntimeError(f"ambiguous mutation anchor: {name}")

    local = REPO / "pruvc-rs/target/release/pruvc"
    installed = LAIR.parent / "pruv/pruvc-rs/target/release/pruvc"
    compiler = Path(os.getenv("PRUVC_RS") or (local if local.is_file() else installed)).resolve()
    cases = fixtures(args.seed, args.random)
    data = ("\n".join(cases) + "\n").encode()
    with tempfile.TemporaryDirectory(prefix=".gate-", dir=HERE) as tmp:
        work = Path(tmp)
        os.environ["TMPDIR"] = str(work)
        lair = args.lair_copy or HERE / "lair-copy"
        if args.lair_copy is None and not (lair / SOURCE).is_file():
            lair = work / "lair"
            dest = lair / SOURCE
            dest.parent.mkdir(parents=True)
            dest.write_bytes(command(["git", "-C", LAIR, "show", f"{COMMIT}:{SOURCE}"]).stdout)
        expected = command([os.getenv("NODE", "node"), HERE / "judge.mjs", lair.resolve()],
                           data=data).stdout.decode().splitlines()
        if len(expected) != len(cases):
            raise RuntimeError(f"TS judge produced {len(expected)} lines for {len(cases)} fixtures")
        print(f"TS oracle: {len(cases)} fixtures (seed={args.seed}, random={args.random})", flush=True)
        if not compiler.is_file():
            raise RuntimeError("set PRUVC_RS to an existing pruvc-rs executable")

        mutants = {}
        for name, before, after in Q_MUTANTS:
            source = work / name / ROOT.name
            source.parent.mkdir()
            source.write_text(original.replace(before, after))
            shutil.copyfile(HERE / "pruv.json", source.with_name("pruv.json"))
            mutants[name] = source

        failed = False
        for backend in ("rust", "llvm"):
            try:
                exe, errors = build(compiler, backend, ROOT, work / backend)
                if errors:
                    raise RuntimeError(f"baseline verification failed: {errors}")
                print(f"rs/{backend}", flush=True)
                hand_ok = compare(exe, "hand", cases, data, expected)
                pruv_ok = compare(exe, "pruv", cases, data, expected)
                failed |= not (hand_ok and pruv_ok)
                if args.perf and hand_ok and pruv_ok:
                    print(command([exe, "perf", args.rounds]).stdout.decode(), end="", flush=True)
                killed = 0
                for name, source in mutants.items():
                    print(f"rs/{backend}/{name}", flush=True)
                    mutant, errors = build(compiler, backend, source, work / backend / name)
                    if errors:
                        print("killed by verification", flush=True)
                        killed += 1
                    else:
                        killed += not compare(mutant, "pruv", cases, data, expected, mutation=True)
                print(f"rs/{backend}: {killed}/{len(mutants)} mutants killed", flush=True)
                failed |= killed != len(mutants)
            except (OSError, RuntimeError, subprocess.SubprocessError) as exc:
                print(f"rs/{backend}: {exc}", file=sys.stderr, flush=True)
                failed = True
        return int(failed)


if __name__ == "__main__":
    try:
        sys.exit(main())
    except (OSError, RuntimeError, subprocess.SubprocessError) as exc:
        sys.exit(str(exc))
