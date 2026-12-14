#!/usr/bin/env python3
"""Compare the pinned Lair placement trace with hand Rust and verified Pruv."""
import argparse
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
SEED = 47643086
ROOT = "root.pruv"
HAND = "hand/bookmarkplace.rs"
HARNESS = "harness.rs"
sys.dont_write_bytecode = True
sys.path.insert(0, str(REPO / "tests"))
import llvm_lto  # noqa: E402

MUTANTS = (
    ("premature-offsets", "dynamic-offsets", HARNESS,
     '            el.write(Property::Width, &px(requested_width));\n'
     '            let width = el.offset_width(&sizes);\n'
     '            let height = el.offset_height(&sizes);',
     '            let width = el.offset_width(&sizes);\n'
     '            let height = el.offset_height(&sizes);\n'
     '            el.write(Property::Width, &px(requested_width));'),
    ("strict-less-fit", "inclusive-fit", HAND,
     "below + height <= viewport.height - 8.0", "below + height < viewport.height - 8.0"),
    ("omit-lower-clamp", "oversized", HAND,
     "let clamped_left = rect.left.min(viewport.width - width - 8.0).max(8.0);",
     "let clamped_left = rect.left.min(viewport.width - width - 8.0);"),
    ("requested-width-for-left", "measured-not-requested", HARNESS,
     "placement::coordinates(rect, viewport, PanelSize { width, height });",
     "placement::coordinates(rect, viewport, PanelSize { width: requested_width as i64, height });"),
)


class CommandError(RuntimeError):
    pass


def run(args, *, cwd=HERE, payload=None, env=None):
    args = list(map(str, args))
    result = subprocess.run(args, cwd=cwd, env=env, input=payload, capture_output=True,
                            encoding="utf-8", timeout=180)
    if result.returncode:
        raise CommandError(f"{' '.join(args)} exited {result.returncode}\n"
                           f"{result.stdout}{result.stderr}".rstrip())
    return result.stdout


def replace_once(source, old, new):
    if source.count(old) != 1:
        raise RuntimeError(f"Expected exactly one copy of {old!r}")
    return source.replace(old, new, 1)


def prepare_abi_error(diagnostic):
    source = (HERE / ROOT).read_text().splitlines()
    for line in diagnostic.splitlines():
        if not line.startswith("{"):
            continue
        event = json.loads(line)
        if (event.get("stage"), event.get("code")) not in (
            ("codegen", "unsupported_type"), ("type", "entry_signature"),
        ):
            continue
        at = event.get("line", 0)
        if (0 < at <= len(source) and "pub fn prepare(" in source[at - 1]
                or "prepare" in event.get("message", "")):
            return True
    return False


def build(backend, work, env, *, mutant=None, adapter=False, show_entries=False):
    lane = mutant[0] if mutant else f"{backend}-abi-adapter" if adapter else backend
    folder = work / lane
    (folder / "hand").mkdir(parents=True)
    for path in (HARNESS, HAND, "pruv.json"):
        shutil.copyfile(HERE / path, folder / path)
    if mutant:
        _, _, path, original, replacement = mutant
        destination = folder / path
        destination.write_text(replace_once(destination.read_text(), original, replacement))
    rustc = env.get("RUSTC", "rustc")
    flags = ["--cfg", "hand"] if backend == "hand" else []
    if backend != "hand":
        source = (HERE / ROOT).read_text()
        if adapter:
            source = replace_once(source, "pub fn prepare(", "fn prepare(")
            source += "\n" + (HERE / "harness_entry.pruv").read_text()
            flags += ["--cfg", "abi_adapter"]
        (folder / ROOT).write_text(source)
        command = [env["PRUVC_RS"], ROOT, "--manifest", "pruv.json", "--backend", backend,
                   "--proof-cache", work / "proof", "--module-cache", work / "modules"]
        command += (["--emit", "ll", "-o", "solution.ll", "--rust-bindings", "solution.rs"]
                    if backend == "llvm" else ["--emit", "rs", "-o", "solution.rs"])
        run(command, cwd=folder, env=env)
        if show_entries:
            entries = r"[ _](?:begin|prepare|judge_prepare|coordinates)(?:__typed)?\("
            for line in (folder / "solution.rs").read_text().splitlines():
                if line.strip().startswith("pub fn ") and re.search(entries, line):
                    print(f"{lane} binding: {line.strip()}", flush=True)
        if backend == "llvm":
            if show_entries:
                for line in (folder / "solution.ll").read_text().splitlines():
                    if line.startswith("define ") and "pruv_abi_" in line and re.search(entries, line):
                        print(f"{lane} LLVM: {line}", flush=True)
            flags += llvm_lto.bench_link_args(env.get("CLANG", "clang"), folder / "solution.ll",
                                              REPO / "pruvc/runtime.c", rustc=rustc, native=True)
    exe = folder / "runner"
    run([rustc, "--edition=2021", "-O", "-C", "target-cpu=native", HARNESS, "-o", exe, *flags],
        cwd=folder, env=env)
    return exe


