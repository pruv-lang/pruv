#!/usr/bin/env python3
"""Check the pinned Lair frame origin / axis rect code and run proof mutants and perf smoke."""
import argparse
from collections import Counter
import json
import os
from pathlib import Path
from random import Random
import shutil
import subprocess
import sys
import tempfile

sys.dont_write_bytecode = True
HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
sys.path.insert(0, str(REPO / "tests"))
import llvm_lto

PIN = HERE / "lair-lines.json"
CELLS = ("frame_key", "origin_index", "axis_rect", "contains")
GEOMETRY = frozenset(("Q",))
GEOMETRY_MARKER = "\npub struct Quad "
MUTANTS = (
    ("opaque_walks_on", "if f.security_set { return None::<i64>; }", "if f.security_set { return Some::<i64>(i64(at)); }"),
    ("security_after_inherit", "if f.security_http { return Some::<i64>(i64(at)); }", "if f.security_http && !f.about_blank { return Some::<i64>(i64(at)); }"),
    ("url_http_ignored", "if f.url_http { return Some::<i64>(i64(at)); }", "if f.url_http { return None::<i64>; }"),
    ("orphan_blank_has_origin", "if !f.has_parent { return None::<i64>; }\n      if usize(f.parent) >= len(frames) { return None::<i64>; }\n      at = usize(f.parent);",
     "if !f.has_parent { return Some::<i64>(i64(at)); }\n      if usize(f.parent) >= len(frames) { return None::<i64>; }\n      at = usize(f.parent);"),
    ("unparsed_has_origin", "      return None::<i64>;\n    }\n    steps = steps + 1;", "      return Some::<i64>(i64(at));\n    }\n    steps = steps + 1;"),
    ("key_swapped", "u64(target_gen) * 4294967296 + u64(frame_doc)", "u64(frame_doc) * 4294967296 + u64(target_gen)"),
    ("contains_root_skipped", "if at == usize(root) { return true; }", "if at == usize(root) && steps > 0 { return true; }"),
    ("contains_one_level", "    at = usize(f.parent);\n    steps = steps + 1;\n  }\n  return false;\n}\n\npub struct Quad",
     "    return at == usize(root) || usize(f.parent) == usize(root);\n  }\n  return false;\n}\n\npub struct Quad"),
    ("contains_any_ancestor", "if usize(root) >= len(frames) { return false; }", "if usize(root) >= len(frames) { return true; }"),
    ("eps_strict", "gap(q.y0, q.y1) <= 0.5", "gap(q.y0, q.y1) < 0.5"),
    ("height_uses_y1", "let height: f64 = q.y3 - q.y0;", "let height: f64 = q.y3 - q.y1;"),
    ("zero_width_rect", "if width <= 0.0 || height <= 0.0 { return AxisRect::Empty; }", "if width < 0.0 || height < 0.0 { return AxisRect::Empty; }"),
    ("negative_not_tilted", "if width < -0.5 || height < -0.5 { return AxisRect::Tilted; }", "if width < -0.5 || height < -0.5 { return AxisRect::Empty; }"),
)


def run(command, *, payload=None, check=True):
    result = subprocess.run(list(map(str, command)), cwd=HERE, input=payload,
                            text=True, capture_output=True, timeout=240)
    if check and result.returncode:
        raise RuntimeError(f"{command}\n{result.stdout}\n{result.stderr}")
    return result


URLS = ("https://a.example/x", "http://B.Example:8080/y?z", "https://c.example:443/", "http://d.example:80",
        "ftp://e.example/f", "file:///tmp/g", "data:text/html,hi", "not a url", "", "javascript:0",
        "https://user@f.example/path")
SECURITY = ("", "https://A.Example", "http://b.example:81", "null", "://", "https://x/y", "chrome://z", "HTTPS://UP.example",
            "https://", "ftp://h.example")
