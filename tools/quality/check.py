"""Ratchet compiler warnings, duplication and large definitions. Run from any directory."""
import argparse
import json
import os
from pathlib import Path
import re
import subprocess
import tempfile

HERE = Path(__file__).resolve().parent
WS = HERE.parents[1] / "pruvc-rs"
BASE = HERE / "baseline.json"


def clippy():
    # Use the workspace's pinned Rust toolchain and reuse the CI release build.
    result = subprocess.run(
        ["cargo", "clippy", "--locked", "--release", "--workspace", "--all-targets",
         "--message-format=short", "--color=never"],
        cwd=WS, stderr=subprocess.PIPE, encoding="utf-8")
    if result.returncode:
        raise SystemExit(result.stderr)
    # Cargo's per-target summaries include duplicates. Count the diagnostics themselves.
    return sum(": warning:" in line for line in result.stderr.splitlines())


def duplication(files):
    with tempfile.TemporaryDirectory() as output:
        subprocess.run(["npx", "--yes", "jscpd@4.3.0", "--format", "rust",
                        "--min-tokens", "70", "--max-lines", "1000000", "--max-size", "10mb",
                        "--reporters", "json", "--output", output, *files], cwd=WS, check=True, stdout=subprocess.DEVNULL)
        report = json.loads((Path(output) / "jscpd-report.json").read_text(encoding="utf-8"))
    total = report["statistics"]["total"]
    if total["sources"] != len(files):
        raise SystemExit(f"jscpd read {total['sources']} of {len(files)} Rust files")
    return total["percentage"]


def sizes(files):
    result = {}
    for path in files:
        lines = len((WS / path).read_bytes().splitlines())
        if lines > 3000:
            result[path] = lines
    # Use the Rust syntax tree, so braces and functions in emitted source strings don't count.
    rule = """id: function-size
language: Rust
rule:
  kind: function_item
  has: {field: name, pattern: $NAME}
severity: info
message: size"""
    matches = subprocess.check_output(
        ["npx", "--yes", "--package=@ast-grep/cli@0.39.5", "ast-grep", "scan",
         "--inline-rules", rule, "--json=stream", *files], cwd=WS, encoding="utf-8")
    for line in matches.rstrip("\n").split("\n"):
        match = json.loads(line)
        span = match["range"]
        length = span["end"]["line"] - span["start"]["line"] + 1
        if length > 300:
            name = match["metaVariables"]["single"]["NAME"]["text"]
            key = f"{Path(match['file']).as_posix()}::{name}"
            if key in result:
                raise SystemExit(f"Ambiguous large function name: {key}")
            result[key] = length
    return result


def plain_extern_blocks():
    """Bridge and package sources join crates of edition 2024, where `extern` blocks must be unsafe."""
    found = []
    for top in ("bridge", "pkgs"):
        for directory, dirs, names in os.walk(WS.parent / top):
            dirs[:] = [name for name in dirs if name not in ("target", "vendor")]
            for path in (Path(directory) / name for name in names if name.endswith(".rs")):
                for number, line in enumerate(path.read_text(encoding="utf-8").splitlines(), 1):
                    if re.match(r'\s*(pub(\([^)]*\))?\s+)?extern\s+("[^"]*"\s*)?\{', line):
                        found.append(f"{path.relative_to(WS.parent).as_posix()}:{number}: write `unsafe extern`")
    return found


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--lower", action="store_true", help="record improvements only")
    mode.add_argument("--refresh", action="store_true",
                      help="replace all limits after a reviewed tree-wide reformat")
    args = parser.parse_args()
    found = plain_extern_blocks()
    if found:
        raise SystemExit("\n".join(found))
    files = []
    for directory, dirs, names in os.walk(WS):
        if "target" in dirs:
            dirs.remove("target")
        files.extend((Path(directory) / name).relative_to(WS).as_posix()
                     for name in names if name.endswith(".rs"))
    files.sort()
    current = {"clippy": clippy(), "duplication_percent": duplication(files), **sizes(files)}
    print(f"Clippy warnings: {current['clippy']}, duplication: {current['duplication_percent']}%")
    if not args.refresh:
        previous = json.loads(BASE.read_text(encoding="utf-8"))
        regressions = []
        for key, value in current.items():
            limit = previous.get(key, 300 if "::" in key else 3000)
            if value > limit:
                regressions.append(f"{key}: {value} exceeds {limit}")
        if regressions:
            raise SystemExit("\n".join(regressions))
        if current == previous:
            return
        if not args.lower:
            print("::notice::Quality improved. Run python3 tools/quality/check.py --lower "
                  "and commit tools/quality/baseline.json.")
            return
    BASE.write_text(json.dumps(current, indent=2, sort_keys=True) + "\n", encoding="utf-8")


if __name__ == "__main__":
    main()
