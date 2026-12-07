#!/usr/bin/env python3
"""Check agents' browser bar state against the pinned Lair TypeScript."""
import argparse
from collections import Counter
import json
import os
from pathlib import Path
from random import Random
import shutil
import subprocess
import sys
import tempfile

sys.dont_write_bytecode = True
HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
sys.path.insert(0, str(REPO / "tests"))
import llvm_lto

CELLS = ("agent_work", "done_op", "now_op", "clock")
OPS = ("click type fill press hover scroll drag upload navigate open read "
       "screenshot console network evaluate resize dialog").split()
MUTANTS = (
    ("done_network_other", ' || string_eq(op, "network") { return DoneOp::Checking;', ' { return DoneOp::Checking;'),
    ("now_console_read", 'return NowOp::Console;', 'return NowOp::Read;'),
    ("now_open_other", ' || string_eq(op, "open") { return NowOp::Navigate;', ' { return NowOp::Navigate;'),
    ("label_accepts_foreign_session", "if !matches_session { return None; }", ""),
    ("ignore_no_session", "if !tab.has_session || tab.handoff", "if tab.handoff"),
    ("ignore_handoff", "if !tab.has_session || tab.handoff || tab.user_turn", "if !tab.has_session || tab.user_turn"),
    ("ignore_user_turn", " || tab.user_turn || tab.takeover {", " || tab.takeover {"),
    ("ignore_takeover", " || tab.takeover {", " {"),
    ("ignore_listed_status", "tab.has_turn || tab.listed_active", "tab.has_turn"),
    ("listed_has_empty_key", 'string_from("listed")', 'string_new()'),
    ("reuse_other_turn", "running && same_turn", "running"),
    ("reuse_when_stopped", "running && same_turn", "same_turn"),
    ("discard_old_start", "start = previous.start;", "start = now_ms;"),
    ("discard_parsed_start", "start = parsed;", "start = now_ms;"),
    ("strict_since_start", "op.at >= start", "op.at > start"),
    ("accept_foreign_op", "op.matches_session && op.at >= start", "op.at >= start"),
    ("accept_foreign_now", "has_now = now.matches_session;", "has_now = true;"),
    ("flicker_between_calls", "since_start || has_now || same", "since_start || has_now"),
    ("duplicate_seqs", "since_start && !contains(run.seqs, op.seq)", "since_start"),
    ("ignore_stale_op_step", "op.has_step && (since_start || same)", "op.has_step && since_start"),
    ("ignore_now_step", "if now.matches_session && now.has_step { steps = now.step; }", ""),
    ("ignore_now_fallback", "if has_now { steps = steps + 1; }", ""),
    ("minutes_at_sixty", "if seconds > 60", "if seconds >= 60"),
    ("round_clock_up", "seconds = (now_ms - start) / 1000;", "seconds = (now_ms - start + 999) / 1000;"),
    ("zero_minute_remainder", "seconds % 60", "0"),
)


def run(command, *, payload=None, check=True):
    result = subprocess.run(list(map(str, command)), cwd=HERE, input=payload,
                            text=True, capture_output=True, timeout=240)
    if check and result.returncode:
        raise RuntimeError(f"{command}\n{result.stdout}{result.stderr}")
    return result


def tick(now_ms=1500, *, turn="turn", start=1000, status="idle", op=None,
         now=None, active=False, owner="owner", shared=None, **flags):
    if op is not None:
        session, at, seq, step = op
        op = dict(sessionId=session, at=at, seq=seq)
        if step is not None:
            op["step"] = step
    if now is not None:
        session, step = now
        now = dict(sessionId=session)
        if step is not None:
            now["step"] = step
    if turn is None:
        start = None
    return dict(
        nowMs=now_ms, status=status,
        turn=None if turn is None else dict(id=turn, createdAt="invalid" if start is None else
                                           f"1970-01-01T00:00:{start // 1000:02d}.{start % 1000:03d}Z"),
        tab=dict(ownerSessionId=owner, sharedSessionId=shared,
                 agentOp=op, agentNow=now, agentActive=active, **flags),
    )


