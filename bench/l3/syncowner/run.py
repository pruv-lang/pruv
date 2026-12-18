#!/usr/bin/env python3
"""Check syncowner against Lair and optionally run the performance smoke cells.

Judged Lair names: transferSyncOwner, stampSyncOwners (with their deps types SyncOwnerDeps, StampOwnersDeps), all in
src/backend/sync-owner.ts. LAIR_REPO names the Lair checkout (default ~/Projects/lair).
"""
import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import statistics
import subprocess
import sys
import tempfile
sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', '..', '..', 'tests'))
import llvm_lto  # noqa: E402

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
ROOT = HERE / "root.pruv"
HAND = HERE / "hand/syncowner.rs"
MANIFEST = HERE / "pruv.json"
LAIR_COMMIT = 'dc75b4738'
SOURCE = "src/backend/sync-owner.ts"
# (path, first line, last line, sha256 of the lines joined by '\n'); each range is asserted by number and hash.
RANGES = (
    (SOURCE, 19, 36, "6bdb039f7ab22b672fc275d75fa2243b1de51aec0241b1312ce808b1dee41237"),
    (SOURCE, 48, 59, "ffbfe12b1af364b3dfbc6d2ad7198b2a2dd8bb8f67f58d3773455c1d48ee8548"),
)
CELLS = ("home_pick-L", "stamp_batch-M", "stamp-tiny")
DEVICE = "      if name_same { return Stamp::Skip; }\n      return Stamp::Write;\n"
LONGER = "if c.path_len > best_len {"
# name -> (text in root.pruv that occurs once, replacement)
MUTANTS = {
    "home-later-wins-ties": (LONGER, "if c.path_len >= best_len {"),
    "home-shortest": (LONGER, "if c.path_len < best_len {"),
    "home-ignores-within": ("if c.within {", "if true {"),
    "home-index-zero-none": (LONGER, "if b == 0 || c.path_len > best_len {"),
    "home-first-only": ("Some(b) => { if c.path_len > best_len { best = Some(i); best_len = c.path_len; } }", "Some(b) => { }"),
    "stamp-temporary-stamped": ("if temporary || terminal {", "if terminal {"),
    "stamp-terminal-stamped": ("if temporary || terminal {", "if temporary {"),
    "stamp-previous-skipped": ("Owner::Previous => { return Stamp::Write; }", "Owner::Previous => { return Stamp::Skip; }"),
    "stamp-foreign-stamped": ("Owner::Other => { return Stamp::Skip; }", "Owner::Other => { return Stamp::Write; }"),
    "stamp-rename-skipped": (DEVICE, "      return Stamp::Skip;\n"),
    "stamp-same-name-stamped": (DEVICE, "      return Stamp::Write;\n"),
    "stamp-nosync-skipped": ("Owner::Unsynced => { return Stamp::Write; }", "Owner::Unsynced => { return Stamp::Skip; }"),
    "batch-drops-last": ("while k < n\n", "while k + 1 < n\n"),
    "batch-swaps-flags": ("stamp(r.temporary, r.terminal, r.owner)", "stamp(r.terminal, r.terminal, r.owner)"),
    "batch-inverted": ("out = vec_push::<Stamp>(move out, stamp(r.temporary, r.terminal, r.owner));",
                       "if stamp(r.temporary, r.terminal, r.owner) == Stamp::Write { out = vec_push::<Stamp>(move out, Stamp::Skip); }\n"
                       "    else { out = vec_push::<Stamp>(move out, Stamp::Write); }"),
}


def command(args, check=True):
    result = subprocess.run(list(map(str, args)), capture_output=True, timeout=600)
    if check and result.returncode:
        raise RuntimeError(f"{args[0]} exited {result.returncode}\n"
                           + (result.stdout + result.stderr).decode(errors="replace"))
    return result


def cut_ranges(work, lair_copy):
    """The judged lines, cut by number from the pinned files and asserted by line count and sha256."""
    files, parts, count = {}, [], 0
    for path, first, last, digest in RANGES:
        if path not in files:
            if lair_copy:
                text = (lair_copy / path).read_text(encoding="utf-8")
            else:
                repo = os.getenv("LAIR_REPO") or Path.home() / "Projects/lair"
                text = command(["git", "-C", repo, "show", f"{LAIR_COMMIT}:{path}"]).stdout.decode()
            files[path] = text.split("\n")
        lines = files[path][first - 1:last]
        part = "\n".join(lines)
        assert len(lines) == last - first + 1 and hashlib.sha256(part.encode()).hexdigest() == digest, (path, first, last)
        parts.append(part)
        count += len(lines)
    print(f"source: {count} lines in {len(RANGES)} ranges match {LAIR_COMMIT} (number, sha256)", flush=True)
    cut = work / "cut.ts"
    cut.write_text("\n".join(parts) + "\n", encoding="utf-8")
    return cut


