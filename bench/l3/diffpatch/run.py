#!/usr/bin/env python3
"""Compare both ports against the pinned Lair TypeScript on both Pruv back ends."""
import argparse
from collections import Counter
from difflib import SequenceMatcher
import json
import os
from pathlib import Path
import random
import re
import shutil
import statistics
import subprocess
import tempfile

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
LAIR = Path("/Users/spica4345/Projects/lair")
SOURCE = Path("src/renderer/mention-sources.ts")
COMMIT = "8bd72631"
MUTANTS = {
    "seven_line_gap": ("next_from_a - last_a > 2 * CONTEXT_LINES",
                       "next_from_a - last_a > 2 * CONTEXT_LINES + 1"),
    "staged_size": ("if !unstaged { return -1; }", "if !unstaged { return 0; }"),
    "size_saturation": ("const FILE_SIZE_LIMIT: i64 = 9007199254740992;",
                        "const FILE_SIZE_LIMIT: i64 = 9007199254740991;"),
    "removed_marker": ('out = string_push_str(move out, " −");',
                       'out = string_push_str(move out, " -");'),
}


def run(args, env, payload=None, check=True):
    result = subprocess.run(list(map(str, args)), cwd=HERE, env=env, input=payload,
                            encoding="utf-8", capture_output=True, timeout=600)
    if check and result.returncode:
        raise RuntimeError(f"{args[0]} exited {result.returncode}\n{result.stdout}{result.stderr}")
    return result


def rust_tool(name):
    return os.environ.get(name.upper()) or shutil.which(name) or Path.home() / ".cargo/bin" / name


def compiler_path(env):
    if env.get("PRUVC_RS"):
        return Path(env["PRUVC_RS"]).resolve()
    candidate = REPO / "pruvc-rs/target/release/pruvc"
    if candidate.is_file():
        return candidate
    raise RuntimeError("No prebuilt compiler found. Set PRUVC_RS.")


def link(out, env, *flags):
    shutil.copyfile(HERE / "harness.rs", out / "harness.rs")
    shutil.copytree(HERE / "hand", out / "hand")
    exe = out / "runner"
    run([rust_tool("rustc"), "--edition=2021", "-O", out / "harness.rs", "-o", exe, *flags], env)
    return exe


def build(compiler, backend, source, out, env):
    out.mkdir()
    root, binding, ir = (out / name for name in ("root.pruv", "solution.rs", "solution.ll"))
    root.write_text(source)
    llvm = backend == "llvm"
    command = [compiler, root, "--lib", HERE.parent / "lib", "--backend", backend,
               "--proof-cache", out.parent / "proof", "--module-cache", out.parent / "modules",
               "--emit", "ll" if llvm else "rs", "-o", ir if llvm else binding]
    if llvm:
        command += ["--rust-bindings", binding]
    result = run(command, env, check=False)
    if result.returncode:
        return None, result.stdout + result.stderr
    flags = []
    if llvm:
        clang = env.get("CLANG") or shutil.which("clang-22") or shutil.which("clang")
        if not clang:
            raise RuntimeError("clang not found")
        generated, runtime = out / "generated.o", out.parent / "runtime.o"
        run([clang, "-O2", "-Wno-override-module", "-c", ir, "-o", generated], env)
        if not runtime.exists():
            run([clang, "-O2", "-std=c11", "-DPRUV_RUST_ALLOCATOR", "-c",
                 REPO / "pruvc/runtime.c", "-o", runtime], env)
        flags = ["--cfg", "pruv_llvm", "-C", f"link-arg={generated}", "-C", f"link-arg={runtime}"]
    return link(out, env, *flags), ""


def source_copy(directory, lair_copy, env):
    if lair_copy:
        return lair_copy.resolve() / SOURCE
    target = directory / SOURCE
    target.parent.mkdir(parents=True)
    target.write_text(run(["git", "-C", LAIR, "show", f"{COMMIT}:{SOURCE}"], env).stdout,
                      encoding="utf-8")
    return target


def diff_case(before, after, ranges=(), op="diff"):
    columns = list(zip(*ranges)) if ranges else [()] * 4
    return op, "new/💡", "old/한", before, after, "EOL only", *columns