def generate():
    rng = Random(870324)
    cases = [[kind, op] for kind in ("D", "N")
             for op in OPS + ["", "Click", "navigate ", "읽기", "click\x00", "click\n"]]
    cases += [["L", {"sessionId": session, "op": op}]
              for session in ("owner", "foreign") for op in OPS + [""]]
    cases.append(["L", None])
    for _ in range(1000):
        op = rng.choice(OPS + ["진행", "", " read"])
        cases.append([rng.choice(("D", "N")), rng.choice((op, op.upper(), op + "."))])
    for start in (-4 * 10**15, -1, 0, 123456, 4 * 10**15):
        for delta in (-1001, -1, 0, 1, 999, 1000, 59999, 60000, 60999, 61000, 119999, 120000):
            cases.append(["C", max(-4 * 10**15, min(4 * 10**15, start + delta)), start])
    for _ in range(1000):
        start = rng.randrange(-4 * 10**15, 4 * 10**15)
        cases.append(["C", start + rng.randrange(-1000, 300_000), start])
    cases.extend([["C", 4 * 10**15, -4 * 10**15], ["C", -4 * 10**15, 4 * 10**15]])

    equal = ("owner", 1000, 1, None)
    cases.append(["W", [
        tick(op=equal),
        tick(1600, op=equal, start=2000),
        tick(1700),
        tick(1800, op=("owner", 999, 2, 7)),
        tick(1900, op=("owner", 1900, 2, 7), now=("owner", 0)),
        tick(2000, now=("owner", None)),
        tick(2100, turn="next"),
        tick(2200, turn="next", start=None, now=("owner", 4)),
        tick(2300, turn="next", start=None, op=("owner", 2299, 3, None)),
    ]])
    for flag in ("handoff", "userTurn", "takeover"):
        cases.append(["W", [tick(op=equal), tick(active=True, **{flag: True}), tick()]])
    cases += [
        ["W", [tick(op=equal), tick(active=True, owner=""), tick()]],
        ["W", [tick(owner=None, shared="owner", op=equal), tick(owner="foreign", shared="owner", op=equal)]],
        ["W", [tick(op=("foreign", 1000, 1, 8)), tick(now=("foreign", 0)), tick(op=equal)]],
        ["W", [tick(op=equal), tick(now=("foreign", 3), op=("foreign", 2000, 2, 4))]],
        ["W", [tick(turn=None, active=True), tick(1600, turn=None, active=True), tick(turn=None)]],
        ["W", [
            tick(turn=None, status="running", now=("owner", None)),
            tick(1700, turn=None, status="running"),
            tick(1800, turn=None),
            tick(1900, turn=None, status="running"),
        ]],
        ["W", [tick(i + 1000, op=("owner", i + 1000, i, None)) for i in range(200)]],
    ]
    dispatched = tick(2000, op=("owner", 1100, 5, None))
    dispatched["turn"]["dispatchedAt"] = "1970-01-01T00:00:01.100Z"
    cases.append(["W", [dispatched, tick(2100)]])
    for _ in range(400):
        calls = []
        for i in range(rng.randint(1, 20)):
            now_ms = 1000 + i * 100
            op = (rng.choice(("owner", "owner", "foreign")), now_ms + rng.choice((-1000, 0, 100)),
                  rng.randrange(-2, 10), rng.choice((None, None, 0, 1, 2**32 - 1)))
            now = (rng.choice(("owner", "foreign")), rng.choice((None, 0, 2, 2**32 - 1)))
            calls.append(tick(
                now_ms, turn=rng.choice(("turn", "turn", "다음", "", None)),
                status=rng.choice(("running", "idle", None)), start=rng.choice((0, 1000, 2000, None)),
                op=rng.choice((op, op, None)), now=rng.choice((now, None, None)),
                active=rng.randrange(5) == 0, owner=rng.choice(("owner", "owner", None)),
                shared=rng.choice(("owner", None)), handoff=rng.randrange(20) == 0,
                userTurn=rng.randrange(20) == 0, takeover=rng.randrange(20) == 0,
            ))
        cases.append(["W", calls])
    return cases


