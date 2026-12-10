"""LMAP-NH / LMAP-ABP differential gate: Node judges cases on the Lair source at the pinned commit; hand Rust and Pruv
are compared on rs/rust and rs/llvm; mutants of root.pruv; a structure check; an optional perf smoke.
usage: run.py [--only structure|cases|mutants|perf] [--seed N] [--random N] [--perf] [--rounds N] [--lair-copy DIR]"""
import argparse
import hashlib
import importlib.util
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys
import tempfile

sys.dont_write_bytecode = True
HERE = Path(__file__).resolve().parent
HAND = HERE / "hand/grokjudge.rs"
ROOT = HERE / "root.pruv"
COMPILER = HERE.parents[2] / "pruvc-rs/target/release/pruvc"
LAIR = Path(os.environ.get("LAIR_REPO", str(Path.home() / "Projects/lair")))
LAIR_COMMIT = 'dc75b4738'

# Judged Lair files and the names judged in them:
#   src/backend/grok-worker.ts: READ_TOOLS, WEB_TOOLS, workerWebOn, WRITE_TOOLS, WRITE_FIELDS, COMMAND_TOOL,
#     MAX_COMMAND, MAX_FAILURES, MAX_FAILURE_TEXT, workerBoundary, ACP_KIND, acpTarget, abortError, judgeWrite, judge
#   src/shared/delegation-types.ts: DELEGATION_ACTIVITY_TARGET_MAX
#   src/shared/schedule-lists.ts: WORKER_ACTIVITY_KINDS (the order of `Kind`)
# (path, first line, last line, sha256 of those lines joined by '\n'): asserted before the judge runs.
RANGES = [
    ("src/backend/grok-worker.ts", 39, 127, "f63278cd349aca15f178be195c66a12c766ae0db44fb5f820498bf095a34039c"),
    ("src/shared/delegation-types.ts", 67, 67, "2dfd01edac336d547de31392056a870fe802c1b4f40df8593b8f6c983ad0d971"),
    ("src/shared/schedule-lists.ts", 19, 19, "ee9b1be56c4381f5d7f8d9130b51f7cb543578e190e3b81ab17a59b1f7e458f8"),
]

# name -> edits of root.pruv, each (text that occurs once, replacement)
GENERATE = "    if mode == Mode::Generate { return Verdict::TextOnly; }\n"
WRITE = """            if mode == Mode::Write && (t == Tool::Write || t == Tool::SearchReplace) {
                if truncated { return Verdict::TooLong; }
                match raw {
                    Raw::Missing => { return Verdict::NeedPath; }
                    Raw::NonText => { return Verdict::Outside; }
                    Raw::Text(_) => { return Verdict::CheckWrite; }
                }
            }
"""
WEB = """            if t == Tool::WebSearch || t == Tool::WebFetch {
                if web_on { return Verdict::Allow; }
                return Verdict::Unavailable;
            }
"""
READS = "            if t != Tool::ReadFile && t != Tool::ListDir && t != Tool::Grep { return Verdict::Unavailable; }\n"
FILE_TARGET = "    if len(file_path) > 0 { return Some(Target { field: TargetField::FilePath, end: kept_end(file_path) }); }\n"
PATH_TARGET = "    if len(path) > 0 { return Some(Target { field: TargetField::Path, end: kept_end(path) }); }\n"
FILE_WRITE = """    match file_path {
        Raw::Missing => {}
        _ => { return Some(WriteField::FilePath); }
    }
"""
PATH_WRITE = """    match path {
        Raw::Missing => {}
        _ => { return Some(WriteField::Path); }
    }
"""
MUTANTS = (
    ("generate-after-web", ((GENERATE, ""), (WEB, WEB + GENERATE))),
    ("write-after-tool-filter", ((WRITE, ""), (READS, READS + WRITE))),
    ("grep-needs-path", (("                    if t == Tool::Grep { return Verdict::Allow; }\n", ""),)),
    ("approval-shell-allowed", (("if shell_approval && t == Tool::RunTerminalCommand { return Verdict::Unavailable; }",
                                 "if shell_approval && t == Tool::RunTerminalCommand { return Verdict::Allow; }"),)),
    ("tilde-ignored", (("if len(bytes) > 0 && bytes[0] == 126 { return true; }",
                        "if len(bytes) > 0 && bytes[0] == 127 { return true; }"),)),
    ("percent-ignored", (("if byte == 36 || byte == 37 { return true; }", "if byte == 36 { return true; }"),)),
    ("cut-501", (("    let limit: usize = acp_target_max();\n", "    let limit: usize = 501;\n"),)),
    ("check-shell-cell", (("return Boundary { read_files: Guard::App, read_shell: Guard::Open,",
                           "return Boundary { read_files: Guard::App, read_shell: Guard::EngineRule,"),)),
    ("delete-not-edit", (('    if string_eq(kind, "delete") { return Kind::Edit; }\n', ""),)),
    ("target-path-before-file", ((FILE_TARGET + PATH_TARGET, PATH_TARGET + FILE_TARGET),)),
    ("write-path-first", ((FILE_WRITE + PATH_WRITE, PATH_WRITE + FILE_WRITE),)),
    ("research-web-open-always", (("            if web { page = Guard::Open; }\n",
                                   "            page = Guard::Open;\n"),)),
)


