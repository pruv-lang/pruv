"""Boundary tests for the shared codegen constants, run on the selected compiler.

The numbers below are hard-coded on purpose (never read from pruvc/data/*.json), so a wrong
JSON value makes this test fail.

    INLINE_SMALL=8   (inline_policy.json; SPEC R-7-3: small or single call site, no copy budget)
    MAX_TYPE_APPS=4096, MAX_TYPE_NODES=65536   (mono_limits.json)

Usage: python tests/check_codegen_boundaries.py WORK (--py|--rs) PATH
"""
from pathlib import Path
import json
import re
import shutil
import subprocess
import sys

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import compiler_driver as CD  # noqa: E402

INLINE_SMALL = 8
LARGE_BODY = 1501
MAX_TYPE_APPS = 4096
MAX_TYPE_NODES = 65536


def inline_source(lines, sites):
    """probe has a body of exactly `lines` Rust lines and is called from `sites` call sites."""
    lets = "\n".join(f"  let v{i}: i64 = x;" for i in range(lines - 1))
    calls = "\n".join(f"  let r{i}: i64 = probe(0);" for i in range(sites))
    return (f"fn probe(x: i64) -> i64 {{\n{lets}\n  return x;\n}}\n"
            f"fn caller() -> i64 {{\n{calls}\n  return 0;\n}}\n")


def apps_source(n):
    """n distinct applications of a 13-parameter generic struct (bool/i64 per bit of the index)."""
    params = ", ".join(f"T{b}" for b in range(13))
    parts = [f"struct Tag<{params}> {{ id: i64 }}"]
    for start in range(0, n, 64):
        parts.append(f"fn block{start}() -> i64 {{")
        for i in range(start, min(start + 64, n)):
            args = ", ".join("bool" if (i >> b) & 1 else "i64" for b in range(13))
            parts.append(f"  let v{i}: Tag<{args}> = Tag::<{args}> {{ id: 0 }};")
        parts.append("  return 0;\n}")
    return "\n".join(parts)


def nodes_source(wrappers):
    """d15's T is 65535 nodes; each Option wrapper adds one node."""
    parts = ["struct P<A, B> { a: A, b: B }", "fn leaf<T>() -> i64 { return 0; }"]
    arg = "Option<" * wrappers + "T" + ">" * wrappers
    parts.append(f"fn d15<T>() -> i64 {{ return leaf::<{arg}>(); }}")
    for i in reversed(range(15)):
        parts.append(f"fn d{i}<T>() -> i64 {{ return d{i+1}::<P<T,T>>(); }}")
    parts.append("fn root() -> i64 { return d0::<i64>(); }")
    return "\n".join(parts)


def compile_case(drv, work, name, source):
    d = work / "codegen_boundaries" / name
    if d.exists():
        shutil.rmtree(d)
    d.mkdir(parents=True, exist_ok=True)
    src, out = d / "src.pruv", d / "out.rs"
    src.write_text(source)
    res = drv.run(drv.argv(src, out, ["--no-verify"], "rust"), timeout=600)
    return res, out


def diagnostics(res):
    diags = []
    for line in res.stdout.splitlines():
        try:
            d = json.loads(line)
        except ValueError:
            continue
        if isinstance(d, dict):
            diags.append(d)
    return diags


def check_inline(drv, work, name, lines, sites, expect):
    res, out = compile_case(drv, work, name, inline_source(lines, sites))
    assert res.returncode == 0, f"exit {res.returncode} (expected 0): {res.stdout}{res.stderr}"
    text = out.read_text()
    found = re.findall(r"^(#\[inline(?:\(always\))?\])\n(?:pub )?fn probe\(", text, re.M)
    assert len(found) == 1, f"expected exactly one attribute before probe, got {found}"
    assert found[0] == expect, f"expected {expect}, got {found[0]}"


def check_apps_ok(drv, work, name):
    res, out = compile_case(drv, work, name, apps_source(MAX_TYPE_APPS))
    assert res.returncode == 0, f"exit {res.returncode} (expected 0): {res.stdout[-600:]}{res.stderr[-600:]}"
    n = len(re.findall(r"^(?:pub )?struct pruv_g3_t_", out.read_text(), re.M))
    assert n == MAX_TYPE_APPS, f"expected {MAX_TYPE_APPS} specialized struct definitions, got {n}"