def real_diff(before, after):
    def split(text):
        return text.removesuffix("\n").split("\n") if text else []

    ranges = [(a, b, c, d)
              for tag, a, b, c, d in SequenceMatcher(None, split(before), split(after),
                                                       autojunk=False).get_opcodes()
              if tag != "equal"]
    return diff_case(before, after, ranges)


def file_case(folder, paths, counted, added, removed, title="Changes 💡"):
    return "files", folder, title, paths, counted, added, removed


def cases_for(seed, count):
    for stamp in ("", ":", ":0", "0:", "0:0", "000:0001", "1:179999", "1:180000",
                  "1:180001", "1:9007199254740991", "1:9007199254740992",
                  "1:9007199254740993", "1:" + "9" * 400, "1:" + "0" * 400,
                  "1:2\n", "1:2\r", "1:2\u2028", "1:2\t", "1:2:", "1:+2", "1:-2",
                  " 1:2", "١:2", "1:２", "💡:2", "1:2\x00"):
        for unstaged in (0, 1):
            yield "size", stamp, unstaged

    for before, after in (("", ""), ("", "\n"), ("x", "x\n"), ("a\n\n", "a\n"),
                          ("a\r\nb", "a\nb"), ("", "💡"), ("💡", ""),
                          ("x\n\nz", "x\n한\nz"), ("x\ny\nz\n", "x\nz\n")):
        yield real_diff(before, after)
    left = "".join(f"a{i}\n" for i in range(24))
    right = "".join(f"b{i}\r\n" for i in range(24))
    for gap in (0, 5, 6, 7):
        for gap_b in (0, 5, 6, 7):
            yield diff_case(left, right, [(5, 6, 0, 1), (6 + gap, 7 + gap, 1 + gap_b, 2 + gap_b)])
    for ranges in ([(0, 0, 0, 0)], [(24, 24, 24, 24)], [(1, 1, 0, 1), (1, 2, 1, 1)],
                   [(20, 25, 0, 2), (0, -1, 2, 99)], [(-2**63, 2**63 - 1, -1, 0)]):
        invalid = any(not (0 <= a <= b <= 24 and 0 <= c <= d <= 24) for a, b, c, d in ranges)
        yield diff_case(left, right, ranges, "clamp" if invalid else "diff")
    yield "diff", "", "", "", "after", "note", (1,), (), (), ()
    yield "diff", "new", "old", left, right, "", (1, 500), (2,), (3,), (4,)
    yield diff_case(left, right, [(8, 10, 4, 7), (3, 6, 2, 3), (17, 19, 12, 13)], "clamp")

    for folder in ("", "/", "\\\\", "/root//\\", "C:\\proj\\", "根💡/", "a\n"):
        root = folder.rstrip("/\\")
        paths = [root, root + "/", root + "/f", root + "\\한", root + "x/f",
                 root + "//f", "💡\nfile", "/elsewhere", "\\absolute"]
        yield file_case(folder, paths, [i % 2 for i in range(9)],
                        list(range(9)), [-2**63] * 9)
    yield file_case("root", [], [], [], [], "")
    for counted, added, removed in (([1], [4, 5], [2, 3]), ([1, 1], [4], [2, 3]),
                                    ([1, 1], [4, 5], [2]), ([1, 1], [], [2])):
        yield file_case("root/", ["root/a", "root/b"], counted, added, removed)
    yield file_case("root", ["root/f"], [1], [2**63 - 1], [-2**63], "💡\n")

    rng = random.Random(seed)
    words = ("", "a", "b", "\0", "한", "💡", "\r", "a\r", "x/y\\z")

    def content():
        return "\n".join(rng.choices(words, k=rng.randrange(36))) + rng.choice(("", "\n"))

    def monotone(length, n):
        return sorted(rng.choices(range(length + 1), k=2 * n))

    def line_count(value):
        return value.count("\n") + int(bool(value) and not value.endswith("\n"))

    for i in range(count):
        kind = i % 6
        if kind == 0:
            size = str(rng.randrange(10**rng.randrange(1, 60)))
            stamp = f"{rng.randrange(10**10)}:{rng.choice(('', '-', '00', '💡'))}{size}"
            yield "size", stamp + rng.choice(("", "", "", "\n")), rng.randrange(2)
        elif kind == 1:
            before = content()
            lines = before.split("\n")
            at = rng.randrange(len(lines))
            lines[at:at + rng.randrange(4)] = rng.choices(words, k=rng.randrange(4))
            yield real_diff(before, "\n".join(lines))
        elif kind in (2, 3):
            before, after = content(), content()
            n = rng.randrange(13)
            a, b = monotone(line_count(before), n), monotone(line_count(after), n)
            ranges = list(zip(a[::2], a[1::2], b[::2], b[1::2]))
            if kind == 2:
                yield diff_case(before, after, ranges)
            else:
                ranges.insert(rng.randrange(n + 1),
                              (-rng.randrange(1, 21), rng.randrange(-20, 60),
                               rng.randrange(-20, 60), rng.randrange(-20, 60)))
                yield diff_case(before, after, ranges, "clamp")
        else:
            root = rng.choice(words)
            n = rng.randrange(15)
            paths = [root + rng.choice(("", "/", "\\")) + rng.choice(words) for _ in range(n)]
            yield file_case(root + rng.choice(("", "\\/")), paths,
                            rng.choices((0, 1), k=rng.randrange(n + 1)),
                            [rng.randrange(-100, 101) for _ in paths],
                            [rng.randrange(-100, 101) for _ in paths], rng.choice(words))