ABOUT = ("about:blank", "about:srcdoc", "ABOUT:BLANK", "about:blank?x", "about:other", "about:")


def generate():
    cases = []

    def add(op, args):
        cases.append({"op": op, "args": args})

    rng = Random(514302)
    for a, b in ((0, 0), (1, 0), (0, 1), (3, 7), (2**31, 5), (2**32 - 1, 2**32 - 1), (123456, 654321), (7, 2**32 - 1)):
        add("K", [a, b])
    for _ in range(100):
        add("K", [rng.randrange(2**32), rng.randrange(2**32)])

    def frame(parent, so=None, url=None):
        return {"parent": parent, "so": rng.choice(SECURITY) if so is None else so,
                "url": rng.choice(URLS + ABOUT) if url is None else url}

    # every (security origin, url) pair, alone and below an inheriting child
    for so in SECURITY:
        for url in URLS + ABOUT:
            add("O", {"frames": [frame(None, so, url)], "start": 0})
            add("O", {"frames": [frame(None, "https://root.example", "x"), frame(0, so, url)], "start": 1})
    # chains of about:blank frames below different roots, depth 0..17
    for depth in range(18):
        for root_so, root_url in (("https://r.example", "x"), ("", "about:blank"), ("null", "x"), ("", "https://u.example/p"),
                                  ("", "nope")):
            frames = [frame(None, root_so, root_url)]
            for i in range(depth):
                frames.append(frame(i, "", rng.choice(ABOUT[:4])))
            add("O", {"frames": frames, "start": depth})
    # start out of range, parent out of range, parent cycles (TS overflows the stack: port gives None)
    add("O", {"frames": [], "start": 0})
    add("O", {"frames": [frame(None)], "start": 5})
    add("O", {"frames": [frame(None)], "start": -1})
    add("O", {"frames": [frame(9, "", "about:blank")], "start": 0})
    add("O", {"frames": [frame(0, "", "about:blank")], "start": 0})
    add("O", {"frames": [frame(1, "", "about:blank"), frame(0, "", "about:srcdoc")], "start": 0})
    add("O", {"frames": [frame(1, "", "about:blank"), frame(2, "", "about:blank"), frame(0, "", "about:blank")], "start": 1})
    # random forests, parents anywhere
    for _ in range(600):
        n = rng.randrange(1, 12)
        frames = [frame(rng.choice([None] + list(range(n + 1))) if rng.randrange(4) else None,
                        "" if rng.randrange(3) else None) for _ in range(n)]
        add("O", {"frames": frames, "start": rng.randrange(n)})

    # contains: acyclic trees (parents anywhere, no cycles), plus cycles judged by the walk spec
    def tree(n):
        order = list(range(n))
        rng.shuffle(order)
        parents = [None] * n
        for k, node in enumerate(order):
            if k and rng.randrange(5):
                parents[node] = order[rng.randrange(k)]
            elif k and rng.randrange(2):
                parents[node] = n + rng.randrange(3)  # parent frame that does not exist
        return parents

    for n in range(0, 9):
        for _ in range(20 if n else 1):
            parents = tree(n)
            for root in range(-1, n + 1):
                for target in range(0, n + 1):
                    if rng.randrange(max(1, n)) < 2:
                        add("C", {"parents": parents, "root": root, "target": target})
    for _ in range(200):
        n = rng.randrange(1, 40)
        parents = tree(n)
        add("C", {"parents": parents, "root": rng.randrange(n), "target": rng.randrange(n)})
    chain64 = [None] + list(range(63))
    for root, target in ((0, 63), (63, 0), (10, 10), (0, 0), (5, 63), (62, 63), (64, 3), (3, 64)):
        add("C", {"parents": chain64, "root": root, "target": target})
    for parents, root, target in (([0], 0, 0), ([0], 0, 0), ([1, 0], 0, 1), ([1, 0], 1, 0), ([1, 2, 0], 2, 1),
                                  ([1, 2, 0, 0], 3, 0), ([1, 2, 0, 0], 3, 3), ([1, 0, None], 2, 0)):
        add("Y", {"parents": parents, "root": root, "target": target})

    coords = ("NaN", "Infinity", "-Infinity", "0", "-0", "0.5", "-0.5", "0.4999", "0.5001", "1", "-1", "10", "100.25", "-3.5", "1e308")
    base = ["0", "0", "10", "0", "10", "5", "0", "5"]
    add("Q", base)
    for index in range(8):
        for value in coords:
            q = list(base)
            q[index] = value
            add("Q", q)
    for _ in range(500):
        left, top = rng.uniform(-50, 50), rng.uniform(-50, 50)
        w, h = rng.choice((0, 0.25, 0.5, 1, 7.5, -0.25, -0.5, -0.75, 20)), rng.choice((0, 0.25, 0.5, 1, 9, -0.25, -0.5, -0.75, 30))
        jitter = [rng.choice((0, 0, 0.25, 0.5, -0.5, 0.5001, -0.75)) for _ in range(4)]
        q = [left, top, left + w, top + jitter[0], left + w + jitter[1], top + h + jitter[2], left + jitter[3], top + h]
        add("Q", [repr(v) for v in q])
    return cases


