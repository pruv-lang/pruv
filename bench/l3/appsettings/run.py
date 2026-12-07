"""Verify the pinned Lair app-settings decisions on both rs backends."""
import argparse
import importlib.util
import os
from pathlib import Path
import shutil
import subprocess
import sys

sys.dont_write_bytecode = True
HERE = Path(__file__).resolve().parent
WORK = HERE / "work"
ROOT = HERE / "root.pruv"
COMPILERS = (
    Path("/Users/spica4345/Projects/.lair-worktrees/pruv-f58396ab/pruvc-rs/target/release/pruvc"),
    Path("/Users/spica4345/Projects/pruv/pruvc-rs/target/release/pruvc"),
)
MUTANTS = (
    ("default-grok-off", "let mut on: bool = i < 4;", "let mut on: bool = i < 3;"),
    ("ignore-saved-engine", "Some(e) => { if vec_get::<bool>(on, engine_index(e))", "Some(e) => { if !vec_get::<bool>(on, engine_index(e))"),
    ("keep-unknown-account", "vec_get::<AcctPick>(rows, i).known", "!vec_get::<AcctPick>(rows, i).known"),
    ("allow-last-disable", "return EnableVerdict::LastEngine;", "return EnableVerdict::Save;"),
    ("invert-update", "return !input.enabled;", "return input.enabled;"),
    ("lose-keep-consent", "keep_user_consent: keep,", "keep_user_consent: !keep,"),
    ("forget-without-save", "if answered { return ConsentPlan::KeepOnly; }", "if !answered { return ConsentPlan::KeepOnly; }"),
    ("hide-unknown", "if string_eq(vec_get::<String>(given, j), name)", "if !string_eq(vec_get::<String>(given, j), name)"),
    ("ignore-removed-login", "if !present && input.removed_login", "if present && input.removed_login"),
    ("rewrite-seen", "if string_eq(value, version)", "if !string_eq(value, version)"),
    ("legacy-250k", "if n == legacy_tokens_1() { return Some(legacy_percent_1()); }", "if n == legacy_tokens_1() { return Some(legacy_percent_0()); }"),
    ("consent-79", "if units + width > 80", "if units + width > 79"),
)


def command(*args, allowed=(0,), **kwargs):
    result = subprocess.run([str(arg) for arg in args], capture_output=True, timeout=600, **kwargs)
    if result.returncode not in allowed:
        message = (result.stdout + result.stderr).decode(errors="replace")
        raise RuntimeError(f"{args[0]} exit {result.returncode}\n{message}")
    return result