def evaluate(exe, cases, env):
    payload = "".join(case["input"] + "\n" for case in cases)
    output = run([exe], payload=payload, env=env).splitlines()
    if len(output) != len(cases):
        raise RuntimeError(f"{exe.parent.name}: {len(output)} outputs for {len(cases)} inputs")
    return [line.split("|") for line in output]


def compare(exe, cases, env):
    for case, got in zip(cases, evaluate(exe, cases, env)):
        if got != case["expected"]:
            raise RuntimeError(f"{exe.parent.name} {case['label']}: {case['input']}\n"
                               f"expected {case['expected']}\n     got {got}")
    print(f"{exe.parent.name}: {len(cases)} compared, 0 differences, 0 exclusions", flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--lair-copy", type=Path)
    parser.add_argument("--seed", type=int, default=SEED)
    parser.add_argument("--random", type=int, default=20_000)
    parser.add_argument("--backend", choices=("hand", "rust", "llvm"), action="append")
    parser.add_argument("--oracle-only", action="store_true")
    parser.add_argument("--no-mutants", action="store_true")
    parser.add_argument("--show-entries", action="store_true")
    args = parser.parse_args()
    if not 0 < args.seed < 2**32 or args.random < 0:
        parser.error("seed must be a nonzero 32-bit integer and random count must be nonnegative")

    with TemporaryDirectory(prefix="ahv_", dir="/tmp") as temp:
        work = Path(temp)
        print(f"TEMP {temp} (automatically removed on exit)", flush=True)
        env = dict(os.environ, TMPDIR=temp, XDG_CACHE_HOME=str(work / "cache"))
        env.setdefault("PRUVC_RS", str(REPO / "pruvc-rs/target/release/pruvc"))
        os.environ["TMPDIR"] = temp
        os.environ.setdefault("PRUVC_RS", env["PRUVC_RS"])
        cases = json.loads(run([env.get("NODE", "node"), HERE / "judge.mjs",
                                args.lair_copy.resolve() if args.lair_copy else "",
                                args.seed, args.random], env=env))
        mode = "copy" if args.lair_copy else "Git"
        print(f"oracle ({mode}): {len(cases) - args.random} fixed, {args.random} seeded, "
              f"seed {args.seed}, no exclusions", flush=True)
        if args.oracle_only:
            return

        errors = []
        for backend in args.backend or ("hand", "rust", "llvm"):
            try:
                try:
                    exe = build(backend, work, env, show_entries=args.show_entries)
                except CommandError as error:
                    diagnostic = str(error)
                    if backend != "llvm" or not prepare_abi_error(diagnostic):
                        raise
                    print(f"llvm exact Option<Viewport> entry refused:\n{diagnostic}", flush=True)
                    exe = build(backend, work, env, adapter=True, show_entries=args.show_entries)
                compare(exe, cases, env)
            except RuntimeError as error:
                errors.append(error)
                print(error, file=sys.stderr, flush=True)

        if not args.no_mutants:
            by_label = {case["label"]: case for case in cases}
            for mutant in MUTANTS:
                name, label, *_ = mutant
                case = by_label[label]
                [got] = evaluate(build("hand", work, env, mutant=mutant), [case], env)
                if got == case["expected"]:
                    errors.append(RuntimeError(f"surviving mutant {name}: {label}"))
                else:
                    difference = next((f"{expected} -> {observed}" for expected, observed
                                       in zip(case["expected"], got) if expected != observed),
                                      "trace length changed")
                    print(f"mutant killed: {name} ({label}): {difference}", flush=True)
        if errors:
            raise SystemExit(1)


if __name__ == "__main__":
    main()
