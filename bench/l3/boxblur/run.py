#!/usr/bin/env python3
"""Build the verified box-blur kernels and compare them with pinned Lair."""
import argparse
from collections import Counter
import importlib.util
import json
import os
from pathlib import Path
import random
import shutil
from statistics import median
import subprocess
import sys
import tempfile

sys.dont_write_bytecode = True
HERE = Path(__file__).resolve().parent
COMMIT = "8bd72631"
SOURCE = "src/logic/image-blur.ts"
MUTANTS = (
    ("clamp_edge", "if value > last { return last; }", "if value > last { return 0; }"),
    ("horizontal_window", "clamp_index(x + radius + 1, last)", "clamp_index(x + radius, last)"),
    ("horizontal_channel", "dst[row + x * 4 + channel] =", "dst[row + x * 4 + (3 - channel)] ="),
    ("vertical_row", "dst[out + at] =", "dst[(height - 1 - y) * stride + at] ="),
)


def fixtures(seed, count):
    rng = random.Random(seed)
    for last in (0, 1, 1920):
        for value in (-2**53, -1, 0, 1, last - 1, last, last + 1, 2**53):
            yield ["c", value, last]
    for span in range(1, 18):
        for total in range(255 * span + 1):
            yield ["t", total, span]
    for span in range(18, 512):
        near = {0, 1, 255 * span - 1, 255 * span}
        for byte in (0, 1, 127, 253, 254):
            tie = byte * span + (span + 1) // 2
            near.update(range(tie - 1, tie + 2))
        for total in sorted(near):
            yield ["t", total, span]

    def pixels(w, h):
        return rng.choices(range(256), k=4 * w * h)

    for w, h in ((1, 1), (1, 7), (7, 1), (3, 8), (8, 3)):
        data = pixels(w, h)
        for radius in (0, 1, 2, 12, 255):
            for kind in ("h", "v"):
                yield [kind, w, h, radius, data]
                yield [kind, w, h, radius, [255] * len(data)]
                yield [kind, w, h, radius, [0] * len(data)]
        for sigma in (0, -1, 0.1, 0.5, 1, 20, 128, "NaN", "inf", "-inf"):
            yield ["b", w, h, sigma, data]
        yield ["b", w, h, 8, data[:-3]]
        yield ["b", w, h, 8, data + [1, 2, 3, 4]]
    for w, h in ((0, 2), (2, 0), (-1, 2), (-1, -2)):
        yield ["b", w, h, 1, pixels(2, 2)]
    for n in range(1, 9):
        for sigma in (0, 0.1, 0.5, 1, 2, 4, 20, 128):
            yield ["r", sigma, n]
    for _ in range(count):
        w, h = rng.randint(1, 21), rng.randint(1, 21)
        data = pixels(w, h)
        radius, sigma = rng.randint(0, 255), rng.uniform(0, 128)
        yield ["r", sigma, rng.randint(1, 8)]
        yield ["h", w, h, radius, data]
        yield ["v", w, h, radius, data]
        yield ["b", w, h, sigma, data]


def run(cmd):
    proc = subprocess.run(list(map(str, cmd)), capture_output=True, text=True, timeout=600)
    if proc.returncode:
        raise RuntimeError(f"{cmd[0]} (exit {proc.returncode})\n{proc.stdout}\n{proc.stderr}")
    return proc.stdout


def verify_results(exe, lane, wire, expected, label, show_examples=True):
    actual = run([exe, lane, wire]).splitlines()
    if len(actual) != len(expected):
        raise RuntimeError(f"{label}: received {len(actual)} of {len(expected)} results")
    known = Counter()
    differences = 0
    for i, (got, want) in enumerate(zip(actual, expected), 1):
        if json.loads(got) != want["result"]:
            differences += 1
            if show_examples and differences <= 3:
                print(f"{label} case {i}: expected {str(want['result'])[:150]}, got {got[:150]}")
        elif want["known"]:
            known[want["known"]] += 1
    print(f"{label}: {len(actual)} cases, {differences} unexplained differences; spec cases {dict(known)}", flush=True)
    return differences


def perf(exe, rounds):
    samples = {}
    for line in run([exe, "perf", rounds]).splitlines():
        name, hand, pruv = line.split()
        hands, pruvs = samples.setdefault(name, ([], []))
        hands.append(int(hand))
        pruvs.append(int(pruv))
    for name, (hands, pruvs) in samples.items():
        print(f"{name}: hand {median(hands):.0f} ns, Pruv {median(pruvs):.0f} ns", flush=True)


