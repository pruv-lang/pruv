"""Rust function records, invalidation and replay boundaries."""
import os
from pathlib import Path
import sys

from check_cache import APP, Harness, INFER_OK, attempts, dep_util, strip_cached, single
from store_format import records


# A small resource-sensitive division proof. Priming with addition
# skips 50 checks before the subtraction in the pinned solver.
GRID = """struct Grid {
  first: i64, bands: i64, cols: i64, count: i64, style: i64,
  px: i64, py: i64, pw: i64, ph: i64, sx: i64, sy: i64
}
struct Coding {
  levels: i64, bx: i64, by: i64, lossless: bool, precinct: i64, style: i64, roi: i64, quant: i64
}
struct Component { x: i64, y: i64, end_x: i64, end_y: i64, sx: i64, sy: i64 }
fn grid(b: [u8], spec: Coding, comp: Component, r: i64, first: i64) -> Option<Grid> {
  if r < 0 || r > spec.levels || spec.levels > 16 || comp.x < 0 || comp.x > comp.end_x ||
     comp.y < 0 || comp.y > comp.end_y || comp.end_x > 32768 || comp.end_y > 32768 ||
     comp.sx < 1 || comp.sx > 255 || comp.sy < 1 || comp.sy > 255 { return None; }
  let stride: i64 = 1 << (spec.levels-r);
  if stride < 1 || stride > 65536 { return None; }
  let mut pp: i64 = 255;
  if spec.precinct >= 0 {
    if spec.precinct >= len(b)-r { return None; }
    pp = b[spec.precinct+r];
  }
  let pw: i64 = 1 << (pp%16);
  let ph: i64 = 1 << (pp/16);
  if pw < 1 || ph < 1 || pw > 32768 || ph > 32768 || (r > 0 && (pw == 1 || ph == 1)) { return None; }
  let x: i64 = (comp.x+stride-1)/stride;
  let y: i64 = (comp.y+stride-1)/stride;
  let end_x: i64 = (comp.end_x+stride-1)/stride;
  let end_y: i64 = (comp.end_y+stride-1)/stride;
  let cols: i64 = if x == end_x { 0 } else { (end_x+pw-1)/pw-x/pw };
  return None; }
"""


def counts(result, hits, misses, stores):
    expected = dict(hits=hits, misses=misses, stores=stores)
    assert result.rep and result.rep["function_cache"] == expected, (result.text, result.rep, expected)


