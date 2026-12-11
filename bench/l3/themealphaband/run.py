#!/usr/bin/env python3
"""Compare the pinned canvas band traversal with independent hand Rust."""

import argparse
import hashlib
import os
from pathlib import Path
import shutil
import subprocess
import tempfile


HERE = Path(__file__).resolve().parent
LAIR_COMMIT = "8dd71329923844de248a3b5fe9bb167ccb9ba07f"
LAIR_SOURCE = Path("src/renderer/theme-image.ts")
LAIR_SHA256 = "35b8840ea3423e3ddb3c4cc2b2020cb156fa0b2758f1510caeb6cfe51d68b9df"
MUTATIONS = {
    "final-band-length": [("ALPHA_BAND_ROWS.min(height - top)", "ALPHA_BAND_ROWS")],
    "band-step": [("top += ALPHA_BAND_ROWS;", "top += ALPHA_BAND_ROWS - 1;")],
    "early-stop": [
        ("let mut top = 0;", "let mut top = 0;\n    let mut hit = false;"),
        ("                return true;", "                hit = true;\n                break;"),
        ("    false\n", "    hit\n"),
    ],
    "channel-index": [("let mut at = 3;", "let mut at = 2;")],
}


def pinned_helper(lair_git, lair_copy):
    if lair_copy is None:
        blob = subprocess.check_output(["git", "-C", lair_git, "show", f"{LAIR_COMMIT}:{LAIR_SOURCE}"])
        mode = "git"
    else:
        path = lair_copy / LAIR_SOURCE if lair_copy.is_dir() else lair_copy
        blob = path.read_bytes()
        mode = "copy"
    digest = hashlib.sha256(blob).hexdigest()
    if digest != LAIR_SHA256:
        raise ValueError(f"{mode} {LAIR_SOURCE} SHA-256 {digest}, expected {LAIR_SHA256}")
    print(f"source mode={mode} commit={LAIR_COMMIT} sha256={digest} lines=18-27", flush=True)
    return b"".join(blob.splitlines(keepends=True)[17:27]).decode("utf-8")


def judge_cases(source):
    result = subprocess.run(
        ["node", HERE / "judge.mjs"], input=source, text=True, stdout=subprocess.PIPE, check=True,
    )
    cases = []
    for line in result.stdout.splitlines():
        label, width, height, patches, transparent, trace = line.split("\t")
        cases.append(("\t".join((label, width, height, patches)), "\t".join((label, transparent, trace))))
    return cases


def hand_results(harness, exe, cases):
    subprocess.run(
        [os.environ.get("RUSTC", "rustc"), "--edition=2021", "-C", "opt-level=3", harness, "-o", exe],
        check=True,
    )
    payload = "".join(request + "\n" for request, _ in cases)
    results = subprocess.check_output([exe], input=payload, text=True).splitlines()
    if len(results) != len(cases):
        raise ValueError(f"hand returned {len(results)} cases, expected {len(cases)}")
    return results


def compare(work, cases):
    results = hand_results(HERE / "harness.rs", work / "hand-run", cases)
    for (request, expected), actual in zip(cases, results):
        if actual != expected:
            raise AssertionError(f"{request!r}\nJS {expected!r}\nhand {actual!r}")
    fixed = [case for case in cases if case[0].startswith("fixed/")]
    print(f"JS and hand Rust: {len(fixed)} fixed + {len(cases) - len(fixed)} seeded cases, zero differences", flush=True)

    shutil.copyfile(HERE / "harness.rs", work / "harness.rs")
    (work / "hand").mkdir()
    hand = Path("hand/themealphaband.rs")
    source = (HERE / hand).read_text(encoding="utf-8")
    for mutation, replacements in MUTATIONS.items():
        changed = source
        for before, after in replacements:
            if changed.count(before) != 1:
                raise AssertionError(f"{mutation} source anchor {before!r}")
            changed = changed.replace(before, after)
        (work / hand).write_text(changed, encoding="utf-8")
        output = hand_results(work / "harness.rs", work / "mutant-run", fixed)
        kills = []
        for (_, expected), actual in zip(fixed, output):
            name, tag, detail = actual.split("\t")
            if name != expected.split("\t", 1)[0]:
                raise AssertionError(f"{mutation} invalid case label {name!r} for {expected!r}")
            if actual != expected:
                kills.append((name, detail if tag == "error" else "result differs"))
        if not kills:
            raise AssertionError(f"hand mutant {mutation} survived")
        if mutation == "early-stop" and kills[0] != (
            "fixed/stop-at-row-255", "read after the first transparent band",
        ):
            raise AssertionError(f"the stop witness did not reject the extra read: {kills[0]}")
        print(f"hand mutant {mutation}: killed by {' / '.join(kills[0])}", flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    source_mode = parser.add_mutually_exclusive_group()
    source_mode.add_argument("--lair-git", type=Path, default=Path.home() / "Projects/lair", help="Git repository with the pinned commit")
    source_mode.add_argument("--lair-copy", type=Path, help="complete pinned TypeScript file or Lair source tree")
    args = parser.parse_args()
    cases = judge_cases(pinned_helper(args.lair_git, args.lair_copy))
    with tempfile.TemporaryDirectory(prefix="ags_", dir="/tmp") as directory:
        print(f"temporary directory={directory}", flush=True)
        compare(Path(directory), cases)


if __name__ == "__main__":
    main()