def check_limit_reject(drv, work, name, source, fragment):
    res, _ = compile_case(drv, work, name, source)
    assert res.returncode == 1, f"exit {res.returncode} (expected 1): {res.stdout[-600:]}{res.stderr[-600:]}"
    diags = diagnostics(res)
    good = [d for d in diags if d.get("stage") == "codegen" and d.get("code") == "specialization_limit"
            and fragment in str(d.get("message", ""))]
    assert good, (f"expected stage=codegen code=specialization_limit message containing {fragment!r}; "
                  f"got {[(d.get('stage'), d.get('code'), str(d.get('message'))[:120]) for d in diags]}")


def check_nodes_ok(drv, work, name):
    res, out = compile_case(drv, work, name, nodes_source(1))
    assert res.returncode == 0, f"exit {res.returncode} (expected 0): {res.stdout[-600:]}{res.stderr[-600:]}"
    assert out.exists(), "out.rs not written"


def check_edition_2024(drv, work):
    """Compile the generated FFI declarations and exports, including cfg-gated Wasm glue."""
    work.mkdir(parents=True, exist_ok=True)
    rustc = shutil.which("rustc") or Path.home() / ".cargo/bin/rustc"

    def emit(src, name, markers, *flags, llvm=False):
        out = work / (name + ".rs")
        args = (["--emit", "ll", "-o", work / (name + ".ll"), "--rust-bindings", out]
                if llvm else ["--emit", "rs", "-o", out])
        subprocess.run([drv.path, src, "--no-verify", *args, *flags], check=True)
        text = out.read_text(encoding="utf-8")
        for marker in markers:
            assert marker in text, (name, marker)
        assert not re.search(r'(?<!unsafe )extern "(?:C|system)" \{', text), name
        # Type-check the portable glue on the host without requiring a wasm32 target.
        if name == "wasm":
            guard = '#[cfg(target_arch = "wasm32")]\n'
            assert text.count(guard) == 1
            out.write_text(text.replace(guard, ""), encoding="utf-8")
        subprocess.run([rustc, "--edition=2024", "--crate-type=lib", "--emit=metadata",
                        "--out-dir", work, out], check=True)

    find = HERE / "runtime/sdl32_rt_find_byte.pruv"
    emit(find, "wasm", ["fn memchr(", "fn pruv_w_probe("], "--wasm-glue", work / "glue.mjs")
    emit(HERE / "g10_proc/frontend/borrows.pruv", "proc", ["fn signal(signum:"])
    emit(HERE / "g10_async/frontend/relay.pruv", "relay",
         ["fn signal(signum:", "fn poll(", "fn WriteFile("])
    emit(HERE / "g7/frontend/pub_single_file.pruv", "parallel", ["fn pruv_g7_v1_run("], llvm=True)
    emit(HERE / "runtime/s5_call.pruv", "cost", ["fn pruv_panic_cost("], llvm=True)
    emit(HERE / "runtime/g10p_tree.pruv", "tree", ["fn pruv_copy_v2("], llvm=True)
    emit(HERE / "runtime/lg1_g2_string_str.pruv", "trusted", ["mod pruv_g6_alloc {"], llvm=True)
    src = work / "entry.pruv"
    src.write_text("""pub fn pass_vec(take x: Vec<f64>) -> Vec<f64> ! alloc { return move x; }
pub fn lower(s: str) -> String ! alloc { return s.to_lowercase(); }
""")
    emit(src, "wrapper", ["fn entry(", "fn pruv_copy_v2("], llvm=True)
    manifest = work / "pruv.json"
    manifest.write_text(json.dumps(dict(name="edtest", version="0.1.0", root=src.name, raw_entries="c")))
    src.write_text("""pub fn calc(st: [i64], x: i64) -> i64 ! alloc {
  let m: HashMap<i64, i64> = map_new::<i64, i64>();
  let a: Option<i64> = map_get::<i64, i64>(m, x);
  return x;
}
""")
    emit(src, "handle", ["__pruv_handle_new(", "__pruv_g6_bridge_v1:"], "--manifest", manifest, llvm=True)

    # A 32-bit sum would wrap before comparing it with the length cap.
    sizes = work / "sizes.pruv"
    sizes.write_text("""const CAPS: [usize; 2] = [1, 4294967296];
pub fn cell(n: usize) -> bool requires n <= 4294967295 { return n + CAPS[0] == CAPS[1]; }
pub fn unit() -> usize { return CAPS[0]; }
pub fn over(n: usize, m: usize) -> bool
  requires n <= 1099511627776 && m <= 1099511627776
{ return n + m > 1099511627776; }
pub fn below(n: isize) -> bool { return -2147483649 > n; }
pub fn fits(n: usize) -> bool { return n == 4294967295; }
pub fn wide(n: usize) -> u64 requires n <= 10 { return u64(n + 1099511627776); }
pub fn value(n: usize) -> bool ! alloc {
  let m: HashMap<i64, i64> = map_new::<i64, i64>();
  return (match map_get::<i64, i64>(m, 1) { Some(x) => n, None => usize(0) }) > 4294967296;
}
pub fn same(n: usize) -> bool requires n <= 4294967295 { return usize(n + 1) == 4294967296; }
pub fn real(n: usize) -> f64 requires n <= 10 { return f64(n + 4294967296); }
pub fn pair(n: usize, b: bool) -> bool {
  return (match (b, n) { (true, x) => x, _ => usize(0) }) < 4294967296;
}
""")
    out = work / "sizes.rs"
    exe = work / ("sizes.exe" if sys.platform == "win32" else "sizes")
    for flags in ([], ["--no-verify"]):
        subprocess.run([drv.path, sizes, "--emit", "rs", "-o", out, *flags], check=True)
        text = out.read_text(encoding="utf-8")
        assert "4294967295usize" in text and "1099511627776usize" not in text
        assert "(-2147483649i64) > (n as i64)" in text
        assert "size out of range" not in text
        assert ("pruv_add_u64((n as u64), 1u64)" if flags else "((n as u64) + 1u64)") in text
        assert ("pruv_add_u64((n as u64), (m as u64))" if flags else
                "((n as u64) + (m as u64))") in text
        with out.open("a", encoding="utf-8") as f:
            f.write("""
fn main() {
    assert_eq!(unit(), 1);
    assert!(cell(u32::MAX as usize));
    assert!(same(u32::MAX as usize));
    assert_eq!(real(1), 4294967297.0);
    assert!(pair(1, true));
    assert!(!value(1));
    assert!(fits(u32::MAX as usize));
    assert_eq!(wide(1), (1u64 << 40) + 1);
    #[cfg(target_pointer_width = "64")]
    {
        let cap = 1usize << 40;
        assert!(!over(cap - 1, 1));
        assert!(over(cap - 1, 2));
        assert!(below(-2147483650));
    }
}
""")
        subprocess.run([rustc, "--edition=2024", out, "-o", exe], check=True)
        subprocess.run([exe], check=True)


