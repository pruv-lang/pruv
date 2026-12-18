#!/usr/bin/env python3
"""Verify the Claude worker pure functions against pinned Lair."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import statistics
import subprocess
import tempfile
import sys
sys.path.insert(0, str(Path(__file__).resolve().parents[3] / 'tests'))
sys.dont_write_bytecode = True
import llvm_lto  # noqa: E402

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
LAIR = Path(os.environ.get('LAIR_REPO', Path.home() / 'Projects/lair'))
LAIR_COMMIT = 'dc75b4738'
SOURCE = 'src/backend/claude-worker.ts'
# The judged lines at LAIR_COMMIT: (first line, last line, sha256 of the lines joined by '\n').
RANGES = (
    (20, 20, '2ea11f4f76388741b8854c676af00a17a620b8d59a8eacf9ad4c3fe60622697f'),
    (28, 45, 'eae0e000757017be994163c287664e41283b2d24757b26dd453c5e86a64bf990'),
    (47, 50, '96830b0c264e3910315a3db8f8ec50a1f18de51038c1590e8c0f6b036aa44cb5'),
    (52, 80, '4fe96e7ab86d87efeb4c809c7c93ad0fe762d590db2f5bf3b5967e26001a26c5'),
    (84, 85, '91578b8ada3b1478e0b277ec1638abd67ed9342c97d33ea10ce6bb0e72248271'),
    (95, 107, '9aa96028a2b7fab639098c1953c7719c67ec30cee38fbf64c80834c9ccd1edeb'),
    (131, 134, '95a71b342e9282fd0bc88d1eb0a013674ea1d45402ade2e2b0cdb6501e9e3f28'),
    (146, 157, '82b2685c9ebe319412fef56e08de14c972653caecb9ab7b97fb0aa25165a0d99'),
    (163, 172, '2084533e68fdd387637df70796ddbeb3a531c60adac5ab4e57fab8b83fe07b0a'),
)
ITERATIONS = 200000
HAND = HERE / 'hand/claudeworker.rs'
ROOT = HERE / 'root.pruv'
BACKENDS = ("rust", "llvm")
CELLS = ("tool_title/M", "activity_target/M", "edit_paths_ok/tiny",
         "same_or_ancestor/tiny", "worker_prompt/M")
MUTANTS = (
    ("title_limit", "clip(target, 60, false)", "clip(target, 59, false)"),
    ("unknown_edit_key", "vec_get::<String>(keys, i)) { return EditPathStatus::UnknownKey; }",
     "vec_get::<String>(keys, i)) { return EditPathStatus::InvalidPath; }"),
    ("linux_missing_socat",
     "return platform == Platform::Darwin || (platform == Platform::Linux && bwrap && socat);",
     "return platform == Platform::Darwin || (platform == Platform::Linux && bwrap);"),
    ("relative_dotdot",
     "if start >= len(path) || (start + 1 < len(path) && path[start] == 46 && path[start + 1] == 46) {",
     "if start >= len(path) {"),
    ("relative_off_by_one", "start = n + 1;\n  }", "start = n;\n  }"),
    ("clip_line_stop", "if (line && c == 10) || units + width > cap {", "if units + width > cap {"),
    ("clip_astral_width", "if c >= 240 { width = 2; }", "if c >= 240 { width = 1; }"),
    ("target_cap", "clip(path, 500, false)", "clip(path, 499, false)"),
    ("edit_empty_allowed", "if len(path) == 0 { return EditPathStatus::InvalidPath; }",
     "if len(path) == 0 { return EditPathStatus::Allowed; }"),
    ("ancestor_prefix_clash", "if n >= len(path) || path[n] != 47 { return false; }", "if n >= len(path) { return false; }"),
    ("dirs_keep_empty", "if path[i] == separator {\n      if start < i {", "if path[i] == separator {\n      if start <= i {"),
    ("check_read_shell", "read_shell = Means::Denied;\n    shell_means = Means::App;",
     "read_shell = Means::EngineRule;\n    shell_means = Means::App;"),
    ("scoped_web_denied", "if scoped { network_web = Means::App; }", "if scoped { network_web = Means::Denied; }"),
    ("prompt_write_order",
     "if mode == Mode::Write {\n    out = string_push_str(move out, between);\n    out = string_push_str(move out, task);",
     "if mode == Mode::Write {\n    out = string_push_str(move out, task);\n    out = string_push_str(move out, between);"),
    ("join_empty_none", "i = i + 1;\n  }\n  return Some(move out);",
     "i = i + 1;\n  }\n  if len(out) == 0 { return None; }\n  return Some(move out);"),
    ("count_negative", "if valid && 0 <= value && value <= 9007199254740991 { return value; }",
     "if valid && value <= 9007199254740991 { return value; }"),
)


def run(cmd, env, *, payload=None, check=True, timeout=240):
    return subprocess.run(list(map(str, cmd)), cwd=HERE, env=env, input=payload, text=True,
                          capture_output=True, check=check, timeout=timeout)


def cut_source(copy, scratch, env):
    """The judged lines, checked by number and sha256, written to one scratch file for the judge."""
    if copy is not None:
        text = (copy / SOURCE).read_text(encoding="utf-8")
    else:
        text = run(["git", "-C", LAIR, "show", f"{LAIR_COMMIT}:{SOURCE}"], env).stdout
    lines = text.split("\n")
    blocks = []
    for first, last, digest in RANGES:
        block = "\n".join(lines[first - 1:last])
        if hashlib.sha256(block.encode()).hexdigest() != digest:
            raise SystemExit(f"Lair lines {first}-{last} do not match {LAIR_COMMIT}")
        blocks.append(block)
    total = sum(last - first + 1 for first, last, _ in RANGES)
    print(f"source: {total} lines in {len(RANGES)} ranges match {LAIR_COMMIT} (number, sha256)", flush=True)
    cut = scratch / "cut.ts"
    cut.write_text("\n".join(blocks), encoding="utf-8")
    return cut


def check_structure():
    """root.pruv against the hand: the same fns and types (with member names) in file order, and per fn the same
    count of loops, reservations and vector pushes. path_dirs is the one language-forced difference (no Vec<str>)."""
    hand = re.sub(r'//[^\n]*', '', HAND.read_text()) + "\n"
    root = re.sub(r'(?m)^\s*//[^\n]*', '', ROOT.read_text()) + "\n"

    def fns(src):
        return re.findall(r'^(?:pub )?fn (\w+)', src, re.M)

    def types(src):
        out = []
        for kind, name, body in re.findall(r'^(?:pub )?(struct|enum) (\w+) \{(.*?)\}', src, re.M | re.S):
            out.append((kind, name, tuple(re.sub(r'^pub ', '', m.strip()).split(':')[0]
                                          for m in body.split(',') if m.strip())))
        return out

    def body(src, name):
        start = re.search(rf'^(?:pub )?fn {name}\b', src, re.M).start()
        return src[start:src.index('\n}\n', start)]

    diffs = 0
    hf, rf = fns(hand), fns(root)
    if hf != rf:
        diffs += 1
        print(f'fns differ: hand {hf}\n  root {rf}')
    ht, rt = types(hand), types(root)
    if ht != rt:
        diffs += 1
        print(f'types differ: hand {ht}\n  root {rt}')
    for name in hf:
        if name not in rf:
            continue
        h = tuple(len(re.findall(p, body(hand, name)))
                  for p in (r'\b(?:while|for) ', r'::with_capacity\(', r"\.push\((?!')"))
        r = tuple(len(re.findall(p, body(root, name)))
                  for p in (r'\b(?:while|for) ', r'vec_reserve::|string_with_capacity\(', r'vec_push::'))
        if h != r:
            if name == 'path_dirs':
                print(f'forced difference (LMAPPLAN168-G1) {name}: hand loops/reservations/pushes {h}, root {r}')
                continue
            diffs += 1
            print(f'  {name}: hand loops/reservations/pushes {h}, root {r}')
    print(f'structure diff vs hand: {diffs} ({len(hf)} fns, {len(ht)} types)')
    return bool(diffs)


def build_harness(binding, out, env, link=()):
    main = out / "main.rs"
    hand = HERE / "hand/claudeworker.rs"
    source = (HERE / "harness.rs").read_text(encoding="utf-8").replace("@HAND@", str(hand))
    if binding is None:
        link = ("--cfg", "hand_only", *link)
    else:
        source = source.replace("@SOL@", str(binding))
    main.write_text(source, encoding="utf-8")
    exe = out / "runner"
    rustc = env.get("RUSTC") or shutil.which("rustc") or Path.home() / ".cargo/bin/rustc"
    run([rustc, "--edition=2021", "-O", main, "-o", exe, *link], env)
    return exe


def build(root, backend, out, env):
    out.mkdir()
    binding = out / "solution.rs"
    llvm = backend == "llvm"
    compiler = env.get("PRUVC_RS", REPO / "pruvc-rs/target/release/pruvc")
    cmd = [compiler, root, "--manifest", root.with_name("pruv.json"), "--backend", backend,
           "--proof-cache", out.parent / "proof", "--module-cache", out.parent / "modules",
           "--emit", "ll" if llvm else "rs", "-o", out / "solution.ll" if llvm else binding]
    if llvm:
        cmd += ["--rust-bindings", binding]
    verification = run(cmd, env, check=False)
    if verification.returncode:
        return None, verification.stdout + verification.stderr
    print(f"rs/{backend}: verified and emitted ({out.name})", flush=True)
    link = []
    if llvm:
        clang = env.get("CLANG", "clang")
        llvm_link = llvm_lto.bench_link_args(clang, out / "solution.ll", REPO / "pruvc/runtime.c")
        link = ["--cfg", "llvm", *llvm_link]
    return build_harness(binding, out, env, link), None


def compare(exe, cases, env, lanes=("hand", "pruv")):
    output = run([exe], env, payload="".join(case["input"] + "\n" for case in cases)).stdout
    lines = output.splitlines()
    if len(lines) != len(cases):
        raise RuntimeError(f"Expected {len(cases)} output lines, got {len(lines)}")
    differences = []
    for i, (case, line) in enumerate(zip(cases, lines), 1):
        expected = case["expected"]
        outputs = line.split("|")
        if len(outputs) != len(lanes):
            raise RuntimeError(f"Expected {len(lanes)} lane outputs for case {i}, got {len(outputs)}")
        for lane, actual in zip(lanes, outputs):
            if actual != expected:
                differences.append((i, case["label"], lane, expected, actual, case["input"]))
    return differences


def killed_by_proof(error):
    for line in error.splitlines():
        try:
            diagnostic = json.loads(line)
        except ValueError:
            continue
        if isinstance(diagnostic, dict) and diagnostic.get("stage") == "verify":
            if diagnostic.get("code") not in ("verify_unknown", "verify_resource_limit", "verify_timeout"):
                return True
    return False


def mutants(cases, scratch, env):
    source = (HERE / "root.pruv").read_text(encoding="utf-8")
    failed = False
    for name, old, new in MUTANTS:
        if source.count(old) != 1:
            raise RuntimeError(f"Stale mutant {name}")
        mutation = scratch / name
        mutation.mkdir()
        shutil.copyfile(HERE / "pruv.json", mutation / "pruv.json")
        root = mutation / "root.pruv"
        root.write_text(source.replace(old, new), encoding="utf-8")
        exe, error = build(root, "rust", mutation / "rust", env)
        if error:
            if not killed_by_proof(error):
                raise RuntimeError(error)
            print(f"{name}: killed by verification")
            continue
        differences = compare(exe, cases, env)
        if any(diff[2] == "hand" for diff in differences):
            raise RuntimeError("Hand Rust differs from the oracle")
        failed |= not differences
        print(f"{name}: killed by {len(differences)} cases" if differences else f"{name}: survived")
    return failed


def smoke(exe, backend, rounds, env):
    """Each cell: `rounds` alternating runs per lane of ITERATIONS calls; medians."""
    for cell in CELLS:
        samples = {"hand": [], "pruv": []}
        for _ in range(rounds):
            for lane in ("hand", "pruv"):
                cmd = [exe, "perf", ITERATIONS, cell, lane]
                if os.uname().sysname == "Linux":
                    cmd = ["/usr/bin/time", "-f", "max RSS: %M KiB", *cmd]
                else:
                    cmd = ["/usr/bin/time", "-l", *cmd]
                measurement = run(cmd, env, timeout=600)
                rss = int(re.search(r"(\d+)\s+maximum resident set size|max RSS: (\d+)",
                                    measurement.stderr).expand(r"\1\2"))
                metrics = re.search(r": (\d+) ns/\d+, (\d+) allocations, (\d+) peak heap bytes",
                                    measurement.stdout)
                samples[lane].append(tuple(map(int, metrics.groups())) + (rss,))
        medians = {lane: [statistics.median(column) for column in zip(*rows)] for lane, rows in samples.items()}
        parts = []
        for name, hand, pruv in zip(("time ns", "allocations", "peak heap", "RSS"), medians["hand"], medians["pruv"]):
            ratio = f"{pruv / hand:.4f}x" if hand else ("1.0000x (both zero)" if not pruv else "hand zero")
            parts.append(f"{name} {pruv:.0f}/{hand:.0f} {ratio}")
        print(f"{cell} pruv/hand: {', '.join(parts)}", flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--only", choices=("cases", "mutants", "structure", "perf"), default="cases")
    parser.add_argument("--lair-copy", type=lambda value: Path(value).resolve())
    parser.add_argument("--seed", type=int, default=1)
    parser.add_argument("--random", type=int, default=500)
    parser.add_argument("--rounds", type=int, default=9)
    parser.add_argument("--hand-only", action="store_true", help="run the case oracle against hand Rust")
    args = parser.parse_args()
    if args.rounds < 1 or args.random < 0:
        parser.error("--rounds must be positive and --random nonnegative")

    if args.hand_only and args.only != "cases":
        parser.error("--hand-only requires --only cases")
    if check_structure():
        return True
    if args.only == "structure":
        return False
    with tempfile.TemporaryDirectory(prefix=".run-", dir=HERE) as temp:
        scratch = Path(temp)
        env = dict(os.environ, TMPDIR=temp, PYTHONDONTWRITEBYTECODE="1")
        compiler = Path(env.get("PRUVC_RS", REPO / "pruvc-rs/target/release/pruvc"))
        if not args.hand_only and not compiler.is_file():
            raise SystemExit(f"Missing Pruv compiler: {compiler}")
        if args.only != "perf":
            source = cut_source(args.lair_copy, scratch, env)
            cases = json.loads(run(["node", HERE / "judge.mjs", source, args.seed, args.random], env).stdout)
            fixed = sum(bool(case.get("fixed")) for case in cases)
            print(f"cases: {len(cases) - fixed} generated + {fixed} fixed", flush=True)
            if args.hand_only:
                exe = build_harness(None, scratch, env)
                differences = compare(exe, cases, env, lanes=("hand",))
                print(f"hand Rust: {len(cases)} cases, {len(differences)} differences")
                for diff in differences[:8]:
                    print("DIFF", repr(diff)[:1000])
                return bool(differences)
            if args.only == "mutants":
                return mutants(cases, scratch, env)
        failed = False
        for backend in BACKENDS:
            try:
                exe, error = build(HERE / "root.pruv", backend, scratch / backend, env)
                if error:
                    print(error, end="")
                    failed = True
                elif args.only == "cases":
                    differences = compare(exe, cases, env)
                    print(f"rs/{backend}: {len(cases)} cases, {len(differences)} unexplained differences")
                    for diff in differences[:8]:
                        print("DIFF", repr(diff)[:1000])
                    failed |= bool(differences)
                else:
                    print(f"rs/{backend}: smoke only, {args.rounds} rounds")
                    smoke(exe, backend, args.rounds, env)
            except subprocess.CalledProcessError as exc:
                report(exc)
                failed = True
        return failed


def report(exc):
    print(exc)
    print(exc.stdout, end="")
    print(exc.stderr, end="")


if __name__ == "__main__":
    try:
        raise SystemExit(main())
    except subprocess.CalledProcessError as exc:
        report(exc)
        raise SystemExit(1)
