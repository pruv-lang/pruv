#!/usr/bin/env python3
"""Check the pinned Lair Cloudflare run code map, want check and tunnel event handler and run proof mutants and perf smoke."""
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

PIN = HERE / "lair-lines.json"
MUTANTS = (
    ("rc_not_ready", "Some(TunnelCode::NotReady) => Some(Code::EdgeDown)", "Some(TunnelCode::NotReady) => Some(Code::Failed)"),
    ("rc_spawn", "Some(TunnelCode::Spawn) => Some(Code::BinaryBroken)", "Some(TunnelCode::Spawn) => Some(Code::Failed)"),
    ("rc_exited", "Some(TunnelCode::Exited) => Some(Code::Failed)", "Some(TunnelCode::Exited) => Some(Code::EdgeDown)"),
    ("rc_ssh_auth", "Some(TunnelCode::Auth) => Some(Code::Failed)", "Some(TunnelCode::Auth) => Some(Code::Permission)"),
    ("rc_pass", "Some(TunnelCode::DoorOff) => Some(Code::DoorOff)", "Some(TunnelCode::DoorOff) => Some(Code::Failed)"),
    ("si_state", "a.state == b.state && a.connections", "a.connections"),
    ("si_connections", "a.connections == b.connections && a.code", "a.code"),
    ("si_code", "a.code == b.code && a.public_check", "a.public_check"),
    ("si_check", "&& a.public_check == b.public_check;", "&& true;"),
    ("wa_desired", "if !f.desired_running || !f.has_tunnel {", "if !f.has_tunnel {"),
    ("wa_tunnel", "if !f.desired_running || !f.has_tunnel {", "if !f.desired_running {"),
    ("wa_stage", "f.mode == Some(Mode::Named) && f.stage == Stage::Routed &&", "f.mode == Some(Mode::Named) && f.stage != Stage::Fresh &&"),
    ("wa_cleanup", "Stage::Routed && !f.cleanup_failed;", "Stage::Routed;"),
    ("wa_token", "|| f.mode == Some(Mode::Token);", "|| f.mode == Some(Mode::Named);"),
    ("wa_snapshot", "if !f.has_snapshot || !f.door_on", "if !f.door_on"),
    ("wa_door", "|| !f.door_on ||", "||"),
    ("wa_enabled", "|| !f.enabled ||", "||"),
    ("wa_via_none", "(f.via != None && f.via != Some(Via::Cloudflare))", "(f.via != Some(Via::Cloudflare))"),
    ("wa_via_proxy", "f.via != Some(Via::Cloudflare))", "f.via == Some(Via::Ssh))"),
    ("wa_port", "return Want { kind: WantKind::Run, port: f.port,", "return Want { kind: WantKind::Run, port: 0,"),
    ("ni_starting_conn", "return Info { state: RunState::Starting, connections: 0,", "return Info { state: RunState::Starting, connections: cur.connections,"),
    ("ni_ready_conn", "connections: cur.connections, code: None, public_check: cur.public_check", "connections: 0, code: None, public_check: cur.public_check"),
    ("ni_ready_code", "connections: cur.connections, code: None, public_check", "connections: cur.connections, code: cur.code, public_check"),
    ("ni_ready_check", "code: None, public_check: cur.public_check", "code: None, public_check: PublicCheck::Unknown"),
    ("ni_retry_code", "RunState::Retrying, connections: 0, code: to_run_code(ev.code)", "RunState::Retrying, connections: 0, code: None"),
    ("ni_failed_default", "None => Some(Code::Failed) }", "None => None }"),
    ("ni_failed_state", "return Info { state: RunState::Failed, connections: 0, code: code,", "return Info { state: RunState::Stopped, connections: 0, code: code,"),
    ("ni_closed_keep", "if cur.state == RunState::Failed { return cur; }", "if cur.state == RunState::Stopped { return cur; }"),
    ("ni_closed_code", "state: RunState::Stopped, connections: 0, code: cur.code,", "state: RunState::Stopped, connections: 0, code: None,"),
    ("ee_stop", "stop_poll: state != TunnelStateName::Ready,", "stop_poll: state == TunnelStateName::Closed,"),
    ("ee_start", "start_poll: state == TunnelStateName::Ready,", "start_poll: state != TunnelStateName::Closed,"),
    ("ee_reset", "reset_tries: state == TunnelStateName::Ready,", "reset_tries: state != TunnelStateName::Starting,"),
    ("ee_read", "read_count: state == TunnelStateName::Ready,", "read_count: false,"),
    ("ee_check", "check_public: state == TunnelStateName::Ready,", "check_public: state != TunnelStateName::Retrying,"),
    ("ee_block", "block: state == TunnelStateName::Failed", "block: state == TunnelStateName::Retrying"),
)
CLOUD = ("missing-binary", "unsupported-platform", "download-failed", "digest-mismatch", "binary-broken", "login-running", "login-timeout", "login-cancelled", "login-failed", "login-needed", "cert-invalid", "no-zone", "zone-unknown", "name-invalid", "name-taken", "dns-conflict", "permission", "network", "api-failed", "create-failed", "route-failed", "token-invalid", "token-storage-unavailable", "token-locked", "edge-down", "door-off", "public-unreachable", "public-protected", "delete-busy", "delete-failed", "dns-cleanup-failed", "target-changed", "busy", "guest-mode", "failed")
SSH = ("auth", "hostkey", "refused", "timeout", "forward", "negotiate", "other")
OWN = ("spawn", "not-ready", "exited")
RUN_STATES = ("stopped", "starting", "ready", "retrying", "failed")
CHECKS = ("unknown", "checking", "ok", "protected", "unreachable")
EVENTS = ("starting", "ready", "retrying", "failed", "closed")
U32 = 2 ** 32 - 1


