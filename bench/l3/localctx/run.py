#!/usr/bin/env python3
"""Check Lair's local context budget decisions (src/backend/local-context.ts, src/shared/engine-model.ts) on hand
Rust and both Pruv back ends; mutants of root.pruv; the structure of root.pruv against the hand; smoke perf cells
with memory."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import statistics
import subprocess
import sys
import tempfile

sys.dont_write_bytecode = True
HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
sys.path.insert(0, str(REPO / "tests"))
import llvm_lto  # noqa: E402

ROOT = HERE / "root.pruv"
HAND = HERE / "hand/localctx.rs"
LAIR_COMMIT = 'dc75b4738'
# The judged lines at LAIR_COMMIT: (path, first, last, sha256 of the lines joined by '\n').
RANGES = [
    ("src/backend/local-context.ts", 8, 17, "3db2f30665213ac12361848be92d4964a8dd965fa452ef8d96912e980f920a87"),
    ("src/backend/local-context.ts", 23, 70, "5ecc0753c5b892ca58203a99b659ebc92c840471eaedc9c2f4941667dd5b6e77"),
    ("src/backend/local-context.ts", 78, 79, "a6fdd7b557cf2a14ca2cd4627fd113039f880aaa83f3322cbe823cf16bd3087b"),
    ("src/backend/local-context.ts", 89, 94, "7e4065fa82a6c91fac71961b8fd51665d90cdcc8346fd241edaa02a428327ce6"),
    ("src/backend/local-context.ts", 142, 145, "3ec4be3b6eda8e51b99ee594f86ed0fe3c40db06c35f5b48c2916bc44c19a587"),
    ("src/backend/local-context.ts", 223, 226, "58fde80cf1082e0060e34bc9e95ceebdc5e53a460fa3088d30fcd2d75f822369"),
    ("src/backend/local-context.ts", 229, 233, "407c35a864a231363369138f068b02fc95db2555aac6632be5fe9e15cee9afa6"),
    ("src/backend/local-context.ts", 239, 241, "f7758fd55f75b0e04f83f380e1fe290f803aa66f9119e298cae77777d0e06256"),
    ("src/shared/engine-model.ts", 49, 53, "5ebeecaa6898565a4782ebf5a3246d0d3931df05bf4a0340ddb8edf07a384572"),
]
CELLS = ("table-L", "parameters-M", "tools-M", "running-M")
CODEX_ARM = "LocalEngine::Codex => {}"
FIRST_VALUE = """NumMatch::Found(value) => {
                    return value;
                }"""
ROW = """            match row.context {
                None => {
                    return None;
                }
                Some(c) => {
                    return positive(c);
                }
            }
"""
TIGHT_TAIL = """            match engine {
                None => {
                    if context_too_tight(c) {
                        return Some(LocalModelWarn::ContextTight);
                    }
                }
                Some(e) => {
                    if !context_fits(Some(e), c) {
                        return Some(LocalModelWarn::ContextTight);
                    }
                }
            }
"""
SMALL = """            if c < warn_threshold() {
                return Some(LocalModelWarn::ContextSmall);
            }
"""
MUTANTS = {
    "wrong_compact_ratio": ("compact: c * 13 / 20,", "compact: c * 12 / 20,"),
    "skip_invalid_first_match": (FIRST_VALUE, """NumMatch::Found(value) => {
                    match value {
                        None => {}
                        Some(v) => {
                            return Some(v);
                        }
                    }
                }"""),
    "keep_browser_tools": ("return keep_browser ||", "return !keep_browser ||"),
    "codex_as_claude": (CODEX_ARM, "LocalEngine::Codex => {\n                    return i64(context) - "
                        "min(limits.output, reserve_cap()) - compact_buffer();\n                }"),
    "warn_order": (TIGHT_TAIL + SMALL, SMALL + TIGHT_TAIL),
    "unknown_is_none": ("return Some(LocalModelWarn::ContextUnknown);", "return None;"),
    "declared_always": ("compact_buffer());\n    }\n    return None;",
                        "compact_buffer());\n    }\n    return Some(i64(context));"),
    "zero_context_known": ("""            if c == 0 {
                return user;
            }
