#!/usr/bin/env python3
"""Regenerate the request policy arms in Pruv and hand Rust."""
import argparse
from pathlib import Path
import re

HERE = Path(__file__).resolve().parent
POLICY = Path("src/shared/request-policy.ts")
BEGIN = "    // BEGIN GENERATED POLICY\n"
END = "    // END GENERATED POLICY\n"


def policies(source):
    body = source.split("export const REQUEST_POLICY = {\n", 1)[1].split("\n} as const", 1)[0]
    rows = {}
    for line in body.splitlines():
        line = line.strip()
        if not line or line.startswith("//"):
            continue
        match = re.fullmatch(r"'([\w-]+)': \{ access: '[\w-]+', direct: (?:true|false), "
                             r"receipt: (true|false), long: (true|false), "
                             r"sentFrom: (?:true|false) \},", line)
        if not match or match[1] in rows:
            raise ValueError(f"Unexpected policy row: {line}")
        rows[match[1]] = (match[2], match[3])
    if not rows:
        raise ValueError("Empty request policy")
    return rows


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--check", action="store_true")
    parser.add_argument("--lair-copy", type=Path, help="default: git show at the pin of run.py")
    args = parser.parse_args()
    if args.lair_copy:
        source = (args.lair_copy / POLICY).read_text()
    else:
        from run import pinned_source
        source = pinned_source(POLICY.as_posix())
    rows = policies(source)
    for filename in ("root.pruv", "hand/wsmutate.rs"):
        path = HERE / filename
        head, rest = path.read_text().split(BEGIN)
        old, tail = rest.split(END)
        if filename.endswith(".pruv"):
            arms = "".join(
                f'    if string_eq(kind, "{kind}") {{ return MutateCall '
                f'{{ mutate: {receipt}, long: {long} }}; }}\n'
                for kind, (receipt, long) in rows.items()
            )
        else:
            arms = "".join(
                f'        "{kind}" => MutateCall {{ mutate: {receipt}, long: {long} }},\n'
                for kind, (receipt, long) in rows.items()
            )
        if args.check:
            if old != arms:
                parser.error(f"{filename} has stale policy arms")
        else:
            path.write_text(head + BEGIN + arms + END + tail)


if __name__ == "__main__":
    main()
