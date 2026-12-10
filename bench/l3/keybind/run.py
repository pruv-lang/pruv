"""Verify and judge the Lair dc75b4738 keybinding port on both rs backends."""
import argparse
import json
import os
from pathlib import Path
import platform
import re
import shutil
import subprocess
import sys

sys.dont_write_bytecode = True
HERE = Path(__file__).resolve().parent
WORK = HERE / "work"
ROOT = HERE / "root.pruv"
REPO = HERE.parents[2]
sys.path.insert(0, str(REPO / "tests"))
import llvm_lto
COMPILER = Path(os.environ.get("PRUVC_RS", str(REPO / "pruvc-rs/target/release/pruvc")))
LAIR = Path(os.environ.get("LAIR_REPO", str(Path.home() / "Projects/lair")))
PIN = "dc75b4738"
SOURCES = ("src/logic/keybindings.ts", "src/shared/keybindings.ts", "src/shared/commands.ts")
MUTANTS = (
    ("minus-as-equal", "if byte == 45 { return Some(75); }", "if byte == 45 { return Some(76); }"),
    ("event-shift-as-alt", "alt: flags.alt,\n                shift: flags.shift,",
     "alt: flags.alt || flags.shift,\n                shift: false,"),
    ("allow-os-reservations", "if !mac && key_protected_other(slot) { return Some(Issue::Protected); }",
     "if !mac && key_protected_other(slot) { return None; }"),
    ("keep-empty-after-protected", "if count == 0 && total > 0 { return refused",
     "if count < 0 && total > 0 { return refused"),
    # the per-OS web record read as one list: the mac list on every OS
    ("split-web-as-same", "if mac { return Some(KeyList::WebMac); }\n                return Some(KeyList::WebOther);",
     "return Some(KeyList::WebMac);"),
    # the per-OS web record ignored: desktop defaults instead
    ("split-web-ignored", "if mac { return Some(KeyList::WebMac); }\n                return Some(KeyList::WebOther);", ""),
    # `bind: { default: [] }` rows (workspace-N) given the first desktop list of the OS-split kind
    ("empty-default-other-os", "if bind.split_default && !mac { return Some(KeyList::DefaultOther); }",
     "if !mac { return Some(KeyList::DefaultOther); }"),
    # web `other: []` read as no web field (filter the desktop keys)
    ("empty-web-list-as-filter", "WebMode::Split => {\n                if mac",
     "WebMode::Split => {\n                if !mac && len(bind.web_other) == 0 { return Some(KeyList::DefaultMac); }\n                if mac"),
)
ABI = {
    "rust": """type PruvText = String;
fn string_slice(value: &PruvText) -> &str { value.as_str() }
""",
    "llvm": """type PruvText = sol::pruv_owned::PruvText;
fn string_slice(value: &PruvText) -> &str { str::from_utf8(value.as_slice()).unwrap() }
""",
}


def command(*args, allowed=(0,), **kwargs):
    result = subprocess.run([str(arg) for arg in args], capture_output=True, timeout=600, **kwargs)
    if result.returncode not in allowed:
        message = (result.stdout + result.stderr).decode(errors="replace")
        raise RuntimeError(f"{args[0]} exit {result.returncode}\n{message}")
    return result


def tool(name):
    return shutil.which(name) or str(Path.home() / ".cargo/bin" / name)


def one_run(exe, cell, lane, data):
    """One process: the harness's timed passes plus that process's max RSS (bytes) from /usr/bin/time."""
    mac = platform.system() == "Darwin"
    result = command("/usr/bin/time", "-l" if mac else "-v", exe, "perf", cell, lane, input=data)
    run = json.loads(result.stdout)
    error = result.stderr.decode()
    if mac:
        run["rss"] = int(re.search(r"(\d+)\s+maximum resident set size", error).group(1))
    else:
        run["rss"] = 1024 * int(re.search(r"Maximum resident set size \(kbytes\): (\d+)", error).group(1))
    return run


def perf(exe, label, data, rounds):
    median = lambda values: sorted(values)[len(values) // 2]
    print(f"{label} performance smoke, load {os.getloadavg()[0]:.1f} ({platform.system()}; median of {rounds} "
          "alternating processes; ratio = Pruv / hand)")
    cells = ("normalize_key M", "key_from_event M", "validate_overrides L", "sanitize_overrides L", "find_conflict L")
    for cell, name in enumerate(cells):
        runs = {"hand": [], "pruv": []}
        for r in range(rounds):
            for lane in (("hand", "pruv") if r % 2 == 0 else ("pruv", "hand")):
                runs[lane].append(one_run(exe, cell, lane, data))
        value = {lane: {key: median([x[key] for x in runs[lane]]) for key in runs[lane][0]} for lane in runs}
        h, s = value["hand"], value["pruv"]
        print(f"  {name}: time {s['ns'] / h['ns']:.3f} ({s['ns']:.0f}/{h['ns']:.0f} ns) allocs {s['allocs']}/{h['allocs']} "
              f"peak heap {s['peak_heap']}/{h['peak_heap']} max RSS {s['rss'] / h['rss']:.3f} ({s['rss']}/{h['rss']})",
              flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--only", choices=("cases", "mutants", "perf"))
    parser.add_argument("--lair-copy", type=Path)
    parser.add_argument("--seed", type=int, default=2026)
    parser.add_argument("--random", type=int, default=200)
    parser.add_argument("--perf", action="store_true")
    parser.add_argument("--rounds", type=int, default=9)
    parser.add_argument("--no-verify", action="store_true")
    parser.add_argument("--compiler", default=str(COMPILER))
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
    harness = (HERE / "harness.rs").read_text().replace("@HAND@", str(HERE / "hand/keybindings.rs"))

    def build(backend, source, name):
        out = WORK / backend / name
        out.mkdir(parents=True, exist_ok=True)
        binding = out / "solution.rs"
        artifact = out / "gen.ll" if backend == "llvm" else binding
        cmd = [args.compiler, source, "--manifest", source.with_name("pruv.json"), "--backend", backend, "-o", artifact,
               "--proof-cache", WORK / "proofs", "--module-cache", WORK / "modules"]
        if backend == "llvm":
            cmd += ["--rust-bindings", binding]
        if args.no_verify:
            cmd += ["--no-verify"]
        command(*cmd)
        link = []
        if backend == "llvm":
            clang = os.environ.get("PRUV_CLANG") or shutil.which("clang") or "clang"
            link = llvm_lto.bench_link_args(clang, artifact, REPO / "pruvc/runtime.c", rustc=tool("rustc"))
        main_rs = out / "main.rs"
        main_rs.write_text(harness.replace("@SOL@", str(binding)).replace("@ABI@", ABI[backend]))
        command(tool("rustc"), "-O", "--edition", "2021", main_rs, "-o", out / "runner", *link)
        return out / "runner"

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
                perf(runner, label, perf_input.read_bytes(), args.rounds)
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
