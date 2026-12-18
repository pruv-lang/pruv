#!/usr/bin/env python3
"""Check the ViewGate ports against the pinned Lair functions.

Judged Lair names: GuestGate, guestMayChange, guestBlockReason, guestConnected, guestLinked, inputOpen,
inputBlockReason, participantMode, participantRole, projectEditable, folderEditable (src/renderer/view-only.ts);
hostFeaturesKnown, hostSupports, orgSettingsAllowed (src/renderer/host-features.ts); GUEST_FEATURE_HOST_ADMIN
(src/remote/shared.ts). LAIR_REPO names the Lair checkout (default ~/Projects/lair).
"""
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
sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', '..', '..', 'tests'))
import llvm_lto  # noqa: E402

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
LAIR_COMMIT = 'dc75b4738'
VIEW, FEATURES, SHARED = "src/renderer/view-only.ts", "src/renderer/host-features.ts", "src/remote/shared.ts"
# (path, first line, last line, sha256 of the lines joined by '\n'); each range is asserted by number and hash.
RANGES = (
    (VIEW, 13, 15, "465b2b238b7cf96b58641668cbdcc38e22f55ad58910316834a0464cc0f91a0e"),
    (VIEW, 21, 27, "f82f62d26f2110e91bcffd9ffbd409bb0a38710cf5326f839ce5daca01760cfc"),
    (VIEW, 38, 38, "8e17cc34d19581e93d632a0b8f9df2b86261ea6fa398491eafb5bb2e19fe70fb"),
    (VIEW, 44, 44, "4557cd3ea39bf25ca617f80030eaca1ddbb07ac11484edf7779249a4dc88065a"),
    (VIEW, 47, 49, "de1e32826c0f415de354582deaa97c78ed81a3dd5577eee4a3064f716483dfc5"),
    (VIEW, 52, 54, "a62ce891182eac7fec57a319f7cc3311ecb4eaa84e7b17537df826676078f205"),
    (VIEW, 81, 81, "d0bde0a36a49080f4a3ab3d5f809096651387a8191eb6a1d7bda4682dc884e65"),
    (VIEW, 87, 90, "68950de07f9ae3c1d0a88ddebbe9d0807b34ec565ab2be4cedf3fa63c374cb4b"),
    (VIEW, 93, 96, "2e328fecbf538ac2b7753e24eb622d8d15c1e50e9ee780fee5e464ad934857b1"),
    (VIEW, 148, 151, "f0369132e3c85316363c46742b594c91cdcfd8252357d7bf802d75d0be22ccdd"),
    (FEATURES, 41, 46, "7be7af2f03c99a13d7792407add4631cab7fe89755f3c001abf45f778d2a68ea"),
    (FEATURES, 49, 54, "f49d2633c14cd3333fbf2d3df983e5c497b98f665325c6e9efcbaa3cc2ac8412"),
    (FEATURES, 57, 59, "3b6108cd3355ab1f1f83bbe60db364bafe01ec6706b31867436fa57b2adaef8b"),
    (SHARED, 267, 267, "bd2cf145ec0799bfc92eb9353faef8b5d9d4406739ca6f5789baed8f5db32ea8"),
)
CELLS = ("participant_role-M", "participant_role-L", "folder_editable-M",
         "host_supports-M", "block_reason-tiny")
# name -> (text in root.pruv that occurs once, replacement)
MUTANTS = {
    "checking_before_revoked": (
        "      if g.phase == Phase::Revoked { return Some(Block::Revoked); }\n"
        "      if g.permission == None { return Some(Block::Checking); }\n",
        "      if g.permission == None { return Some(Block::Checking); }\n"
        "      if g.phase == Phase::Revoked { return Some(Block::Revoked); }\n"),
    "ignore_first_match": ("if string_eq(e.project_id, id) { return Some(i); }",
                           "if i + 1 == n && string_eq(e.project_id, id) { return Some(i); }"),
    "ignore_snapshot": ("return has_participant || snapshot;", "return has_participant;"),
    "wrong_host_feature": ('return host_supports(local, "host-admin", known);',
                           'return host_supports(local, "admin", known);'),
    "viewer_edits": ("return participant_role(project_id, access) == Some(Role::Editor);",
                     "return participant_role(project_id, access) != None;"),
    "connected_ignored": ("  if !guest_connected(true, state) { return false; }\n", ""),
    "linked_ignores_permission": ("Some(g) => { return g.permission != None; }", "Some(g) => { return true; }"),
    "folder_miss_editable": ('return project_editable(remote, state, has_participant, snapshot, "", access);',
                             "return true;"),
    "local_ignored": ("{\n  if local { return true; }\n  match known {\n    None => { return false; }\n    Some(k) => {\n      let n",
                      "{\n  match known {\n    None => { return false; }\n    Some(k) => {\n      let n"),
    "web_allowed": ("if web { return false; }", "if web && false { return false; }"),
}


