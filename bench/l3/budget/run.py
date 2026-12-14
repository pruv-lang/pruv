"""Verified shadow judge for Lair request budgets. Run from any directory."""
import argparse
from collections import Counter
from hashlib import sha256
import json
import os
from pathlib import Path
import platform
import re
import shutil
from statistics import median
import subprocess
import tempfile

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
WORK = HERE / "work"
PIN = "ff223ee4f"
SOURCES = {
    "src/backend/request-budget.ts": "8aed89e54cef2b13aa6c3b78c735a245cc62bfb74e15b142a84f46686ba2369b",
    "src/logic/budget-display.ts": "6dda5b1c0cb0e548d9e8447f2692d23adbcd52421c98f4ff1f10ac70bd38709a",
    "src/shared/engine-text.ts": "091d63dc96424e7ea421ff0680f2bcdfbf6fb00769fb8857cf0c7f9ed21e50f8",
    "src/shared/request-budget.ts": "08160e5431d77ab55efe1ae965f25cc285fee66afe4bc6792296fa0651ffb2f8",
    "src/shared/schedule-lists.ts": "1f66cced9945e2129639db4b29095a2b66d5a55e70d94e77057f02e7c6a14874",
}
PARTS = "types accounting display messages card runtime replay".split()
RUSTC = os.getenv("RUSTC") or shutil.which("rustc") or str(Path.home()/".cargo/bin/rustc")
CLANG = os.getenv("CLANG") or next((p for p in ("/opt/homebrew/opt/llvm@22/bin/clang",
        "/usr/bin/clang-22") if Path(p).exists()), "clang")


def guard(reserve):
    if platform.system() != "Darwin":
        return
    pressure = subprocess.check_output(["memory_pressure"], text=True)
    free = int(re.search(r"free percentage: (\d+)%", pressure)[1])
    swap = subprocess.check_output(["sysctl", "vm.swapusage"], text=True).strip()
    print(f"free {free}%  {swap}  load {os.getloadavg()[0]:.1f}", flush=True)
    if free < 30 + reserve:
        raise SystemExit(f"Need {30 + reserve}% free before this stage.")


def run(*cmd, reserve=0, **kw):
    if reserve:
        guard(reserve)
    return subprocess.run(cmd, cwd=HERE, check=True, **kw)


def generate(args):
    def oracle(src):
        for name, digest in SOURCES.items():
            if sha256((src/name).read_bytes()).hexdigest() != digest:
                raise ValueError(f"Not the pinned {PIN} version of {name}")
        run("node", "--max-old-space-size=192", "oracle.mjs", src, reserve=3)

    if args.lair_copy:
        return oracle(args.lair_copy.resolve())
    with tempfile.TemporaryDirectory(prefix="shadowbudget1_", suffix="_lair") as path:
        with subprocess.Popen(["git", "-C", args.lair, "archive", PIN, *SOURCES],
                              stdout=subprocess.PIPE) as archive:
            run("tar", "-x", "-C", path, stdin=archive.stdout)
            if archive.wait():
                raise RuntimeError("git archive failed")
        oracle(Path(path))


def verify(pruvc):
    # One namespace with private inout calls and explicit read-only ABI entries.
    src = "mod text;\n" + "".join((HERE/(part+".pruv")).read_text() for part in PARTS)
    (WORK/"all.pruv").write_text(src)
    run(pruvc, "work/all.pruv", "--manifest", "shadow.json", "--emit", "rs",
        "-o", "work/gen.rs", "--also-llvm", "work/gen.ll", "work/llvm.rs", reserve=2)


