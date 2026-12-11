#!/usr/bin/env python3
"""Check the pinned Lair approval card and run proof mutants and perf smoke."""
import argparse
from collections import Counter
from itertools import product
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

LAIR_COMMIT = "fc7754176"
LAIR_REPO = Path(os.environ.get("LAIR_REPO", Path.home() / "Projects/lair"))
PIN = HERE / "lair-lines.json"
CELLS = ("file_size", "clamp_rect", "remember_of", "fill_summary")
STRUCTURE_GAP = "fill_summary: LMAPPLAN218-G1"
MUTANTS = (
    ("agent_for_any_status", "status == ApprovalStatus::Accepted && next_agent", "next_agent"),
    ("agent_without_next", "status == ApprovalStatus::Accepted && next_agent",
     "status == ApprovalStatus::Accepted"),
    ("expired_pending", "return StatusKind::Expired;", "return StatusKind::Pending;"),
    ("project_all_label", "return ScopeLabel::Empty;", "return ScopeLabel::Project;"),
    ("once_project_label", "return ScopeLabel::Once;", "return ScopeLabel::Project;"),
    ("remember_other", "remember == RememberFlag::True", "remember != RememberFlag::False"),
    ("code_default", "return FillSummary::CodeDefault;", "return FillSummary::CodeKinds;"),
    ("section_ignored", "if has_section {", "if !has_section {"),
    ("profile_default", "return FillSummary::LoginDefaultCount;", "return FillSummary::KindsCount;"),
    ("b_boundary", "bytes < 1024 {", "bytes <= 1024 {"),
    ("kb_half_down", "(bytes + 512)", "(bytes + 511)"),
    ("mb_half_down", "bytes * 10 + 524288", "bytes * 10 + 524287"),
    ("gb_half_down", "bytes * 10 + 536870912", "bytes * 10 + 536870911"),
    ("width_ignores_x", "cap(unit(r.width), 1.0 - x)", "unit(r.width)"),
    ("height_uses_x", "cap(unit(r.height), 1.0 - y)", "cap(unit(r.height), 1.0 - x)"),
    ("nonfinite_not_zero", "!f64_is_finite(value) || value <= 0.0", "value <= 0.0"),
)

def run(command, *, payload=None, check=True):
    result = subprocess.run(list(map(str, command)), cwd=HERE, input=payload,
                            text=True, capture_output=True, timeout=240)
    if check and result.returncode:
        raise RuntimeError(f"{command}\n{result.stdout}\n{result.stderr}")
    return result


def generate():
    cases = []

    def add(op, *args, fixed=True):
        cases.append({"op": op, "args": args, "fixed": fixed})

    for status, next_agent in product(("pending", "accepted", "declined", "expired"), (None, "agent")):
        add("H", status, next_agent)
    for scope in ("once", "project", "project-all"):
        add("S", scope)
    for approval in ({}, {"browserAction": {}}, {"browserAction": None}):
        add("R", approval)
    for value in (True, False, 1, "true", None, [], {}):
        add("R", {"browserAction": {"remember": value}})
    for part, kinds, section in product(
        ("code", "login", "profile"), ([], ["email", "name"]), (None, "shipping", "")
    ):
        fill = {"part": part, "kinds": kinds, "count": 7}
        if section is not None:
            fill["section"] = section
        add("F", fill)

    max_bytes = 2**53 - 1
    boundaries = (1024, 1536, 2**20, 2**30, 2**20 + 2**18, 2**30 + 2**28,
                  max_bytes - 2, 2**52 + 2**28, 1023 * 1024 + 512)
    for size in sorted({0, 1, 1023, max_bytes} | {n + d for n in boundaries for d in range(-2, 3)}):
        add("B", size)

    rng = Random(514252)
    for left, right in ((0, 1024), (1024, 2**20), (2**20, 2**30), (2**30, 2**53)):
        for _ in range(200):
            add("B", rng.randrange(left, right), fixed=False)
    # Neighbors of toFixed ties, including large GB quotients where multiplying a
    # binary64 value by ten can round a near-tie onto the midpoint.
    for divisor in (2**20, 2**30):
        for _ in range(50):
            tenths = rng.randrange(10, 10240 if divisor == 2**20 else 10 * 2**23 - 1)
            near_half = (2 * tenths + 1) * divisor // 20
            for offset in (-1, 0, 1):
                add("B", near_half + offset, fixed=False)

    coords = ("NaN", "Infinity", "-Infinity", "-0", "-1", "0", "5e-324",
              "0.25", "0.75", "1", "1.0000000000000002", "2", "1.7976931348623157e308")
    for value, axis in product(coords, range(4)):
        rect = ["0.25", "0.75", "0.9", "0.8"]
        rect[axis] = value
        add("C", rect)
    for _ in range(300):
        add("C", [rng.choice(coords) if rng.randrange(3) == 0 else repr(rng.uniform(-1, 2))
                  for _ in range(4)], fixed=False)
    return cases


