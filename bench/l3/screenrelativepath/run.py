#!/usr/bin/env python3
"""Check the pinned screen path decision and confirm the blocked Pruv entry."""

import argparse
from collections import Counter
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import tempfile

COMMIT = "fc7754176"
SOURCE = "src/renderer/screen-ai-image.ts"
SHA256 = "3c71d709993af00aaac688d114afe7c7663904a02dc242f51f3eeab5d9ada94f"
CUT = (18, 25)
HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
HAND = HERE / "hand/screenrelativepath.rs"

BLANK = "    let blank = |part: &str| {"
CHECK_PART = '    if parts.iter().any(|part| blank(part) || *part == "..") {'
RETAIN = '    parts.retain(|part| *part != ".");'
MUTANTS = {
    "trim-output": ('Some(parts.join("/"))', 'Some(parts.join("/").trim().to_owned())'),
    "discard-empty": ("text.split('/').collect()", "text.split('/').filter(|part| !part.is_empty()).collect()"),
    "retain-dot": (RETAIN, ""),
    "pop-parent": (
        CHECK_PART + "\n        return None;\n    }\n" + RETAIN,
        """    if parts.iter().any(|part| blank(part)) {
        return None;
    }
    let mut collapsed = Vec::new();
    for part in parts {
        match part {
            "." => {}
            ".." => { collapsed.pop(); }
            _ => collapsed.push(part),
        }
    }
    let parts = collapsed;""",
    ),
    "reject-all-colons": (
        "matches!(text.as_bytes(), [b'A'..=b'Z' | b'a'..=b'z', b':', ..])",
        "text.contains(':')",
    ),
}


def call(args, check=True, **kwargs):
    result = subprocess.run([str(arg) for arg in args], capture_output=True, timeout=180, **kwargs)
    if check and result.returncode:
        raise SystemExit(f"{args[0]} exited {result.returncode}\n{result.stderr}")
    return result


def extract(lair_copy, destination):
    repo = Path(os.environ.get("LAIR_REPO", Path.home() / "Projects/lair"))
    if lair_copy:
        blob = (lair_copy / SOURCE).read_bytes()
    else:
        blob = call(["git", "-C", repo, "show", f"{COMMIT}:{SOURCE}"]).stdout
    digest = hashlib.sha256(blob).hexdigest()
    if digest != SHA256:
        raise SystemExit(f"{SOURCE}: expected whole SHA-256 {SHA256}, got {digest}")
    start, end = CUT
    lines = blob.decode("utf-8").split("\n")
    destination.write_text("\n".join(lines[start - 1:end]) + "\n", encoding="utf-8")
    print(f"Oracle {'copy' if lair_copy else 'Git'} {COMMIT}:{SOURCE} SHA-256 {digest}", flush=True)


def compile_hand(rustc, scratch, name, source=None):
    path = HAND
    if source is not None:
        path = scratch / f"{name}.rs"
        path.write_text(source, encoding="utf-8")
    harness = (HERE / "harness.rs").read_text(encoding="utf-8")
    main = scratch / f"{name}_main.rs"
    main.write_text(harness.replace("@HAND@", str(path)), encoding="utf-8")
    exe = scratch / name
    call([rustc, "--crate-name", "screenrelativepath", "--edition=2021", "-O",
          "-C", "panic=abort", main, "-o", exe], text=True)
    return exe


def compare(exe, rows, inputs):
    outputs = call([exe], input=inputs, text=True).stdout.splitlines()
    if len(outputs) != len(rows):
        raise SystemExit(f"{exe.name}: expected {len(rows)} verdicts, got {len(outputs)}")
    return [(label, group) for (group, label, _, want), got in zip(rows, outputs) if got != want]


def mutate(source, name):
    if name == "rust-whitespace":
        start = source.index(BLANK)
        end = source.index("\n    if blank(&text)", start)
        return source[:start] + "    let blank = |part: &str| part.trim().is_empty();" + source[end:]
    before, after = MUTANTS[name]
    if source.count(before) != 1:
        raise SystemExit(f"{name}: expected exactly one mutation location")
    return source.replace(before, after, 1)


