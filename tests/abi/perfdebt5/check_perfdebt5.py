#!/usr/bin/env python3
"""Check capacity bounds and take-slot lowering. Use --no-run for IR-only checks.
Runtime cases use Linux x86-64 MAP_NORESERVE for the 2^40-element reserve.
"""
import argparse
import re
import subprocess
import sys
import tempfile
from pathlib import Path

HERE = Path(__file__).resolve().parent
LIMIT = 1 << 40
BAD = "pruv: invalid representation: {} ({})\n"
results = []


def note(name, ok, detail=""):
    results.append((name, ok))
    print(f"{'PASS' if ok else 'FAIL'} {name}{': ' + detail if detail and not ok else ''}")


def function_bodies(ll):
    """name -> body text for every define in an .ll file"""
    out, name, buf = {}, None, []
    for line in ll.splitlines():
        m = re.match(r"define .*?@([\w.$]+)\(", line)
        if m:
            name, buf = m.group(1), []
        elif line == "}" and name:
            out[name] = "\n".join(buf)
            name = None
        elif name:
            buf.append(line)
    return out


def clamps(body):
    """a select that bounds a capacity by 2^40 (the scalar clamp shape in vec_grow / vec_reserve)"""
    return re.search(rf"select i1 %[\w.]+, i64 {LIMIT}, i64 %", body) is not None or \
        re.search(rf"select i1 %[\w.]+, i64 %[\w.]+, i64 {LIMIT}", body) is not None


def ir_checks(pruvc, work):
    ll = work / "enumclamp.ll"
    subprocess.run([pruvc, HERE / "enumclamp.pruv", "--backend", "llvm", "--emit", "ll", "-o", ll], check=True,
                   capture_output=True)
    fns = function_bodies(ll.read_text())
    # vec_grow: the push helper of every element kind clamps the doubled capacity
    for elem in ("Opt", "Pair", "string", "str"):
        body = fns.get(f"pruv_vpush__{elem}")
        note(f"ir.grow_clamp.{elem}", body is not None and clamps(body), "no 2^40 select in the push helper")
    note("ir.deque_grow_clamp.Pair", clamps(fns.get("pruv_dequepush__Pair", "")))
    note("ir.reserve_clamp.view", clamps(fns.get("views__pruv_body", "")))
    # vec_reserve: the reserved capacity is clamped for enum / record / String (grow: Opt, pairs: Pair + String)
    grow = next((b for n, b in fns.items() if n.endswith("_grow__pruv_body")), "")
    pairs = next((b for n, b in fns.items() if n.endswith("_pairs__pruv_body")), "")
    note("ir.reserve_clamp.Opt", clamps(grow), "no 2^40 select after vec_reserve")
    note("ir.reserve_clamp.Pair_and_string", len(re.findall(rf"select i1 %[\w.]+, i64 (%[\w.]+, i64 {LIMIT}|{LIMIT}, i64 %)", pairs)) >= 2,
         "fewer than two 2^40 selects in pairs (Pair and String reserve)")


def run_case(exe, case, code, stdout, stderr):
    p = subprocess.run([exe, case], capture_output=True, text=True)
    ok = (p.returncode, p.stdout, p.stderr) == (code, stdout, stderr)
    note(f"run.{case}", ok, f"want ({code}, {stdout!r}, {stderr!r}) got ({p.returncode}, {p.stdout!r}, {p.stderr!r})")


def runtime_checks(pruvc, root, work):
    runtime = root / "pruvc/runtime.c"
    for name in ("growclamp", "entrychk"):
        subprocess.run([pruvc, HERE / f"{name}.pruv", "--backend", "llvm", "--emit", "ll", "-o", work / f"{name}.ll",
                        "--owned-header", work / f"{name}.h"], check=True, capture_output=True)
    exe = work / "caller"
    subprocess.run(["clang", "-O2", "-Dpruv_node_realloc_v1=perfdebt5_real_realloc_v1",
                    "-Dpruv_regrow_v2=perfdebt5_real_regrow_v2", "-I", runtime.parent,
                    "-c", runtime, "-o", work / "runtime.o"], check=True)
    subprocess.run(["clang", "-O2", "-I", runtime.parent, "-I", work, HERE / "caller.c", work / "growclamp.ll",
                    work / "entrychk.ll", work / "runtime.o", "-o", exe], check=True)
    # S1: a vector reserved past 2^40 by Pruv comes back with cap == 2^40 and passes the raw entry check
    for case in ("rec_reserve", "str_reserve"):
        run_case(exe, case, 0, f"cap {LIMIT}\ncount 1\n", "")
    # S1: the raw C entry still refuses a bad descriptor
    run_case(exe, "bad_cap", 101, "", BAD.format(LIMIT + 1, "cap of owned buffer"))
    run_case(exe, "bad_len", 101, "", BAD.format(3, "len of owned buffer"))
    run_case(exe, "good_rows", 0, "2\n", "")
    # S2: the raw C entry still refuses ill-formed UTF-8 (root String field, Option<String> field, direct String)
    run_case(exe, "bad_name", 101, "", BAD.format(0, "str UTF-8, byte offset"))
    run_case(exe, "bad_got", 101, "", BAD.format(1, "str UTF-8, byte offset"))
    run_case(exe, "bad_text", 101, "", BAD.format(0, "str UTF-8, byte offset"))
    for case, out in (("good_name", "2\n"), ("good_got", "2\n"), ("good_text", "3\n")):
        run_case(exe, case, 0, out, "")
    # S3: one empty descriptor for both take slots stays correct; one shared buffer is refused
    run_case(exe, "same_empty_slot", 0, "20\n", "")
    # review R1: a [u8] reserved past 2^40 turned into a String field keeps cap <= 2^40
    run_case(exe, "tagged", 0, f"outer 4 inner {LIMIT}\ncount 1\n", "")
    run_case(exe, "same_buffer", 101, "", "pruv: requires violated: crate::two_takes: overlapping argument storage\n")