def tokens(case):
    op, args = case["op"], case["args"]
    if op == "H":
        fields = [args[0], args[1] == "agent"]
    elif op == "R":
        action = args[0].get("browserAction") or {}
        value = action.get("remember")
        fields = ["absent" if "remember" not in action else
                  "true" if value is True else "false" if value is False else "other"]
    elif op == "F":
        fill = args[0]
        fields = [fill["part"] == "code", not fill["kinds"], bool(fill.get("section"))]
    elif op == "C":
        fields = args[0]
    else:
        fields = args
    return "\t".join([op, *(str(value).lower() if isinstance(value, bool) else str(value) for value in fields)])


def oracle(scratch, lair_copy):
    if lair_copy is None:
        lair_copy = scratch / "lair"
        for relative in json.loads(PIN.read_text(encoding="utf-8")):
            target = lair_copy / relative
            target.parent.mkdir(parents=True, exist_ok=True)
            target.write_bytes(subprocess.check_output(
                ["git", "-C", LAIR_REPO, "show", f"{LAIR_COMMIT}:{relative}"]))
    cases = generate()
    path = scratch / "cases.json"
    path.write_text(json.dumps(cases, allow_nan=False), encoding="utf-8")
    expected = run(["node", HERE / "judge.mjs", PIN, lair_copy, path]).stdout.splitlines()
    if len(expected) != len(cases):
        raise RuntimeError(f"Judge returned {len(expected)} results for {len(cases)} cases")
    return cases, expected, "\n".join(map(tokens, cases)) + "\n"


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

    result = compile_pruv(root)
    if result.returncode:
        return None, result.stdout + result.stderr

    extra = []
    if backend == "llvm":
        plan = llvm_lto.plan(rustc, clang)
        print("rs/llvm link: " + (f"ThinLTO ({plan['clang']})" if "clang" in plan
                                 else f"objects ({plan['reason']})"), flush=True)
        extra = llvm_lto.bench_link_args(clang, ir, REPO / "pruvc/runtime.c", rustc=rustc)
    main = folder / "main.rs"
    main.write_text((HERE / "harness.rs").read_text(encoding="utf-8")
                    .replace("@SOL@", str(binding))
                    .replace("@HAND@", str(HERE / "hand/approvalcard.rs")), encoding="utf-8")
    executable = folder / "runner"
    run([rustc, "--edition=2021", "-O", main, "-o", executable, *extra])
    return executable, ""


def compare(executable, data, *, mutant=False):
    cases, expected, payload = data
    actual = run([executable, "cases"], payload=payload).stdout.splitlines()
    if len(actual) != len(cases):
        raise RuntimeError(f"Runner returned {len(actual)} results for {len(cases)} cases")
    differences = []
    for case, want, line in zip(cases, expected, actual):
        hand, pruv = line.split("\t")
        if not mutant and hand != want:
            differences.append(("hand", case, want, hand))
        if pruv != want:
            differences.append(("pruv", case, want, pruv))
    return differences