def main(h):
    # A mutable local prevents contract expansion (x_auto), so only ensures
    # can prove the caller and the callee body really is hidden.
    source = single().replace("return x + 1;", "let mut y: i64 = x; y = y + 1; return y;")
    source += "pub fn other() -> i64 { return 1; }\n"
    root = h.source(source)
    cache = h.newdir()

    def run(text, expected, flags=(), fail=False):
        root.write_text(text)
        result = h.compile("rs", root, cache, flags)
        assert (result.rc != 0) == fail, result.text
        counts(result, *expected)
        return result

    cold, warm = (0, 3, 3), (3, 0, 0)
    for flags in ([], ["--backend", "llvm", "--emit", "ll"]):
        cache = h.newdir()
        bare = h.compile("rs", root, None, flags)
        assert bare.rc == 0 and bare.gen and "function_cache" not in bare.rep, bare.text
        for expected in (cold, warm):
            r = run(source, expected, flags)
            assert (bare.gen, bare.out, bare.err) == (r.gen, r.out, r.err)
        assert r.counts == dict(hits=0, misses=0, stores=0)
        loops = source + "pub fn scan(a: [i64]) -> i64 { for x in a.iter() { if x > 0 { return x; } } return 0; }\n"
        original = run(loops, (3, 1, 1), flags)
        shifted = run(loops.replace("pub fn f", "\n\n\npub fn f"), (4, 0, 0), flags)
        assert shifted.counts == dict(hits=0, misses=0, stores=0)
        expected = original.gen
        if "llvm" in flags:
            # Only the two lowered LLVM locals carry the tagged source line.
            line = (1 << 32) + loops.count("\n")
            for role in ("end", "i"):
                old = f"__pruv_for_{role}_{line}_".encode()
                assert old in expected
                expected = expected.replace(old, f"__pruv_for_{role}_{line + 3}_".encode())
        assert expected and expected == shifted.gen
        assert shifted.gen == h.compile("rs", root, None, flags).gen
        root.write_text(source)
    refined = ("fn bounded() -> i64 ! alloc { let mut x: i64 | 0..=10 = 0; x = 1; "
               "let mut a: [i64 | 0..=10] = alloc(1, 0); a[0] = x; return a[0]; }\n")
    run(refined, (0, 1, 1))
    run("\n\n\n" + refined, (1, 0, 0))
    bad = refined.replace("x = 1;", "x = 11;")
    run(bad, (0, 1, 0), fail=True)
    moved = run("\n\n\n" + bad, (0, 1, 0), fail=True)
    bare = h.compile("rs", root)
    assert bare.rc == moved.rc and (bare.out, bare.err) == (moved.out, moved.err)
    run("\n\n" + source, warm)
    run(source.replace("return 1;", "return 2;"), (2, 1, 1))
    run(source.replace("y = y + 1;", "y = 1 + y;"), (2, 1, 1))
    run(source.replace("result == x + 1", "result == x + 1 && result > x"), (1, 2, 2))
    weak = source.replace("result == x + 1", "result >= x")
    run(weak, (1, 2, 1), fail=True)
    run(weak, (2, 1, 0), fail=True)
    run(source, cold, ["--infer"])
    run(source, warm, ["--infer"])
    trace = h.trace("rs", root, False, cache)
    assert attempts(trace) and strip_cached(trace) == strip_cached(h.trace("rs", root))
    loops = h.source(INFER_OK)
    flags = ["--infer", "--show-inferred"]
    assert h.compile("rs", loops, cache, ["--infer"]).rc == 0
    shown = h.compile("rs", loops, cache, flags)
    counts(shown, 0, 0, 0)
    assert shown.rc == 0 and shown.err and shown.err == h.compile("rs", loops, None, flags).err

    cache = h.newdir()
    jobs = [h.launch("rs", h.source(source), cache) for _ in range(2)]
    for job in jobs:
        result = h.finish(job)
        assert result.rc == 0, result.text
    assert sorted(name for _, name in records(cache, "fn")) == ["crate::f", "crate::inc", "crate::other"]
    log = next((cache / "pruv-store-1").glob("fn.*.log"))
    log.write_bytes(log.read_bytes()[:-1])
    run(source, (2, 1, 1))
    run(source, warm)
    if os.name == "posix" and os.geteuid() != 0:
        lock = log.parent / "lock"
        lock.chmod(0o444)
        try:
            run(source.replace("return 1;", "return 9;"), (2, 1, 0))
        finally:
            lock.chmod(0o644)
    # G10: first change only the callee interface, then only the type
    # reachable through Pack. Neither edit should invalidate unrelated.
    cache = h.newdir()
    resource = """trusted rust type H = "::std::fs::File" drop ! fs;
struct Pack { file: H, n: i64 }
fn consume(take p: Pack) -> i64 ! fs { let n: i64 = p.n; return n; }
fn caller(take p: Pack) -> i64 ! fs, alloc { return consume(move p); }
fn unrelated() -> i64 { return 1; }
"""
    run(resource, cold)
    run(resource, warm)
    widened = resource.replace("! fs {", "! fs, alloc {")
    run(widened, (1, 2, 2))
    changed = widened.replace("drop ! fs;", "drop ! fs, alloc;")
    run(changed, (1, 2, 2))
    run(changed, warm)

    modules = h.newdir()
    explicit = h.project({"app.pruv": APP, "util.pruv": dep_util()}) / "app.pruv"
    flags = ["--module-cache", str(modules)]
    first = h.compile("rs", explicit, cache, flags)
    assert first.rc == 0 and first.rep["module_cache"]["stores"] == 2, first.text
    counts(first, 0, 2, 2)
    again = h.compile("rs", explicit, cache, flags)
    assert again.rc == 0 and again.rep["module_cache"]["hits"] == 2
    counts(again, 0, 0, 0)
    # No binary-dependent query digests or artificial failures. A partial
    # log must not turn this cold success into verify_resource_limit.
    cache = h.newdir()
    prime = GRID.replace("/pw-x/pw", "/pw+x/pw")
    run(prime, (0, 1, 1))
    recovered = run(GRID, (0, 1, 1))
    assert recovered.counts["hits"] > 0 and recovered.counts["misses"] > 0
    assert recovered.gen == h.compile("rs", root, h.newdir()).gen
    run(GRID, (1, 0, 0))

    # A real counterexample must survive exactly one retry. Keep earlier
    # functions' obligations and discard the failed function's first trace.
    cache = h.newdir()
    invalid = ("fn ok() -> i64 { return 1; }\n"
               "fn bad(x: i64) -> i64 requires x > 0 { assert x >= 1; assert x > 2; return x; }\n")
    run(invalid, (0, 2, 1), fail=True)
    again = run(invalid, (1, 1, 0), fail=True)
    assert again.counts["reruns"] == 1
    trace_cache = h.newdir()
    cold_trace = h.trace("rs", root, False, trace_cache)
    retried = h.trace("rs", root, False, trace_cache)
    assert retried.pop("proof_cache") == {"reruns": 1}
    assert retried == cold_trace and cold_trace["errors"]
    print("function cache passed")


if __name__ == "__main__":
    main(Harness(Path(sys.argv[1]) / "function", sys.argv[sys.argv.index("--rs") + 1]))