def run(command, *, payload=None, check=True):
    result = subprocess.run(list(map(str, command)), cwd=HERE, input=payload,
                            text=True, capture_output=True, timeout=600)
    if check and result.returncode:
        raise RuntimeError(f"{command}\n{result.stdout}\n{result.stderr}")
    return result


def info(state, connections, code, check):
    return {"state": state, "connections": connections, "code": code, "publicCheck": check}


def generate():
    cases = []

    def add(op, *args):
        cases.append({"op": op, "args": args})

    rng = Random(20261207)
    all_codes = CLOUD + SSH + OWN
    for code in (None, *all_codes):
        add("C", code)

    bases = [info(s, c, k, p) for s in RUN_STATES for c in (0, 3, U32) for k in (None, "failed", "door-off") for p in CHECKS]
    for a in bases:
        add("S", a, dict(a))
        for field, values in (("state", RUN_STATES), ("connections", (0, 1, U32)), ("code", (None, "failed", "edge-down")),
                              ("publicCheck", CHECKS)):
            for value in values:
                if value != a[field]:
                    add("S", a, {**a, field: value})
    for _ in range(300):
        add("S", rng.choice(bases), rng.choice(bases))

    for desired in (False, True):
        for tunnel in (False, True):
            for mode in (None, "named", "token"):
                for stage in ("none", "created", "routed"):
                    for cleanup in (False, True):
                        for snapshot in (False, True):
                            for door in (False, True):
                                for enabled in (False, True):
                                    for via in (None, "cloudflare", "proxy", "ssh"):
                                        for port in (0, 8080, U32):
                                            add("W", {"desiredRunning": desired, "hasTunnel": tunnel, "mode": mode, "stage": stage,
                                                      "cleanupFailed": cleanup, "hasSnapshot": snapshot, "doorOn": door,
                                                      "enabled": enabled, "via": via, "port": port})

    starts = [info(s, c, k, p) for s in RUN_STATES for c in (0, 3) for k in (None, "failed", "door-off") for p in CHECKS]
    codes = (None, "spawn", "not-ready", "exited", "auth", "failed", "edge-down", "busy", "timeout")
    for start in starts:
        for event in EVENTS:
            for code in codes:
                for timer in (False, True):
                    add("T", start, event, code, timer)
    for code in all_codes:
        for event in EVENTS:
            for start in (starts[0], starts[40], starts[-1]):
                add("T", start, event, code, rng.random() < .5)
    return cases


def tokens(case):
    op, a = case["op"], case["args"]
    flag = lambda value: str(int(bool(value)))
    packet = lambda i: f"{i['state']},{i['connections']},{i['code'] or '-'},{i['publicCheck']}"
    if op == "C":
        return f"C\t{a[0] or '-'}"
    if op == "S":
        return f"S\t{packet(a[0])}\t{packet(a[1])}"
    if op == "W":
        f = a[0]
        return "\t".join(["W", flag(f["desiredRunning"]), flag(f["hasTunnel"]), f["mode"] or "-", f["stage"], flag(f["cleanupFailed"]),
                          flag(f["hasSnapshot"]), flag(f["doorOn"]), flag(f["enabled"]), f["via"] or "-", str(f["port"])])
    return f"T\t{packet(a[0])}\t{a[1]}\t{a[2] or '-'}\t{flag(a[3])}"

