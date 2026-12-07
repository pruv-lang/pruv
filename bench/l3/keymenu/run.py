"""Verify and judge the Lair 8bd72631 keybinding port on both rs backends."""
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
COMPILER = WORK / "target/release/pruvc"
LAIR = Path("/Users/spica4345/Projects/lair")
PIN = "8bd72631"
SOURCES = ("src/logic/keybindings.ts", "src/shared/keybindings.ts", "src/shared/commands.ts", "src/renderer/keybindings.ts")
MUTANTS = (
    ("first-wins", "let key_index: usize = i;",
     "let key_index: usize = start + (end - 1 - i);"),
    ("menu-return", "} else if !web || web_key_class(key, mac) != 1 {",
     "}\n                if !web || web_key_class(key, mac) != 1 {"),
    ("uncatchable", "web_key_class(key, mac) != 1", "web_key_class(key, mac) != 3"),
    ("same-removal", "if (same == -1 || command != same) && (len(out) == 0 || command != direct)",
     "if len(out) == 0 || command != direct"),
)
ABI = {"rust": "Vec<i64>", "llvm": "sol::pruv_owned::PruvOwned<i64>"}
# The LLVM entry record carries its own Tables type (sol::pruv_elements::Tables).
TABLES = {"rust": "sol::Tables", "llvm": "sol::pruv_elements::Tables"}


def command(*args, allowed=(0,), **kwargs):
    result = subprocess.run([str(arg) for arg in args], capture_output=True, timeout=600, **kwargs)
    if result.returncode not in allowed:
        message = (result.stdout + result.stderr).decode(errors="replace")
        raise RuntimeError(f"{args[0]} exit {result.returncode}\n{message}")
    return result


def tools():
    compiler = Path(os.getenv("PRUVC_RS", str(COMPILER)))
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
    parser.add_argument("--random", type=int, default=200)
    parser.add_argument("--perf", action="store_true")
    parser.add_argument("--rounds", type=int, default=3)
    args = parser.parse_args()
    if args.rounds < 1 or args.random < 0:
        parser.error("rounds must be positive and random must be nonnegative")
    if args.perf and args.only in ("cases", "mutants"):
        parser.error("--perf conflicts with --only cases or --only mutants")

    WORK.mkdir(exist_ok=True)
    os.environ["TMPDIR"] = str(WORK)
    lair = args.lair_copy.resolve() if args.lair_copy else WORK / "lair"
    if args.lair_copy is None:
        for path in SOURCES:
            output = lair / path
            output.parent.mkdir(parents=True, exist_ok=True)
            output.write_bytes(command("git", "-C", LAIR, "show", f"{PIN}:{path}").stdout)

    perf_input = WORK / "perf.txt"
    judge = (os.getenv("NODE", "node"), "--no-warnings", HERE / "judge.mjs", lair, perf_input, args.seed, args.random)
    print(command(*judge).stdout.decode().strip(), flush=True)
    common, g2, run = tools()
    harness = (HERE / "harness.rs").read_text().replace("@HAND@", str(HERE / "hand/keymenu.rs"))

    def build(backend, source, name):
        return common.build(
            g2, run, "rs", backend, source, WORK / backend / name,
            harness.replace("@WORDS@", ABI[backend]).replace("@TABLES@", TABLES[backend]), "keymenu",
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
        hand_src.write_text(harness.replace("@WORDS@", "Vec<i64>").replace("@TABLES@", "sol::Tables"))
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
                result = command(runner, "perf", args.rounds, input=perf_input.read_bytes())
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
