#!/usr/bin/env python3
"""Compare the people and invite rules at Lair 512ea1d47 on rs/rust and rs/llvm."""

import argparse
from collections import Counter
import importlib.util
import json
import os
from pathlib import Path
import re
import subprocess
import sys
import tempfile

sys.dont_write_bytecode = True
HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
ROOT = HERE / "root.pruv"
HAND = HERE / "hand/peopleinv.rs"
LAIR = Path(os.environ.get("LAIR_REPO", str(Path.home() / "Projects/lair")))
COMMIT = "512ea1d47"
SOURCES = [Path("src/renderer") / name for name in ("people-ui.ts", "remote-status-text.ts")]
CELLS = {"remaining-tiny": 100_000, "reach-S": 20_000, "here_people-S": 4_096, "here_people-M": 4_096}

MUTANTS = (
    ("remaining_zero", "if left_ms <= 0", "if left_ms < 0"),
    ("days_threshold", "if hours >= 48", "if hours >= 47"),
    ("identity_prefix", 'string_from("…")', 'string_from("...")'),
    ("device_role", "if has_editor(access)", "if !has_editor(access)"),
    ("visible_removed", "if !vec_get::<Person>(people, i).removed {", "if vec_get::<Person>(people, i).removed {"),
    ("here_project", "&& person_has_project(people, i, project)", "&& !person_has_project(people, i, project)"),
    ("invite_project", "if string_eq(project_id, project)", "if !string_eq(project_id, project)"),
    ("reach_no_origins", "if len(web_origins) == 0 { return ReachKind::NoWebOrigin; }",
     "if len(web_origins) == 0 { return ReachKind::Failed; }"),
    ("listen_gate", "if ts_wanted && ts_enabled", "if ts_wanted || ts_enabled"),
    ("notice_title", "out = vec_push::<String>(move out, string_from(title));", 'out = vec_push::<String>(move out, string_from(""));'),
    ("blocked_problem", "if blocked { return Some(string_from(blocked_text)); }",
     "if blocked { return Some(string_from(\"\")); }"),
    ("candidate_project", "&& !person_has_project(people, i, project)",
     "&& person_has_project(people, i, project)"),
    ("who_missing", "  return string_from(new_person);", "  return string_from(who);"),
    ("trim_nbsp", "t[k + 1] == 160", "t[k + 1] == 161"),
    ("device_first", "if len(name) == 0 { return None; }", "if len(name) == 0 { return Some(string_from(\"?\")); }"),
    ("invite_state", "&& vec_get::<Invite>(invites, i).state == InviteState::Open {",
     "&& vec_get::<Invite>(invites, i).state == InviteState::Revoked {"),
    ("draw_warn", "if warn { return DrawKind::FormWarn; }", "if warn { return DrawKind::Form; }"),
)


def command(argv, **kwargs):
    return subprocess.run(argv, text=True, encoding="utf-8", capture_output=True, timeout=600, **kwargs)


def load_module(name, path):
    spec = importlib.util.spec_from_file_location(name, path)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def structure():
    pattern = r"^(pub )?fn (\w+)"
    p, h = (re.findall(pattern, path.read_text(encoding="utf-8"), re.M) for path in (ROOT, HAND))
    print(f"structure: {len(p)} fns, {sum(bool(pub) for pub, _ in p)} pub; diff vs hand = {int(p != h)}")
    if p != h:
        print("Pruv:", p, "\nhand:", h)
    return p != h


def lair_copy(path, work):
    if path is not None:
        return path.resolve()
    dest = work / "lair"
    for source in SOURCES:
        target = dest / source
        target.parent.mkdir(parents=True, exist_ok=True)
        target.write_text(command(["git", "-C", LAIR, "show", f"{COMMIT}:{source}"], check=True).stdout,
                          encoding="utf-8")
    return dest


