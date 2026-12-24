#!/usr/bin/env python3
"""Print the licence texts of everything linked into the pruvc release build (no LLVM). Run it in pruvc-rs/ after the build."""
import json
import pathlib
import subprocess
import sys


def out(*cmd):
    return subprocess.run(cmd, check=True, stdout=subprocess.PIPE).stdout.decode()


def main():
    sys.stdout.reconfigure(encoding="utf-8")
    linked = set()
    for line in out("cargo", "tree", "--locked", "-p", "pruvc", "--no-default-features", "-e", "normal",
                    "--prefix", "none", "-f", "{p}").splitlines():
        name, version = line.split()[:2]
        linked.add((name, version.lstrip("v")))
    # z3-src is a build dependency, but the Z3 it compiles is linked into the executable.
    packages = json.loads(out("cargo", "metadata", "--locked", "--format-version", "1"))["packages"]
    print("pruvc is licensed under MIT OR Apache-2.0 (LICENSE-MIT, LICENSE-APACHE). It links the following projects.")
    z3 = False
    for p in sorted(packages, key=lambda p: (p["name"], p["version"])):
        if p["source"] is None or not ((p["name"], p["version"]) in linked or p["name"] == "z3-src"):
            continue
        root = pathlib.Path(p["manifest_path"]).parent
        files = sorted(f for f in root.iterdir() if f.is_file() and f.name.upper().startswith(("LICEN", "COPYING", "NOTICE")))
        if p["name"] == "z3-src":
            files.append(root / "z3" / "LICENSE.txt")
            z3 = True
        print(f"\n{'=' * 78}\n{p['name']} {p['version']}: {p['license']}\n{p['repository'] or ''}")
        for f in files:
            print(f"\n--- {f.name}\n{f.read_text(encoding='utf-8').strip()}")
    if not z3:
        sys.exit("z3-src not found: the Z3 licence is missing")
    std = pathlib.Path(out("rustc", "--print", "sysroot").strip()) / "share" / "doc" / "rust"
    print(f"\n{'=' * 78}\nThe Rust standard library: MIT OR Apache-2.0\nhttps://github.com/rust-lang/rust")
    for f in sorted(std.glob("LICENSE*")) + sorted(std.glob("licenses/*MIT*")):
        print(f"\n--- {f.name}\n{f.read_text(encoding='utf-8').strip()}")


main()