def build(compiler, backend, source, directory, no_verify=False):
    directory.mkdir(parents=True, exist_ok=True)
    generated = directory / "generated.rs"
    llvm = directory / "generated.ll"
    if backend == "rust":
        flags = ["--emit", "rs", "-o", generated]
    else:
        flags = ["--backend", "llvm", "--emit", "ll", "--rust-bindings", generated, "-o", llvm]
    if no_verify:
        flags = [*flags, "--no-verify"]
    result = command([compiler, source, "--manifest", source.with_name("pruv.json"), *flags], check=False)
    if result.returncode:
        errors = []
        for line in (result.stdout + result.stderr).decode(errors="replace").splitlines():
            if line.startswith("{"):
                errors.append(json.loads(line))
        if errors and all(error.get("stage") == "verify" for error in errors):
            return None, errors
        raise RuntimeError((result.stdout + result.stderr).decode(errors="replace"))

    link = []
    if backend == "llvm":
        clang = os.getenv("CLANG", "clang")
        link.extend(llvm_lto.bench_link_args(clang, llvm, REPO / "pruvc/runtime.c"))
    harness = directory / "main.rs"
    harness.write_text((HERE / "harness.rs").read_text()
                       .replace("@SOL@", str(generated)).replace("@HAND@", str(HAND)))
    exe = directory / "runner"
    rustc = os.getenv("RUSTC") or shutil.which("rustc") or Path.home() / ".cargo/bin/rustc"
    command([rustc, "-O", "--edition", "2021", *(["--cfg", "llvm"] if backend == "llvm" else []), harness, "-o", exe, *link])
    return exe, None


def compare(judge, exe, lane, mutation=False):
    result = command([*judge, exe, lane], check=False)
    output = result.stdout.decode().strip()
    verdict = re.fullmatch(rf"{lane}: \d+ fixtures, (\d+) unexplained differences", output)
    if not verdict or result.returncode != int(int(verdict[1]) != 0):
        raise RuntimeError(f"judge failed\n{output}\n{result.stderr.decode()}")
    print(output, flush=True)
    if result.returncode and not mutation:
        print(result.stderr.decode(), end="", file=sys.stderr)
    return result.returncode == 0


def check_structure():
    """root.pruv against the hand: the same types (member names and types) and fns in file order, and per fn the same
    count of loops, ifs, matches and comparisons (string_eq / is_empty count as comparisons)."""
    hand = re.sub(r"//[^\n]*", "", (HERE / "hand/syncowner.rs").read_text())
    root = re.sub(r"//[^\n]*", "", (HERE / "root.pruv").read_text())

    def types(src):
        out = []
        for kind, name, body in re.findall(r"^(?:pub )?(struct|enum) (\w+) \{(.*?)\}", src, re.M | re.S):
            # a named payload field (root) is positional in the hand
            body = re.sub(r"\(\w+: ", "(", body)
            out.append((kind, name, tuple(m.strip().removeprefix("pub ") for m in body.split(",") if m.strip())))
        return out

    def fns(src):
        return re.findall(r"^(?:pub )?fn (\w+)", src, re.M)

    def body(src, name, contracts):
        whole = re.search(rf"^(?:pub )?fn {name}\b.*?^}}", src, re.M | re.S).group(0)
        if contracts:
            whole = whole[whole.index("\n{\n"):]
            whole = re.sub(r"(?m)^\s*(?:invariant|decreases)\b[^\n]*", "", whole)
        else:
            whole = whole[whole.index("{"):]
        return whole

    def form(code):
        return (len(re.findall(r"\bwhile\b", code)), len(re.findall(r"\bif\b", code)),
                len(re.findall(r"\bmatch\b", code)), len(re.findall(r"==|!=|string_eq\(|\.is_empty\(\)", code)))

    diffs = 0
    ht, rt, hf, rf = types(hand), types(root), fns(hand), fns(root)
    if ht != rt:
        diffs += 1
        print(f"types differ: hand {ht}\n  root {rt}")
    if hf != rf:
        diffs += 1
        print(f"fns differ: hand {hf}\n  root {rf}")
    for name in hf:
        if name in rf:
            h, r = form(body(hand, name, False)), form(body(root, name, True))
            if h != r:
                diffs += 1
                print(f"  {name}: hand loops/ifs/matches/comparisons {h}, root {r}")
    print(f"structure diff vs hand: {diffs} ({len(hf)} fns, {len(ht)} types)", flush=True)
    return bool(diffs)


def memory(exe, lane, cell):
    """allocations and peak heap of one call, and the max RSS (KB) of that process"""
    process = subprocess.Popen([str(exe), "mem", lane, cell], stdout=subprocess.PIPE, text=True)
    out = process.stdout.read()
    _, status, usage = os.wait4(process.pid, 0)
    process.returncode = os.waitstatus_to_exitcode(status)
    assert process.returncode == 0, (lane, cell, process.returncode)
    rss = usage.ru_maxrss // 1024 if sys.platform == "darwin" else usage.ru_maxrss
    return {**json.loads(out), "rss_kb": rss}