def check_gaps(pruvc):
    for path in sorted((HERE/"gaps").glob("*.pruv")):
        result = subprocess.run([pruvc, path, "--emit", "rs", "-o", WORK/"repro.rs"],
                                cwd=HERE, capture_output=True)
        if path.name in ("string_slice.pruv", "check_slice.pruv"):
            result.check_returncode()
            print(path.name, "accepted")
            continue
        if result.returncode != 1:
            raise RuntimeError(f"Revisit {path.name}: exit {result.returncode}")
        error = json.loads(result.stdout or result.stderr)
        diagnostic = "{stage}/{code} {line}:{col} {message}".format(**error)
        if path.read_text().splitlines()[-1] != "// " + diagnostic:
            raise RuntimeError(f"Changed diagnostic for {path.name}: {diagnostic}")
        print(path.name, diagnostic)


def build(tag):
    extra = []
    if tag == "native":
        run(CLANG, "-O2", "-c", "work/gen.ll", "-o", "work/gen.o", reserve=3)
        run(CLANG, "-O2", "-std=c11", "-DPRUV_RUST_ALLOCATOR", "-c", ROOT/"pruvc/runtime.c",
            "-o", "work/rt.o", reserve=3)
        extra = ["-C", "link-arg=work/gen.o", "-C", "link-arg=work/rt.o"]
    run(RUSTC, "--edition=2021", "-Awarnings", "-O", "--cfg", tag, "shadow_harness.rs",
        *extra, "-o", WORK/tag, reserve=3)


def judge(tags):
    data = (WORK/"input").read_bytes()
    cases = data.splitlines()
    inventory = Counter(chr(x[0]) for x in cases)
    if inventory != Counter(S=3182, C=240, T=120, U=7, P=1):
        raise ValueError(inventory)
    digest = lambda x: sha256(x).hexdigest()
    actual = {"ts": (WORK/"expected").read_bytes().splitlines()}
    for tag in tags:
        output = run(WORK/tag, input=data, stdout=subprocess.PIPE).stdout
        (WORK/(tag+".actual")).write_bytes(output)
        actual[tag] = output.splitlines()
    if any(len(rows) != len(cases) for rows in actual.values()):
        raise ValueError("Wrong row count")
    hashes = [{k: digest(v[i]) for k, v in actual.items()} for i in range(len(cases))]
    (WORK/"hashes.json").write_text(json.dumps(hashes, indent=2)+"\n")
    failed = [i+1 for i, h in enumerate(hashes) if len(set(h.values())) > 1]
    if failed:
        raise SystemExit(f"{len(failed)} mismatches, first lines {failed[:8]}")
    print("Equal", list(actual), len(hashes), inventory, digest((WORK/"expected").read_bytes()))


def timing(tags):
    samples = {tag: [] for tag in tags}
    for i in range(11):
        for tag in (tags if i % 2 == 0 else tags[::-1]):
            result = run(WORK/tag, "--time", stdout=subprocess.PIPE)
            samples[tag].append(float(result.stdout))
    (WORK/"timing.json").write_text(json.dumps(samples, indent=2)+"\n")
    print("Refusal median ns/call", {k: median(v) for k, v in samples.items()})


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--pruvc", type=Path, default=os.getenv("PRUVC", ROOT/"pruvc-rs/target/release/pruvc"))
    parser.add_argument("--lair", type=Path, default=os.getenv("LAIR_REPO", Path.home()/"Projects/lair"))
    parser.add_argument("--lair-copy", type=Path)
    parser.add_argument("--time", action="store_true")
    tags = ["hand", "generated", "native"]
    parser.add_argument("--stage", choices=["oracle","verify",*tags,"judge","gaps"])
    args = parser.parse_args()
    WORK.mkdir(exist_ok=True)
    if args.stage == "gaps":
        check_gaps(args.pruvc.resolve())
    if args.stage in (None, "oracle"):
        generate(args)
    if args.stage in (None, "verify"):
        verify(args.pruvc.resolve())
    for tag in tags:
        if args.stage in (None, tag):
            build(tag)
    if args.stage in (None, "judge"):
        judge(tags)
        if args.time:
            timing(tags)


if __name__ == "__main__":
    main()
