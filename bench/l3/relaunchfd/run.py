"""Judge relaunchfd against the pinned Lair source and run Pruv checks."""
import argparse
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys
import tempfile

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
SOURCE = HERE / "root.pruv"
HAND = HERE / "hand/relaunchfd.rs"
LAIR = Path(os.environ.get("LAIR_REPO", str(Path.home() / "Projects/lair")))
PIN = "330f069f:src/desktop/linux-relaunch.ts"
Q_MUTANTS = (
    ("skip-first-close", "if stat[i - 1] == 41 { return i; }",
     "if stat[i - 1] == 41 { return 0; }"),
    ("ignore-zombie", "&& stat[begin] == 90;", "&& stat[begin] == 83;"),
    ("wrong-start-field", "if field == 19 {", "if field == 18 {"),
    ("parse-base-seven", "value * 8 +", "value * 7 +"),
    ("allow-empty-target", "if start >= end || target[end] != 93",
     "if start > end || target[end] != 93"),
    ("ignore-link-mismatch", "if !string_eq(link, target) { return 4; }",
     "if string_eq(link, target) { return 4; }"),
    ("wrong-cloexec-bit", "return (flags & 524288) != 0;", "return (flags & 262144) != 0;"),
    ("wrong-helper-log", 'if string_eq(code, "log") { return 4; }',
     'if string_eq(code, "log") { return 5; }'),
)


def command(args, *, env, check=True):
    result = subprocess.run(list(map(str, args)), capture_output=True, text=True, timeout=600, env=env)
    if check and result.returncode:
        raise RuntimeError(f"{args[0]} exited {result.returncode}\n{result.stdout}{result.stderr}")
    return result


def build(rustc, compiler, backend, source, dest, env):
    dest.mkdir(parents=True, exist_ok=True)
    generated = dest / "generated.rs"
    link = []
    cfg = []
    if compiler is not None:
        cfg = ["--cfg", "pruv"]
        llvm = dest / "generated.ll"
        flags = ["--emit", "rs", "-o", generated]
        if backend == "llvm":
            flags = ["--backend", "llvm", "--emit", "ll", "--rust-bindings", generated, "-o", llvm]
        result = command([compiler, source, "--manifest", source.with_name("pruv.json"), *flags],
                         env=env, check=False)
        if result.returncode:
            output = result.stdout + result.stderr
            diagnostics = [json.loads(line) for line in output.splitlines() if line.startswith("{")]
            if diagnostics and all(d.get("stage") == "verify" for d in diagnostics):
                return None, output.strip()
            raise RuntimeError(output.strip())
        if backend == "llvm":
            sys.dont_write_bytecode = True
            sys.path.insert(0, str(REPO / "tests"))
            import llvm_lto

            link, error = llvm_lto.host_objects(
                rustc, env.get("CLANG", "clang"), llvm, REPO / "pruvc/runtime.c", dest, "generated"
            )
            if error:
                raise RuntimeError(error)
    harness = dest / "main.rs"
    harness.write_text((HERE / "harness.rs").read_text()
                       .replace("@SOL@", str(generated)).replace("@HAND@", str(HAND)))
    exe = dest / "runner"
    command([rustc, "-O", "--edition", "2021", *cfg, harness, "-o", exe, *link], env=env)
    return exe, None