def wire(case):
    def tokens(value):
        if isinstance(value, str):
            return [value.encode().hex() or "-"]
        if isinstance(value, (tuple, list)):
            return [str(len(value)), *(piece for item in value for piece in tokens(item))]
        return [str(value)]

    op, *args = case
    return " ".join([op, *(piece for arg in args for piece in tokens(arg))]) + "\n"


def compare(exe, lane, payload, expected, env):
    results = run([exe, lane], env, payload).stdout.splitlines()
    if len(results) != len(expected):
        raise RuntimeError(f"{lane}: got {len(results)} result lines, expected {len(expected)}")
    return [(i, want, got) for i, (want, got) in enumerate(zip(expected, results)) if want != got]


def smoke(exe, backend, rounds, env):
    long = "line with UTF-8: 한💡 and a few words\n" * 4000
    medium = "text\n" * 600
    long_ranges = [(i, i + 8, i, i + 8) for i in (2, 750, 1500, 3000, 3999 - 8)]
    medium_ranges = [(i, i + 1, i, i + 1) for i in range(0, 600, 4)]

    def changed(before, ranges, line):
        lines = before.split("\n")
        for start, end, _, _ in ranges:
            lines[start:end] = [line] * (end - start)
        return "\n".join(lines)

    cells = [
        ("unified_diff L", diff_case(long, changed(long, long_ranges, "updated 한💡"), long_ranges), 100),
        ("unified_diff M", diff_case(medium, changed(medium, medium_ranges, "new"), medium_ranges), 300),
        ("turn_files_md M", file_case("/root", [f"/root/file-{i}" for i in range(300)],
                                      [1] * 300, [20] * 300, [13] * 300), 300),
    ]
    for label, case, repeats in cells:
        samples = {"hand": [], "pruv": []}
        for i in range(rounds):
            order = ("hand", "pruv") if i % 2 == 0 else ("pruv", "hand")
            rows = {}
            for lane in order:
                result = run([exe, lane, repeats], env, wire(case))
                samples[lane].append(float(result.stderr))
                rows[lane] = result.stdout
            if rows["hand"] != rows["pruv"]:
                raise RuntimeError(f"{backend} {label}: perf payload mismatch")
        hand, pruv = (statistics.median(samples[lane]) for lane in ("hand", "pruv"))
        print(f"{backend} {label} (smoke): hand {hand:.0f} ns, Pruv {pruv:.0f} ns, "
              f"{pruv / hand:.2f}x", flush=True)