def oracle(scratch, lair_copy):
    cases = generate()
    path = scratch / "cases.json"
    path.write_text(json.dumps(cases, allow_nan=False), encoding="utf-8")
    lines = run(["node", HERE / "judge.mjs", PIN, lair_copy, path]).stdout.splitlines()
    if len(lines) != len(cases):
        raise RuntimeError(f"Judge returned {len(lines)} results for {len(cases)} cases")
    return cases, lines, "\n".join(map(tokens, cases)) + "\n"


def build(backend, folder, source=None):
    folder.mkdir()
    root = HERE / "root.pruv"
    if source is not None:
        root = folder / "root.pruv"
        root.write_text(source, encoding="utf-8")
        shutil.copyfile(HERE / "pruv.json", root.with_name("pruv.json"))
    compiler = os.environ.get("PRUVC_RS") or REPO / "pruvc-rs/target/release/pruvc"
    rustc = os.environ.get("RUSTC") or shutil.which("rustc") or Path.home() / ".cargo/bin/rustc"
    clang = os.environ.get("CLANG", "clang")
    binding = folder / "solution.rs"
    ir = folder / "solution.ll"
    command = [compiler, root, "--manifest", root.with_name("pruv.json"), "--backend", backend,
               "--proof-cache", folder.parent / "proof", "--module-cache", folder.parent / "modules"]
    if backend == "llvm":
        command.extend(["--emit", "ll", "-o", ir, "--rust-bindings", binding])
    else:
        command.extend(["--emit", "rs", "-o", binding])
    result = run(command, check=False)
    if result.returncode:
        return None, result.stdout + result.stderr
    extra = []
    if backend == "llvm":
        plan = llvm_lto.plan(rustc, clang)
        print("rs/llvm link: " + (f"ThinLTO ({plan['clang']})" if "clang" in plan
                                 else f"objects ({plan['reason']})"), flush=True)
        extra = llvm_lto.bench_link_args(clang, ir, REPO / "pruvc/runtime.c", rustc=rustc)
    main = folder / "main.rs"
    main.write_text((HERE / "harness.rs").read_text(encoding="utf-8")
                    .replace("@SOL@", str(binding))
                    .replace("@HAND@", str(HERE / "hand/tunnelrun.rs"))
                    , encoding="utf-8")
    executable = folder / "runner"
    run([rustc, "--edition=2021", "-O", main, "-o", executable, *extra])
    return executable, ""


def compare(executable, data, *, mutant=False):
    cases, expected, payload = data
    result = run([executable, "cases"], payload=payload, check=not mutant)
    if mutant and result.returncode:
        return [("pruv", "crash", "", result.stderr[-200:], "")]
    actual = result.stdout.splitlines()
    if len(actual) != len(cases):
        raise RuntimeError(f"Runner returned {len(actual)} results for {len(cases)} cases")
    differences = []
    for case, want, line in zip(cases, expected, actual):
        hand, pruv = line.split("\t")
        if not mutant and hand != want:
            differences.append(("hand", case["op"], want, hand, tokens(case)[:300]))
        if pruv != want:
            differences.append(("pruv", case["op"], want, pruv, tokens(case)[:300]))
    return differences


def cases_mode(scratch, data):
    cases = data[0]
    counts = Counter(case["op"] for case in cases)
    failed = False
    for backend in ("rust", "llvm"):
        executable, error = build(backend, scratch / backend)
        if error:
            raise RuntimeError(error)
        diff = compare(executable, data)
        print(f"rs/{backend}: {len(cases)} hand, {len(cases)} port, {len(diff)} unexplained differences", flush=True)
        for item in diff[:8]:
            print(item, flush=True)
        failed |= bool(diff)
    print("Cases by entry:", dict(sorted(counts.items())))
    return failed


def diagnostics(error):
    for line in error.splitlines():
        try:
            item = json.loads(line)
        except ValueError:
            continue
        if isinstance(item, dict):
            yield item


