"""LMAP-NL differential gate and runtime mutation checks."""
import argparse
import importlib.util
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys
import tempfile

sys.dont_write_bytecode = True
HERE = Path(__file__).resolve().parent
HAND = HERE / "hand/tailscaleup.rs"
ROOT = HERE / "root.pruv"
COMPILER = Path("/Users/spica4345/Projects/pruv/pruvc-rs/target/release/pruvc")
LLVM_OWNED_TEXT = """impl OwnedText for sol::pruv_owned::PruvOwned<u8> {
    fn into_text(self) -> String {
        String::from_utf8(self.as_slice().to_vec()).unwrap()
    }
    fn byte_len(&self) -> usize {
        self.as_slice().len()
    }
}"""
MUTANTS = (
    ("url-case", "if low(t[i]) != 104 ||", "if t[i] != 104 ||"),
    ("cap-199", "if units + w > 200 {", "if units + w >= 200 {"),
    ("trim-space-only", "while b > a && is_ws(t[b - 1])", "while b > a && t[b - 1] == 32"),
    ("bare-url", "if is_ws(t[p]) { return 0; }", "if false { return 0; }"),
    ("surrogate-width", "if c >= 240 { w = 2; }", "if c >= 240 { w = 1; }"),
    ("err-len-2", "if len(err) > 0 { return reason_text(err); }", "if len(err) > 2 { return reason_text(err); }"),
    ("case-sensitive-text", "if low(byte_at(e, o, p + k)) != w[k] { return false; }", "if byte_at(e, o, p + k) != w[k] { return false; }"),
    ("denied-no-permission", 'lit(e, o, n, i, str_bytes("access denied")) || lit(e, o, n, i, str_bytes("permission denied"))', 'lit(e, o, n, i, str_bytes("access denied")) || false'),
    ("retry-ignores-closing", "return launched && !login && timed_out && !closing;", "return launched && !login && timed_out;"),
    ("state-before-text", "if text_class == 1 { return 1; }\n    if text_class == 2 { return 2; }\n    if state_code == 1 { return 3; }", "if state_code == 1 { return 3; }\n    if text_class == 1 { return 1; }\n    if text_class == 2 { return 2; }"),
)


def command(*args, allowed=(0,)):
    result = subprocess.run(list(map(str, args)), capture_output=True, text=True, timeout=120)
    if result.returncode not in allowed:
        raise RuntimeError(f"{args[0]} exited {result.returncode}\n{result.stdout}{result.stderr}")
    return result


def compare(exe, label, lane, wire):
    result = command(exe, lane, wire, allowed=(0, 1))
    output = result.stdout.strip()
    print(f"{label}/{lane}: {output}", flush=True)
    summary = re.fullmatch(r"([1-9][0-9]*) cases, ([0-9]+) mismatches", output)
    if not summary or (int(summary[2]) != 0) != (result.returncode == 1):
        raise RuntimeError(f"{label}/{lane}: invalid harness result\n{result.stderr}")
    if result.stderr:
        print(result.stderr, end="", file=sys.stderr, flush=True)
    return result.returncode == 0


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--lair-copy", type=Path, required=True)
    parser.add_argument("--seed", type=int, default=2026)
    parser.add_argument("--random", type=int, default=2000)
    parser.add_argument("--perf", action="store_true", help="print smoke ratios (Pruv/hand) for clean backends")
    parser.add_argument("--rounds", type=int, default=3)
    args = parser.parse_args()
    if args.random < 0:
        parser.error("--random must be nonnegative")

    original = ROOT.read_text()
    pattern = r"^(pub )?fn (\w+)"
    if re.findall(pattern, HAND.read_text(), re.M) != re.findall(pattern, original, re.M):
        raise RuntimeError("Hand and Pruv function order or visibility differs")
    for name, old, _new in MUTANTS:
        if original.count(old) != 1:
            raise RuntimeError(f"{name}: nonunique mutation anchor")

    if COMPILER.is_file():
        os.environ.setdefault("PRUVC_RS", str(COMPILER))
    spec = importlib.util.spec_from_file_location("common", HERE.parent / "supervisor/common.py")
    common = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(common)

    with tempfile.TemporaryDirectory(prefix=".gate-", dir=HERE) as tmp:
        work = Path(tmp)
        os.environ["TMPDIR"] = tmp
        wire = work / "cases.txt"
        oracle = command(os.getenv("NODE", "node"), HERE / "judge.mjs", args.lair_copy.resolve(),
                         wire, args.seed, args.random)
        print(oracle.stdout.strip(), flush=True)
        g2, run = common.configure(work)
        harness = (HERE / "harness.rs").read_text().replace("@HAND@", HAND.as_posix())

        def build(backend, source, dest, extra=()):
            lane_harness = harness.replace("@LLVM_OWNED_TEXT@", LLVM_OWNED_TEXT if backend == "llvm" else "")
            return common.build(g2, run, "rs", backend, source, dest, lane_harness, "tailscaleup",
                                ["--manifest", str(source.with_name("pruv.json")),
                                 "--proof-cache", str(work / "proof-cache"),
                                 "--module-cache", str(work / "module-cache"), *extra])

        clean = {}
        for backend in ("rust", "llvm"):
            label = f"rs/{backend}"
            try:
                exe = build(backend, ROOT, work / backend)
                hand = compare(exe, label, "hand", wire)
                pruv = compare(exe, label, "pruv", wire)
                clean[backend] = hand and pruv
                if args.perf and clean[backend]:
                    print(label + "\n" + command(exe, "perf", args.rounds).stdout, end="", flush=True)
            except (RuntimeError, OSError, subprocess.SubprocessError) as error:
                print(f"{label}: {error}", file=sys.stderr, flush=True)
                clean[backend] = False

        killed = 0
        if clean["rust"]:
            for name, old, new in MUTANTS:
                directory = work / name
                directory.mkdir()
                mutant = directory / "root.pruv"
                mutant.write_text(original.replace(old, new, 1))
                shutil.copyfile(HERE / "pruv.json", directory / "pruv.json")
                # A mismatch must kill each mutant even when verification would reject it.
                exe = build("rust", mutant, directory, ("--no-verify",))
                killed += not compare(exe, name, "pruv", wire)
        print(f"Mutants: {killed}/{len(MUTANTS)} killed", flush=True)
        return int(not all(clean.values()) or killed != len(MUTANTS))


if __name__ == "__main__":
    try:
        sys.exit(main())
    except (RuntimeError, OSError, subprocess.SubprocessError) as error:
        sys.exit(str(error))