def execute(args, work):
    spec = importlib.util.spec_from_file_location("l3_common", HERE.parent / "supervisor/common.py")
    common = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(common)
    local_compiler = HERE / ".build/target/release/pruvc"
    if local_compiler.exists():
        os.environ.setdefault("PRUVC_RS", str(local_compiler))
    compiler, _ = common.configure(work)
    root = HERE / "root.pruv"
    harness = (HERE / "harness.rs").read_text().replace("@HAND@", str(HERE / "hand/boxblur.rs"))
    proof_flags = ["--proof-cache", str(work / "proof"), "--module-cache", str(work / "modules")]

    def compile_source(backend, source, directory, manifest):
        built = compiler.compile_pruv("rs", str(source), directory, backend,
                                      ["--manifest", str(manifest), *proof_flags])
        if built["rc"]:
            return built, []
        extra = []
        if built["ll"]:
            extra, error = compiler.llvm_lto.host_objects(
                compiler.RUSTC, compiler.CLANG, built["ll"], Path(compiler.ROOT) / "pruvc/runtime.c", str(directory), "boxblur", native=True)
            if error:
                raise RuntimeError(error)
        return built, extra

    if args.only != "perf":
        copy = work / "lair"
        dst = copy / SOURCE
        dst.parent.mkdir(parents=True)
        supplied = args.lair_copy / SOURCE
        if args.lair_copy.exists() or args.lair_copy != HERE / "_lair":
            shutil.copyfile(supplied, dst)
        else:
            repo = os.environ.get("LAIR_REPO", str(HERE.parents[2].with_name("lair")))
            dst.write_bytes(subprocess.check_output(["git", "-C", repo, "show", f"{COMMIT}:{SOURCE}"]))
        cases, wire, oracle = (work / filename for filename in ("cases.json", "wire", "expected.json"))
        cases.write_text(json.dumps(list(fixtures(args.seed, args.random))))
        run([os.getenv("NODE", "node"), HERE / "judge.mjs", copy, cases, wire, oracle])
        expected = json.loads(oracle.read_text())
        llvm_wire = work / "wire-llvm"
        llvm_rows, llvm_expected = [], []
        rows = wire.read_text().splitlines()
        if len(rows) != len(expected):
            raise RuntimeError("judge emitted different numbers of cases and answers")
        for row, answer in zip(rows, expected):
            if not row.startswith("r "):
                llvm_rows.append(row)
                llvm_expected.append(answer)
        llvm_wire.write_text("\n".join(llvm_rows) + "\n")

    def build(backend, source, directory, radii_rs=""):
        directory.mkdir(exist_ok=True)
        manifest = source.with_name("pruv.json")
        if source != root:
            shutil.copyfile(HERE / "pruv.json", manifest)
        built, extra = compile_source(backend, source, directory, manifest)
        if built["rc"]:
            return None, built
        main = directory / "main.rs"
        main.write_text(harness.replace("@SOL@", built["rs"]).replace("@RADII@", radii_rs))
        if radii_rs:
            extra.extend(["--cfg", "rust_radii"])
        exe = directory / "runner"
        run([compiler.RUSTC, "--edition", "2021", "-O", "-C", "target-cpu=native", main, "-o", exe, *extra])
        return exe, built

    failed = False
    for backend in ("rust", "llvm"):
        label = f"rs/{backend}"
        exe, built = build(backend, root, work / backend)
        if not exe:
            raise RuntimeError(f"{label}: {built['errors'] or built['stderr']}")
        print(f"{label} kernels verified", flush=True)
        if args.only == "perf":
            perf(exe, args.rounds)
            continue
        failed |= bool(verify_results(exe, "hand", wire, expected, label + "/hand"))
        failed |= bool(verify_results(exe, "pruv", llvm_wire, llvm_expected, label + "/pruv"))

    if args.only == "gates" and not failed:
        original = root.read_text()
        for backend in ("rust", "llvm"):
            killed = 0
            for name, before, after in MUTANTS:
                if original.count(before) != 1:
                    raise RuntimeError(f"expected one mutation site for {name}")
                label = f"rs/{backend}/{name}"
                directory = work / f"{backend}-{name}"
                directory.mkdir()
                source = directory / "root.pruv"
                source.write_text(original.replace(before, after, 1))
                exe, built = build(backend, source, directory)
                if exe:
                    dead = bool(verify_results(exe, "pruv", llvm_wire, llvm_expected, label, show_examples=False))
                else:
                    errors = built["errors"]
                    dead = bool(errors) and all(err.get("stage") == "verify" for err in errors)
                    if not dead or any(term in str(errors).lower() for term in ("timeout", "unknown", "resource_limit")):
                        raise RuntimeError(f"{label}: {errors or built['stderr']}")
                print(f"{label}: {'killed' if dead else 'survived'}", flush=True)
                killed += dead
            print(f"rs/{backend} mutants killed: {killed}/{len(MUTANTS)}", flush=True)
            failed |= killed != len(MUTANTS)
    if args.only == "gates":
        radii_dir = work / "radii"
        radii_dir.mkdir()
        radii_source = radii_dir / "radii.pruv"
        shutil.copyfile(HERE / "radii.pruv", radii_source)
        manifest = json.loads((HERE / "pruv.json").read_text())
        manifest["root"] = radii_source.name
        radii_manifest = radii_dir / "pruv.json"
        radii_manifest.write_text(json.dumps(manifest))
        built, _ = compile_source("rust", radii_source, radii_dir, radii_manifest)
        print("rs/llvm box_radii OFF gate (LG20-L1)", flush=True)
        if built["rc"]:
            print(f"rs/rust box_radii failed: {built['errors'] or built['stderr']}", file=sys.stderr, flush=True)
            failed = True
        else:
            exe, linked = build("rust", root, radii_dir, built["rs"])
            if not exe:
                raise RuntimeError(str(linked["errors"] or linked["stderr"]))
            print("rs/rust box_radii verified", flush=True)
            failed |= bool(verify_results(exe, "pruv", wire, expected, "rs/rust/pruv with box_radii"))
    return int(failed)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--lair-copy", type=Path, default=HERE / "_lair")
    parser.add_argument("--only", choices=("gates", "perf"), default="gates")
    parser.add_argument("--seed", type=int, default=834)
    parser.add_argument("--random", type=int, default=100)
    parser.add_argument("--rounds", type=int, default=3)
    args = parser.parse_args()
    if args.rounds < 1 or args.random < 0:
        parser.error("rounds must be positive and random must be non-negative")
    with tempfile.TemporaryDirectory(prefix=".run-", dir=HERE) as tmp:
        return execute(args, Path(tmp))


if __name__ == "__main__":
    try:
        sys.exit(main())
    except (OSError, RuntimeError, subprocess.SubprocessError) as error:
        sys.exit(str(error))