def command(*args, allowed=(0,)):
    result = subprocess.run(list(map(str, args)), capture_output=True, timeout=900)
    if result.returncode not in allowed:
        details = (result.stdout + result.stderr).decode(errors="replace")
        raise RuntimeError(f"{args[0]} exited {result.returncode}\n{details}")
    return result


def lair_copy(work, given):
    """The pinned sources (from --lair-copy or git), with every judged range checked by number and sha256."""
    copy = given.resolve() if given else work / "lair"
    for path in dict.fromkeys(r[0] for r in RANGES):
        if not given:
            (copy / path).parent.mkdir(parents=True, exist_ok=True)
            (copy / path).write_bytes(command("git", "-C", LAIR, "show", f"{LAIR_COMMIT}:{path}").stdout)
    for path, first, last, digest in RANGES:
        lines = (copy / path).read_text(encoding="utf-8").split("\n")
        got = hashlib.sha256("\n".join(lines[first - 1:last]).encode()).hexdigest()
        if got != digest:
            raise RuntimeError(f"{path} {first}-{last}: sha256 {got} differs from the pin")
    return copy


def types_of(source):
    """(kind, name, members): struct fields with their types, enum variants with their payload types."""
    out = []
    for kind, name, body in re.findall(r"^(?:pub )?(struct|enum) (\w+) \{(.*?)\}", source, re.M | re.S):
        body = re.sub(r"\(([^)]*)\)", lambda m: "(" + re.sub(r"\w+: ", "", m[1]) + ")", body)
        out.append((kind, name, tuple(m.strip().removeprefix("pub ") for m in body.split(",") if m.strip())))
    return out


def fns_of(source, pruv):
    """(visibility, name, params, result, body form) per fn; contracts are Pruv-only text."""
    if pruv:
        source = re.sub(r"^ +(?:ensures|requires|invariant|decreases) .*\n", "", source, flags=re.M)
    out = []
    for public, name, params, result, body in re.findall(
            r"^(pub )?fn (\w+)\((.*?)\) -> ([^\n{]+?)\s*\{(.*?)^\}", source, re.M | re.S):
        form = tuple(len(re.findall(p, body)) for p in (
            r"\bwhile\b", r"\bif\b", r"\bmatch\b", r"=>", r"\breturn\b", r"&&", r"\|\|", r'string_eq\(| == "'))
        out.append((public, name, params.replace("&", ""), result, form))
    return out


def check_structure():
    """root.pruv against the hand: the same types and fns (visibility, signatures, `&` aside) in file order, and per fn
    the same count of loops, ifs, matches, arms, returns, && / || and text comparisons."""
    hand = re.sub(r"(?m)^[ \t]*(?://|#\[).*\n", "", HAND.read_text())
    root = re.sub(r"(?m)^[ \t]*//.*\n", "", ROOT.read_text())
    differences = 0
    counts = []
    for label, h, p in (("types", types_of(hand), types_of(root)), ("fns", fns_of(hand, False), fns_of(root, True))):
        counts.append(len(h))
        for index in range(max(len(h), len(p))):
            a = h[index] if index < len(h) else None
            b = p[index] if index < len(p) else None
            if a != b:
                differences += 1
                print(f"{label} differ: hand {a}\n  root {b}")
    declared = len(re.findall(r"^(?:pub )?fn ", hand, re.M))
    if counts != [10, declared]:
        differences += 1
        print(f"parser read {counts[0]} of 10 types, {counts[1]} of {declared} fns")
    print(f"structure diff vs hand: {differences} ({counts[0]} types, {counts[1]} fns)", flush=True)
    return differences == 0


def check_kind_order(copy):
    line = (copy / "src/shared/schedule-lists.ts").read_text(encoding="utf-8").split("\n")[18]
    lair = [w.capitalize() for w in re.findall(r"'(\w+)'", line)]
    ours = next(m for k, n, m in types_of(HAND.read_text()) if n == "Kind")
    if list(ours) != lair:
        raise RuntimeError(f"Kind order {list(ours)} differs from Lair {lair}")


def compare(exe, label, lane, wire):
    result = command(exe, lane, wire, allowed=(0, 1))
    output = result.stdout.decode().strip()
    print(f"{label}/{lane}: {output}", flush=True)
    summary = re.fullmatch(r"([1-9][0-9]*) cases, ([0-9]+) mismatches", output)
    if not summary or (int(summary[2]) != 0) != (result.returncode == 1):
        raise RuntimeError(f"{label}/{lane}: invalid harness result\n{result.stderr.decode()}")
    if result.stderr:
        print(result.stderr.decode()[:600], end="", file=sys.stderr, flush=True)
    return result.returncode == 0


def mutate(original, changes):
    for old, new in changes:
        if original.count(old) != 1:
            raise RuntimeError(f"nonunique mutation anchor: {old}")
        original = original.replace(old, new, 1)
    return original