def proof_rejected(error):
    try:
        diagnostics = [json.loads(line) for line in error.splitlines() if line.strip()]
    except ValueError:
        return False
    return bool(diagnostics) and all(d.get("stage") == "verify" and d.get("code") in {
        "assert", "requires", "ensures", "invariant_entry", "invariant_preserved", "decreases",
        "call_requires", "string_slice_range", "utf8_boundary", "arith_overflow", "index_oob",
    } for d in diagnostics)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--only", choices=("cases", "mutants", "perf"))
    parser.add_argument("--lair-copy", type=Path)
    parser.add_argument("--seed", type=int, default=1)
    parser.add_argument("--random", type=int, default=3000)
    parser.add_argument("--rounds", type=int, default=3)
    args = parser.parse_args()
    if args.rounds < 1 or args.random < 0:
        parser.error("--rounds >= 1 and --random >= 0 required")

    source = (HERE / "root.pruv").read_text(encoding="utf-8")
    hand = (HERE / "hand/diffpatch.rs").read_text(encoding="utf-8")
    pattern = r"^(?:pub )?fn (\w+)"
    # These helpers express Rust scalar and byte methods in Pruv.
    primitive_adapters = {"min", "max", "digit"}
    pruv_fns = [name for name in re.findall(pattern, source, re.M) if name not in primitive_adapters]
    if pruv_fns != re.findall(pattern, hand, re.M):
        raise RuntimeError("Runtime function order differs")

    failed = False
    with tempfile.TemporaryDirectory(prefix=".run-", dir=HERE) as tmp:
        directory = Path(tmp)
        env = dict(os.environ, TMPDIR=tmp)
        compiler = compiler_path(env)
        if args.only != "perf":
            lair_source = source_copy(directory, args.lair_copy, env)
            cases = list(cases_for(args.seed, args.random))
            payload = "".join(map(wire, cases))
            rows = run(["node", HERE / "judge.mjs", lair_source], env, payload).stdout.splitlines()
            if len(rows) != len(cases):
                raise RuntimeError(f"Node returned {len(rows)} rows for {len(cases)} cases")
            kinds, expected = zip(*(row.split("\t") for row in rows))
            counts = Counter(kinds)
            hand_count = len(cases) - counts["KD-2"]
            print(f"{len(cases)} cases: {dict(counts)}", flush=True)

        for backend in ("rust", "llvm"):
            label = f"rs/{backend}"
            exe, diagnostic = build(compiler, backend, source, directory / backend, env)
            if not exe:
                print(f"{label} build failed:\n{diagnostic}", flush=True)
                failed = True
                continue
            if args.only == "perf":
                smoke(exe, label, args.rounds, env)
                continue

            hand_results = run([exe, "hand"], env, payload).stdout.splitlines()
            if len(hand_results) != len(expected):
                raise RuntimeError("Unexpected hand result count")
            oracle = [got if kind == "KD-2" else want
                      for kind, want, got in zip(kinds, expected, hand_results)]
            differences = {
                "hand": [(i, want, got) for i, (want, got) in enumerate(zip(oracle, hand_results))
                         if want != got],
                "pruv": compare(exe, "pruv", payload, oracle, env),
            }
            total = sum(map(len, differences.values()))
            print(f"{label}: {hand_count - len(differences['hand'])}/{hand_count} hand, "
                  f"{len(cases) - len(differences['pruv'])}/{len(cases)} Pruv; "
                  f"{total} unexplained differences", flush=True)
            for lane, diffs in differences.items():
                for i, want, got in diffs[:5]:
                    print(f"  {lane}: {cases[i]!r} expected {want[:160]}, got {got[:160]}", flush=True)
            failed |= total != 0
            if args.only in (None, "mutants") and total == 0:
                outcomes = Counter()
                for name, (old, new) in MUTANTS.items():
                    if source.count(old) != 1:
                        raise RuntimeError(f"Mutant site is not unique: {name}")
                    mutated = source.replace(old, new, 1)
                    mutant, diagnostic = build(compiler, backend, mutated, directory / f"{backend}-{name}", env)
                    if mutant:
                        outcome = "judge" if compare(mutant, "pruv", payload, oracle, env) else "survived"
                    else:
                        outcome = "proof" if proof_rejected(diagnostic) else f"build failed: {diagnostic}"
                    outcomes[outcome] += 1
                    print(f"{label} {name}: {outcome}", flush=True)
                killed = outcomes["judge"] + outcomes["proof"]
                print(f"{label}: {killed}/{len(MUTANTS)} mutants killed "
                      f"({outcomes['judge']} judge, {outcomes['proof']} proof)", flush=True)
                failed |= killed != len(MUTANTS)
    return int(failed)


if __name__ == "__main__":
    raise SystemExit(main())