def tool(name):
    return shutil.which(name) or Path.home() / ".cargo/bin" / name


def run(command, env, payload=None, check=True):
    result = subprocess.run(list(map(str, command)), cwd=env["TMPDIR"], env=env, input=payload,
                            capture_output=True, text=True, timeout=900)
    if check and result.returncode:
        raise RuntimeError(result.stdout + result.stderr)
    return result


def cut_ranges(work, lair_copy, env):
    """The judged lines, cut by number from the pinned files and asserted by line count and sha256."""
    files, parts, count = {}, [], 0
    for path, first, last, digest in RANGES:
        if path not in files:
            if lair_copy:
                text = (lair_copy / path).read_text(encoding="utf-8")
            else:
                repo = env.get("LAIR_REPO", str(Path.home() / "Projects/lair"))
                text = run(["git", "-C", repo, "show", f"{LAIR_COMMIT}:{path}"], env).stdout
            files[path] = text.split("\n")
        lines = files[path][first - 1:last]
        part = "\n".join(lines)
        assert len(lines) == last - first + 1 and hashlib.sha256(part.encode()).hexdigest() == digest, (path, first, last)
        parts.append(part)
        count += len(lines)
    print(f"source: {count} lines in {len(RANGES)} ranges match {LAIR_COMMIT} (number, sha256)", flush=True)
    cut = work / "cut.ts"
    cut.write_text("\n".join(parts) + "\n", encoding="utf-8")
    return cut


def make_harness(out, binding, env, link=(), hand_only=False):
    main = out / "main.rs"
    source = (HERE / "harness.rs").read_text()
    main.write_text(source.replace("@SOL@", str(binding))
                    .replace("@HAND@", str(HERE / "hand/viewgate.rs")))
    exe = out / "runner"
    flags = ["--cfg", "hand_only"] if hand_only else []
    run([tool("rustc"), "--edition=2021", "-O", main, "-o", exe, *flags, *link], env)
    return exe


def build(compiler, backend, source, out, env, no_verify=False):
    """(runner, diagnostic, rejected by the verifier)"""
    out.mkdir()
    root = out / "root.pruv"
    root.write_text(source)
    manifest = out / "pruv.json"
    shutil.copyfile(HERE / "pruv.json", manifest)
    binding = out / "solution.rs"
    llvm = backend == "llvm"
    artifact = out / "solution.ll" if llvm else binding
    command = [compiler, root, "--manifest", manifest, "--backend", backend,
               "--proof-cache", out.parent / "proof", "--module-cache", out.parent / "modules",
               "--emit", "ll" if llvm else "rs", "-o", artifact]
    if llvm:
        command += ["--rust-bindings", binding]
    if no_verify:
        command += ["--no-verify"]
    result = run(command, env, check=False)
    if result.returncode:
        diagnostic = result.stdout + result.stderr
        messages = []
        for line in diagnostic.splitlines():
            try:
                messages.append(json.loads(line))
            except json.JSONDecodeError:
                pass
        proof_failed = bool(messages) and all(
            isinstance(message, dict) and message.get("stage") == "verify"
            and message.get("code") not in ("verify_unknown", "verify_resource_limit", "verify_timeout") for message in messages
        )
        return None, diagnostic, proof_failed
    link = []
    if llvm:
        link = ["--cfg", "llvm", *llvm_lto.bench_link_args(env.get("CLANG", "clang"), artifact, REPO / "pruvc/runtime.c")]
    return make_harness(out, binding, env, link), "", False