def oracle(scratch, lair_copy):
    cases = generate()
    path = scratch / "cases.json"
    path.write_text(json.dumps(cases), encoding="utf8")
    rows = run(["node", HERE / "judge.mjs", lair_copy or "", path]).stdout.splitlines()
    if len(rows) != len(cases):
        raise RuntimeError("Judge returned the wrong number of cases")
    expected, payload = [], []
    for case, row in zip(cases, rows):
        calls = json.loads(row)
        sequence = case[0] == "W"
        if len(calls) != (len(case[1]) if sequence else 1):
            raise RuntimeError(f"Wrong number of oracle calls in {case[0]}")
        if sequence:
            payload.append("R")
        for packet, want in calls:
            expected.append((packet, want))
            payload.append(packet)
    counts = Counter(c[0] for c in cases)
    print(f"Judge: {len(expected)} calls, {counts['W']} work sequences "
          f"({sum(len(c[1]) for c in cases if c[0] == 'W')} work calls), "
          f"{counts['D']} done, {counts['N']} now, {counts['L']} scoped label, {counts['C']} clock", flush=True)
    return expected, "\n".join(payload) + "\n"


def build(backend, folder, source=None, proof_cache=None):
    folder.mkdir()
    root = HERE / "root.pruv"
    if source is not None:
        root = folder / root.name
        root.write_text(source, encoding="utf8")
        shutil.copyfile(HERE / "pruv.json", folder / "pruv.json")

    compiler = os.environ.get("PRUVC_RS") or REPO / "pruvc-rs/target/release/pruvc"
    rustc = os.environ.get("RUSTC") or shutil.which("rustc") or Path.home() / ".cargo/bin/rustc"
    clang = os.environ.get("CLANG", "clang")
    binding, ir = folder / "solution.rs", folder / "solution.ll"
    command = [compiler, root, "--manifest", root.with_name("pruv.json"), "--backend", backend]
    if proof_cache is not None:
        command += ["--proof-cache", proof_cache]
    command += (["--emit", "ll", "-o", ir, "--rust-bindings", binding] if backend == "llvm"
                else ["--emit", "rs", "-o", binding])
    result = run(command, check=False)
    if result.returncode:
        return None, result.stdout + result.stderr

    extra = []
    if backend == "llvm":
        plan = llvm_lto.plan(rustc, clang)
        print(f"rs/llvm link: {plan}", flush=True)
        extra = llvm_lto.bench_link_args(clang, ir, REPO / "pruvc/runtime.c", rustc=rustc)
    main = folder / "main.rs"
    main.write_text((HERE / "harness.rs").read_text(encoding="utf8")
                    .replace("@SOL@", str(binding)).replace("@HAND@", str(HERE / "hand/agentbar.rs")),
                    encoding="utf8")
    executable = folder / "runner"
    cfg = ["--cfg", "pruv_llvm"] if backend == "llvm" else []
    result = run([rustc, "--edition=2021", "-O", *cfg, main, "-o", executable, *extra], check=False)
    return (None, result.stdout + result.stderr) if result.returncode else (executable, "")


def compare(executable, data):
    expected, payload = data
    actual = run([executable, "cases"], payload=payload).stdout.splitlines()
    if len(actual) != len(expected):
        raise RuntimeError(f"Runner returned {len(actual)} of {len(expected)} results")
    diffs = {"hand": [], "pruv": []}
    for index, ((packet, want), line) in enumerate(zip(expected, actual), 1):
        hand, pruv = line.split("\t")
        for lane, got in (("hand", hand), ("pruv", pruv)):
            if got != want:
                diffs[lane].append((index, packet, want, got))
    return diffs


def cases_mode(scratch, data):
    failed = False
    proof_cache = scratch / "proof-cache"
    for backend in ("rust", "llvm"):
        try:
            exe, error = build(backend, scratch / backend, proof_cache=proof_cache)
            if error:
                raise RuntimeError(error)
            diffs = compare(exe, data)
        except (RuntimeError, OSError, subprocess.SubprocessError) as exc:
            print(f"rs/{backend}: {exc}", file=sys.stderr, flush=True)
            failed = True
            continue
        total = len(data[0])
        print(f"rs/{backend}: {total} hand + {total} port, "
              f"{len(diffs['hand'])} hand and {len(diffs['pruv'])} port differences", flush=True)
        for lane, items in diffs.items():
            failed |= bool(items)
            for item in items[:8]:
                print(lane, item)
    return failed