def frame_tokens(frames, facts):
    out = []
    for frame, fact in zip(frames, facts):
        parent = frame["parent"]
        parent = -1 if parent is None or parent < 0 else parent
        out += [parent, int(fact["securityHttp"]), int(fact["securitySet"]), int(fact["aboutBlank"]),
                int(fact["urlHttp"]), "=" + fact["text"]]
    return out


def oracle(scratch, lair_copy):
    cases = generate()
    path = scratch / "cases.json"
    path.write_text(json.dumps(cases, allow_nan=False), encoding="utf-8")
    judged = [json.loads(line) for line in run(["node", HERE / "judge.mjs", PIN, lair_copy, path]).stdout.splitlines()]
    if len(judged) != len(cases):
        raise RuntimeError(f"Judge returned {len(judged)} results for {len(cases)} cases")
    expected, lines = [], []
    for case, item in zip(cases, judged):
        op, args = case["op"], case["args"]
        out = item["out"]
        expected.append(str(out))
        if op == "K":
            fields = args
        elif op == "O":
            frames = args["frames"]
            fields = [args["start"] % 2**32, len(frames), *frame_tokens(frames, item["facts"])]
        elif op in ("C", "Y"):
            parents = args["parents"]
            blank = {"securityHttp": 0, "securitySet": 0, "aboutBlank": 0, "urlHttp": 0, "text": ""}
            fields = [args["root"] % 2**32, args["target"] % 2**32, len(parents),
                      *frame_tokens([{"parent": p} for p in parents], [blank] * len(parents))]
        else:
            fields = args
        lines.append("\t".join(map(str, [op, *fields])))
    return cases, expected, "\n".join(lines) + "\n"


def diagnostics(error):
    for line in error.splitlines():
        try:
            item = json.loads(line)
        except ValueError:
            continue
        if isinstance(item, dict):
            yield item