def tools():
    compiler = Path(os.getenv("PRUVC_RS") or next((p for p in COMPILERS if p.is_file()), COMPILERS[0]))
    if not compiler.is_file():
        raise RuntimeError(f"Set PRUVC_RS to the prebuilt compiler (missing {compiler})")
    os.environ["PRUVC_RS"] = str(compiler.resolve())
    spec = importlib.util.spec_from_file_location("common", HERE.parent / "supervisor/common.py")
    common = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(common)
    g2, run = common.configure(WORK)
    cargo_rustc = Path.home() / ".cargo/bin/rustc"
    g2.RUSTC = os.getenv("RUSTC", shutil.which("rustc") or (str(cargo_rustc) if cargo_rustc.is_file() else g2.RUSTC))
    brew_clang = Path("/opt/homebrew/opt/llvm/bin/clang")
    g2.CLANG = os.getenv("CLANG", str(brew_clang) if brew_clang.is_file() else (shutil.which("clang") or g2.CLANG))
    return common, g2, run


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--only", choices=("cases", "mutants", "perf"))
    parser.add_argument("--lair-copy", type=Path)
    parser.add_argument("--seed", type=int, default=2026)
    parser.add_argument("--random", type=int, default=2400)
    parser.add_argument("--perf", action="store_true")
    parser.add_argument("--rounds", type=int, default=3)
    args = parser.parse_args()
    if args.rounds < 1 or args.random < 0:
        parser.error("rounds must be positive and random must be nonnegative")
    if args.perf and args.only in ("cases", "mutants"):
        parser.error("--perf conflicts with --only cases or --only mutants")

    WORK.mkdir(exist_ok=True)
    os.environ["TMPDIR"] = str(WORK)
    lair = args.lair_copy.resolve() if args.lair_copy else "-"
    judge = (os.getenv("NODE", "node"), "--no-warnings", HERE / "judge.mjs", lair, args.seed, args.random)
    if args.only != "perf":
        print(command(*judge).stdout.decode().strip(), flush=True)
    common, g2, run = tools()
    harness = (HERE / "harness.rs").read_text().replace("@HAND@", str(HERE / "hand/appsettings.rs"))

    def build(backend, source, name):
        def link(cmd):
            flags = ["--cfg", "llvm"] if backend == "llvm" else []
            return run([*cmd, *flags])

        return common.build(
            g2, link, "rs", backend, source, WORK / backend / name,
            harness, "appsettings",
            ["--manifest", str(source.with_name("pruv.json")), "--proof-cache", str(WORK / "proofs")],
        )

    def compare(exe, label, lane, expected_status=0):
        result = command(*judge, exe, lane, allowed=(0, 1))
        print(f"{label}: {result.stdout.decode().strip()}", flush=True)
        if result.returncode != expected_status:
            print(result.stderr.decode().strip(), file=sys.stderr)
            return False
        return True

    mutants = {}
    if args.only in (None, "mutants"):
        original = ROOT.read_text()
        for name, before, after in MUTANTS:
            if original.count(before) != 1:
                raise RuntimeError(f"nonunique mutation anchor: {name}")
            directory = WORK / "mutants" / name
            directory.mkdir(parents=True, exist_ok=True)
            shutil.copyfile(HERE / "pruv.json", directory / "pruv.json")
            source = directory / "root.pruv"
            source.write_text(original.replace(before, after))
            mutants[name] = source

    failed = False
    if args.only != "perf":
        hand_src = WORK / "hand.rs"
        hand_exe = WORK / "hand"
        hand_src.write_text(harness.replace("@SOL@", "unused.rs"))
        command(g2.RUSTC, "-O", "--edition", "2021", "--cfg", "hand_only", hand_src, "-o", hand_exe)
        failed |= not compare(hand_exe, "hand", "hand")
    for backend in ("rust", "llvm"):
        label = f"rs/{backend}"
        try:
            runner = build(backend, ROOT, "baseline")
            baseline_ok = True
            if args.only != "perf":
                hand_ok = compare(runner, f"{label} hand", "hand")
                pruv_ok = compare(runner, f"{label} Pruv", "pruv")
                baseline_ok = hand_ok and pruv_ok
                failed |= not baseline_ok
            if baseline_ok and (args.perf or args.only == "perf"):
                result = command(runner, "perf", args.rounds)
                print(f"{label} performance smoke\n" + result.stdout.decode(), end="", flush=True)
            if mutants and baseline_ok:
                killed = 0
                for name, source in mutants.items():
                    try:
                        executable = build(backend, source, name)
                        killed += compare(executable, f"{label}/{name}", "pruv", expected_status=1)
                    except (OSError, RuntimeError, subprocess.SubprocessError) as exc:
                        print(f"{label}/{name} could not be judged\n{exc}", file=sys.stderr, flush=True)
                print(f"{label}: {killed}/{len(mutants)} mutants killed by cases", flush=True)
                failed |= killed != len(mutants)
        except (OSError, RuntimeError, subprocess.SubprocessError) as exc:
            print(f"{label}: {exc}", file=sys.stderr, flush=True)
            failed = True
    return int(failed)


if __name__ == "__main__":
    try:
        sys.exit(main())
    except (OSError, RuntimeError, subprocess.SubprocessError) as exc:
        sys.exit(str(exc))