def check_gap(compiler, scratch, count):
    for backend, emit in (("rust", "rs"), ("llvm", "ll")):
        for name, position in (("replace_gap", (2, 14)), ("root", (7, 30))):
            flags = ["--manifest", HERE / "pruv.json"] if name == "root" else []
            result = call([
                compiler, HERE / f"{name}.pruv", *flags, "--backend", backend, "--emit", emit,
                "--proof-cache", scratch / "proof", "--module-cache", scratch / "modules",
                "-o", scratch / f"{name}.{emit}",
            ], check=False, text=True)
            diagnostics = [
                json.loads(line) for line in (result.stdout + "\n" + result.stderr).splitlines()
                if line.startswith("{")
            ]
            if not result.returncode or len(diagnostics) != 1:
                raise SystemExit(f"AGD-G1 unexpected {backend}/{name} result:\n{result.stdout}\n{result.stderr}")
            diag = diagnostics[0]
            if (
                (diag.get("line"), diag.get("col")) != position
                or diag.get("stage") != "type" or diag.get("code") != "unknown_method"
                or diag.get("message") != "type 'str' has no method 'replace'"
            ):
                raise SystemExit(f"AGD-G1 unexpected {backend}/{name} diagnostic: {diag}")
            print(f"AGD-G1 {backend} {name}.pruv:{position[0]}:{position[1]} "
                  "type/unknown_method str.replace", flush=True)
        print(f"Verified {backend}: 0 compared, {count} excluded by AGD-G1", flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--lair-copy", type=Path)
    parser.add_argument("--oracle-only", action="store_true")
    args = parser.parse_args()
    rustc = os.environ.get("RUSTC") or shutil.which("rustc") or Path.home() / ".cargo/bin/rustc"
    compiler = os.environ.get("PRUVC_RS", REPO / "pruvc-rs/target/release/pruvc")
    with tempfile.TemporaryDirectory(prefix="lmap_screenrelativepath_", dir="/tmp") as work:
        print(f"Temporary directory (automatic removal): {work}", flush=True)
        scratch = Path(work)
        extract(args.lair_copy, scratch / "cut.js")
        judged = call([os.environ.get("NODE", "node"), HERE / "judge.mjs", scratch / "cut.js"], text=True)
        print(judged.stderr, end="", flush=True)
        rows = [line.split("\t") for line in judged.stdout.splitlines()]
        counts = Counter(group for group, *_ in rows)
        if any(counts[group] != 5000 for group in ("valid", "early-invalid", "late-invalid", "arbitrary")):
            raise SystemExit(f"Wrong seeded distribution: {counts}")
        digest = hashlib.sha256(judged.stdout.encode("ascii")).hexdigest()
        presence = Counter("null" if want == "null" else "string" for *_, want in rows)
        print(f"Pinned JS: {len(rows)} compared, 0 excluded; groups={dict(counts)}; "
              f"presence={dict(presence)}; stream SHA-256={digest}", flush=True)
        if args.oracle_only:
            return
        inputs = "".join(raw + "\n" for _, _, raw, _ in rows)
        diffs = compare(compile_hand(rustc, scratch, "baseline"), rows, inputs)
        if diffs:
            raise SystemExit(f"Hand Rust differs on {len(diffs)} rows: {diffs[:5]}")
        print(f"Hand Rust: {len(rows)} compared, 0 excluded, zero differences", flush=True)
        source = HAND.read_text(encoding="utf-8")
        for name in (*MUTANTS, "rust-whitespace"):
            diffs = compare(compile_hand(rustc, scratch, name, mutate(source, name)), rows, inputs)
            if not diffs:
                raise SystemExit(f"mutant survived: {name}")
            print(f"Mutant {name}: {len(diffs)} differing cases, first {diffs[0][0]}", flush=True)
        check_gap(compiler, scratch, len(rows))


if __name__ == "__main__":
    main()