def build(backend, folder, source=None):
    folder.mkdir()
    root = HERE / "root.pruv"
    if source is not None:
        root = folder / "root.pruv"
        root.write_text(source, encoding="utf-8")
        shutil.copyfile(HERE / "pruv.json", root.with_name("pruv.json"))
    compiler = os.environ.get("PRUVC_RS") or REPO / "pruvc-rs/target/release/pruvc"
    rustc = os.environ.get("RUSTC") or shutil.which("rustc") or Path.home() / ".cargo/bin/rustc"
    clang = os.environ.get("CLANG", "clang")
    binding = folder / "solution.rs"
    ir = folder / "solution.ll"

    def compile_pruv(path):
        command = [compiler, path, "--manifest", path.with_name("pruv.json"), "--backend", backend]
        if backend == "llvm":
            command.extend(["--emit", "ll", "-o", ir, "--rust-bindings", binding])
        else:
            command.extend(["--emit", "rs", "-o", binding])
        return run(command, check=False)

    geometry = backend == "rust"
    if not geometry:
        scalar, marker, _ = root.read_text(encoding="utf-8").partition(GEOMETRY_MARKER)
        if not marker:
            raise RuntimeError("Geometry section marker is missing")
        root = folder / "root.pruv"
        root.write_text(scalar + "\n", encoding="utf-8")
        shutil.copyfile(HERE / "pruv.json", root.with_name("pruv.json"))
    result = compile_pruv(root)
    if result.returncode:
        return None, geometry, result.stdout + result.stderr

    extra = []
    if backend == "llvm":
        plan = llvm_lto.plan(rustc, clang)
        print("rs/llvm link: " + (f"ThinLTO ({plan['clang']})" if "clang" in plan
                                 else f"objects ({plan['reason']})"), flush=True)
        extra = llvm_lto.bench_link_args(clang, ir, REPO / "pruvc/runtime.c", rustc=rustc)
    main = folder / "main.rs"
    main.write_text((HERE / "harness.rs").read_text(encoding="utf-8")
                    .replace("@SOL@", str(binding))
                    .replace("@HAND@", str(HERE / "hand/frameorigin.rs")), encoding="utf-8")
    executable = folder / "runner"
    cfg = (["--cfg", "pruv_geometry"] if geometry else []) + (["--cfg", "pruv_llvm"] if backend == "llvm" else [])
    run([rustc, "--edition=2021", "-O", *cfg, main, "-o", executable, *extra])
    return executable, geometry, ""


def compare(executable, geometry, data, *, mutant=False):
    cases, expected, payload = data
    actual = run([executable, "cases"], payload=payload).stdout.splitlines()
    if len(actual) != len(cases):
        raise RuntimeError(f"Runner returned {len(actual)} results for {len(cases)} cases")
    differences = []
    for case, want, line in zip(cases, expected, actual):
        hand, pruv = line.split("\t")
        if not mutant and hand != want:
            differences.append(("hand", case, want, hand))
        port = want if geometry or case["op"] not in GEOMETRY else "-"
        if pruv != port:
            differences.append(("pruv", case, port, pruv))
    return differences


def cases_mode(scratch, data):
    cases, _, _ = data
    counts = Counter(case["op"] for case in cases)
    failed = False
    for backend in ("rust", "llvm"):
        executable, geometry, error = build(backend, scratch / backend)
        if error:
            raise RuntimeError(error)
        diff = compare(executable, geometry, data)
        skipped = 0 if geometry else sum(counts[op] for op in GEOMETRY)
        print(f"rs/{backend}: {len(cases)} hand, {len(cases) - skipped} port, {skipped} hand-only, "
              f"{len(diff)} unexplained differences", flush=True)
        for item in diff[:8]:
            print(item, flush=True)
        failed |= bool(diff)
    print("Cases by entry:", dict(sorted(counts.items())))
    return failed


def mutants_mode(scratch, data):
    source = (HERE / "root.pruv").read_text(encoding="utf-8")
    killed = 0
    for name, old, new in MUTANTS:
        if source.count(old) != 1:
            raise RuntimeError(f"Stale mutant {name}")
        executable, geometry, error = build("rust", scratch / name, source.replace(old, new, 1))
        if any(d.get("stage") == "verify" and d.get("code") == "ensures" for d in diagnostics(error)):
            status = "killed by postcondition"
            killed += 1
        elif error:
            status = f"build failure (uncounted): {error}"
        else:
            diff = compare(executable, geometry, data, mutant=True)
            status = f"killed by {len(diff)} cases" if diff else "SURVIVED"
            killed += bool(diff)
        print(f"{name}: {status}", flush=True)
    print(f"Mutants killed: {killed}/{len(MUTANTS)}")
    return killed != len(MUTANTS)