def bench(exe, backend, rounds):
    for cell in CELLS:
        samples = {"hand": [], "pruv": []}
        for i in range(rounds):
            for lane in ("hand", "pruv") if i % 2 == 0 else ("pruv", "hand"):
                samples[lane].append(float(command([exe, "bench", lane, cell]).stdout))
        hand, pruv = samples["hand"], samples["pruv"]
        ratios = [p / h for h, p in zip(hand, pruv)]
        mh, mp = memory(exe, "hand", cell), memory(exe, "pruv", cell)
        print(f"rs/{backend} {cell} hand {statistics.median(hand):.1f} ns pruv {statistics.median(pruv):.1f} ns "
              f"ratio {statistics.median(ratios):.3f} ({min(ratios):.3f}-{max(ratios):.3f}) "
              f"allocs {mp['allocs']}/{mh['allocs']} heap {mp['peak_heap']}/{mh['peak_heap']} "
              f"rss {mp['rss_kb']}/{mh['rss_kb']} KB", flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--lair-copy", type=Path, help="directory containing the pinned src tree")
    parser.add_argument("--seed", type=int, default=2026)
    parser.add_argument("--random", type=int, default=200)
    parser.add_argument("--backend", choices=("rust", "llvm"), action="append")
    parser.add_argument("--only", choices=("cases", "mutants", "perf", "structure"))
    parser.add_argument("--no-verify", action="store_true", help="pass --no-verify to pruvc for the mutants")
    parser.add_argument("--bench", type=int, default=0, metavar="ROUNDS")
    args = parser.parse_args()
    if min(args.random, args.bench) < 0:
        parser.error("counts must be nonnegative")
    if args.only == "perf" and not args.bench:
        args.bench = 5
    if args.only == "structure":
        return int(check_structure())

    compiler = Path(os.getenv("PRUVC_RS") or REPO / "pruvc-rs/target/release/pruvc")
    if not compiler.is_file():
        raise RuntimeError("set PRUVC_RS to an existing pruvc-rs executable")

    with tempfile.TemporaryDirectory(prefix=".gate-", dir=HERE) as tmp:
        work = Path(tmp)
        os.environ["TMPDIR"] = str(work)
        failed = False
        if args.only is None:
            failed |= check_structure()
        judge = None
        if args.only != "perf":
            cut = cut_ranges(work, args.lair_copy.resolve() if args.lair_copy else None)
            judge = [os.getenv("NODE", "node"), HERE / "judge.mjs", cut, args.seed, args.random]
            print(command(judge).stdout.decode().strip(), flush=True)

        original = ROOT.read_text()
        for backend in tuple(dict.fromkeys(args.backend or ("rust", "llvm"))):
            exe, errors = build(compiler, backend, ROOT, work / backend)
            if errors:
                print(f"rs/{backend}: baseline verification failed: {errors}", flush=True)
                failed = True
                continue
            if judge:
                print(f"rs/{backend}", flush=True)
                hand_ok = compare(judge, exe, "hand")
                pruv_ok = compare(judge, exe, "pruv")
                if not (hand_ok and pruv_ok):
                    failed = True
                    continue
            if args.only in (None, "mutants"):
                killed = rejected = 0
                for name, (before, after) in MUTANTS.items():
                    if original.count(before) != 1:
                        raise RuntimeError(f"ambiguous mutation anchor: {name}")
                    source = work / f"{backend}-{name}" / ROOT.name
                    source.parent.mkdir()
                    source.write_text(original.replace(before, after))
                    shutil.copyfile(MANIFEST, source.with_name("pruv.json"))
                    mutant, errors = build(compiler, backend, source, source.parent, args.no_verify)
                    gave_up = ""
                    if errors and any(e.get("code") in ("verify_unknown", "verify_resource_limit", "verify_timeout") for e in errors):
                        # not a proof rejection: the cases have to catch it
                        gave_up = "solver gave up, "
                        mutant, errors = build(compiler, backend, source, source.parent, True)
                    if errors:
                        print(f"rs/{backend} mutant {name}: rejected by the verifier", flush=True)
                        killed += 1
                        rejected += 1
                        continue
                    result = command([*judge, mutant, "pruv"], check=False)
                    wrong = re.search(r"(\d+) unexplained differences", result.stdout.decode())
                    wrong = int(wrong[1]) if wrong else 0
                    killed += bool(wrong)
                    print(f"rs/{backend} mutant {name}: {gave_up}{f'detected ({wrong} cases)' if wrong else 'SURVIVED'}", flush=True)
                print(f"rs/{backend}: {killed}/{len(MUTANTS)} mutants killed ({rejected} by the verifier)", flush=True)
                failed |= killed != len(MUTANTS)
            if args.bench and args.only in (None, "perf"):
                bench(exe, backend, args.bench)
        return int(failed)


if __name__ == "__main__":
    try:
        sys.exit(main())
    except (OSError, RuntimeError, subprocess.SubprocessError) as exc:
        sys.exit(str(exc))