def mutants_mode(scratch, data):
    source = (HERE / "root.pruv").read_text(encoding="utf-8")
    killed = 0
    for name, old, new in MUTANTS:
        if source.count(old) != 1:
            raise RuntimeError(f"Stale mutant {name}: {source.count(old)} matches")
        executable, error = build("rust", scratch / name, source.replace(old, new, 1))
        if any(d.get("stage") == "verify" and d.get("code") == "ensures" for d in diagnostics(error)):
            status = "killed by postcondition"
            killed += 1
        elif error:
            status = f"build failure (uncounted): {error[:300]}"
        else:
            diff = compare(executable, data, mutant=True)
            status = f"killed by {len(diff)} cases" if diff else "SURVIVED"
            killed += bool(diff)
        print(f"{name}: {status}", flush=True)
    print(f"Mutants killed: {killed}/{len(MUTANTS)}")
    return killed != len(MUTANTS)


CELLS = ("to_run_code", "wanted", "next_info", "same_info")


def ratio(hand, pruv):
    return f"{pruv / hand:.6f}x" if hand else "1.000000x (0/0)" if not pruv else "inf"


def smoke_sample(executable, cell, lane, rounds):
    return tuple(map(int, run([executable, "perf", cell, lane, rounds]).stdout.split()))


def alternate_mode(scratch, rounds, cell, times):
    """Alternate hand and Pruv `times` times for one cell and print the per-pair time ratios."""
    print(f"Alternating {cell}: {times} pairs of {rounds} rounds each (Pruv/hand time)")
    for backend in ("rust", "llvm"):
        executable, error = build(backend, scratch / backend)
        if error:
            raise RuntimeError(error)
        ratios = []
        for _ in range(times):
            hand = smoke_sample(executable, cell, "hand", rounds)
            pruv = smoke_sample(executable, cell, "pruv", rounds)
            ratios.append(pruv[0] / hand[0])
        ordered = sorted(ratios)
        print(f"rs/{backend} {cell}: " + " ".join(f"{r:.2f}" for r in ratios) + f" median={ordered[len(ordered) // 2]:.3f}x",
              flush=True)


def perf_mode(scratch, rounds):
    print(f"Perf smoke: {rounds} rounds; Pruv/hand; ns, Rust allocation count, VmHWM kB (one process per sample)")
    for backend in ("rust", "llvm"):
        executable, error = build(backend, scratch / backend)
        if error:
            raise RuntimeError(error)
        for cell in CELLS:
            h_ns, h_alloc, h_check, h_rss = smoke_sample(executable, cell, "hand", rounds)
            p_ns, p_alloc, p_check, p_rss = smoke_sample(executable, cell, "pruv", rounds)
            if h_check != p_check:
                raise RuntimeError(f"Smoke checksum mismatch: {backend}/{cell}: {h_check} != {p_check}")
            print(f"rs/{backend} {cell}: time={ratio(h_ns, p_ns)} ({h_ns}/{p_ns} ns hand/Pruv), "
                  f"allocs={ratio(h_alloc, p_alloc)} ({h_alloc}/{p_alloc}), "
                  f"rss={ratio(h_rss, p_rss)} ({h_rss}/{p_rss} kB)", flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("mode", choices=("cases", "mutants", "perf"))
    parser.add_argument("--lair-copy", type=lambda value: Path(value).resolve(), default=HERE / "_lair")
    parser.add_argument("--rounds", type=int, default=7)
    parser.add_argument("--alternate", metavar="CELL", help="perf: alternate hand/Pruv for one cell")
    parser.add_argument("--pairs", type=int, default=9)
    args = parser.parse_args()
    if args.rounds < 1:
        parser.error("--rounds must be positive")
    with tempfile.TemporaryDirectory(prefix=".tunnelrun-", dir=HERE) as temp:
        scratch = Path(temp)
        os.environ["TMPDIR"] = temp
        os.environ["LC_ALL"] = "C"
        tempfile.tempdir = temp
        if args.mode == "perf":
            if args.alternate:
                return alternate_mode(scratch, args.rounds, args.alternate, args.pairs)
            return perf_mode(scratch, args.rounds)
        data = oracle(scratch, args.lair_copy)
        return cases_mode(scratch, data) if args.mode == "cases" else mutants_mode(scratch, data)


if __name__ == "__main__":
    sys.exit(main())
