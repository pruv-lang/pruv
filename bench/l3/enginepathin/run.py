#!/usr/bin/env python3
"""Compare the hand port and compiler outputs with the pinned Lair oracle."""
import argparse
from difflib import unified_diff
import json
import os
from pathlib import Path
import re
import shutil
from statistics import median
import subprocess
import sys
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
HAND = HERE / "hand/enginepathin.rs"
SMOKE_LABEL = "smoke, PC Linux" if sys.platform == "linux" else "smoke"
CELLS = {"version-L": 100, "path-M": 1_000, "cmp-tiny": 1_000_000}
MUTANTS = {
    "word-boundary": ("(p == 0 || !is_word(bytes[p - 1]))", "true"),
    "mark-case": ("word_at(t, i, n, pat, true)", "word_at(t, i, n, pat, false)"),
    "cellar-v": ("ver_at(t, k + 1, n, false)", "ver_at(t, k + 1, n, true)"),
    "prerelease": ("return pre_end(bytes, c + 1, n);", "return c;"),
    "undefined-ok": ("code == 2 || code < 0", "code < 0"),
    "text-swap": (
        'o.push_str(name);\n        o.push_str("이 아니거나 버전 출력을 읽지 못했어(");\n        o.push_str(path);',
        'o.push_str(path);\n        o.push_str("이 아니거나 버전 출력을 읽지 못했어(");\n        o.push_str(name);',
    ),
}


def run(cmd, env, payload=None, check=True, cwd=HERE):
    result = subprocess.run([str(arg) for arg in cmd], cwd=cwd, env=env, input=payload,
                            text=True, encoding="utf-8", capture_output=True, timeout=600)
    if check and result.returncode:
        raise RuntimeError(f"{cmd[0]} exited {result.returncode}\n{result.stdout}{result.stderr}")
    return result


