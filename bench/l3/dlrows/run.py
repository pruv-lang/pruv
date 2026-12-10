#!/usr/bin/env python3
"""Check download-row decisions against Node, or run a local smoke measurement."""
import argparse
from collections import Counter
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
PIN = "dc75b4738"
SOURCES = (
    "src/desktop/browser/downloads.ts",
    "src/renderer/browser-library.ts",
    "src/shared/preview-tab.ts",
)
MUTANTS = {
    "forget_receiving": ("receive: show && f.web && f.receive", "receive: false"),
    "receive_without_web": ("receive: show && f.web && f.receive", "receive: show && f.receive"),
    "allow_live_remove": ("if f.entry_live { return ControlVerdict::Busy; }",
                          "if f.entry_live { return ControlVerdict::Done; }"),
    "busy_for_non_remove": ("if !f.record_present || !f.entry_live { return ControlVerdict::Refused; }",
                            "if !f.record_present || !f.entry_live { return ControlVerdict::Busy; }"),
    "paused_stored_as_itself": (
        "  if state == DownloadState::Progress || state == DownloadState::Paused || state == DownloadState::Interrupted {\n    return",
        "  if state == DownloadState::Progress || state == DownloadState::Interrupted {\n    return"),
    "lose_received_on_failure": ("if event == FinishEvent::Completed || item >= previous { return item; }",
                                 "if event == FinishEvent::Completed || item < previous { return item; }"),
    "reverse_start_time_ties": (".started <= vec_get::<DlRow>(rows, b).started;",
                                ".started < vec_get::<DlRow>(rows, b).started;"),
    "per_scope_off_by_one": ("let mut excess: usize = end - target_head - per_scope;",
                             "let mut excess: usize = end - target_head - per_scope - 1;"),
    "round_decimal_mb_early": ("} else if bytes < 10 * MB {", "} else if bytes < 9 * MB {"),
    "bytes_none_as_zero": ('None => { return string_from("invalid"); }', 'None => { return string_from("0"); }'),
}


def shape(path):
    source = path.read_text(encoding="utf-8")
    starts = list(re.finditer(r"^(pub )?fn (\w+)\(", source, re.M))
    functions = []
    for i, entry in enumerate(starts):
        end = starts[i + 1].start() if i + 1 < len(starts) else len(source)
        body = source[source.index("{", entry.end()):end]
        control = re.findall(r"(?:^\s*|[{;]\s+)(if\b|while\b|match\b|}\s*else\b)", body, re.M)
        functions.append((bool(entry[1]), entry[2], [part.split()[0] for part in control]))
    return functions


def tool(name):
    return shutil.which(name) or Path.home() / ".cargo" / "bin" / name


def run(command, env, payload=None, check=True):
    result = subprocess.run(
        [str(arg) for arg in command], cwd=HERE, env=env, input=payload,
        capture_output=True, text=True, timeout=900,
    )
    if check and result.returncode:
        raise RuntimeError(f"{command[0]} exited {result.returncode}\n{result.stdout}{result.stderr}")
    return result


def pin_sources(work, env):
    copy = work / "lair"
    lair = env.get("LAIR_REPO", Path.home() / "Projects" / "lair")
    for source in SOURCES:
        path = copy / source
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(run(["git", "-C", lair, "show", f"{PIN}:{source}"], env).stdout,
                        encoding="utf-8")
    return copy


def build(compiler, backend, source, out, env):
    out.mkdir()
    hand = HERE / "hand/dlrows.rs"
    binding = out / "solution.rs"
    link = []
    if backend == "hand":
        binding = hand
    else:
        root = out / "root.pruv"
        root.write_text(source, encoding="utf-8")
        manifest = out / "pruv.json"
        shutil.copyfile(HERE / "pruv.json", manifest)
        llvm = backend == "llvm"
        artifact = out / "solution.ll" if llvm else binding
        cmd = [
            compiler, root, "--manifest", manifest, "--backend", backend,
            "--proof-cache", out.parent / "proof", "--module-cache", out.parent / "modules",
            "--emit", "ll" if llvm else "rs", "-o", artifact,
        ]
        if llvm:
            cmd += ["--rust-bindings", binding]
        result = run(cmd, env, check=False)
        if result.returncode:
            return None, result.stdout + result.stderr
        if llvm:
            clang = env.get("CLANG") or tool("clang")
            link = llvm_lto.bench_link_args(clang, artifact, REPO / "pruvc/runtime.c")
    main = out / "main.rs"
    main.write_text((HERE / "harness.rs").read_text(encoding="utf-8")
                    .replace("@HAND@", str(hand)).replace("@SOL@", str(binding)),
                    encoding="utf-8")
    executable = out / "runner"
    run([tool("rustc"), "--edition=2021", "-O", main, "-o", executable, *link], env)
    return executable, ""


