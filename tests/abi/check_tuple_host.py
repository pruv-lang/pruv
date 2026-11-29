#!/usr/bin/env python3
"""Check tuple host wrappers with a C caller and inspect both x64 targets."""
import argparse
import subprocess
import tempfile
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parent.parent
INPUT = HERE / "winci" / "src" / "p12e_tuple.pruv"


def check(work, compiler):
    ir = work / "tuple.ll"
    exe = work / "caller"
    emit = [compiler, INPUT, "--backend", "llvm", "--emit", "ll", "-o", ir]
    for target in ("x86_64-unknown-linux-gnu", "x86_64-pc-windows-msvc"):
        subprocess.run(emit + ["--target", target], check=True)
        lines = ir.read_text().splitlines()
        sysv = target.endswith("gnu")
        a, b = ("i8 signext", "i8 zeroext") if sysv else ("i8", "i8")
        assert f"define void @pruv_abi_pack({a} %a.x, {b} %a.y, i64 %a.b, ptr %out) {{" in lines, target
        for name in ("direct", "nested"):
            assert f"define i64 @pruv_abi_{name}(ptr %a.p) {{" in lines, target
    for flags in ([], ["--trust-callers"]):
        subprocess.run(emit + flags, check=True)
        subprocess.run(["clang", "-O2", ir, ROOT / "pruvc/runtime.c",
                        HERE / "winci/c_caller_p12e.c", "-o", exe], check=True)
        subprocess.run([exe], capture_output=True, text=True, check=True)
        for entry in ("direct", "nested", "opt"):
            child = subprocess.run([exe, entry], capture_output=True, text=True)
            assert child.returncode == 101 and not child.stdout, child
            assert "pruv: invalid representation: 2 (bool 0..=1)" in child.stderr, child
    print("tuple host ABI passed")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--pruvc", type=Path, default=ROOT / "pruvc-rs/target/release/pruvc")
    parser.add_argument("--keep", type=Path)
    args = parser.parse_args()
    if args.keep:
        args.keep.mkdir(parents=True, exist_ok=True)
        check(args.keep, args.pruvc.resolve())
    else:
        with tempfile.TemporaryDirectory(prefix="p12e_") as tmp:
            check(Path(tmp), args.pruvc.resolve())