def structure(hand, source):
    # Contracts can continue on indented operator-led lines.
    source = re.sub(r"(?m)^[ \t]*(?:requires|ensures|invariant|decreases|assert)\b[^\n]*\n"
                    r"(?:[ \t]+(?:&&|\|\||==>)[^\n]*\n)*", "", source)
    source = source.replace("const MAX_TEXT: i64 = 1073741824;", "")
    hand = hand.replace("#![allow(dead_code)]", "")
    # Rust permits a final expression where the Pruv port uses return.
    hand = re.sub(r"(?m)^    (?!return\b)([^\n]+?)(?<![,;])\n(?=\})",
                  r"    return \1;\n", hand)
    old, new = source.split("fn is_dig(b:", 1)
    old = old.replace("pub fn is_space", "fn is_space").replace("pub fn is_digit", "fn is_digit")
    old = re.sub(r"\b([txy]): str\b", r"\1: &[u8]", old)
    old = re.sub(r"\b(lo|hi|a|b|pre_lo|pre_hi|xa|xb|ya|yb|xlo|xhi|ylo|yhi): i64"
                 r"(?=[,)]| \})", r"\1: usize", old)
    old = re.sub(r"(fn is_(?:space|digit|ident)\(b: )usize", r"\1u8", old)
    old = re.sub(r"(fn (?:trim_start|trim_end|digits_end|ident_end|dot_end|zeros_end)\([^\n]+\) -> )i64",
                 r"\1usize", old)
    old = old.replace("trim_start(text, 0, len(text))", "trim_start(t, 0, t.len())")
    old = old.replace("trim_end(text, lo, len(text))", "trim_end(t, lo, t.len())")
    old = old.replace("fn parse_semver(text: str) -> Semver\n{",
                      "fn parse_semver(text: str) -> Semver\n{\nlet t = text.as_bytes();")
    start = old.index("fn parse_semver(")
    end = old.index("pub fn parse_semver_ok")
    parser = old[start:end].replace("text[", "t[")
    parser = re.sub(r"\b(digits_end|ident_end|read_num)\(text,", r"\1(t,", parser)
    old = old[:start] + parser + old[end:]
    old = old.replace("(t[k] - 48);", "(t[k] - 48) as i64;")
    old = old.replace("string_from(subview(text, s.pre_lo, s.pre_hi))", "String::from(&text[s.pre_lo..s.pre_hi])")
    old = old.replace("compare_pre(a, l.pre_lo, l.pre_hi, b,", "compare_pre(a.as_bytes(), l.pre_lo, l.pre_hi, b.as_bytes(),")
    old = old.replace("string_new()", "String::new()")
    old = re.sub(r"if !has \{\s*return false;\s*\}\s*let s: Semver = parse_semver\(text\);"
                 r"\s*return s\.(ok|has_pre);", r"return has && parse_semver(text).\1;", old)
    old = re.sub(r"let s: Semver = parse_semver\(text\);\s*if !s.ok \{\s*return 0;\s*\}"
                 r"\s*return s\.(major|minor|patch);", r"return parse_semver(text).\1;", old)
    old = re.sub(r"\b(major|minor|patch|has_pre|pre_lo|pre_hi): \1(?=[, }])", r"\1", old)

    rust_form = old + "fn is_dig(b:" + new
    rust_form = rust_form.replace("! alloc", "")
    rust_form = re.sub(r"\breturn move (out|o);", r"return \1;", rust_form)
    rust_form = rust_form.replace("-> str\n", "-> &'static str\n")
    rust_form = re.sub(r": (?:ref )?str\b", ": &str", rust_form)
    rust_form = re.sub(r": (?:ref )?\[u8\]", ": &[u8]", rust_form)
    rust_form = re.sub(r"u8\((\w+\[[^\]]+\])\)", r"\1", rust_form)
    rust_form = re.sub(r"str_bytes\((\w+)\)", r"\1.as_bytes()", rust_form)
    rust_form = re.sub(r"usize\(len\((\w+)\)\)", r"\1.len()", rust_form)
    rust_form = re.sub(r"\blen\((\w+)\)", r"\1.len()", rust_form)
    rust_form = re.sub(r"i64\(([se])\)", r"\1 as i64", rust_form)
    rust_form = re.sub(r"vec_get::<i64>\((\w+), (\d+)\)", r"\1[\2]", rust_form)
    rust_form = re.sub(r"(\w+) = vec_push::<i64>\(move \1, ([^\n]+)\);", r"\1.push(\2);", rust_form)
    rust_form = re.sub(r"(\w+) = string_push_str\(move \1, ([^\n]+)\);", r"\1.push_str(\2);", rust_form)
    rust_form = rust_form.replace("vec_new::<i64>()", "Vec::new()")
    rust_form = rust_form.replace("string_with_capacity(", "String::with_capacity(")
    rust_form = re.sub(r"is_char_boundary\(output, ([se])\)", r"output.is_char_boundary(\1 as usize)", rust_form)
    rust_form = rust_form.replace("subview(output, s, e)", "&output[(s as usize)..(e as usize)]")

    def normalize(code):
        # Keep literals intact, including spaces and apparent comment markers.
        tokens = re.findall(r'"(?:\\.|[^"\\])*"|//[^\n]*|\w+|[^\s"]', code)
        code = " ".join(token for token in tokens if not token.startswith("//"))
        code = re.sub(r"(\blet (?:mut )?\w+) : (?:& )?(?:Vec < i64 >|\[ u8 \]|\w+) =", r"\1 =", code)
        code = re.sub(r"\b(\w+) = \1 \+ ([^;]+) ;", r"\1 + = \2 ;", code)
        code = re.sub(r"\b(\w+) = \1 - ([^;]+) ;", r"\1 - = \2 ;", code)
        code = re.sub(r"return if ([^{}]+) \{ (-? ?\b[01]) \} else \{ (-? ?\b[01]) \} ;",
                      r"if \1 { return \2 ; } return \3 ;", code)
        code = code.replace("return if l . has_pre = = r . has_pre { 0 } else if l . has_pre { - 1 } else { 1 } ;",
                            "if l . has_pre = = r . has_pre { return 0 ; } if l . has_pre { return - 1 ; } return 1 ;")
        code = code.replace(" , }", " }")
        return code

    left, right = normalize(hand), normalize(rust_form)
    if left != right:
        diff = "\n".join(unified_diff(left.split(), right.split(),
                                      fromfile="hand", tofile="root.pruv", lineterm=""))
        raise RuntimeError(f"Hand/Pruv structure differs (normalized tokens)\n{diff}")
    print("structure: 0 differences")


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
    (out / "hand/enginepathin.rs").write_text(hand, encoding="utf-8")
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
        if llvm:
            clang = env.get("CLANG", "clang")
            generated, runtime = out / "generated.o", out.parent / "runtime.o"
            run([clang, "-O2", "-Wno-override-module", "-c", ir, "-o", generated], env)
            if not runtime.exists():
                run([clang, "-O2", "-std=c11", "-DPRUV_RUST_ALLOCATOR", "-c",
                     REPO / "pruvc/runtime.c", "-o", runtime], env)
            flags = ["--cfg", "llvm", "-C", f"link-arg={generated}", "-C", f"link-arg={runtime}"]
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