def judged(path, work, seed, random_count):
    argv = ["node", HERE / "judge.mjs", path]
    cuts = json.loads(command([*argv, "--print-cuts"], check=True).stdout)
    files = [(path / name).read_text(encoding="utf-8").splitlines() for name in SOURCES]
    if not cuts:
        raise RuntimeError("judge emitted no source cuts")
    for cut in cuts:
        lines = cut.split("\n")
        if not lines or not any(src[i:i + len(lines)] == lines for src in files for i in range(len(src))):
            raise RuntimeError(f"not a consecutive pinned source cut: {cut!r}")
    output = command([*argv, str(seed), str(random_count)], check=True).stdout
    rows = [line.split("\t") for line in output.splitlines()]
    if not rows:
        raise RuntimeError("judge emitted no cases")
    counts = Counter()
    for expected, lair, packet in rows:
        counts[packet.split()[0]] += 1
        if expected != lair:
            raise RuntimeError(f"unexpected spec/Lair difference: {expected!r} != {lair!r}: {packet}")
    packet_file = work / "cases.txt"
    packet_file.write_text("".join(packet + "\n" for _, _, packet in rows), encoding="utf-8")
    print(f"judge: {len(cuts)} exact cuts at {COMMIT}; {len(rows)} rows; KD=0; {dict(counts)}")
    return packet_file, [expected for expected, _, _ in rows]


def build(g, llvm_lto, root, backend, out):
    out.mkdir()
    built = g.compile_pruv("rs", str(root), str(out), backend, ["--manifest", str(root.with_name("pruv.json"))])
    if built["rc"]:
        return None, built
    link = []
    if backend == "llvm":
        link = ["--cfg", "llvm", *llvm_lto.bench_link_args(
            os.environ.get("CLANG", "clang"), built["ll"], REPO / "pruvc/runtime.c", rustc=g.RUSTC, native=True)]
    main = out / "main.rs"
    main.write_text((HERE / "harness.rs").read_text(encoding="utf-8")
                    .replace("@SOL@", built["rs"]).replace("@HAND@", str(HAND)), encoding="utf-8")
    exe = out / "runner"
    command([g.RUSTC, "-O", "-C", "target-cpu=native", "--edition=2021", main, "-o", exe, *link], check=True)
    return exe, None


def compare(exe, packet_file, expected):
    rows = command([exe, "cases", packet_file], check=True).stdout.splitlines()
    if len(rows) != len(expected):
        raise RuntimeError(f"runner returned {len(rows)} rows for {len(expected)} cases")
    diffs = []
    for i, (wanted, row) in enumerate(zip(expected, rows), 1):
        hand, pruv = row.split("|")
        for lane, actual in (("hand", hand), ("pruv", pruv)):
            if actual != wanted:
                diffs.append((i, lane, wanted, actual))
    return diffs


def cases(executables, packet_file, expected):
    failed = False
    for backend, exe in executables.items():
        differences = compare(exe, packet_file, expected)
        print(f"rs/{backend}: {len(expected)} cases, {len(differences)} differences")
        for difference in differences[:12]:
            print("DIFF", difference)
        failed |= bool(differences)
    return failed


def mutants(g, llvm_lto, work, packet_file, expected):
    original = ROOT.read_text(encoding="utf-8")
    survivors = []
    for name, old, new in MUTANTS:
        if original.count(old) != 1:
            raise RuntimeError(f"stale mutant {name}")
        folder = work / name
        folder.mkdir()
        root = folder / "root.pruv"
        root.write_text(original.replace(old, new), encoding="utf-8")
        root.with_name("pruv.json").write_bytes(ROOT.with_name("pruv.json").read_bytes())
        exe, error = build(g, llvm_lto, root, "rust", folder / "rust")
        if error:
            codes = [e.get("code", "") for e in error["errors"] if isinstance(e, dict)]
            if not codes or any(c in codes for c in ("verify_unknown", "verify_resource_limit", "verify_timeout")):
                raise RuntimeError(f"{name}: inconclusive compiler failure: {error}")
            print(f"{name}: rejected ({', '.join(codes)})")
            continue
        diffs = compare(exe, packet_file, expected)
        if any(lane == "hand" for _, lane, _, _ in diffs):
            raise RuntimeError(f"{name}: hand differs from the oracle")
        if diffs:
            print(f"{name}: detected ({len(diffs)} cases)")
        else:
            survivors.append(name)
            print(f"{name}: SURVIVED")
    print("mutant survivors:", ", ".join(survivors) or "none")
    return bool(survivors)


