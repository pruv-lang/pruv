#!/usr/bin/env python3
"""Check narrow host wrappers with a C caller and inspect both x64 targets."""
import argparse
import subprocess
import tempfile
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parent.parent
INPUT = HERE / "winci" / "src" / "p12d_narrow.pruv"


def check(work, compiler):
    ir = work / "narrow.ll"
    exe = work / "caller"
    emit = [compiler, INPUT, "--backend", "llvm", "--emit", "ll", "-o", ir]
    for target in ("x86_64-unknown-linux-gnu", "x86_64-pc-windows-msvc"):
        subprocess.run(emit + ["--target", target], check=True)
        lines = ir.read_text().splitlines()
        sysv = target.endswith("gnu")
        for name, width, ext in (("u8", "i8", "zeroext"), ("u16", "i16", "zeroext"), ("i8", "i8", "signext"),
                                 ("i16", "i16", "signext"), ("u32", "i32", ""), ("i32", "i32", ""),
                                 ("u64", "i64", ""), ("usize", "i64", ""), ("isize", "i64", "")):
            ret, param = width, width
            if sysv and ext:
                ret, param = f"{ext} {width}", f"{width} {ext}"
            assert f"define {ret} @pruv_abi_id_{name}({param} %a.x) {{" in lines, (target, name)
        a, b = ("i8 zeroext", "i16 signext") if sysv else ("i8", "i16")
        assert (f"define void @pruv_abi_units({a} %a.a, {b} %a.b, i64 %a.c, ptr %a.sid.a, i64 %a.sid.n, ptr %out) {{"
                in lines), target
        # Single-buffer length bound: 2^40 is accepted, anything above (or negative, as unsigned) is not.
        assert "  %ln.p0 = icmp ugt i64 %a.sid.n, 1099511627776" in lines, target
        # The record is shared; each signature independently chooses its output layout.
        mixed = ROOT / "tests/spec/g13_2_result_record_enum_err_mixed.pruv"
        subprocess.run([compiler, mixed, "--backend", "llvm", "--emit", "ll",
                        "--target", target, "-o", ir], check=True)
        contents = ir.read_text()
        for suffix in ("", "__typed"):
            def wrapper(name):
                start = contents.index(f"define void @pruv_abi_{name}{suffix}(")
                return contents[start:contents.index("\n}", start)]
            assert "zext i32" in wrapper("old_tail")
            assert "store %pruv_t_LogTail %result.value, ptr %out" in wrapper("new_tail")
    subprocess.run([compiler, mixed, "--backend", "llvm", "--emit", "ll", "-o", ir], check=True)
    caller = """#include <stdint.h>
extern void pruv_abi_legacy_bytes(int64_t *out);
int main(void) {
    int64_t out[7] = {-1, -1, -1, -1, -1, -1, -1};
    pruv_abi_legacy_bytes(out);
    return !(out[0] == 0 && out[6] == 1);
}
"""
    subprocess.run(["clang", "-O2", ir, ROOT / "pruvc/runtime.c", "-x", "c", "-", "-o", exe],
                   input=caller, text=True, check=True)
    subprocess.run([exe], check=True)
    for flags in ([], ["--trust-callers"]):
        subprocess.run(emit + flags, check=True)
        subprocess.run(["clang", "-O2", "-DPRUV_COUNT_ALLOCS", ir, ROOT / "pruvc/runtime.c",
                        HERE / "winci/c_caller_p12d.c", "-o", exe], check=True)
        normal = subprocess.run([exe], capture_output=True, text=True, check=True)
        balance = normal.stderr.split("pruv-alloc-balance: ")[1].split()
        assert int(balance[0]) > 0 and balance[0] == balance[1], normal.stderr
        for entry in ("two", "one", "braw", "btyped"):
            for n in (-1, 2**40 + 1):
                child = subprocess.run([exe, entry, str(n)], capture_output=True, text=True)
                assert child.returncode == 101 and not child.stdout, child
                assert f"pruv: invalid representation: {n} (array length)" in child.stderr, child
    print("narrow host ABI passed")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--pruvc", type=Path, default=ROOT / "pruvc-rs/target/release/pruvc")
    parser.add_argument("--keep", type=Path)
    args = parser.parse_args()
    if args.keep:
        args.keep.mkdir(parents=True, exist_ok=True)
        check(args.keep, args.pruvc.resolve())
    else:
        with tempfile.TemporaryDirectory(prefix="p12d_") as tmp:
            check(Path(tmp), args.pruvc.resolve())