def mutants(source, hand, work, cases, env):
    killed = 0
    for name, (old, new) in MUTANTS.items():
        if hand.count(old) != 1:
            raise RuntimeError(f"Mutant site is not unique: {name}")
        changed = hand.replace(old, new, 1)
        exe, _ = build("hand", None, source, changed, work / name, env)
        outcome = "judge" if compare(exe, "hand", cases, env) else "survived"
        killed += outcome == "judge"
        print(f"hand {name}: {outcome}")
    print(f"hand: {killed}/{len(MUTANTS)} mutants killed")
    return killed != len(MUTANTS)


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
        print(f"{SMOKE_LABEL} | rs/{backend} {cell}: {p_ns / h_ns:.3f} pruv/hand, "
              f"{h_ns:.1f}/{p_ns:.1f} ns hand/Pruv, "
              f"{h_alloc:g}/{p_alloc:g} allocs/call, checksum {next(iter(checksums))}")


def rustc_available(env):
    rustc = env.get("RUSTC") or shutil.which("rustc") or Path.home() / ".cargo/bin/rustc"
    try:
        return run([rustc, "--version"], env, check=False).returncode == 0
    except FileNotFoundError:
        return False


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--lair-copy", type=Path)
    parser.add_argument("--only", choices=("judge", "hand", "cases", "mutants", "perf"))
    parser.add_argument("--seed", type=int, default=1)
    parser.add_argument("--random", type=int, default=60)
    parser.add_argument("--rounds", type=int, default=4)
    parser.add_argument("--smoke", action="store_true", help="include one timing round")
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
            cmd = ["node", HERE / "judge.mjs", "--seed", args.seed, "--random", args.random]
            if args.lair_copy:
                cmd.extend(("--lair-copy", args.lair_copy.resolve()))
            cases = json.loads(run(cmd, env).stdout)
            print(f"judge: {len(cases)} cases")
        if args.only == "judge":
            return 0
        if not rustc_available(env):
            print("rustc: 없음. Rust 실행을 건너뜁니다.")
            return 0
        backends = ("hand",) if args.only in ("hand", "mutants") else ("hand", "rust", "llvm")
        failed = False
        for backend in backends:
            if args.only == "perf" and backend == "hand":
                continue
            lane = "hand" if backend == "hand" else "pruv"
            label = "hand" if lane == "hand" else f"rs/{backend}"
            try:
                compiler = None if backend == "hand" else compiler_path()
                exe, error = build(backend, compiler, source, hand, work / backend, env)
            except (OSError, RuntimeError) as exc:
                exe, error = None, str(exc)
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
                if backend == "hand" and args.only in (None, "hand", "mutants"):
                    failed |= mutants(source, hand, work, cases, env)
            if args.only == "hand" and args.smoke:
                for cell, iterations in CELLS.items():
                    ns, allocs, checksum = run([exe, lane, cell, iterations], env).stdout.split()
                    print(f"{SMOKE_LABEL} | hand {cell}: {ns} ns, {allocs} allocs/call, checksum {checksum}")
            if backend != "hand" and (args.only == "perf" or args.smoke):
                perf(exe, backend, 1 if args.smoke else args.rounds, env)
        return int(failed)


if __name__ == "__main__":
    raise SystemExit(main())
