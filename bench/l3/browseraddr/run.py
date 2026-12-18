#!/usr/bin/env python3
"""Run the browser-address benchmark on rs/rust and rs/llvm."""
import argparse
from collections import Counter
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
WORK = HERE / "work"
LAIR_COMMIT = "6fc47362c"
LAIR_FILE = Path("src/desktop/browser/address.ts")
BACKENDS = ("rust", "llvm")
sys.dont_write_bytecode = True

# Each edit must match one source fragment. Boundaries in judge.mjs exercise these
# even when no random cases are requested.
MUTANTS = (
    ("digit_low", "if !(t[k] >= 48 && t[k] <= 57)", "if !(t[k] >= 49 && t[k] <= 57)"),
    ("digit_high", "if !(t[k] >= 48 && t[k] <= 57)", "if !(t[k] >= 48 && t[k] <= 56)"),
    ("port_length", "hi - lo > 5 {", "hi - lo > 6 {"),
    ("normalize_length", "units_over(t, lo, hi, 2048)", "units_over(t, lo, hi, 2049)"),
    ("normalize_astral", "if b >= 240 { units = units + 1; }", "if b >= 241 { units = units + 1; }"),
    ("leading_nbsp", "t[k + 1] == 160 {", "t[k + 1] == 161 {"),
    ("trailing_nbsp", "&& c == 160 {", "&& c == 161 {"),
    ("leading_narrow_nbsp", " || e == 175", ""),
    ("trailing_narrow_nbsp", " || c == 175", ""),
    ("scheme_colon", "if b == 58 { return true; }", "if b == 59 { return true; }"),
    ("scheme_plus", " || b == 43", ""),
    ("scheme_dot", " || b == 46", ""),
    ("scheme_dash", " || b == 45", ""),
    ("scheme_digit", " || is_digit(b)", ""),
    ("host_port_no_slash", "k == hi || t[k] == 47 ||", "k == hi ||"),
    ("host_port_no_query", " || t[k] == 63", ""),
    ("host_port_no_fragment", " || t[k] == 35", ""),
    ("port_prefix", 'string_push_str(move out, "http://localhost:")', 'string_push_str(move out, "https://localhost:")'),
    ("loopback_prefix", 'lo, hi, "127."', 'lo, hi, "128."'),
    ("localhost_length", "if n == 9 &&", "if n == 8 &&"),
    ("trailing_dot", "  if hi > lo && t[hi - 1] == 46 { hi = hi - 1; }\n", ""),
    ("ipv6_brackets", "t[0] == 91 && t[hi - 1] == 93", "t[0] == 93 && t[hi - 1] == 91"),
    ("loopback_part_length", "k - start > 3", "k - start > 4"),
    ("wildcard_ipv4", 'hostname, "0.0.0.0"', 'hostname, "0.0.0.1"'),
    ("wildcard_ipv6", 'hostname, "[::]"', 'hostname, "[::1]"'),
    ("replacement_ipv6", 'Finish::Host(string_from("[::1]"))', 'Finish::Host(string_from("[::2]"))'),
    ("http_protocol", 'protocol, "http:"', 'protocol, "http"'),
    ("https_protocol", 'protocol, "https:"', 'protocol, "https"'),
    ("guest_first", "  if !is_file { return Open::Normalize; }\n  if guest { return Open::Guest; }",
     "  if guest { return Open::Guest; }\n  if !is_file { return Open::Normalize; }"),
    ("file_priority", "  match inside {\n    Some(path) => { return Open::Inside(string_from(path)); }\n    None => {}\n  }\n  match out_inside {",
     "  match out_inside {\n    Some(path) => { return Open::Inside(string_from(path)); }\n    None => {}\n  }\n  match inside {"),
    ("refusal_length", "if units + width > 200", "if units + width > 201"),
    ("refusal_split_pair", "if units + width > 200", "if units + 1 > 200"),
)


def run(cmd, env, *, payload=None, check=True, timeout=600):
    result = subprocess.run(list(map(str, cmd)), cwd=HERE, env=env, input=payload,
                            capture_output=True, text=True, encoding="utf-8", timeout=timeout)
    if check and result.returncode:
        raise RuntimeError(f"{cmd[0]} exited {result.returncode}\n{result.stdout}{result.stderr}")
    return result


def source_text(copy, env):
    if copy:
        return (copy / LAIR_FILE).read_text(encoding="utf-8")
    repo = env.get("LAIR_REPO", Path.home() / "Projects/lair")
    return run(["git", "-C", repo, "show", f"{LAIR_COMMIT}:{LAIR_FILE.as_posix()}"], env).stdout