def compare(exe, cases, env, hand_only=False):
    payload = "".join(case["input"] + "\n" for case in cases)
    output = run([exe], env, payload).stdout.splitlines()
    if len(output) != len(cases):
        raise RuntimeError(f"expected {len(cases)} rows, got {len(output)}")
    differences = []
    for case, row in zip(cases, output):
        lanes = row.split("|")
        if len(lanes) != (1 if hand_only else 2):
            raise RuntimeError(f"invalid output row: {row}")
        for lane, actual in zip(("hand", "pruv"), lanes):
            if actual != case["expected"]:
                differences.append((lane, case, actual))
    return differences


def check_structure():
    """root.pruv against the hand: the same types (member names and types) and fns in file order, and per fn the same
    count of loops, ifs, matches and comparisons (string_eq / is_empty count as comparisons)."""
    hand = re.sub(r"//[^\n]*", "", (HERE / "hand/viewgate.rs").read_text())
    root = re.sub(r"//[^\n]*", "", (HERE / "root.pruv").read_text())

    def types(src):
        out = []
        for kind, name, body in re.findall(r"^(?:pub )?(struct|enum) (\w+) \{(.*?)\}", src, re.M | re.S):
            out.append((kind, name, tuple(m.strip().removeprefix("pub ") for m in body.split(",") if m.strip())))
        return out

    def fns(src):
        return re.findall(r"^(?:pub )?fn (\w+)", src, re.M)

    def body(src, name, contracts):
        whole = re.search(rf"^(?:pub )?fn {name}\b.*?^}}", src, re.M | re.S).group(0)
        if contracts:
            whole = whole[whole.index("\n{\n"):]
            whole = re.sub(r"(?m)^\s*(?:invariant|decreases)\b[^\n]*", "", whole)
        else:
            whole = whole[whole.index("{"):]
        return whole

    def form(code):
        return (len(re.findall(r"\bwhile\b", code)), len(re.findall(r"\bif\b", code)),
                len(re.findall(r"\bmatch\b", code)), len(re.findall(r"==|!=|string_eq\(|\.is_empty\(\)", code)))

    diffs = 0
    ht, rt, hf, rf = types(hand), types(root), fns(hand), fns(root)
    if ht != rt:
        diffs += 1
        print(f"types differ: hand {ht}\n  root {rt}")
    if hf != rf:
        diffs += 1
        print(f"fns differ: hand {hf}\n  root {rf}")
    for name in hf:
        if name in rf:
            h, r = form(body(hand, name, False)), form(body(root, name, True))
            if h != r:
                diffs += 1
                print(f"  {name}: hand loops/ifs/matches/comparisons {h}, root {r}")
    print(f"structure diff vs hand: {diffs} ({len(hf)} fns, {len(ht)} types)", flush=True)
    return bool(diffs)


def memory(exe, lane, cell):
    """allocations and peak heap of one call, and the max RSS (KB) of that process"""
    process = subprocess.Popen([str(exe), "mem", lane, cell], stdout=subprocess.PIPE, text=True)
    out = process.stdout.read()
    _, status, usage = os.wait4(process.pid, 0)
    process.returncode = os.waitstatus_to_exitcode(status)
    assert process.returncode == 0, (lane, cell, process.returncode)
    rss = usage.ru_maxrss // 1024 if sys.platform == "darwin" else usage.ru_maxrss
    return {**json.loads(out), "rss_kb": rss}