def proof_failure(error):
    for line in error.splitlines():
        try:
            item = json.loads(line)
        except ValueError:
            continue
        if isinstance(item, dict) and item.get("stage") == "verify" and item.get("code") == "ensures":
            return True
    return False


def mutants_mode(scratch, data):
    source = (HERE / "root.pruv").read_text(encoding="utf8")
    for name, old, _ in MUTANTS:
        if source.count(old) != 1:
            raise RuntimeError(f"Stale mutant {name}")
    proof_cache = scratch / "proof-cache"
    base, error = build("rust", scratch / "base", proof_cache=proof_cache)
    if error:
        raise RuntimeError(error)
    if any(compare(base, data).values()):
        raise RuntimeError("Mutant baseline differs from the judge")
    killed = 0
    for name, old, new in MUTANTS:
        executable, error = build("rust", scratch / name, source.replace(old, new, 1),
                                  proof_cache=proof_cache)
        if proof_failure(error):
            status = "killed by postcondition"
            killed += 1
        elif error:
            status = f"build failure (uncounted)\n{error}"
        else:
            count = len(compare(executable, data)["pruv"])
            status = f"killed at {count} calls" if count else "SURVIVED"
            killed += bool(count)
        print(f"{name}: {status}", flush=True)
    print(f"Mutants killed: {killed}/{len(MUTANTS)}")
    return killed != len(MUTANTS)


def ratio(hand, port):
    return f"{port / hand:.6f}x" if hand else ("inf" if port else "1.000000x")


def sample(exe, cell, lane, args):
    command = [exe, "perf", cell, lane, args.rounds]
    if args.rss:
        command = ["/usr/bin/time", "-v", *command]
    result = run(command)
    ns, allocs, checksum = map(int, result.stdout.split())
    rss = None
    if args.rss:
        rss, = [int(line.split()[-1]) for line in result.stderr.splitlines()
                if "Maximum resident set size" in line]
    return ns, allocs, checksum, rss


def perf_mode(scratch, args):
    for backend in ("rust", "llvm"):
        exe, error = build(backend, scratch / backend)
        if error:
            raise RuntimeError(error)
        for cell in CELLS:
            h_ns, h_alloc, h_sum, h_rss = sample(exe, cell, "hand", args)
            p_ns, p_alloc, p_sum, p_rss = sample(exe, cell, "pruv", args)
            if h_sum != p_sum:
                raise RuntimeError(f"Smoke checksum mismatch: {backend}/{cell}: {h_sum} != {p_sum}")
            rss = f", RSS {h_rss}/{p_rss} KiB ({ratio(h_rss, p_rss)})" if args.rss else ""
            print(f"rs/{backend} {cell}: time {h_ns}/{p_ns} ns ({ratio(h_ns, p_ns)}), "
                  f"allocations {h_alloc}/{p_alloc} ({ratio(h_alloc, p_alloc)}){rss}", flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("mode", choices=("cases", "mutants", "perf"))
    parser.add_argument("--lair-copy", type=lambda value: Path(value).resolve())
    parser.add_argument("--rounds", type=int, default=7)
    parser.add_argument("--rss", action="store_true", help="measure RSS with GNU /usr/bin/time -v")
    args = parser.parse_args()
    if args.rounds < 1:
        parser.error("--rounds must be positive")
    with tempfile.TemporaryDirectory(prefix=".agentbar-", dir=HERE) as temp:
        os.environ["TMPDIR"] = temp
        os.environ["LC_ALL"] = "C"
        tempfile.tempdir = temp
        if args.mode == "perf":
            return perf_mode(Path(temp), args)
        data = oracle(Path(temp), args.lair_copy)
        return cases_mode(Path(temp), data) if args.mode == "cases" else mutants_mode(Path(temp), data)


if __name__ == "__main__":
    sys.exit(main())
