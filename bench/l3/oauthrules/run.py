"""Check oauthrules against Lair and optionally run the performance smoke cells."""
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
ROOT = HERE / "root.pruv"
HAND = HERE / "hand/oauthrules.rs"
MANIFEST = HERE / "pruv.json"
LAIR = Path("/Users/spica4345/Projects/lair")
COMMIT = "d0be5789"
SOURCES = ("src/backend/mcp-oauth.ts",)
Q_MUTANTS = (
    ("loopback-no-ipv6", '|| string_eq(host, "[::1]"));', ");"),
    ("secure-no-target-loopback", "(mcp_loopback && target_loopback && same_host)) {", "(mcp_loopback && same_host)) {"),
    ("endpoint-and", "if parse_ok && (https || loopback) {", "if parse_ok && (https && loopback) {"),
    ("challenge-no-fold", "fold(header[s + k]) == fold(name[k])", "header[s + k] == name[k]"),
    ("prefix-no-comma", "is_ws(header[s - 1]) || header[s - 1] == 44 {", "is_ws(header[s - 1]) {"),
    ("empty-quoted-kept", "if j == p + 1 {", "if j == p + 2 {"),
    ("protected-root-path", 'let path_len: i64 = if string_eq(pathname, "/") { 0 } else { len(pathname) };', "let path_len: i64 = len(pathname);"),
    ("meta-index2-no-end", "} else if index == 2 && end > 0 {", "} else if index == 2 {"),
    ("issuer-first-only", "invariant 0 <= i && i <= ea && ea <= len(a) && ea <= len(b) && (i > 0 ==> a[0] == b[0])\n    decreases ea - i\n  {\n    if a[i] != b[i] {", "invariant 0 <= i && i <= ea && ea <= len(a) && ea <= len(b) && (i > 0 ==> a[0] == b[0])\n    decreases ea - i\n  {\n    if a[0] != b[0] {"),
    ("pkce-code", "if !pkce {\n    return 2;", "if !pkce {\n    return 3;"),
    ("rev-unchecked-flag", "if has_rev && !rev_ok {", "if !rev_ok {"),
    ("discover-declared", "if declared && !same {", "if !same {"),
    ("reserved-no-resource", '|| string_eq(name, "scope") || string_eq(name, "resource");', '|| string_eq(name, "scope");'),
    ("set-pair-keeps-duplicate", "if !seen {\n          seen = true;", "if true {\n          seen = true;"),
    ("scope-always", "if has_scope {\n    q = set_pair(q", "if true {\n    q = set_pair(q"),
    ("extra-reserved-allowed", "if !authorize_reserved(subview(extra, i, k)) {", "if true {"),
)


def command(args, check=True):
    result = subprocess.run(list(map(str, args)), capture_output=True, timeout=600)
    if check and result.returncode:
        raise RuntimeError(f"{args[0]} exited {result.returncode}\n"
                           + (result.stdout + result.stderr).decode(errors="replace"))
    return result


def build(compiler, backend, source, directory):
    directory.mkdir(parents=True, exist_ok=True)
    generated = directory / "generated.rs"
    llvm = directory / "generated.ll"
    if backend == "rust":
        flags = ["--emit", "rs", "-o", generated]
    else:
        flags = ["--backend", "llvm", "--emit", "ll", "--rust-bindings", generated, "-o", llvm]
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
        for path, flags in (
            (llvm, ["-Wno-override-module"]),
            (REPO / "pruvc/runtime.c", ["-std=c11", "-DPRUV_RUST_ALLOCATOR"]),
        ):
            obj = directory / (path.stem + ".o")
            command([clang, "-O2", *flags, "-c", path, "-o", obj])
            link.extend(["-C", f"link-arg={obj}"])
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


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--lair-copy", type=Path, help="directory containing the pinned src tree")
    parser.add_argument("--seed", type=int, default=2026)
    parser.add_argument("--random", type=int, default=200)
    parser.add_argument("--perf", action="store_true")
    parser.add_argument("--rounds", type=int, default=3)
    args = parser.parse_args()
    if args.rounds < 1 or args.random < 0:
        parser.error("rounds must be positive and random must be nonnegative")

    original = ROOT.read_text()
    functions = r"^((?:pub )?)fn (\w+)"
    if re.findall(functions, original, re.M) != re.findall(functions, HAND.read_text(), re.M):
        raise RuntimeError("hand and Pruv function order or visibility differs")
    local = REPO / "pruvc-rs/target/release/pruvc"
    installed = LAIR.parent / "pruv/pruvc-rs/target/release/pruvc"
    compiler = Path(os.getenv("PRUVC_RS") or (local if local.is_file() else installed))
    if not compiler.is_file():
        raise RuntimeError("set PRUVC_RS to an existing pruvc-rs executable")

    with tempfile.TemporaryDirectory(prefix=".gate-", dir=HERE) as tmp:
        work = Path(tmp)
        os.environ["TMPDIR"] = str(work)
        lair = args.lair_copy.resolve() if args.lair_copy else work / "lair"
        if not args.lair_copy:
            for source in SOURCES:
                dest = lair / source
                dest.parent.mkdir(parents=True, exist_ok=True)
                dest.write_bytes(command(["git", "-C", LAIR, "show", f"{COMMIT}:{source}"]).stdout)
        judge = [os.getenv("NODE", "node"), HERE / "judge.mjs", lair, args.seed, args.random]
        print(command(judge).stdout.decode().strip(), flush=True)

        mutants = {}
        for name, before, after in Q_MUTANTS:
            if original.count(before) != 1:
                raise RuntimeError(f"ambiguous mutation anchor: {name}")
            source = work / name / ROOT.name
            source.parent.mkdir()
            source.write_text(original.replace(before, after))
            shutil.copyfile(MANIFEST, source.with_name("pruv.json"))
            mutants[name] = source

        failed = False
        for backend in ("rust", "llvm"):
            try:
                exe, errors = build(compiler, backend, ROOT, work / backend)
                if errors:
                    raise RuntimeError(f"baseline verification failed: {errors}")
                print(f"rs/{backend}", flush=True)
                hand_ok = compare(judge, exe, "hand")
                pruv_ok = compare(judge, exe, "pruv")
                failed |= not (hand_ok and pruv_ok)
                if args.perf and hand_ok and pruv_ok:
                    print(command([exe, "perf", args.rounds]).stdout.decode(), end="", flush=True)
                killed = 0
                for name, source in mutants.items():
                    print(f"rs/{backend}/{name}", flush=True)
                    mutant, errors = build(compiler, backend, source, work / backend / name)
                    if errors:
                        print("killed by verification", flush=True)
                        killed += 1
                    else:
                        killed += not compare(judge, mutant, "pruv", mutation=True)
                print(f"rs/{backend}: {killed}/{len(mutants)} mutants killed", flush=True)
                failed |= killed != len(mutants)
            except (OSError, RuntimeError, subprocess.SubprocessError) as exc:
                print(f"rs/{backend}: {exc}", file=sys.stderr, flush=True)
                failed = True
        return int(failed)


if __name__ == "__main__":
    try:
        sys.exit(main())
    except (OSError, RuntimeError, subprocess.SubprocessError) as exc:
        sys.exit(str(exc))