def measure(exe, rounds, calls, cell, lane, work):
    # A separate child for each cell/lane. A regular file avoids blocking on a pipe
    # before wait4 and lets the parent reap exactly the child it measures.
    with tempfile.TemporaryFile(mode="w+b", dir=work) as output:
        argv = list(map(str, [exe, "perf", rounds, calls, cell, lane]))
        pid = os.posix_spawn(str(exe), argv, os.environ,
                             file_actions=[(os.POSIX_SPAWN_DUP2, output.fileno(), 1)])
        _, status, usage = os.wait4(pid, 0)
        if os.waitstatus_to_exitcode(status) != 0:
            raise RuntimeError(f"{cell}/{lane} failed with wait status {status}")
        output.seek(0)
        return {**json.load(output), "rss_kib": usage.ru_maxrss}


def ratio(value, base):
    if base == 0:
        return "1.000" if value == 0 else "inf"
    return f"{value / base:.3f}"


def perf(executables, work, rounds):
    print("smoke, PC Linux — ratio = Pruv / hand")
    above = []
    for cell, calls in CELLS.items():
        hand = measure(executables["rust"], rounds, calls, cell, "hand", work)
        print(f"{cell} hand calls={calls} {json.dumps(hand)}")
        for backend, exe in executables.items():
            pruv = measure(exe, rounds, calls, cell, "pruv", work)
            if pruv["check"] != hand["check"]:
                raise RuntimeError(f"{cell} rs/{backend}: checksum differs from hand")
            fields = ("median_ns", "allocs_per_round", "rss_kib")
            ratios = {field: ratio(pruv[field], hand[field]) for field in fields}
            print(f"{cell} rs/{backend} calls={calls} {json.dumps(pruv)} ratio={ratios}")
            for field in fields:
                if pruv[field] > hand[field]:
                    above.append((cell, f"rs/{backend}", field, ratios[field]))
    print("ratios > 1.0x:", json.dumps(above))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--only", choices=("structure", "cases", "mutants", "perf"))
    parser.add_argument("--lair-copy", type=Path)
    parser.add_argument("--seed", type=int, default=1)
    parser.add_argument("--random", type=int, default=4000)
    parser.add_argument("--rounds", type=int, default=9)
    args = parser.parse_args()
    if args.random < 0 or args.rounds < 1:
        parser.error("--random must be nonnegative and --rounds must be positive")
    if args.only == "structure":
        return structure()
    if sys.platform != "linux":
        parser.error("cases, mutants and perf run on the PC Linux lane")
    failed = structure() if args.only is None else False
    common = load_module("peopleinv_common", HERE.parent / "supervisor/common.py")
    llvm_lto = load_module("llvm_lto", REPO / "tests/llvm_lto.py")
    with tempfile.TemporaryDirectory(prefix="work-", dir=HERE) as temp:
        work = Path(temp)
        g, _ = common.configure(work)
        if args.only != "perf":
            packet_file, expected = judged(lair_copy(args.lair_copy, work), work, args.seed, args.random)
        if args.only in (None, "cases", "perf"):
            executables = {}
            for _, backend in common.PAIRS:
                exe, error = build(g, llvm_lto, ROOT, backend, work / backend)
                if error:
                    raise RuntimeError(f"baseline rs/{backend} failed: {error}")
                executables[backend] = exe
            if args.only in (None, "cases"):
                failed |= cases(executables, packet_file, expected)
            if args.only in (None, "perf"):
                perf(executables, work, args.rounds)
        if args.only in (None, "mutants"):
            if args.only == "mutants":
                exe, error = build(g, llvm_lto, ROOT, "rust", work / "baseline")
                if error:
                    raise RuntimeError(f"baseline rs/rust failed: {error}")
                if compare(exe, packet_file, expected):
                    raise RuntimeError("baseline rs/rust differs from the oracle")
            if not failed:
                failed |= mutants(g, llvm_lto, work, packet_file, expected)
    return failed


if __name__ == "__main__":
    try:
        raise SystemExit(main())
    except subprocess.CalledProcessError as error:
        print(error, error.stdout, error.stderr, file=sys.stderr)
        raise SystemExit(1)