def perf(exe, label, rounds):
    print(label + "\n" + command(exe, "perf", rounds).stdout.decode(), end="", flush=True)
    for cell in range(6):
        row = []
        for lane in ("pruv", "hand"):
            p = subprocess.Popen([str(exe), "mem", str(cell), lane], stdout=subprocess.PIPE, text=True)
            name, allocs, peak = p.stdout.read().split()
            _, status, usage = os.wait4(p.pid, 0)
            p.returncode = os.waitstatus_to_exitcode(status)
            if p.returncode:
                raise RuntimeError(f"mem {cell} {lane} exited {p.returncode}")
            rss = usage.ru_maxrss // 1024 if sys.platform == "darwin" else usage.ru_maxrss
            row.append((allocs, peak, rss))
        (pa, pp, pr), (ha, hp, hr) = row
        print(f"memory {name.replace('_', ' ')}: allocs {pa}/{ha} peak heap {pp}/{hp} max RSS KB {pr}/{hr} (pruv/hand)",
              flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--only", choices=["structure", "cases", "mutants", "perf"])
    parser.add_argument("--lair-copy", type=Path)
    parser.add_argument("--seed", type=int, default=2026)
    parser.add_argument("--random", type=int, default=2000)
    parser.add_argument("--perf", action="store_true")
    parser.add_argument("--rounds", type=int, default=9)
    args = parser.parse_args()
    if args.rounds < 1 or args.random < 0:
        parser.error("rounds must be positive and random must be nonnegative")

    failed = False
    if args.only in (None, "structure"):
        failed = not check_structure()
        if args.only == "structure":
            return int(failed)

    if COMPILER.is_file():
        os.environ.setdefault("PRUVC_RS", str(COMPILER))
    explicit_compiler = os.getenv("PRUVC_RS")
    if explicit_compiler and not Path(explicit_compiler).is_file():
        raise RuntimeError(f"PRUVC_RS does not name a compiler: {explicit_compiler}")
    spec = importlib.util.spec_from_file_location("common", HERE.parent / "supervisor/common.py")
    common = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(common)

    with tempfile.TemporaryDirectory(prefix=".gate-", dir=HERE) as tmp:
        work = Path(tmp)
        wire = work / "cases.txt"
        copy = lair_copy(work, args.lair_copy)
        check_kind_order(copy)
        oracle = command(os.getenv("NODE", "node"), HERE / "judge.mjs", "--lair-copy", copy,
                         "--seed", args.seed, "--random", args.random, wire)
        print(oracle.stdout.decode().strip(), flush=True)
        g2, run = common.configure(work)
        harness = (HERE / "harness.rs").read_text().replace("@HAND@", str(HAND))

        def build(backend, source, dest, extra=()):
            return common.build(g2, run, "rs", backend, source, dest, harness, "grokjudge",
                                ["--manifest", str(source.with_name("pruv.json")),
                                 "--proof-cache", str(work / "proof-cache"), *extra])

        for backend in ("rust", "llvm"):
            if args.only == "mutants":
                break
            label = f"rs/{backend}"
            try:
                exe = build(backend, ROOT, work / backend)
                if args.only != "perf":
                    hand = compare(exe, label, "hand", wire)
                    pruv = compare(exe, label, "pruv", wire)
                    failed |= not (hand and pruv)
                if args.perf or args.only == "perf":
                    perf(exe, label, args.rounds)
            except (RuntimeError, OSError, subprocess.SubprocessError) as error:
                print(f"{label}: {error}", file=sys.stderr, flush=True)
                failed = True

        if args.only in (None, "mutants"):
            original = ROOT.read_text()
            killed = rejected = 0
            for name, changes in MUTANTS:
                directory = work / name
                directory.mkdir()
                mutant = directory / "root.pruv"
                mutant.write_text(mutate(original, changes))
                shutil.copyfile(HERE / "pruv.json", directory / "pruv.json")
                try:
                    build("rust", mutant, directory / "verified")
                    print(f"{name}: verifier accepts", flush=True)
                except RuntimeError as error:
                    if not str(error).startswith("compile/verify failed"):
                        raise
                    rejected += 1
                    print(f"{name}: rejected by the verifier", flush=True)
                # The differential cases must also kill the mutant at runtime.
                try:
                    exe = build("rust", mutant, directory / "unverified", ("--no-verify",))
                    killed += not compare(exe, name, "pruv", wire)
                except (RuntimeError, OSError, subprocess.SubprocessError) as error:
                    print(f"{name}: {error}", file=sys.stderr, flush=True)
            print(f"Mutants: {killed}/{len(MUTANTS)} killed by cases, {rejected}/{len(MUTANTS)} rejected by the verifier",
                  flush=True)
            failed |= killed != len(MUTANTS)
        return int(failed)


if __name__ == "__main__":
    try:
        sys.exit(main())
    except (RuntimeError, OSError, subprocess.SubprocessError) as error:
        sys.exit(str(error))