def judge(lair, exe, case_file, env):
    result = command([env.get("NODE", "node"), HERE / "judge.mjs", lair, exe, case_file],
                     env=env, check=False)
    line = result.stdout.strip()
    match = re.fullmatch(r"stat=\d+ flags=\d+ fd=\d+ helper=\d+ KD=\d+ rows=\d+ differences=(\d+)", line)
    if not match or result.returncode != int(int(match[1]) != 0):
        raise RuntimeError(f"judge failed\n{line}\n{result.stderr}")
    return int(match[1]), line, result.stderr


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--lair-copy", type=Path)
    parser.add_argument("--hand-only", action="store_true")
    parser.add_argument("--only", choices=["cases", "mutants", "perf"])
    parser.add_argument("--backend", choices=["rust", "llvm", "both"], default="both")
    parser.add_argument("--rounds", type=int, default=3)
    parser.add_argument("--pruvc", default=os.getenv("PRUVC_RS"))
    args = parser.parse_args()
    if args.rounds < 1:
        parser.error("--rounds must be positive")
    if args.hand_only and args.only in ("mutants", "perf"):
        parser.error("--hand-only supports cases")
    rustc = os.getenv("RUSTC") or shutil.which("rustc") or str(Path.home() / ".cargo/bin/rustc")
    compiler = None
    if not args.hand_only:
        candidates = [REPO / "pruvc-rs/target/release/pruvc", Path.home() / "Projects/pruv/pruvc-rs/target/release/pruvc"]
        compiler = args.pruvc or shutil.which("pruvc") or next((p for p in candidates if p.is_file()), None)
        if compiler is None:
            parser.error("set --pruvc to a pruvc executable")
        compiler = shutil.which(str(compiler)) or str(Path(compiler).resolve())

    original = SOURCE.read_text()
    signatures = r"^((?:pub )?)fn (\w+)"
    if re.findall(signatures, original, re.M) != re.findall(signatures, HAND.read_text(), re.M):
        raise RuntimeError("hand and Pruv function order or visibility differs")
    failures = 0
    with tempfile.TemporaryDirectory(prefix=".run-", dir=HERE) as tmp:
        work = Path(tmp)
        env = {**os.environ, "TMPDIR": tmp}
        os.environ["TMPDIR"] = tmp  # llvm_lto launches its own subprocesses.
        lair = args.lair_copy.resolve() if args.lair_copy else work / "lair"
        if not args.lair_copy and args.only != "perf":
            path = lair / PIN.split(":", 1)[1]
            path.parent.mkdir(parents=True)
            path.write_text(command(["git", "-C", LAIR, "show", PIN], env=env).stdout)

        if args.only in (None, "cases"):
            exe, _ = build(rustc, None, "rust", SOURCE, work / "hand", env)
            differences, summary, stderr = judge(lair, exe, work / "cases.tsv", env)
            print("hand", summary, flush=True)
            if differences:
                print(stderr, file=sys.stderr)
                failures += 1
        if args.hand_only:
            return int(failures != 0)

        mutants = []
        if args.only in (None, "mutants"):
            for name, before, after in Q_MUTANTS:
                if original.count(before) != 1:
                    raise RuntimeError(f"ambiguous mutation anchor {name}")
                source = work / "mutants" / name / "root.pruv"
                source.parent.mkdir(parents=True)
                source.write_text(original.replace(before, after))
                shutil.copyfile(HERE / "pruv.json", source.with_name("pruv.json"))
                mutants.append((name, source))

        backends = ("rust", "llvm") if args.backend == "both" else (args.backend,)
        for backend in backends:
            try:
                exe, verification = build(rustc, compiler, backend, SOURCE, work / backend, env)
                if verification:
                    raise RuntimeError(f"baseline verification failed\n{verification}")
                if args.only in (None, "cases", "mutants"):
                    differences, summary, stderr = judge(lair, exe, work / "cases.tsv", env)
                    print(backend, summary, flush=True)
                    if differences:
                        raise RuntimeError(stderr)
                if args.only in (None, "perf"):
                    print(backend, command([exe, "perf", args.rounds], env=env).stdout, end="", flush=True)
                killed = 0
                for name, source in mutants:
                    mutant, error = build(rustc, compiler, backend, source, work / backend / name, env)
                    if error:
                        verdict = "verifier"
                    else:
                        differences, _, _ = judge(lair, mutant, work / "cases.tsv", env)
                        verdict = "judge" if differences else "survived"
                    killed += verdict != "survived"
                    print(f"{backend} {name} {verdict}", flush=True)
                if mutants:
                    print(f"{backend} {killed}/{len(mutants)} mutants killed", flush=True)
                    failures += killed != len(mutants)
            except (OSError, RuntimeError, subprocess.SubprocessError) as error:
                print(f"{backend}: {error}", file=sys.stderr, flush=True)
                failures += 1
    return int(failures != 0)


if __name__ == "__main__":
    try:
        sys.exit(main())
    except (OSError, RuntimeError, subprocess.SubprocessError) as error:
        sys.exit(str(error))