def compare(executable, cases, env, *, hand_only=False):
    command = [executable, "hand", 0] if hand_only else [executable]
    payload = "".join(case["input"] + "\n" for case in cases)
    result = run(command, env, payload, check=False)
    lines = result.stdout.splitlines()
    if result.returncode:
        next_case = cases[len(lines)]["input"][:180] if len(lines) < len(cases) else "end of input"
        raise RuntimeError(f"runner exited {result.returncode} after {len(lines)} cases "
                           f"near {next_case!r}\n{result.stderr}")
    if len(lines) != len(cases):
        raise RuntimeError(f"expected {len(cases)} lines, received {len(lines)}")
    differences = []
    for case, line in zip(cases, lines):
        expected = case["spec"] if case["kd"] else case["expected"]
        tokens = [str(int(token)) if isinstance(token, bool) else str(token)
                  for token in expected]
        lanes = ("hand",) if hand_only else ("hand", "pruv")
        results = line.split("|")
        if len(results) != len(lanes):
            raise RuntimeError(f"invalid runner output: {line!r}")
        for lane, value in zip(lanes, results):
            if value.split() != tokens:
                differences.append((lane, case["input"][:180], tokens[:20], value[:180]))
    return differences


def proof_rejection(error):
    for line in error.splitlines():
        try:
            diagnostic = json.loads(line)
        except json.JSONDecodeError:
            continue
        if isinstance(diagnostic, dict) and diagnostic.get("stage") == "verify":
            return True
    return False


def smoke_inputs(cases):
    cells = (
        ("enforce_limits", "L", 2_000, lambda fields: fields[4] == "2100"),
        ("row_buttons", "M", 20_000_000, lambda fields: fields[1] == "3"),
        ("bytes_text", "M", 1_000_000, lambda fields: fields[1] == "10433332"),
        ("read_entry", "M", 2_000_000, lambda fields: fields[7] == "1" and
         0 < len(fields[8]) < 256 and fields[8] != "-"),
    )
    for op, size, repetitions, pick in cells:
        for case in cases:
            if case["op"] == op and not case["kd"] and pick(case["input"].split()):
                yield op, size, repetitions, case["input"]
                break
        else:
            raise RuntimeError(f"judge did not include the {op} {size} smoke input")


def sample(executable, lane, repetitions, payload, work):
    # wait4 reports the peak RSS of this process only. Darwin uses bytes, Linux KiB.
    case = work / "smoke.txt"
    case.write_text(payload + "\n", encoding="utf-8")
    log = work / "smoke.err"
    with case.open() as stdin, log.open("w") as stderr:
        process = subprocess.Popen([str(executable), lane, str(repetitions)], stdin=stdin,
                                   stdout=subprocess.DEVNULL, stderr=stderr)
        _, status, usage = os.wait4(process.pid, 0)
        process.returncode = os.waitstatus_to_exitcode(status)
    if process.returncode:
        raise RuntimeError(f"{lane} smoke exited {process.returncode}\n{log.read_text()}")
    ns, allocs, peak = log.read_text().split()
    return float(ns), usage.ru_maxrss / (1024 if sys.platform == "darwin" else 1), int(allocs), int(peak)