def judged_cases(args, scratch, env):
    source = source_text(args.lair_copy, env)
    judge = ["node", HERE / "judge.mjs", "-"]
    cuts = json.loads(run([*judge, "--print-cuts"], env, payload=source).stdout)
    lines = source.split("\n")
    for cut in cuts:
        piece = cut.split("\n")
        if not cut or not any(lines[i:i + len(piece)] == piece for i in range(len(lines))):
            raise RuntimeError(f"Nonconsecutive Lair cut {piece[0]!r}")
    print(f"judge: {len(cuts)} consecutive cuts from Lair {LAIR_COMMIT}")

    result = run([*judge, "--seed", args.seed, "--random", args.random], env, payload=source)
    expected, inputs = [], []
    kinds, known = Counter(), Counter()
    # Split only on LF. JSON strings can contain U+2028 or U+2029.
    for row in result.stdout.rstrip("\n").split("\n"):
        spec, lair, packet = row.split("\t")
        spec, lair = json.loads(spec), json.loads(lair)
        tag, kind, _ = packet.split(" ", 2)
        if spec != lair:
            if tag != "KD-1":
                raise RuntimeError(f"Unexplained spec/Lair difference at row {len(expected) + 1}")
            known[tag] += 1
        elif tag != "-":
            raise RuntimeError(f"Unexpected KD tag {tag}")
        expected.append("x" + spec.encode("utf-8").hex())
        inputs.append(packet.split(" ", 1)[1])
        kinds[kind] += 1
    path = scratch / "cases.txt"
    path.write_text("\n".join(inputs) + "\n", encoding="ascii")
    print(f"judge: {len(expected)} cases {dict(kinds)}, known differences {dict(known)}")
    return path, expected, inputs


def signatures(path):
    functions = {}
    for match in re.finditer(r"^(pub )?fn (\w+)\(([^)]*)\)", path.read_text(), re.M):
        public, name, params = match.groups()
        # Normalize borrowing conventions across the source languages.
        params = re.sub(r"\s+|&", "", params)
        functions[name] = (bool(public), params)
    return functions


def structure():
    pruv = signatures(HERE / "root.pruv")
    hand = signatures(HERE / "hand/browseraddr.rs")
    public = lambda fns: [(name, params) for name, (pub, params) in fns.items() if pub]
    pruv_public, hand_public = public(pruv), public(hand)
    shared = pruv.keys() & hand.keys()
    pruv_order = [name for name in pruv if name in shared]
    hand_order = [name for name in hand if name in shared]
    # Internal helpers are language-specific. Keep their differences visible.
    private_diffs = [name for name in dict.fromkeys([*pruv, *hand])
                     if pruv.get(name) != hand.get(name) and
                     not (pruv.get(name, (False,))[0] or hand.get(name, (False,))[0])]
    diff = int(pruv_public != hand_public or pruv_order != hand_order)
    print(f"structure: {len(pruv_public)} public signatures, diff vs hand = {diff} "
          f"(public signatures and shared function order); private differences {private_diffs}")
    if diff:
        print(f"Pruv {pruv_public} / {pruv_order}\nhand {hand_public} / {hand_order}")
    return not diff


def build(root, backend, out, cache, env):
    out.mkdir()
    llvm = backend == "llvm"
    binding, ir = out / "solution.rs", out / "solution.ll"
    compiler = env.get("PRUVC_RS") or shutil.which("pruvc") or REPO / "pruvc-rs/target/release/pruvc"
    rustc = env.get("RUSTC") or shutil.which("rustc") or Path.home() / ".cargo/bin/rustc"
    cmd = [compiler, root, "--manifest", root.with_name("pruv.json"), "--backend", backend,
           "--proof-cache", cache / "proof", "--module-cache", cache / "modules",
           "--emit", "ll" if llvm else "rs", "-o", ir if llvm else binding]
    if llvm:
        cmd += ["--rust-bindings", binding]
    result = run(cmd, env, check=False)
    if result.returncode:
        return None, (result.stdout + result.stderr).strip()

    link, cfg = [], []
    if llvm:
        sys.path.insert(0, str(REPO / "tests"))
        import llvm_lto
        clang = env.get("CLANG") or env.get("PRUV_CLANG") or "clang"
        link = llvm_lto.bench_link_args(clang, ir, REPO / "pruvc/runtime.c", rustc=rustc)
        cfg = ["--cfg", "llvm"]
    harness = out / "main.rs"
    template = (HERE / "harness.rs").read_text()
    harness.write_text(template.replace("@SOL@", str(binding)).replace("@HAND@", str(HERE / "hand/browseraddr.rs")))
    exe = out / "runner"
    run([rustc, "--edition=2021", "-O", *cfg, harness, "-o", exe, *link], env)
    return exe, ""


def differences(exe, case_data, env, lanes=("hand", "pruv")):
    packet, expected, inputs = case_data
    answers = run([exe, "cases", packet], env).stdout.splitlines()
    if len(answers) != len(expected):
        raise RuntimeError(f"Expected {len(expected)} answers, got {len(answers)}")
    for i, (expect, answer) in enumerate(zip(expected, answers), 1):
        left, right = answer.split("|")
        for lane, value in (("hand", left), ("pruv", right)):
            if lane in lanes and value != expect:
                yield i, inputs[i - 1][:120], lane, expect, value