""", ""),
    "running_skips_invalid": (ROW, """            match row.context {
                None => {}
                Some(c) => {
                    if c > 0 && c <= max_safe() {
                        return positive(c);
                    }
                }
            }
"""),
}


def tool(name):
    return shutil.which(name) or Path.home() / ".cargo/bin" / name


def run(cmd, env, payload=None, check=True):
    result = subprocess.run(list(map(str, cmd)), cwd=HERE, env=env, input=payload,
                            capture_output=True, encoding="utf-8", timeout=1800)
    if check and result.returncode:
        raise RuntimeError(f"{cmd[0]} exited {result.returncode}\n{result.stdout}{result.stderr}")
    return result


def sources(copy, work, env):
    """The pinned files (from --lair-copy or `git show`), with every judged range asserted by number and hash."""
    if copy is None:
        copy = work / "lair"
        for path in dict.fromkeys(r[0] for r in RANGES):
            (copy / path).parent.mkdir(parents=True, exist_ok=True)
            (copy / path).write_text(run(["git", "-C", env.get("LAIR_REPO", str(Path.home() / "Projects/lair")),
                                          "show", f"{LAIR_COMMIT}:{path}"], env).stdout, encoding="utf-8")
    for path, first, last, want in RANGES:
        cut = "\n".join((copy / path).read_text(encoding="utf-8").split("\n")[first - 1:last])
        if hashlib.sha256(cut.encode()).hexdigest() != want:
            raise RuntimeError(f"{path}:{first}-{last} does not match {LAIR_COMMIT}")
    print(f"source: {len(RANGES)} ranges match {LAIR_COMMIT} (number, sha256)", flush=True)
    return copy


def build(compiler, backend, source, out, env, mutant=False, flags=()):
    """Returns (runner, None), or (None, diagnostics) when the compiler rejects a mutant."""
    out.mkdir(exist_ok=True)
    root = out / "root.pruv"
    root.write_text(source, encoding="utf-8")
    manifest = out / "pruv.json"
    shutil.copyfile(HERE / "pruv.json", manifest)
    binding = out / "solution.rs"
    llvm = backend == "llvm"
    artifact = out / "solution.ll" if llvm else binding
    command = [compiler, root, "--manifest", manifest, "--backend", backend,
               "--proof-cache", out.parent / "proof", "--module-cache", out.parent / "modules",
               "--emit", "ll" if llvm else "rs", "-o", artifact, *flags]
    if llvm:
        command += ["--rust-bindings", binding]
    result = run(command, env, check=False)
    if result.returncode:
        diagnostic = result.stdout + result.stderr
        try:
            messages = [json.loads(line) for line in diagnostic.splitlines() if line.strip()]
        except json.JSONDecodeError:
            messages = []
        if mutant and messages and all(isinstance(m, dict) and m.get("stage") == "verify" for m in messages):
            return None, messages
        raise RuntimeError(diagnostic)
    link = []
    if llvm:
        link = ["--cfg", "llvm", *llvm_lto.bench_link_args(env.get("CLANG", "clang"), artifact, REPO / "pruvc/runtime.c")]
    main = out / "main.rs"
    harness = (HERE / "harness.rs").read_text(encoding="utf-8")
    main.write_text(harness.replace("@SOL@", str(binding)).replace("@HAND@", str(HAND)), encoding="utf-8")
    exe = out / "runner"
    run([tool("rustc"), "--edition=2021", "-O", main, "-o", exe, *link], env)
    return exe, None


def compare(exe, cases, env):
    payload = "".join(case["input"] + "\n" for case in cases)
    lines = run([exe], env, payload).stdout.splitlines()
    if len(lines) != len(cases):
        raise RuntimeError(f"expected {len(cases)} lines, received {len(lines)}")
    differences = []
    for index, (line, case) in enumerate(zip(lines, cases)):
        hand, pruv = line.split("|")
        for lane, actual in (("hand", hand), ("pruv", pruv)):
            if actual != case["expected"]:
                differences.append((index, lane, case, actual))
    return differences


def structure():
    """root.pruv against the hand: the same types (with member names) and fns in file order, and per fn the same count
    of loops, ifs, matches, equality tests and pushes."""
    hand = re.sub(r"//[^\n]*", "", HAND.read_text())
    root = re.sub(r"//[^\n]*", "", ROOT.read_text())
    root = re.sub(r"(?m)^\s*(?:requires|ensures|invariant|decreases) [^\n]*\n", "", root)

    def types(src):
        out = []
        for kind, name, body in re.findall(r"^(?:pub )?(struct|enum) (\w+) \{(.*?)\}", src, re.M | re.S):
            members = tuple(re.sub(r"^pub ", "", m.strip()).split(":")[0].split("(")[0]
                            for m in body.split(",") if m.strip())
            out.append((kind, name, members))
        return out

    def fns(src):
        return re.findall(r"^(?:pub )?fn (\w+)", src, re.M)

    def form(src, name):
        body = re.search(rf"^(?:pub )?fn {name}\b.*?^}}", src, re.M | re.S).group(0)
        # string_eq / eq_range / starts_with are the two languages' spellings of a text test
        return tuple(len(re.findall(p, body)) for p in
                     (r"\b(?:while|for) ", r"\bif ", r"\bmatch ", r"==|string_eq\(|eq_range\(|starts_with\("))

    ht, rt, hf, rf = types(hand), types(root), fns(hand), fns(root)
    diffs = 0
    if ht != rt:
        diffs += 1
        print(f"types differ: hand {ht}\n  root {rt}")
    if hf != rf:
        diffs += 1
        print(f"fns differ: hand {hf}\n  root {rf}")
    for name in hf:
        if name in rf and form(hand, name) != form(root, name):
            diffs += 1
            print(f"  {name}: hand loops/ifs/matches/eq {form(hand, name)}, root {form(root, name)}")
    print(f"structure diff vs hand: {diffs} ({len(hf)} fns, {len(ht)} types)", flush=True)
    return bool(diffs)


def memory(exe, cell, lane):
    """allocations and peak heap of one sample of one lane, and the max RSS (KB) of that process"""
    p = subprocess.Popen([str(exe), "mem", lane, cell], stdout=subprocess.PIPE, text=True)
    out = p.stdout.read()
    _, status, usage = os.wait4(p.pid, 0)
    p.returncode = os.waitstatus_to_exitcode(status)
    if p.returncode:
        raise RuntimeError(f"mem {cell} {lane} exited {p.returncode}")
    allocs, peak = map(int, out.split())
    return allocs, peak, usage.ru_maxrss // 1024 if sys.platform == "darwin" else usage.ru_maxrss


def bench(exe, backend, rounds, env):
    for cell in CELLS:
        samples = {"hand": [], "pruv": []}
        for i in range(rounds):
            first, second = ("hand", "pruv") if i % 2 == 0 else ("pruv", "hand")
            for lane in (first, second):
                elapsed, checksum = run([exe, "bench", lane, cell], env).stdout.split()
                samples[lane].append(float(elapsed))
                if lane == first:
                    expected_checksum = checksum
                elif checksum != expected_checksum:
                    raise RuntimeError(f"rs/{backend} {cell} checksum mismatch")
        hand, pruv = samples["hand"], samples["pruv"]
        ratio = statistics.median(p / h for h, p in zip(hand, pruv))
        ha, hp, hr = memory(exe, cell, "hand")
        pa, pp, pr = memory(exe, cell, "pruv")
        print(f"rs/{backend} {cell}: hand {statistics.median(hand):.1f} ns, Pruv {statistics.median(pruv):.1f} ns, "
              f"ratio {ratio:.3f}; allocs {pa}/{ha}, peak heap {pp}/{hp} B, max RSS {pr}/{hr} KB (smoke)", flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--only", choices=("cases", "mutants", "structure", "perf"))
    parser.add_argument("--lair-copy", type=Path, help="directory containing both pinned sources at their original relative paths")
    parser.add_argument("--seed", type=int, default=1)
    parser.add_argument("--random", type=int, default=600)
    parser.add_argument("--backend", action="append", choices=("rust", "llvm"))
    parser.add_argument("--bench", type=int, default=0, metavar="ROUNDS", help="perf smoke rounds (--only perf: 9)")
    args = parser.parse_args()
    if min(args.random, args.bench) < 0:
        parser.error("--random and --bench must be non-negative")
    rounds = args.bench or (9 if args.only == "perf" else 0)
    backends = tuple(dict.fromkeys(args.backend or ("rust", "llvm")))
    failed = False
    if args.only in (None, "structure"):
        failed |= structure()
    if args.only == "structure":
        return int(failed)
    with tempfile.TemporaryDirectory(prefix=".localctx-", dir=HERE) as temp:
        work = Path(temp)
        env = dict(os.environ, TMPDIR=str(work))
        if args.only != "perf":
            copy = sources(args.lair_copy.resolve() if args.lair_copy else None, work, env)
            judge_dir = work / "oracle"
            judge_dir.mkdir()
            (judge_dir / "ranges.json").write_text(json.dumps(RANGES))
            cases = json.loads(run(["node", HERE / "judge.mjs", copy, judge_dir, args.seed, args.random,
                                    judge_dir / "ranges.json"], env).stdout)
            known = sum("difference" in case for case in cases)
            fixed = sum("fixed" in case for case in cases)
            print(f"Oracle: {len(cases)} cases ({fixed} fixed), including {known} separate spec expectations",
                  flush=True)
        compiler = env.get("PRUVC_RS")
        if compiler:
            compiler = Path(compiler).expanduser().resolve()
        else:
            target = work / "target"
            run([tool("cargo"), "build", "--release", "--offline", "--manifest-path",
                 REPO / "pruvc-rs/Cargo.toml", "--target-dir", target, "--bin", "pruvc"], env)
            compiler = target / "release/pruvc"

        source = ROOT.read_text(encoding="utf-8")
        for backend in backends:
            exe, _ = build(compiler, backend, source, work / backend, env)
            differences = []
            if args.only in (None, "cases"):
                differences = compare(exe, cases, env)
                print(f"rs/{backend}: {len(cases)} cases per lane, {len(differences)} unexplained diffs", flush=True)
                for diff in differences[:10]:
                    print(diff)
                failed |= bool(differences)
            if args.only in (None, "mutants"):
                killed = 0
                for name, (old, new) in MUTANTS.items():
                    if source.count(old) != 1:
                        raise RuntimeError(f"expected a unique mutation site: {name}")
                    changed_source = source.replace(old, new)
                    out = work / f"{backend}-{name}"
                    mutant, errors = build(compiler, backend, changed_source, out, env, mutant=True)
                    how = "survived"
                    if errors:
                        codes = sorted({e.get("code") for e in errors})
                        if any(code not in ("verify_unknown", "verify_resource_limit", "verify_timeout") for code in codes):
                            how = f"verifier {codes}"
                        else:
                            # the solver gave up: that is no kill, so build it unverified and let the judge decide
                            mutant, errors = build(compiler, backend, changed_source, out, env, flags=("--no-verify",))
                    if mutant and any(diff[1] == "pruv" for diff in compare(mutant, cases, env)):
                        how = "judge"
                    killed += how != "survived"
                    print(f"rs/{backend} {name}: {how}", flush=True)
                print(f"rs/{backend}: {killed}/{len(MUTANTS)} mutants killed", flush=True)
                failed |= killed != len(MUTANTS)
            if rounds and args.only in (None, "perf") and not differences:
                bench(exe, backend, rounds, env)
    return int(failed)


if __name__ == "__main__":
    raise SystemExit(main())