def smoke(executable, backend, cases, rounds, work):
    print(f"rs/{backend} smoke, load {os.getloadavg()[0]:.2f}: cell hand_ns pruv_ns ratio(min-max) "
          "hand_rss_kib pruv_rss_kib rss_ratio hand_allocs pruv_allocs hand_peak pruv_peak", flush=True)
    for op, size, repetitions, payload in smoke_inputs(cases):
        got = {"hand": [], "pruv": []}
        for index in range(rounds):
            for lane in ("hand", "pruv") if index % 2 == 0 else ("pruv", "hand"):
                got[lane].append(sample(executable, lane, repetitions, payload, work))
        h, p = (statistics.median(row[0] for row in got[lane]) for lane in ("hand", "pruv"))
        each = [b[0] / a[0] for a, b in zip(got["hand"], got["pruv"])]
        hr, pr = (statistics.median(row[1] for row in got[lane]) for lane in ("hand", "pruv"))
        print(f"{op}_{size} {h:.2f} {p:.2f} {p / h:.3f}({min(each):.3f}-{max(each):.3f}) "
              f"{hr:.0f} {pr:.0f} {pr / hr:.3f} {got['hand'][0][2]} {got['pruv'][0][2]} "
              f"{got['hand'][0][3]} {got['pruv'][0][3]}", flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--only", choices=("cases", "mutants", "perf", "structure"), default="cases")
    parser.add_argument("--lair-copy", type=Path)
    parser.add_argument("--seed", type=int, default=1)
    parser.add_argument("--random", type=int, default=100)
    parser.add_argument("--backend", choices=("rust", "llvm", "hand"))
    parser.add_argument("--rounds", type=int, default=5)
    args = parser.parse_args()
    if args.random < 0:
        parser.error("--random must be nonnegative")
    if args.backend == "hand" and args.only != "cases":
        parser.error("--backend hand is for case checks")
    hand_shape, pruv_shape = shape(HERE / "hand/dlrows.rs"), shape(HERE / "root.pruv")
    differ = [name for name in sorted({row[1] for row in hand_shape + pruv_shape})
              if [r for r in hand_shape if r[1] == name] != [r for r in pruv_shape if r[1] == name]]
    differ += ["function order"] if [r[1] for r in hand_shape] != [r[1] for r in pruv_shape] else []
    print(f"Structure: {len(pruv_shape)} functions; diff vs hand = {len(differ)} {differ}", flush=True)
    if args.only == "structure" or differ:
        return int(bool(differ))
    with tempfile.TemporaryDirectory(prefix=".dlrows-", dir=HERE) as temporary:
        work = Path(temporary)
        env = dict(os.environ, TMPDIR=str(work), TMP=str(work), TEMP=str(work))
        copy = args.lair_copy.resolve() if args.lair_copy else pin_sources(work, env)
        judged = run(["node", HERE / "judge.mjs", copy, args.seed, args.random], env)
        cases = json.loads(judged.stdout)
        print("".join(line + "\n" for line in judged.stderr.splitlines() if line.startswith("fixed ")),
              end="", flush=True)
        compiler = env.get("PRUVC_RS")
        if not compiler and args.backend != "hand":
            target = work / "target"
            run([tool("cargo"), "build", "--release", "--offline", "--manifest-path",
                 REPO / "pruvc-rs/Cargo.toml", "--target-dir", target, "--bin", "pruvc"], env)
            compiler = target / "release/pruvc"
        source = (HERE / "root.pruv").read_text(encoding="utf-8") if args.backend != "hand" else ""
        failed = False
        for backend in (args.backend,) if args.backend else ("rust", "llvm"):
            executable, error = build(compiler, backend, source, work / backend, env)
            if error:
                print(f"rs/{backend} build failed\n{error}", flush=True)
                failed = True
                continue
            if args.only == "perf":
                smoke(executable, backend, cases, args.rounds, work)
                continue
            differences = compare(executable, cases, env, hand_only=backend == "hand")
            kd = Counter(case["kd"] for case in cases if case["kd"])
            label = "hand" if backend == "hand" else f"rs/{backend}"
            print(f"{label}: {len(cases)} cases, {len(differences)} unexplained differences, "
                  f"KD {dict(kd)}", flush=True)
            for diff in differences[:10]:
                print(diff, flush=True)
            failed |= bool(differences)
            if args.only != "mutants" or differences:
                continue
            killed = 0
            for name, (old, new) in MUTANTS.items():
                if source.count(old) != 1:
                    raise RuntimeError(f"nonunique mutation site: {name}")
                mutant, error = build(compiler, backend, source.replace(old, new),
                                      work / f"{backend}-{name}", env)
                if error and not proof_rejection(error):
                    raise RuntimeError(error)
                changed = mutant and any(diff[0] == "pruv"
                                         for diff in compare(mutant, cases, env))
                killed += bool(error or changed)
                print(f"{label} {name}: "
                      f"{'proof' if error else 'oracle' if changed else 'survived'}", flush=True)
            print(f"{label}: {killed}/{len(MUTANTS)} mutants killed", flush=True)
            failed |= killed != len(MUTANTS)
        return int(failed)


if __name__ == "__main__":
    raise SystemExit(main())
