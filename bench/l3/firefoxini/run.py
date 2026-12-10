#!/usr/bin/env python3
"""Compare the hand port and compiler outputs with the pinned Lair oracle."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import shutil
from statistics import median
import subprocess
import sys
from tempfile import TemporaryDirectory
import os as _os, sys as _sys
_sys.path.insert(0, _os.path.join(_os.path.dirname(_os.path.abspath(__file__)), '..', '..', '..', 'tests'))
import llvm_lto  # noqa: E402

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
HAND = HERE / "hand/firefoxini.rs"
LAIR = Path(os.environ.get("LAIR_REPO", str(Path.home() / "Projects/lair")))
LAIR_COMMIT = "dc75b4738"
SOURCE = "src/desktop/browser/import/detect.ts"
# The judged lines of SOURCE at LAIR_COMMIT: (first, last, sha256 of the lines joined by '\n').
RANGES = [
    (83, 83, "f810135fb0716b6ca3bb863ed18bed5e9439c004eae4c1dc92c4736d38bd2828"),    # the section type
    (85, 101, "8d3614e5f6ddcef7820a63f77036a16a8c794cb6ab4235fb642279653b16ae14"),   # parseIni
    (106, 121, "1f27712099b222e2acaa202a22b4cb0080f43a1f6b91f345b1ff620872c0c103"),  # selection and ordering
]
CELLS = {"M": 100_000, "L": 2_000}
# name -> (old, new) applied to both languages, or {"pruv": .., "hand": ..} where the spellings differ.
MUTANTS = {
    "ignore-relative-key": ('"IsRelative"', '"IsRelativE"'),
    "ignore-install": ('"Install"', '"Ignored"'),
    "empty-name": ("if s.name.start < s.name.end {", "if s.name.start == s.name.end {"),
    "zero-is-relative": ("!bytes_equal(b, s.relative", "bytes_equal(b, s.relative"),
    "wrong-default-match": ("if bytes_equal(b, path.start", "if !bytes_equal(b, path.start"),
    "rank_last_default": {
        "pruv": ("let d: Span = vec_get::<Span>(defaults, i);\n        if bytes_equal(b, path.start, path.end, b, d.start, d.end) { return i; }",
                 "let d: Span = vec_get::<Span>(defaults, usize(len(defaults)) - 1 - i);\n        if bytes_equal(b, path.start, path.end, b, d.start, d.end) { return usize(len(defaults)) - 1 - i; }"),
        "hand": ("let d = defaults[i];\n        if bytes_equal(b, path.start, path.end, b, d.start, d.end) { return i; }",
                 "let d = defaults[defaults.len() - 1 - i];\n        if bytes_equal(b, path.start, path.end, b, d.start, d.end) { return defaults.len() - 1 - i; }"),
    },
    "key_desc": {"pruv": ("return i64(r.rank);", "return 0 - i64(r.rank);"),
                 "hand": ("return r.rank as i64;", "return 0 - r.rank as i64;")},
    "profile_empty_digits": ("end - start < 8", "end - start < 7"),
    "value_keeps_eq": ("eq + 1, line.end)", "eq, line.end)"),
    # an empty default only shifts every later rank, so the output is the same: the contract must reject it
    "default_empty": {"pruv": ("if s.default.start < s.default.end {", "if s.default.start <= s.default.end {")},
}


def run(cmd, env, payload=None, check=True, cwd=HERE):
    result = subprocess.run([str(arg) for arg in cmd], cwd=cwd, env=env, input=payload,
                            text=True, encoding="utf-8", capture_output=True, timeout=600)
    if check and result.returncode:
        raise RuntimeError(f"{cmd[0]} exited {result.returncode}\n{result.stdout}{result.stderr}")
    return result


def structure(hand, source):
    """the same fns and the same types (member names) in file order, and per fn the same count of loops and pushes"""
    hand = re.sub(r"//[^\n]*", "", hand)
    source = re.sub(r"(?m)^\s*//[^\n]*", "", source)
    source = re.sub(r"^pred fn .*?^}\n", "", source, flags=re.M | re.S)

    def fns(src):
        return re.findall(r"^(?:pub )?fn (\w+)", src, re.M)

    def types(src):
        out = []
        for kind, name, body in re.findall(r"^(?:pub )?(struct|enum) (\w+) \{(.*?)\}", src, re.M | re.S):
            out.append((kind, name, tuple(re.sub(r"^pub ", "", m.strip()).split(":")[0]
                                          for m in body.split(",") if m.strip())))
        return out

    def body(src, name):
        m = re.search(rf"^(?:pub )?fn {name}\b", src, re.M)
        n = re.compile(r"^(?:pub )?(?:fn|struct|enum|const) ", re.M).search(src, m.end())
        return src[m.start():n.start() if n else len(src)]

    diffs = []
    hf, rf = fns(hand), fns(source)
    if hf != rf:
        diffs.append(f"fns differ: hand {hf}, Pruv {rf}")
    ht, rt = types(hand), types(source)
    if ht != rt:
        diffs.append(f"types differ: hand {ht}, Pruv {rt}")
    for name in hf:
        if name in rf:
            h = tuple(len(re.findall(p, body(hand, name))) for p in (r"\bwhile\b", r"\.push(?:_str)?\("))
            r = tuple(len(re.findall(p, body(source, name))) for p in (r"\bwhile\b", r"vec_push::|string_push_str\("))
            if h != r:
                diffs.append(f"{name}: hand loops/pushes {h}, Pruv {r}")
    if diffs:
        raise RuntimeError("Hand/Pruv structure differs\n" + "\n".join(diffs))
    print(f"structure: 0 differences ({len(hf)} fns, {len(ht)} types)", flush=True)


def write_lair(work, lair_copy):
    """work/lair.ts: the judged ranges, asserted by number and hash, inside a host wrapper; Node strips the types"""
    if lair_copy:
        text = (lair_copy / SOURCE).read_text(encoding="utf-8")
    else:
        text = subprocess.run(["git", "-C", str(LAIR), "show", f"{LAIR_COMMIT}:{SOURCE}"], check=True,
                              capture_output=True).stdout.decode("utf-8")
    lines = text.split("\n")
    parts = []
    for first, last, digest in RANGES:
        part = "\n".join(lines[first - 1:last])
        if hashlib.sha256(part.encode()).hexdigest() != digest:
            raise RuntimeError(f"{SOURCE} lines {first}-{last} do not match {LAIR_COMMIT}")
        parts.append(part)
    (work / "lair.ts").write_text(
        f"{parts[0]}\n{parts[1]}\n"
        "export function detect(text: string, p: { join(root: string, path: string): unknown }, root: string) {\n"
        f"{parts[2]}\n  return ordered;\n}}\nexport {{ parseIni }};\n", encoding="utf-8")
    print(f"source: {len(RANGES)} ranges of {SOURCE} match {LAIR_COMMIT} (number, hash)", flush=True)


def compiler_path():
    override = os.environ.get("PRUVC_RS")
    if override:
        return Path(override).resolve()
    for folder in (REPO / "pruvc-rs/target", REPO / "target"):
        for profile in ("release", "debug"):
            if (folder / profile / "pruvc").is_file():
                return folder / profile / "pruvc"
    candidate = shutil.which("pruvc") or shutil.which("pruvc-rs")
    if candidate:
        return candidate
    raise RuntimeError("Set PRUVC_RS to an existing Rust Pruv compiler executable")


def build(backend, compiler, source, hand, out, env):
    out.mkdir()
    exe = out / "runner"
    shutil.copyfile(HERE / "harness.rs", out / "harness.rs")
    (out / "hand").mkdir()
    (out / "hand/firefoxini.rs").write_text(hand, encoding="utf-8")
    flags = []
    if backend == "hand":
        flags = ["--cfg", "hand_only"]
    else:
        root, binding, ir = (out / name for name in ("root.pruv", "solution.rs", "solution.ll"))
        llvm = backend == "llvm"
        root.write_text(source, encoding="utf-8")
        shutil.copyfile(HERE / "pruv.json", out / "pruv.json")
        cmd = [compiler, root, "--manifest", out / "pruv.json", "--backend", backend,
               "--proof-cache", out.parent / "proof", "--module-cache", out.parent / "modules",
               "--emit", "ll" if llvm else "rs", "-o", ir if llvm else binding]
        if llvm:
            cmd.extend(("--rust-bindings", binding))
        result = run(cmd, env, check=False, cwd=out)
        if result.returncode:
            return None, result.stdout + result.stderr
        if not llvm:
            generated_rust = binding.read_text(encoding="utf-8")
            for vector in ("ranked", "out"):
                if not re.search(rf"let mut {vector}: [^\n]+ = ::std::vec::Vec::with_capacity\(", generated_rust):
                    raise RuntimeError(f"Rust lowering did not fold reserve for {vector}")
        if llvm:
            clang = env.get("CLANG", "clang")
            generated, runtime = out / "generated.o", out.parent / "runtime.o"
            llvm_link = llvm_lto.bench_link_args(clang, ir, REPO / "pruvc/runtime.c")
            flags = ["--cfg", "llvm", *llvm_link]
    rustc = env.get("RUSTC") or shutil.which("rustc") or Path.home() / ".cargo/bin/rustc"
    link_flags = ["-C", f"linker={env['RUST_LINKER']}"] if "RUST_LINKER" in env else []
    run([rustc, "--edition=2021", "-O", out / "harness.rs", "-o", exe, *flags, *link_flags], env)
    return exe, ""


def compare(exe, lane, cases, env):
    inputs = "".join(case["input"] + "\n" for case in cases)
    lines = run([exe, lane], env, inputs).stdout.splitlines()
    if len(lines) != len(cases):
        raise RuntimeError(f"{lane}: got {len(lines)} results for {len(cases)} cases")
    return [(c["label"], c["expected"], got) for c, got in zip(cases, lines) if c["expected"] != got]


def proof_rejected(error):
    stages = set()
    for line in error.splitlines():
        try:
            item = json.loads(line)
        except ValueError:
            continue
        if isinstance(item, dict) and "stage" in item:
            stages.add(item["stage"])
    return stages == {"verify"}


def mutants(backend, compiler, source, hand, work, cases, env):
    lane = "hand" if backend == "hand" else "pruv"
    original = hand if lane == "hand" else source
    killed = total = 0
    for name, spec in MUTANTS.items():
        if isinstance(spec, dict):
            if lane not in spec:
                continue
            old, new = spec[lane]
        else:
            old, new = spec
        total += 1
        if original.count(old) != 1:
            raise RuntimeError(f"Mutant site is not unique: {name}")
        changed = original.replace(old, new)
        exe, error = build(backend, compiler, changed if lane == "pruv" else source,
                           changed if lane == "hand" else hand, work / f"{backend}-{name}", env)
        if exe:
            outcome = "judge" if compare(exe, lane, cases, env) else "survived"
        elif proof_rejected(error):
            outcome = "proof"
        else:
            raise RuntimeError(f"{backend} {name}: unexpected compiler failure\n{error}")
        killed += outcome != "survived"
        print(f"{backend} {name}: {outcome}")
    print(f"{backend}: {killed}/{total} mutants killed")
    return killed != total


def memory(exe, lane, cell, env):
    """peak heap bytes of one call, and the max RSS (KB) of that process"""
    p = subprocess.Popen([str(exe), "mem", lane, cell], stdout=subprocess.PIPE, text=True, env=env)
    out = p.stdout.read()
    _, status, usage = os.wait4(p.pid, 0)
    p.returncode = os.waitstatus_to_exitcode(status)
    if p.returncode:
        raise RuntimeError(f"mem {lane} {cell} exited {p.returncode}")
    return int(out), usage.ru_maxrss // 1024 if sys.platform == "darwin" else usage.ru_maxrss


def perf(exe, backend, rounds, env):
    for cell, iterations in CELLS.items():
        samples = {"hand": [], "pruv": []}
        checksums = set()
        for index in range(rounds):
            lanes = ("hand", "pruv") if index % 2 == 0 else ("pruv", "hand")
            for lane in lanes:
                ns, allocations, checksum = run([exe, lane, cell, iterations], env).stdout.split()
                samples[lane].append((float(ns), float(allocations)))
                checksums.add(checksum)
        if len(checksums) != 1:
            raise RuntimeError(f"{backend} {cell}: checksum mismatch")
        h_ns, h_alloc = (median(col) for col in zip(*samples["hand"]))
        p_ns, p_alloc = (median(col) for col in zip(*samples["pruv"]))
        h_mem, p_mem = (memory(exe, lane, cell, env) for lane in ("hand", "pruv"))
        print(f"rs/{backend} {cell}: {h_ns:.1f}/{p_ns:.1f} ns hand/Pruv (ratio {p_ns / h_ns:.3f}), "
              f"{h_alloc:g}/{p_alloc:g} allocs/call, peak heap {h_mem[0]}/{p_mem[0]} B, max RSS {h_mem[1]}/{p_mem[1]} KB, "
              f"checksum {next(iter(checksums))}")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--lair-copy", type=Path)
    parser.add_argument("--only", choices=("judge", "hand", "cases", "mutants", "perf"))
    parser.add_argument("--seed", type=int, default=1)
    parser.add_argument("--random", type=int, default=3000)
    parser.add_argument("--rounds", type=int, default=4)
    parser.add_argument("--smoke", action="store_true", help="run the fixed cases and at most 100 random cases (one round in perf mode)")
    args = parser.parse_args()
    if args.rounds < 1 or args.random < 0:
        parser.error("--rounds >= 1 and --random >= 0 required")
    hand, source = (p.read_text(encoding="utf-8") for p in (HAND, HERE / "root.pruv"))
    structure(hand, source)
    with TemporaryDirectory(prefix="run-", dir=HERE) as temp:
        work = Path(temp)
        env = dict(os.environ, TMPDIR=temp)
        cases = []
        if args.only != "perf":
            write_lair(work, args.lair_copy.resolve() if args.lair_copy else None)
            cmd = ["node", HERE / "judge.mjs", "--lair", work, "--seed", args.seed,
                   "--random", min(args.random, 100) if args.smoke else args.random]
            cases = json.loads(run(cmd, env).stdout)
            print(f"judge: {len(cases)} cases", flush=True)
        if args.only == "judge":
            return 0
        compiler = None if args.only == "hand" else compiler_path()
        backends = ("hand",) if args.only == "hand" else ("hand", "rust", "llvm")
        failed = False
        for backend in backends:
            if args.only == "perf" and backend == "hand":
                continue
            lane = "hand" if backend == "hand" else "pruv"
            label = "hand" if lane == "hand" else f"rs/{backend}"
            exe, error = build(backend, compiler, source, hand, work / backend, env)
            if not exe:
                print(f"{label}: build failed\n{error}")
                failed = True
                continue
            if cases:
                diffs = compare(exe, lane, cases, env)
                print(f"{label}: {len(cases)} cases, {len(diffs)} differences")
                for name, expected, got in diffs[:5]:
                    print(f"  {name}: expected {expected[:100]}, got {got[:100]}")
                failed |= bool(diffs)
                if not diffs and args.only in (None, "hand", "mutants"):
                    failed |= mutants(backend, compiler, source, hand, work, cases, env)
            if backend != "hand" and args.only == "perf":
                perf(exe, backend, 1 if args.smoke else args.rounds, env)
        return int(failed)


if __name__ == "__main__":
    raise SystemExit(main())
