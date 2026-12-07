"""Judge pinned Lair file-menu decisions on both Pruv backends."""
import argparse
import importlib.util
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile

sys.dont_write_bytecode = True
HERE = Path(__file__).resolve().parent
ROOT = HERE / "root.pruv"
COMPILER = Path("/Users/spica4345/Projects/.lair-worktrees/pruv-f58396ab/pruvc-rs/target/release/pruvc")
if not COMPILER.is_file():
    COMPILER = Path("/Users/spica4345/Projects/pruv/pruvc-rs/target/release/pruvc")

MUTANTS = (
    ("mac-trash-code", 'string_eq(code, "Backspace")', 'string_eq(code, "Del")'),
    ("relative-modifier", 'else { !mods.meta && mods.ctrl && mods.alt && mods.shift })',
     'else { !mods.meta && mods.ctrl && mods.alt && !mods.shift })'),
    ("drop-open-action", 'FileKey::OpenDefault => has_open,', 'FileKey::OpenDefault => false,'),
    ("ignore-trash-block", 'FileKey::Trash => can_trash,', 'FileKey::Trash => true,'),
    ("drive-cut", 'cut == 0 || abs[cut - 1] == 58', 'cut == 0'),
    ("preview-label", 'enter_label: keys && item == Item::Preview,', 'enter_label: false,'),
    ("editor-disabled", 'Item::OpenWith, spec.keys, web, editor_blocked',
     'Item::OpenWith, spec.keys, web, false'),
    ("editor-last", 'last: has_last && string_eq(editor.id, last)', 'last: false'),
    ("relative-menu", 'if spec.has_rel {', 'if !spec.has_rel {'),
)

def command(*args, allowed=(0,), **kwargs):
    result = subprocess.run([str(arg) for arg in args], capture_output=True, timeout=600, **kwargs)
    if result.returncode not in allowed:
        message = (result.stdout + result.stderr).decode(errors="replace")
        raise RuntimeError(f"{args[0]} exit {result.returncode}\n{message}")
    return result


def tools(work):
    compiler = Path(os.getenv("PRUVC_RS", str(COMPILER)))
    if not compiler.is_file():
        raise RuntimeError(f"Set PRUVC_RS to the prebuilt compiler (missing {compiler})")
    os.environ["PRUVC_RS"] = str(compiler.resolve())
    spec = importlib.util.spec_from_file_location("common", HERE.parent / "supervisor/common.py")
    common = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(common)
    g2, run = common.configure(work)
    cargo_rustc = Path.home() / ".cargo/bin/rustc"
    g2.RUSTC = os.getenv("RUSTC", shutil.which("rustc") or (str(cargo_rustc) if cargo_rustc.is_file() else g2.RUSTC))
    brew_clang = Path("/opt/homebrew/opt/llvm/bin/clang")
    g2.CLANG = os.getenv("PRUV_CLANG") or os.getenv("CLANG", str(brew_clang) if brew_clang.is_file() else (shutil.which("clang") or g2.CLANG))
    return common, g2, run




def run(args, work):
    common, g2, link = tools(work)
    harness = (HERE / "harness.rs").read_text().replace("@HAND@", str(HERE / "hand/filemenu.rs"))
    judge = (os.getenv("NODE", "node"), "--no-warnings", HERE / "judge.mjs",
             args.lair_copy.resolve() if args.lair_copy else "-", args.seed, args.random)

    def build(backend, source, name):
        llvm = "all()" if backend == "llvm" else "any()"
        bound = harness.replace("not(llvm)", f"not({llvm})").replace(", llvm))]", f", {llvm}))]")
        return common.build(
            g2, link, "rs", backend, source, work / backend / name, bound, "filemenu",
            ["--manifest", str(source.with_name("pruv.json")), "--proof-cache", str(work / "proofs")],
        )

    def compare(exe, label, lane, expected=0):
        result = command(*judge, exe, lane, allowed=(0, 1))
        print(f"{label}: {result.stdout.decode().strip()}", flush=True)
        return result.returncode == expected

    failed = False
    mutants = {}
    if args.only != "perf":
        print(command(*judge).stdout.decode().strip(), flush=True)
        hand_src = work / "hand.rs"
        hand_exe = work / "hand"
        hand_src.write_text(harness)
        command(g2.RUSTC, "-O", "--edition", "2021", "--cfg", "hand_only", hand_src, "-o", hand_exe)
        failed |= not compare(hand_exe, "hand", "hand")
    if args.only in (None, "mutants"):
        original = ROOT.read_text()
        for name, before, after in MUTANTS:
            if original.count(before) != 1:
                raise RuntimeError(f"nonunique mutation anchor: {name}")
            directory = work / "mutants" / name
            directory.mkdir(parents=True)
            shutil.copyfile(HERE / "pruv.json", directory / "pruv.json")
            source = directory / "root.pruv"
            source.write_text(original.replace(before, after, 1))
            mutants[name] = source

    for backend in ("rust", "llvm"):
        label = f"rs/{backend}"
        try:
            executable = build(backend, ROOT, "baseline")
            if args.only == "perf":
                print(label, flush=True)
                print(command(executable, "perf", args.rounds).stdout.decode(), end="", flush=True)
                continue
            baseline_ok = compare(executable, f"{label} Pruv", "pruv")
            failed |= not baseline_ok
            if mutants and baseline_ok:
                killed = 0
                for name, source in mutants.items():
                    try:
                        killed += compare(build(backend, source, name), f"{label}/{name}", "pruv", expected=1)
                    except (OSError, RuntimeError, subprocess.SubprocessError) as exc:
                        print(f"{label}/{name}: {exc}", file=sys.stderr, flush=True)
                print(f"{label}: {killed}/{len(mutants)} mutants killed by cases", flush=True)
                failed |= killed != len(mutants)
        except (OSError, RuntimeError, subprocess.SubprocessError) as exc:
            print(f"{label}: {exc}", file=sys.stderr, flush=True)
            failed = True
    return int(failed)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--only", choices=("cases", "mutants", "perf"))
    parser.add_argument("--lair-copy", type=Path)
    parser.add_argument("--seed", type=int, default=2026)
    parser.add_argument("--random", type=int, default=200)
    parser.add_argument("--rounds", type=int, default=3)
    args = parser.parse_args()
    if args.rounds < 1 or args.random < 0:
        parser.error("rounds must be positive and random must be nonnegative")
    with tempfile.TemporaryDirectory(prefix=".work-", dir=HERE) as work:
        return run(args, Path(work))


if __name__ == "__main__":
    try:
        sys.exit(main())
    except (OSError, RuntimeError, subprocess.SubprocessError) as exc:
        sys.exit(str(exc))