def main(work, kind, path):
    work = Path(work)
    drv = CD.make_driver(kind, path)
    cases = [
        ("inline_small_8", lambda n: check_inline(drv, work, n, INLINE_SMALL, 189, "#[inline(always)]")),
        ("inline_small_9", lambda n: check_inline(drv, work, n, INLINE_SMALL + 1, 189, "#[inline]")),
        ("inline_single_site_large", lambda n: check_inline(drv, work, n, LARGE_BODY, 1, "#[inline(always)]")),
        ("inline_two_sites_large", lambda n: check_inline(drv, work, n, LARGE_BODY, 2, "#[inline]")),
        ("type_apps_4096", lambda n: check_apps_ok(drv, work, n)),
        ("type_apps_4097", lambda n: check_limit_reject(
            drv, work, n, apps_source(MAX_TYPE_APPS + 1),
            f"more than {MAX_TYPE_APPS} distinct generic type applications")),
        ("type_nodes_65536", lambda n: check_nodes_ok(drv, work, n)),
        ("type_nodes_65537", lambda n: check_limit_reject(
            drv, work, n, nodes_source(2), f"more than {MAX_TYPE_NODES} nodes")),
    ]
    if kind == "rs":
        cases.append(("edition_2024", lambda n: check_edition_2024(drv, work / "codegen_boundaries" / n)))
    failures = []
    for name, fn in cases:
        try:
            fn(name)
            print(f"{name}: OK")
        except AssertionError as e:
            print(f"{name}: FAIL {e}")
            failures.append(name)
    print(f"{len(cases) - len(failures)}/{len(cases)} boundary cases OK")
    return 1 if failures else 0


if __name__ == "__main__":
    if len(sys.argv) != 4 or sys.argv[2] not in ("--py", "--rs"):
        sys.exit("usage: check_codegen_boundaries.py WORK (--py|--rs) PATH")
    sys.exit(main(sys.argv[1], sys.argv[2][2:], sys.argv[3]))