def ratio(hand, pruv):
    return f"{pruv / hand:.6f}x" if hand else "1.000000x" if not pruv else "inf"


def smoke_sample(executable, cell, lane, rounds):
    command = [executable, "perf", cell, lane, rounds]
    if RSS:
        command = ["/usr/bin/time", "-v", *command]
    result = run(command)
    if RSS:
        rss = [l.split()[-1] for l in result.stderr.splitlines() if "Maximum resident" in l]
        print(f"{cell} {lane}: max RSS {rss[0]} KB", flush=True)
    return tuple(map(int, result.stdout.split()))


def perf_mode(scratch, rounds, selected_backend, selected_cell, selected_lane):
    print(f"Perf smoke: {rounds} rounds, 100k calls/round; Pruv/hand; ns and Rust allocation count")
    for backend in (selected_backend,) if selected_backend else ("rust", "llvm"):
        executable, geometry, error = build(backend, scratch / backend)
        if error:
            raise RuntimeError(error)
        for cell in (selected_cell,) if selected_cell else CELLS:
            if selected_lane:
                if cell == "axis_rect" and not geometry and selected_lane == "pruv":
                    print(f"rs/{backend} {cell}: hand-only (LG-26)")
                    continue
                ns, allocs, checksum = smoke_sample(executable, cell, selected_lane, rounds)
                print(f"rs/{backend} {cell} {selected_lane}: {ns} ns/{allocs} allocs; checksum={checksum}")
                continue
            h_ns, h_alloc, h_check = smoke_sample(executable, cell, "hand", rounds)
            if cell == "axis_rect" and not geometry:
                print(f"rs/{backend} {cell}: hand={h_ns} ns/{h_alloc} allocs (LG-26 hand-only)")
                continue
            p_ns, p_alloc, p_check = smoke_sample(executable, cell, "pruv", rounds)
            if h_check != p_check:
                raise RuntimeError(f"Smoke checksum mismatch: {backend}/{cell}: {h_check} != {p_check}")
            print(f"rs/{backend} {cell}: time={ratio(h_ns, p_ns)} ({h_ns}/{p_ns} ns hand/Pruv), "
                  f"memory={ratio(h_alloc, p_alloc)} ({h_alloc}/{p_alloc} allocs hand/Pruv)", flush=True)


RSS = False


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("mode", choices=("cases", "mutants", "perf"))
    parser.add_argument("--lair-copy", type=lambda value: Path(value).resolve(), default=HERE / "_lair")
    parser.add_argument("--rounds", type=int, default=7)
    parser.add_argument("--backend", choices=("rust", "llvm"))
    parser.add_argument("--cell", choices=CELLS)
    parser.add_argument("--lane", choices=("hand", "pruv", "handnever"))
    parser.add_argument("--rss", action="store_true", help="measure the harness with GNU /usr/bin/time -v")
    args = parser.parse_args()
    global RSS
    RSS = args.rss
    if args.mode != "perf" and any((args.backend, args.cell, args.lane, args.rss)):
        parser.error("--backend, --cell and --lane select perf runs")
    if args.lane and not (args.backend and args.cell):
        parser.error("--lane requires --backend and --cell")
    if args.rounds < 1:
        parser.error("--rounds must be positive")
    with tempfile.TemporaryDirectory(prefix=".frameorigin-", dir=HERE) as temp:
        scratch = Path(temp)
        os.environ["TMPDIR"] = temp
        os.environ["LC_ALL"] = "C"
        tempfile.tempdir = temp
        if args.mode == "perf":
            return perf_mode(scratch, args.rounds, args.backend, args.cell, args.lane)
        data = oracle(scratch, args.lair_copy)
        return cases_mode(scratch, data) if args.mode == "cases" else mutants_mode(scratch, data)


if __name__ == "__main__":
    sys.exit(main())
