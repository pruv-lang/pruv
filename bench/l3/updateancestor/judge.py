#!/usr/bin/env python3
"""Compare complete AGY verdicts and observation order with pinned Lair JS."""

import argparse
import json
import os
from pathlib import Path
import shutil
import subprocess
import tempfile


HERE = Path(__file__).resolve().parent
COMMIT = "7fa158399edf42f48dcb5cccaa22a0f38df8323d"
SOURCE = Path("src/desktop/update/other-running.ts")
WRONG_LATER_READ = """let Some(parent) = at else {
            break;
        };"""
MUTANTS = {
    "probe_exists_after_later_missing": (
        WRONG_LATER_READ,
        WRONG_LATER_READ.replace("break;", "let _exists = processes.exists(candidate);\n            break;"),
        "later_missing",
    ),
    "check_only_63": ("checked < 64", "checked < 63", "match_check_64"),
    "check_up_to_65": ("checked < 64", "checked < 65", "self_value_read_at_64"),
    "skip_first_parent": (
        "let mut at = Some(first);",
        "let mut at = processes.parent_of(first);",
        "immediate_match",
    ),
}


def run(command, payload=None, env=None):
    return subprocess.run(command, input=payload, stdout=subprocess.PIPE, check=True,
                          env=env, timeout=120).stdout


def source_blob(args):
    if args.lair_git:
        return run(["git", "-C", args.lair_git, "cat-file", "blob", f"{COMMIT}:{SOURCE}"])
    path = args.lair_copy
    if path.is_dir():
        path = path / SOURCE
    return path.read_bytes()


def build(work, env, rustc, name, hand, harness):
    executable = work / name
    # Feed rustc stdin so no temporary source copies are needed.
    combined = f"mod hand {{\n{hand}\n}}\n{harness}"
    run([rustc, "--edition=2021", "--crate-name", "agy_runner", "-O",
         "-o", executable, "-"], combined.encode(), env)
    return executable


def compare(executable, cases, env):
    payload = "".join(case["input"] + "\n" for case in cases).encode()
    actual = run([executable], payload, env).decode().splitlines()
    if len(actual) != len(cases):
        raise RuntimeError(f"{executable.name}: {len(actual)} outputs for {len(cases)} fixtures")
    return [(case, line) for case, line in zip(cases, actual) if line != case["expected"]]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    source = parser.add_mutually_exclusive_group(required=True)
    source.add_argument("--lair-copy", type=Path, help="staged blob or root of a Lair source copy")
    source.add_argument("--lair-git", type=Path, help="Lair Git checkout or bare repository")
    parser.add_argument("--seed", type=lambda value: int(value, 0), default=0xA6712026)
    parser.add_argument("--seeded", type=int, default=20_000)
    parser.add_argument("--rustc", default=shutil.which("rustc") or "rustc")
    parser.add_argument("--build-parent", type=Path, default=Path("/tmp"),
                        help="parent for disposable compiler outputs")
    args = parser.parse_args()
    if not (args.seeded >= 20_000 and 0 < args.seed <= 0xffffffff):
        parser.error("need at least 20,000 seeded cases and a nonzero 32-bit seed")

    oracle = json.loads(run(["node", HERE / "oracle.mjs", str(args.seeded), str(args.seed)],
                            source_blob(args)))
    cases = oracle["cases"]
    fixed_count = oracle["fixedCount"]
    assert len(cases) == fixed_count + args.seeded
    fixed = {case["name"]: case for case in cases[:fixed_count]}
    print(f"pinned blob, {fixed_count} fixed + {args.seeded} seeded, seed={args.seed:#010x}",
          flush=True)

    hand = (HERE / "hand.rs").read_text(encoding="utf-8")
    harness = (HERE / "harness.rs").read_text(encoding="utf-8")
    with tempfile.TemporaryDirectory(prefix="agy_", dir=args.build_parent.resolve()) as scratch:
        work = Path(scratch)
        print(f"temporary build outputs: {work} (cleaned on exit)", flush=True)
        env = dict(os.environ, TMPDIR=scratch)
        executable = build(work, env, args.rustc, "hand", hand, harness)
        differences = compare(executable, cases, env)
        print(f"JS vs hand: {len(differences)} differences across {len(cases)} complete results")
        if differences:
            for case, actual in differences[:5]:
                print(f"{case['name']}: {case['input']}\nexpected {case['expected']}\nactual   {actual}")
            return 1

        killed = 0
        for name, (old, new, witness) in MUTANTS.items():
            if hand.count(old) != 1:
                raise RuntimeError(f"mutation site must occur once: {name}")
            executable = build(work, env, args.rustc, name, hand.replace(old, new), harness)
            result = compare(executable, [fixed[witness]], env)
            if result:
                case, actual = result[0]
                expected_verdict, _, expected_trace = case["expected"].partition(" ")
                actual_verdict, _, actual_trace = actual.partition(" ")
                differences = []
                if actual_verdict != expected_verdict:
                    differences.append("verdict")
                if actual_trace != expected_trace:
                    differences.append("trace")
                print(f"{name}: killed by {witness} ({' and '.join(differences)})")
                killed += 1
            else:
                print(f"{name}: survived {witness}")
        print(f"named hand mutants: {killed}/{len(MUTANTS)} killed")
        return int(killed != len(MUTANTS))


if __name__ == "__main__":
    raise SystemExit(main())
