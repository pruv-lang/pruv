#!/usr/bin/env python3
"""Verify and compare the Lair page gates."""
import argparse
import json
import os
from pathlib import Path
import shutil
import subprocess
import tempfile
import statistics
import sys
sys.dont_write_bytecode = True
sys.path.insert(0, str(Path(__file__).resolve().parents[3] / "tests"))
import llvm_lto  # noqa: E402

LAIR_COMMIT = "dc75b4738"
LAIR = Path(os.environ.get("LAIR_REPO", str(Path.home() / "Projects/lair")))
SOURCES = ("src/desktop/browser/page-basics.ts", "src/desktop/file-input.ts", "src/shared/preview-tab.ts",
           "src/renderer/browser-shortcuts.ts")
HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
BACKENDS = ("rust", "llvm")
MUTANTS = (
    ("image_axis", "width > 16384 || height > 16384", "width >= 16384 || height > 16384"),
    ("png_short_ihdr", "len(bytes) < 33 || header_word", "len(bytes) < 24 || header_word"),
    ("devtools_platform", "text: KeyText::KeyI, modifier: Modifier::PrimaryAlt, shift: false, platform: Platform::Mac",
     "text: KeyText::KeyI, modifier: Modifier::PrimaryAlt, shift: false, platform: Platform::Other"),
    ("owner_evict", "len(order) == 32 && slot == usize(len(order)) { 1 }", "len(order) == 32 && slot == usize(len(order)) { 0 }"),
    ("select_mac_platform", "text: KeyText::Digit1, modifier: Modifier::Ctrl, shift: false, platform: Platform::Mac",
     "text: KeyText::Digit1, modifier: Modifier::Ctrl, shift: false, platform: Platform::Other"),
    ("ctrl_alt_any_text", "ctrl && alt && !meta && digit_key(row.text, key),", "ctrl && alt && !meta,"),
    ("key9_eighth", "action: Action::SelectTab(Tab::Last), text: KeyText::Digit9, modifier: Modifier::Ctrl,",
     "action: Action::SelectTab(Tab::Eighth), text: KeyText::Digit9, modifier: Modifier::Ctrl,"),
    # the first select-tab row and the first devtools row trade places
    ("select_after_devtools", "if index == 16 {", "if index == 99 {", "if index == 34 {", "if index == 16 {",
     "if index == 99 {", "if index == 34 {"),
    ("inspect_shown", "MenuItem::ImageCopy | MenuItem::Inspect => true,", "MenuItem::ImageCopy => true,"),
)


def run(cmd, env, *, payload=None, check=True, timeout=240):
    return subprocess.run(list(map(str, cmd)), cwd=HERE, env=env, input=payload, text=True,
                          capture_output=True, check=check, timeout=timeout)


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
        link = llvm_link
    main = out / "main.rs"
    main.write_text((HERE / "harness.rs").read_text(encoding="utf-8")
                    .replace("@SOL@", str(binding)).replace("@HAND@", str(HERE / "hand/pagegates.rs")),
                    encoding="utf-8")
    exe = out / "runner"
    rustc = env.get("RUSTC") or shutil.which("rustc") or Path.home() / ".cargo/bin/rustc"
    run([rustc, "--edition=2021", "-O", main, "-o", exe, *link], env)
    return exe, None


def compare(exe, cases, env):
    output = run([exe], env, payload="".join(case["input"] + "\n" for case in cases)).stdout
    lines = output.splitlines()
    if len(lines) != len(cases):
        raise RuntimeError(f"Expected {len(cases)} output lines, got {len(lines)}")
    differences = []
    for i, (case, line) in enumerate(zip(cases, lines), 1):
        expected = " ".join(case["expected"])
        hand, pruv = line.split("|")
        for lane, actual in (("hand", hand), ("pruv", pruv)):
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
    for name, *edits in MUTANTS:
        mutated = source
        for old, new in zip(edits[::2], edits[1::2]):
            if mutated.count(old) != 1:
                raise RuntimeError(f"Stale mutant {name}")
            mutated = mutated.replace(old, new)
        mutation = scratch / name
        mutation.mkdir()
        shutil.copyfile(HERE / "pruv.json", mutation / "pruv.json")
        root = mutation / "root.pruv"
        root.write_text(mutated, encoding="utf-8")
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


CELLS = ("table_action", "uuid_ok", "image_dims_ok", "png_dims", "push_owner")


def sample(exe, lane, cell, env):
    # wait4 reports the peak for this process only. Darwin uses bytes, Linux KiB.
    with tempfile.TemporaryFile(dir=env["TMPDIR"], mode="w+") as output:
        with subprocess.Popen([exe, lane, cell], cwd=HERE, env=env, stdout=output) as process:
            _, status, usage = os.wait4(process.pid, 0)
            process.returncode = os.waitstatus_to_exitcode(status)
            if process.returncode != 0:
                raise subprocess.CalledProcessError(process.returncode, process.args)
        output.seek(0)
        ns, allocs, peak = map(int, output.read().split())
        elapsed_ms = ns / 1e6
    rss_kib = usage.ru_maxrss / (1024 if sys.platform == "darwin" else 1)
    return elapsed_ms, rss_kib, allocs, peak


def smoke(exe, rounds, env):
    for cell in CELLS:
        measurements = {"hand": [], "pruv": []}
        for index in range(rounds):
            order = ("hand", "pruv") if index % 2 == 0 else ("pruv", "hand")
            for lane in order:
                measurements[lane].append(sample(exe, lane, cell, env))
        hand_ms = statistics.median(row[0] for row in measurements["hand"])
        pruv_ms = statistics.median(row[0] for row in measurements["pruv"])
        hand_rss = max(row[1] for row in measurements["hand"])
        pruv_rss = max(row[1] for row in measurements["pruv"])
        print(f"{cell} {hand_ms:.3f} {pruv_ms:.3f} {pruv_ms / hand_ms:.4f} "
              f"{hand_rss:.0f} {pruv_rss:.0f} {pruv_rss / hand_rss:.4f} "
              f"{measurements['hand'][0][2]} {measurements['pruv'][0][2]} "
              f"{measurements['hand'][0][3]} {measurements['pruv'][0][3]}", flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--only", choices=("cases", "mutants", "perf"), default="cases")
    parser.add_argument("--lair-copy", type=lambda value: Path(value).resolve())
    parser.add_argument("--seed", type=int, default=1)
    parser.add_argument("--random", type=int, default=500)
    parser.add_argument("--rounds", type=int, default=5)
    args = parser.parse_args()
    if args.only == "perf":
        print("cell hand_ms pruv_ms time_ratio hand_KiB pruv_KiB RSS_ratio hand_allocs pruv_allocs hand_peak_B pruv_peak_B", flush=True)
    if args.rounds < 1 or args.random < 0:
        parser.error("--rounds must be positive and --random nonnegative")

    with tempfile.TemporaryDirectory(prefix=".run-", dir=HERE) as temp:
        scratch = Path(temp)
        env = dict(os.environ, TMPDIR=temp)
        if args.only != "perf":
            source = args.lair_copy
            if source is None:
                source = scratch / "lair"
                for path in SOURCES:
                    target = source / path
                    target.parent.mkdir(parents=True, exist_ok=True)
                    target.write_bytes(subprocess.run(["git", "-C", str(LAIR), "show", f"{LAIR_COMMIT}:{path}"],
                                                      capture_output=True, check=True).stdout)
            cases = json.loads(run(["node", "--disable-warning=ExperimentalWarning", HERE / "judge.mjs", source, args.seed, args.random], env).stdout)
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
                    smoke(exe, args.rounds, env)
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
