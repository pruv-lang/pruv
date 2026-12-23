#!/usr/bin/env python3
"""Build deterministic host archives and exercise the generated C API."""
import argparse
import json
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

HERE = Path(__file__).resolve().parent
SRC = HERE / "staticlib"
EXPECTED = "0 1 2 3 4 5 5 1\n1 2 3 3 6 3\nko-KR,en-US\n"
WIN = sys.platform == "win32"
MAC = sys.platform == "darwin"


def caller(work, label, command, expected=EXPECTED):
    exe = work / (label + (".exe" if WIN else ""))
    subprocess.run([*command, "-o", exe], check=True)
    normal = subprocess.run([exe], capture_output=True, text=True)
    if (normal.returncode, normal.stdout, normal.stderr) != (0, expected, ""):
        raise AssertionError(normal)
    fail = subprocess.run([exe, "fail"], capture_output=True, text=True)
    if fail.returncode != 101 or "requires violated" not in fail.stderr:
        raise AssertionError(fail)
    print("ok", label)


def check(work, compiler):
    def build(name, tag):
        folder = SRC / name
        archive = work / (tag + ".lib" if WIN else "lib" + tag + ".a")
        header = work / (tag + ".h")
        manifest = work / (tag + ".json")
        cmd = [compiler, folder / (name + ".pruv"), "--manifest", folder / "pruv.json",
               "--emit", "staticlib", "-o", archive, "--c-header", header, "--abi-manifest", manifest]
        subprocess.run(cmd, check=True)
        entries = json.loads(manifest.read_text())["entries"]
        text = header.read_text()
        if not entries or any(e["symbol"] + "(" not in text for e in entries) or "__typed(" in text:
            raise AssertionError(text)
        return archive, header, manifest

    first = build("lraw", "lraw")
    again = build("lraw", "again")
    for a, b in zip(first, again):
        if a.read_bytes() != b.read_bytes():
            raise AssertionError(f"non-deterministic {a}")
    print("ok deterministic archive, header and manifest")
    lib, header, _ = first
    extra = build("extra", "extra")[0]
    cross = "x86_64-unknown-linux-gnu" if WIN else "x86_64-pc-windows-msvc"
    out = work / "cross"
    result = subprocess.run([compiler, SRC / "extra/extra.pruv", "--emit", "staticlib",
                             "--target", cross, "-o", out], capture_output=True, text=True)
    if result.returncode != 1 or "target_runtime_missing" not in result.stdout + result.stderr or out.exists():
        raise AssertionError(result)
    print("ok non-host refusal")
    libs = [] if WIN or MAC else ["-lm"]
    for crt in (["static", "dll"] if WIN else ["host"]):
        cc = ["clang", "-std=c11", "-I", work]
        if WIN:
            cc += ["--target=x86_64-pc-windows-msvc", "-fuse-ld=lld", "-fms-runtime-lib=" + crt]
        caller(work, "c-" + crt, [*cc, SRC / "caller.c", lib, *libs])
        caller(work, "two-" + crt, [*cc, SRC / "two_libs.c", lib, extra, *libs], EXPECTED + "1 42 65535 18446744073709551615\n")
    if MAC:
        for tool, source, label in [("clang", "caller.m", "objc"), ("clang++", "caller.mm", "objcpp")]:
            caller(work, label, [tool, "-fobjc-arc", "-I", work, SRC / source, lib, "-framework", "Foundation"])
    if MAC:
        # Universal macOS builds: one pruvc also emits the other macOS architecture.
        import platform
        arm = platform.machine() == "arm64"
        sibling, arch = ("x86_64-apple-darwin", "x86_64") if arm else ("aarch64-apple-darwin", "arm64")
        other = work / "libsibling.a"
        subprocess.run([compiler, SRC / "lraw/lraw.pruv", "--manifest", SRC / "lraw/pruv.json", "--emit", "staticlib",
                        "--target", sibling, "-o", other], check=True)
        both = work / "libboth.a"
        subprocess.run(["lipo", "-create", lib, other, "-output", both], check=True)
        exe = work / "universal"
        subprocess.run(["clang", "-std=c11", "-I", work, "-arch", "arm64", "-arch", "x86_64",
                        SRC / "caller.c", both, "-o", exe], check=True)
        if set(subprocess.run(["lipo", "-archs", exe], capture_output=True, text=True).stdout.split()) != {"arm64", "x86_64"}:
            raise AssertionError("universal caller is missing an architecture")
        if arm and subprocess.run(["arch", "-x86_64", "/usr/bin/true"]).returncode == 0:
            run = subprocess.run(["arch", "-x86_64", exe], capture_output=True, text=True)
            if (run.returncode, run.stdout) != (0, EXPECTED):
                raise AssertionError(run)
        print("ok sibling macOS architecture")
    if MAC or (not WIN and shutil.which("swiftc")):
        caller(work, "swift", ["swiftc", "-import-objc-header", header, SRC / "main.swift", lib, *libs])
    elif not WIN:
        print("skip swift (swiftc missing)")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--pruvc", type=Path, default=HERE.parents[1] / "pruvc-rs/target/release/pruvc")
    with tempfile.TemporaryDirectory(prefix="b11staticlib-") as tmp:
        check(Path(tmp), parser.parse_args().pruvc.resolve())
