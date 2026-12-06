"""Compare the view input readers with pinned Lair and run mutation and timing smoke lanes."""
import argparse
import importlib.util
import json
import os
from pathlib import Path
import random
import shutil
import subprocess
import sys
import tempfile

sys.dont_write_bytecode = True
HERE = Path(__file__).resolve().parent
LAIR = Path("/Users/spica4345/Projects/lair")
COMMIT = "8bd72631"
SOURCES = (
    "src/backend/inputs/worktrees.ts",
    "src/backend/inputs/common.ts",
    "src/backend/requests/common.ts",
    "src/shared/input-limits.ts",
)
ID = "abcdef00-1234-abcd-5678-0123456789ab"
SHA = "a1" * 32
STEP = "A0-" * 12
BASES = (
    ("worktree-status", dict(worktreeId=ID)),
    ("worktree-prep-view", dict(action="settings", sourceRoot="relative")),
    ("worktree-prep-view", dict(action="preview", sourceRoot=".")),
    ("worktree-prep-view", dict(action="output", worktreeId=ID)),
    ("worktree-prep-view", dict(action="env", cwd="/cwd")),
    ("worktree-prep", dict(action="save-command", sourceRoot="/src", command="")),
    ("worktree-prep", dict(action="approve", sourceRoot="/src", hash=SHA)),
    ("worktree-prep", dict(action="rerun", worktreeId=ID)),
    ("worktree-prep", dict(action="skip", worktreeId=ID)),
    ("worktree-merge-view", dict(action="merge", worktreeId=ID)),
    ("worktree-merge-view", dict(action="clean", worktreeId=ID)),
    ("worktree-merge", dict(action="merge", worktreeId=ID, method="squash", message="", expectHead="A" * 40)),
    ("worktree-merge", dict(action="sync-base", worktreeId=ID)),
    ("worktree-merge", dict(action="recheck", worktreeId=ID)),
    ("worktree-merge", dict(action="clean", worktreeId=ID, discard=False, deleteBranch=True)),
    ("copy-view", dict(action="apply", worktreeId=ID)),
    ("copy-view", dict(action="clean", worktreeId=ID)),
    ("copy-change", dict(action="apply", worktreeId=ID, expect=SHA)),
    ("copy-change", dict(action="clean", worktreeId=ID, discard=False)),
    ("branch-view", dict(action="list", folder="/repo")),
    ("branch-view", dict(action="base-files", worktreeId=ID)),
    ("branch-view", dict(action="base-file", worktreeId=ID, path="file")),
    ("branch-view", dict(action="compare-files", sessionId=ID)),
    ("branch-view", dict(action="compare-file", sessionId=ID, after=ID, path="file")),
    ("branch-view", dict(action="delegation-files", sessionId=ID, delegationId=ID, attemptId=ID)),
    ("branch-view", dict(action="delegation-file", sessionId=ID, delegationId=ID, attemptId=ID, path="file")),
    ("branch-change", dict(action="create", folder="/repo", name="")),
    ("branch-change", dict(action="switch", folder="/repo", name="main")),
    ("branch-change", dict(action="rename", folder="/repo", name="new")),
)
MUTANTS = {
    "shift identifier hyphen": ("if i == 8 || i == 13", "if i == 9 || i == 13"),
    "allow uppercase SHA": ("if !lower_hex(s[i])", "if !lower_hex(s[i]) && s[i] != 65"),
    "raise folder path limit": ("return 8192;", "return 8193;"),
    "reject empty command": ("&& command_string && command_ok(command)", "&& command_string && len(command) > 0 && command_ok(command)"),
    "lower minimum head size": ("n < head_min()", "n < head_min() - 1"),
    "reject NUL in file path": ("utf16_fits(s, file_path_max());", "utf16_fits(s, file_path_max()) && no_nul(s);"),
    "drop turnId": ("verdict(4, false, turn_type == 1, false)", "verdict(4, false, false, false)"),
    "drop rename from": ("verdict(2, false, false, from_type == 1)", "verdict(2, false, false, false)"),
    "count astral as one unit": ("if c >= 240 { return 2; }", "if c >= 240 { return 1; }"),
}


def run(command):
    result = subprocess.run(list(map(str, command)), capture_output=True, text=True, timeout=600)
    if result.returncode:
        raise RuntimeError(f"{command}: exit {result.returncode}\n{result.stdout}\n{result.stderr}")
    return result.stdout