def binding_checks(pruvc, work):
    ll = work / "entrychk.ll"
    subprocess.run([pruvc, HERE / "entrychk.pruv", "--backend", "llvm", "--emit", "ll", "-o", ll,
                    "--rust-bindings", work / "sol.rs"], check=True)
    fns = function_bodies(ll.read_text())
    for name in ("pruv_abi_name_len__typed", "pruv_abi_name_len", "pruv_abi_rows__typed", "pruv_abi_rows",
                 "pruv_abi_two_takes"):
        note(f"ir.exists.{name}", name in fns, "function missing from the IR")
    # S3: the raw wrapper hands the body wrapper-local slots, never the caller's descriptor addresses
    tt = fns.get("pruv_abi_two_takes", "")
    call = next((l for l in tt.splitlines() if "two_takes__pruv_entry(" in l), "")
    note("ir.two_takes_local_slots", "two_takes__pruv_entry(ptr %take.slot.a, ptr %take.slot.b)" in call
         and all(f"%take.slot.{q} = alloca " in tt for q in ("a", "b")),
         f"body called with caller slots: {call.strip()}")
    typed_call = fns.get("pruv_abi_two_takes__typed", "")
    note("ir.two_takes_typed_slots", "two_takes__pruv_entry(ptr %a.a, ptr %a.b)" in typed_call)

    slots = work / "takeslots.ll"
    subprocess.run([pruvc, HERE / "takeslots.pruv", "--backend", "llvm", "--emit", "ll", "-o", slots], check=True)
    ir = slots.read_text()
    signature = next((line for line in ir.splitlines() if line.startswith("define ")
                      and "@slots__pruv_body(" in line), "")
    note("ir.take_string_slot_and_byte_buffer", "ptr noalias %p.a," in signature
         and "ptr %p.b.a," in signature, signature)
    floats = function_bodies(ir).get("pruv_abi_floats", "")
    note("ir.float_take_slot", "load { ptr, i64, i64 }, ptr %v0" in floats
         and "@floats__pruv_body(ptr %take0," in floats)
    bindings = (work / "sol.rs").read_text()
    note("bind.text_type", "pub struct PruvText(" in bindings)
    note("bind.no_bytes_for_string", "pub name: super::pruv_owned::PruvText," in bindings)
    for name in ("name_len", "got_len", "text_len", "two_takes"):
        typed = fns.get(f"pruv_abi_{name}__typed")
        note(f"ir.typed_{name}_no_utf8", typed is not None and "pruv_check_utf8" not in typed)
    raw = fns.get("pruv_abi_name_len", "")
    note("ir.raw_name_len_keeps_utf8", "pruv_check_utf8" in raw, "raw entry lost its UTF-8 check")
    rows_typed = fns.get("pruv_abi_rows__typed", "")
    note("ir.typed_rows_no_owned_check", "pruv_owned_check_v1" not in rows_typed,
         "typed read Vec<record> entry still calls pruv_owned_check_v1")
    rows_raw = fns.get("pruv_abi_rows", "")
    note("ir.raw_rows_keeps_owned_check", "pruv_owned_check_v1" in rows_raw, "raw entry lost its descriptor check")


def main():
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--root", type=Path, default=HERE.parent.parent.parent)
    ap.add_argument("--pruvc", type=Path)
    ap.add_argument("--no-run", action="store_true", help="IR and binding checks only (no linking)")
    a = ap.parse_args()
    pruvc = a.pruvc or a.root / "pruvc-rs/target/release/pruvc"
    with tempfile.TemporaryDirectory(prefix="perfdebt5_") as d:
        work = Path(d)
        ir_checks(pruvc, work)
        binding_checks(pruvc, work)
        if not a.no_run:
            runtime_checks(pruvc, a.root, work)
    failed = [n for n, ok in results if not ok]
    print(f"{len(results) - len(failed)}/{len(results)} pass; failing: {' '.join(failed) or 'none'}")
    sys.exit(1 if failed else 0)


if __name__ == "__main__":
    main()