def bench(exe, backend, rounds, env):
    for cell in CELLS:
        samples = {"hand": [], "pruv": []}
        for i in range(rounds):
            for lane in ("hand", "pruv") if i % 2 == 0 else ("pruv", "hand"):
                samples[lane].append(float(run([exe, "bench", lane, cell], env).stdout))
        hand, pruv = samples["hand"], samples["pruv"]
        ratios = [p / h for h, p in zip(hand, pruv)]
        mh, mp = memory(exe, "hand", cell), memory(exe, "pruv", cell)
        print(f"rs/{backend} {cell} hand {statistics.median(hand):.1f} ns pruv {statistics.median(pruv):.1f} ns "
              f"ratio {statistics.median(ratios):.3f} ({min(ratios):.3f}-{max(ratios):.3f}) "
              f"allocs {mp['allocs']}/{mh['allocs']} heap {mp['peak_heap']}/{mh['peak_heap']} "
              f"rss {mp['rss_kb']}/{mh['rss_kb']} KB", flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--lair-copy", type=Path)
    parser.add_argument("--seed", type=int, default=1)
    parser.add_argument("--random", type=int, default=600)
    parser.add_argument("--backend", choices=("rust", "llvm"), action="append")
    parser.add_argument("--bench", type=int, default=0, metavar="ROUNDS")
    parser.add_argument("--only", choices=("cases", "mutants", "perf", "structure"))
    parser.add_argument("--no-verify", action="store_true", help="pass --no-verify to pruvc for the mutants")
    parser.add_argument("--hand-only", action="store_true")
    args = parser.parse_args()
    if min(args.random, args.bench) < 0 or (args.hand_only and (args.only or args.bench)):
        parser.error("use nonnegative counts and run performance or mutants with both lanes")
    if args.only == "perf" and not args.bench:
        args.bench = 5
    if args.only == "structure":
        return int(check_structure())

    with tempfile.TemporaryDirectory(prefix=".viewgate-", dir=HERE) as temp:
        work = Path(temp)
        env = dict(os.environ, TMPDIR=str(work))
        failed = False
        if args.only is None:
            failed |= check_structure()
        cases = []
        if args.only != "perf":
            copy = args.lair_copy.resolve() if args.lair_copy else None
            cut = cut_ranges(work, copy, env)
            judged = json.loads(run(["node", HERE / "judge.mjs", cut, args.seed, args.random], env).stdout)
            cases = judged["cases"]
            print(f"judge: {len(cases)} cases ({judged['fixed']} fixed)", flush=True)
        if args.hand_only:
            exe = make_harness(work, "", env, hand_only=True)
            differences = compare(exe, cases, env, hand_only=True)
            print(f"hand: {len(cases)} cases, {len(differences)} differences")
            for diff in differences[:10]:
                print(diff)
            return int(failed or bool(differences))

        compiler = env.get("PRUVC_RS")
        if compiler:
            compiler = Path(compiler).expanduser().resolve()
        else:
            target = work / "target"
            run([tool("cargo"), "build", "--locked", "--offline", "--manifest-path",
                 REPO / "pruvc-rs/Cargo.toml", "--target-dir", target, "--bin", "pruvc"], env)
            compiler = target / "debug/pruvc"

        source = (HERE / "root.pruv").read_text()
        for backend in tuple(dict.fromkeys(args.backend or ("rust", "llvm"))):
            exe, diagnostic, _ = build(compiler, backend, source, work / backend, env)
            if exe is None:
                print(f"rs/{backend}: baseline blocked (0/{len(cases)} cases)\n{diagnostic}", flush=True)
                failed = True
                continue
            differences = compare(exe, cases, env) if cases else []
            if cases:
                print(f"rs/{backend}: {len(cases)} cases per lane, {len(differences)} differences", flush=True)
                for diff in differences[:10]:
                    print(diff)
            if differences:
                failed = True
                continue
            if args.only in (None, "mutants"):
                killed = rejected = 0
                for name, (old, new) in MUTANTS.items():
                    if source.count(old) != 1:
                        raise RuntimeError(f"expected a unique mutation site: {name}")
                    mutant, error, proof = build(compiler, backend, source.replace(old, new),
                                                 work / f"{backend}-{name}", env, args.no_verify)
                    gave_up = ""
                    if not mutant and not proof and any(f'"{c}"' in error for c in ('verify_unknown', 'verify_resource_limit', 'verify_timeout')):
                        # not a proof rejection: the cases have to catch it
                        gave_up = "solver gave up, "
                        mutant, error, proof = build(compiler, backend, source.replace(old, new),
                                                     work / f"{backend}-{name}-unverified", env, True)
                    wrong = sum(d[0] == "pruv" for d in compare(mutant, cases, env)) if mutant else 0
                    killed += bool(proof or wrong)
                    rejected += proof
                    status = ("rejected by the verifier" if proof else f"detected ({wrong} cases)" if wrong
                              else "SURVIVED" if mutant else "BROKEN")
                    print(f"rs/{backend} mutant {name}: {gave_up}{status}", flush=True)
                    if status == "BROKEN":
                        print(error)
                print(f"rs/{backend}: {killed}/{len(MUTANTS)} mutants killed ({rejected} by the verifier)", flush=True)
                failed |= killed != len(MUTANTS)
            if args.bench and args.only in (None, "perf"):
                bench(exe, backend, args.bench, env)
        return int(failed)


if __name__ == "__main__":
    raise SystemExit(main())