def cases(seed, random_count):
    malformed = (None, [], {}, 7, True, False, "", "\0", "\n", "😀", "한", "\ud800")
    limits = dict(sourceRoot=8192, cwd=8192, folder=8192, path=4096,
                  command=10000, message=4000, name=300, **{"from": 300})

    def lengths(limit):
        for n in (limit - 1, limit, limit + 1):
            yield "x" * n
            yield "한" * n
            yield "😀" * (n // 2) + "x" * (n % 2)

    def variants(key, value):
        yield from malformed
        if key in limits:
            yield from lengths(limits[key])
            yield "x\0y"
            yield "x\n"
        if key in ("worktreeId", "sessionId", "turnId", "after", "delegationId", "attemptId", "hash", "expect"):
            yield from (value, value.upper(), value[:-1], value + "a", value + "\n",
                        value.replace("-", "a", 1), "g" + value[1:])
        if key == "expectHead":
            for n in (39, 40, 41, 63, 64, 65):
                yield "A" * n
                yield "f" * n
            yield from ("G" + "a" * 39, "a" * 40 + "\n", "a" * 39 + "\0")
        if key == "planStepToken":
            yield from (STEP[:-1], STEP, STEP + "-", STEP.lower(), STEP + "\n", "-" * 36, "g" + STEP[1:])
        if key == "method":
            yield from ("merge", "squash", "SQUASH", "rebase")

    for kind, base in BASES:
        yield kind, base
        fields = dict(base)
        if kind == "worktree-merge":
            fields["planStepToken"] = STEP
        if base.get("action") == "compare-files":
            fields["turnId"] = ID
        if base.get("action") == "rename":
            fields["from"] = "old"
        for key, value in fields.items():
            yield kind, {k: v for k, v in fields.items() if k != key}
            for sample in variants(key, value):
                yield kind, dict(fields, **{key: sample})

    # Shared action names across readers with enough fields for all related shapes.
    overlap = dict(worktreeId=ID, method="merge", message="", expectHead="f" * 40,
                   planStepToken=STEP, discard=False, deleteBranch=True, expect=SHA)
    for action in ("apply", "clean", "merge"):
        for kind in ("worktree-merge", "worktree-merge-view", "copy-change", "copy-view"):
            yield kind, dict(overlap, action=action)
            yield kind, dict(overlap, action=action, worktreeId=None)
    yield "branch-change", dict(action="switch", folder="/repo", name="", **{"from": 7})
    for kind in dict(BASES):
        yield kind, {}
        yield kind, []

    rng = random.Random(seed)
    for _ in range(random_count):
        kind, base = rng.choice(BASES)
        sample = dict(base)
        key = rng.choice([*base, "planStepToken", "turnId", "from", "extra"])
        value = sample.get(key, rng.choice((ID, SHA, STEP)))
        if rng.randrange(4) == 0:
            sample.pop(key, None)
        elif isinstance(value, str) and rng.randrange(2) == 0:
            i = rng.randrange(len(value) + 1)
            sample[key] = value[:i] + rng.choice(("", "-", "A", "0", "\0", "\n", "😀")) + value[i + 1:]
        else:
            sample[key] = rng.choice((*malformed, ID, SHA, STEP))
        yield kind, sample


def prepare(work, args):
    lair = args.lair_copy
    if lair is None:
        lair = work / "lair"
        for source in SOURCES:
            target = lair / source
            target.parent.mkdir(parents=True, exist_ok=True)
            target.write_text(run(["git", "-C", LAIR, "show", f"{COMMIT}:{source}"]), encoding="utf-8")
    fixtures = list(cases(args.seed, args.random))
    fixture = work / "cases.json"
    fixture.write_text(json.dumps(fixtures), encoding="ascii")
    wire = work / "cases.txt"
    judge = [os.getenv("NODE", "node"), HERE / "judge.mjs", lair, fixture]
    run([*judge, "--wire", wire])
    return judge, wire, len(fixtures)


def harness():
    return (HERE / "harness.rs").read_text().replace(
        '"hand/worktreein.rs"', json.dumps(str(HERE / "hand/worktreein.rs"), ensure_ascii=False)
    )


def compare(exe, fixture, directory, label, hand_only=False):
    judge, wire, count = fixture
    lanes = ("hand",) if hand_only else ("hand", "pruv")
    outputs = []
    for lane in lanes:
        output = directory / f"{lane}.jsonl"
        output.write_text(run([exe, lane, wire]), encoding="ascii")
        outputs.append(output)
    reports = json.loads(run([*judge, *outputs]))
    differences = []
    for lane, report in zip(lanes, reports):
        differences.append(report["differences"])
        print(f"{label}/{lane}: {count} cases, {differences[-1]} unexplained", flush=True)
        for example in report["examples"]:
            print(json.dumps(example, ensure_ascii=True)[:650])
    return differences


def mutate(common, compiler, compiler_run, work, fixture):
    root = (HERE / "root.pruv").read_text()
    killed = 0
    for index, (name, (before, after)) in enumerate(MUTANTS.items()):
        if root.count(before) != 1:
            raise RuntimeError(f"mutation anchor must be unique: {name}")
        directory = work / f"mutant-{index}"
        directory.mkdir()
        source = directory / "root.pruv"
        source.write_text(root.replace(before, after, 1))
        manifest = directory / "pruv.json"
        shutil.copyfile(HERE / "pruv.json", manifest)
        try:
            exe = common.build(compiler, compiler_run, "rs", "rust", source, directory,
                               harness(), "worktreein", ["--manifest", str(manifest)])
        except RuntimeError as error:
            if "'stage': 'verify'" in str(error) and "timeout" not in str(error).lower():
                print(f"mutant {name}: killed by verifier")
                killed += 1
                continue
            raise
        hand, pruv = compare(exe, fixture, directory, f"mutant {name}")
        killed += int(hand == 0 and pruv > 0)
    print(f"mutants: {killed}/{len(MUTANTS)} killed")
    return killed == len(MUTANTS)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--lair-copy", type=Path, help=f"tree containing the four pinned sources at {COMMIT}")
    parser.add_argument("--only", choices=("cases", "mutants", "perf"))
    parser.add_argument("--hand-only", action="store_true", help="use rustc and Node only")
    parser.add_argument("--seed", type=int, default=2026)
    parser.add_argument("--random", type=int, default=250)
    parser.add_argument("--rounds", type=int, default=3)
    args = parser.parse_args()
    if args.random < 0 or args.rounds < 1:
        parser.error("--random must be nonnegative and --rounds positive")
    if args.hand_only and args.only != "cases":
        parser.error("--hand-only requires --only cases")
    with tempfile.TemporaryDirectory(prefix=".run-", dir=HERE) as temp:
        work = Path(temp)
        os.environ["TMPDIR"] = str(work)
        fixture = prepare(work, args) if args.only != "perf" else None
        if args.hand_only:
            main_rs = work / "main.rs"
            main_rs.write_text(harness())
            exe = work / "runner"
            rustc = os.getenv("RUSTC") or shutil.which("rustc") or Path.home() / ".cargo/bin/rustc"
            run([rustc, "--edition", "2021", "-O", "--cfg", "hand_only", main_rs, "-o", exe])
            return int(any(compare(exe, fixture, work, "hand-only", hand_only=True)))

        module = importlib.util.spec_from_file_location("l3_common", HERE.parent / "supervisor/common.py")
        common = importlib.util.module_from_spec(module)
        module.loader.exec_module(common)
        compiler, compiler_run = common.configure(work)
        flags = ["--manifest", str(HERE / "pruv.json")]
        failed = False
        rust_clean = False
        for backend in ("rust",) if args.only == "mutants" else ("rust", "llvm"):
            directory = work / backend
            label = f"rs/{backend}"
            try:
                exe = common.build(compiler, compiler_run, "rs", backend, HERE / "root.pruv",
                                   directory, harness(), "worktreein", flags)
                if fixture:
                    clean = not any(compare(exe, fixture, directory, label))
                    failed |= not clean
                    if backend == "rust":
                        rust_clean = clean
                if args.only in (None, "perf"):
                    print(label, flush=True)
                    print(run([exe, "perf", args.rounds]), end="")
            except RuntimeError as error:
                print(f"{label}: {error}", file=sys.stderr)
                failed = True
        if args.only in (None, "mutants"):
            if rust_clean:
                failed |= not mutate(common, compiler, compiler_run, work, fixture)
            else:
                print("mutants: blocked by rs/rust baseline", file=sys.stderr)
                failed = True
        return int(failed)


if __name__ == "__main__":
    try:
        sys.exit(main())
    except (RuntimeError, OSError, subprocess.SubprocessError) as error:
        sys.exit(str(error))
