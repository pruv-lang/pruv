"""Check netrecords against Lair and optionally run the performance smoke cells."""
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
HAND = HERE / "hand/netrecords.rs"
MANIFEST = HERE / "pruv.json"
LAIR = Path("/Users/spica4345/Projects/lair")
COMMIT = "33d3e35c"
SOURCES = ("src/desktop/browser/network-records.ts", "src/desktop/browser/agent-type.ts",)
Q_MUTANTS = (
    ("slice-unit-pair-one", "if c >= 240 { w = 2; }", "if c >= 241 { w = 2; }"),
    ("slice-no-pair-width", "if c >= 240 { w = 2; }", "if c >= 255 { w = 2; }"),
    ("slice-continuation-counted", "if c < 128 || c >= 192 {", "if c < 128 || c >= 191 {"),
    ("slice-over-allowed", "if units + w > max {", "if units + w > max + 1 {"),
    ("slice-cut-after-char", "return i64(at);\n      }\n      units", "return i64(at) + 1;\n      }\n      units"),
    ("postcut-limit", "slice_end(post, 2048) < len(post)", "slice_end(post, 2047) < len(post)"),
    ("header-name-cap", "slice_end(name, 100)", "slice_end(name, 101)"),
    ("header-value-cap", "slice_end(value, 1000)", "slice_end(value, 999)"),
    ("weight-base", "ensures result == 200 + url + post + failure + mime + req_headers + res_headers\n{\n  return 200 +", "ensures result == 200 + url + post + failure + mime + req_headers + res_headers\n{\n  return 199 +"),
    ("weight-drops-mime", "failure + mime + req_headers + res_headers;\n}\n\npub fn bytes_after", "failure + req_headers + res_headers;\n}\n\npub fn bytes_after"),
    ("bytes-after-sign", "return bytes + weight - old;", "return bytes + old - weight;"),
    ("ring-count-limit", "while left > 200 ||", "while left > 201 ||"),
    ("ring-bytes-limit", "total > 1048576 &&", "total > 1048577 &&"),
    ("ring-keeps-one", "&& left > 1)", "&& left > 0)"),
    ("ring-bytes-ignored", "(total > 1048576 && left > 1)", "(false && left > 1)"),
    ("ring-no-subtract", "total = total - w;", "total = total - 0;"),
    ("confirm-loader-unset", "let hit: bool = loader_set && main", "let hit: bool = main"),
    ("confirm-main-ignored", "loader_set && main[i] != 0 && is_doc[i]", "loader_set && is_doc[i]"),
    ("confirm-doc-ignored", "is_doc[i] != 0 && loader_eq[i] != 0;", "loader_eq[i] != 0;"),
    ("confirm-loader-ignored", "is_doc[i] != 0 && loader_eq[i] != 0;", "is_doc[i] != 0;"),
    ("main-unknown-false", "  return true;\n}\n\n// kind", "  return false;\n}\n\n// kind"),
    ("verdict-frame-loader-ignored", "if loader_is_text { return 2; }\n    return 1;\n  }\n  if !has_id", "return 1;\n  }\n  if !has_id"),
    ("verdict-frame-parent-ok", "if !frame_main { return 0; }\n    if loader_is_text", "if loader_is_text"),
    ("verdict-redirect-without-existing", "if has_existing && redirect { return 3; }", "if redirect { return 3; }"),
    ("verdict-url-ignored", "if !url_is_text { return 0; }\n    if has_existing", "if has_existing"),
    ("verdict-response-without-existing", "if !has_existing { return 0; }\n  if kind == 2", "if kind == 2 { return 5; }\n  if !has_existing { return 0; }\n  if kind == 2"),
    ("verdict-data-zero", "if data_ok { return 6; }", "if true { return 6; }"),
    ("verdict-finished-code", "if kind == 4 { return 7; }", "if kind == 4 { return 6; }"),
    ("verdict-canceled-last", "if canceled { return 8; }\n    if error_text { return 9; }", "if error_text { return 9; }\n    if canceled { return 8; }"),
    ("verdict-failed-text-ignored", "if error_text { return 9; }", "if false { return 9; }"),
    ("edit-richtext-swapped", "if editable == 1 { return 2; }\n    return 1;", "if editable == 1 { return 1; }\n    return 2;"),
    ("edit-focus-ignored", "if (editable == 1 || editable == 2) && focusable {", "if editable == 1 || editable == 2 {"),
    ("edit-plain-dropped", "if (editable == 1 || editable == 2) && focusable {", "if editable == 1 && focusable {"),
    ("scan-first-wins", "if kinds[i] == 1 {\n      editable = values[i];", "if kinds[i] == 1 && editable == 0 {\n      editable = values[i];"),
    ("scan-focus-sticky", "focusable = values[i] == 1;", "focusable = focusable || values[i] == 1;"),
)


OUTIMPL = "impl Text for sol::pruv_owned::PruvOwned<u8> { fn bytes(&self) -> &[u8] { self.as_slice() } }"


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
                       .replace("@SOL@", str(generated)).replace("@HAND@", str(HAND))
                       .replace("@OUTIMPL@", OUTIMPL if backend == "llvm" else ""))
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