def cases_mode(scratch, data):
    cases, _, _ = data
    counts = Counter(case["op"] for case in cases)
    failed = False
    for backend in ("rust", "llvm"):
        executable, error = build(backend, scratch / backend)
        if error:
            raise RuntimeError(error)
        diff = compare(executable, data)
        fixed = sum(case["fixed"] for case in cases)
        print(f"rs/{backend}: {len(cases)} hand, {len(cases)} port, {fixed} fixed per lane, "
              f"{len(diff)} unexplained differences", flush=True)
        for item in diff[:8]:
            print(item, flush=True)
        failed |= bool(diff)
    fixed_counts = Counter(case["op"] for case in cases if case["fixed"])
    print("Cases by entry (fixed/total):", {op: f"{fixed_counts[op]}/{n}" for op, n in sorted(counts.items())})
    print("Fixed scopes:", [case["args"][0] for case in cases if case["op"] == "S" and case["fixed"]])
    return failed


def mutants_mode(scratch, data):
    source = (HERE / "root.pruv").read_text(encoding="utf-8")
    killed = 0
    for name, old, new in MUTANTS:
        if source.count(old) != 1:
            raise RuntimeError(f"Stale mutant {name}")
        executable, error = build("rust", scratch / name, source.replace(old, new, 1))
        if any(d.get("stage") == "verify" and d.get("code") == "ensures" for d in diagnostics(error)):
            status = "killed by postcondition"
            killed += 1
        elif error:
            status = f"build failure (uncounted): {error}"
        else:
            diff = compare(executable, data, mutant=True)
            status = f"killed by {len(diff)} cases" if diff else "SURVIVED"
            killed += bool(diff)
        if name == "project_all_label":
            if error or not any(case["op"] == "S" and case["fixed"] and case["args"][0] == "project-all"
                                for _, case, _, _ in diff):
                raise RuntimeError("The project-all regression did not fail its fixed scope case")
            status += " (including fixed S project-all)"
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
    print(f"Perf smoke: {rounds} rounds, 1M calls/round; Pruv/hand; ns and Rust allocation count")
    for backend in (selected_backend,) if selected_backend else ("rust", "llvm"):
        executable, error = build(backend, scratch / backend)
        if error:
            raise RuntimeError(error)
        for cell in (selected_cell,) if selected_cell else CELLS:
            if selected_lane:
                ns, allocs, checksum = smoke_sample(executable, cell, selected_lane, rounds)
                print(f"rs/{backend} {cell} {selected_lane}: {ns} ns/{allocs} allocs; checksum={checksum}")
                continue
            h_ns, h_alloc, h_check = smoke_sample(executable, cell, "hand", rounds)
            p_ns, p_alloc, p_check = smoke_sample(executable, cell, "pruv", rounds)
            if h_check != p_check:
                raise RuntimeError(f"Smoke checksum mismatch: {backend}/{cell}: {h_check} != {p_check}")
            print(f"rs/{backend} {cell}: time={ratio(h_ns, p_ns)} ({h_ns}/{p_ns} ns hand/Pruv), "
                  f"memory={ratio(h_alloc, p_alloc)} ({h_alloc}/{p_alloc} allocs hand/Pruv)", flush=True)


RSS = False


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("mode", choices=("cases", "mutants", "perf"))
    parser.add_argument("--lair-copy", type=lambda value: Path(value).resolve(), default=None)
    parser.add_argument("--rounds", type=int, default=7)
    parser.add_argument("--backend", choices=("rust", "llvm"))
    parser.add_argument("--cell", choices=CELLS)
    parser.add_argument("--lane", choices=("hand", "pruv"))
    parser.add_argument("--rss", action="store_true", help="measure the harness with GNU /usr/bin/time -v")
    args = parser.parse_args()
    global RSS
    RSS = args.rss
    if args.mode != "perf" and any((args.backend, args.cell, args.lane, args.rss)):
        parser.error("--backend, --cell and --lane select perf runs")
    if args.lane and not (args.backend and args.cell):
        parser.error("--lane requires --backend and --cell")
    if args.mode == "perf" and STRUCTURE_GAP:
        parser.error(f"performance is held by {STRUCTURE_GAP}")
    if args.rounds < 1:
        parser.error("--rounds must be positive")
    with tempfile.TemporaryDirectory(prefix=".approvalcard-", dir=HERE) as temp:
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