def rejection(log):
    diagnostics = []
    for line in log.splitlines():
        try:
            entry = json.loads(line)
        except json.JSONDecodeError:
            continue
        if isinstance(entry, dict):
            diagnostics.append(entry)
    return next((d["code"] for d in diagnostics if d.get("code") not in (None, "verify_unknown", "verify_resource_limit", "verify_timeout")
                 and d.get("stage") in {"parse", "resolve", "type", "typecheck", "ownership", "verify"}), None)


def mutants(case_data, scratch, env):
    source = (HERE / "root.pruv").read_text()
    survivors = []
    for name, old, new in MUTANTS:
        if source.count(old) != 1:
            raise RuntimeError(f"Stale mutant {name}: expected one occurrence of {old!r}")
        directory = scratch / name
        directory.mkdir()
        root = directory / "root.pruv"
        root.write_text(source.replace(old, new, 1))
        shutil.copyfile(HERE / "pruv.json", directory / "pruv.json")
        exe, log = build(root, "rust", directory / "rust", scratch, env)
        if exe:
            hit = next(differences(exe, case_data, env, lanes=("pruv",)), None)
            status = f"killed by case {hit[0]}" if hit else "SURVIVED"
        else:
            code = rejection(log)
            status = f"killed by compiler ({code})" if code else f"UNRESOLVED compiler failure: {log[:500]}"
        if not status.startswith("killed"):
            survivors.append(name)
        print(f"mutant {name}: {status}", flush=True)
    print(f"mutants: {len(MUTANTS) - len(survivors)}/{len(MUTANTS)} killed; survivors/unresolved {survivors}")
    return not survivors


def perf(exe, backend, rounds, env):
    # Each lane gets its own child process for a separate Linux max RSS reading.
    supervisor = (
        "import resource, subprocess, sys; "
        "child = subprocess.run(sys.argv[1:]); "
        "print(resource.getrusage(resource.RUSAGE_CHILDREN).ru_maxrss, file=sys.stderr); "
        "sys.exit(child.returncode)"
    )
    for calls in (10000, 1000000):
        metrics = {}
        for lane in ("hand", "pruv"):
            command = [exe, "perf", rounds, calls, lane]
            linux = sys.platform == "linux"
            result = run([sys.executable, "-c", supervisor, *command] if linux else command, env, timeout=1800)
            row = json.loads(result.stdout)
            row["max_rss_bytes"] = int(result.stderr.splitlines()[-1]) * 1024 if linux else None
            metrics[lane] = row
        hand, pruv = metrics["hand"], metrics["pruv"]
        print(json.dumps({"backend": f"rs/{backend}", "calls": calls, "rounds": rounds,
                          "ratio_pruv_over_hand": pruv["median_ns"] / max(1, hand["median_ns"]), **metrics}))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--only", choices=("structure", "cases", "mutants", "perf"))
    parser.add_argument("--seed", type=int, default=1)
    parser.add_argument("--random", type=int, default=4000)
    parser.add_argument("--rounds", type=int, default=9)
    parser.add_argument("--lair-copy", type=Path, help="checkout or directory containing the pinned address.ts")
    args = parser.parse_args()
    if args.random < 0 or args.rounds < 1:
        parser.error("random must be nonnegative and rounds must be positive")
    if args.lair_copy:
        args.lair_copy = args.lair_copy.resolve()

    ok = structure() if args.only in (None, "structure") else True
    if args.only == "structure":
        return 0 if ok else 1
    WORK.mkdir(exist_ok=True)
    scratch = Path(tempfile.mkdtemp(prefix="run-", dir=WORK))
    env = {**os.environ, "TMPDIR": str(scratch), "PYTHONDONTWRITEBYTECODE": "1"}
    tempfile.tempdir = str(scratch)
    case_data = judged_cases(args, scratch, env) if args.only != "perf" else None
    if args.only in (None, "cases", "perf"):
        for backend in BACKENDS:
            try:
                exe, log = build(HERE / "root.pruv", backend, scratch / backend, scratch, env)
                if exe is None:
                    raise RuntimeError(log)
                if args.only == "perf":
                    perf(exe, backend, args.rounds, env)
                else:
                    diffs = list(differences(exe, case_data, env))
                    print(f"rs/{backend}: {len(case_data[1])} cases, {len(diffs)} unexplained differences")
                    for diff in diffs[:12]:
                        print(repr(diff)[:500])
                    ok &= not diffs
            except (RuntimeError, OSError, subprocess.TimeoutExpired) as exc:
                print(f"rs/{backend}: {exc}", file=sys.stderr)
                ok = False
    if args.only in (None, "mutants"):
        ok &= mutants(case_data, scratch, env)
    return 0 if ok else 1


if __name__ == "__main__":
    try:
        sys.exit(main())
    except (RuntimeError, OSError, subprocess.TimeoutExpired) as error:
        sys.exit(str(error))
