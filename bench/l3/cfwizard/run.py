#!/usr/bin/env python3
"""Pinned differential cases, judge-killed mutants and loaded smoke (LMAP-SN)."""
import argparse
from itertools import product
import json
import os
from pathlib import Path
from random import Random
import shutil
from statistics import median
import subprocess
import sys
import tempfile

sys.dont_write_bytecode = True
HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
sys.path.insert(0, str(REPO / "tests"))
import llvm_lto

COMMIT = "6e0d8b40"
SOURCES = ("src/renderer/remote-cloudflare.ts", "src/remote/cloudflare-route.ts")
BACKENDS = ("rust", "llvm")
CELLS = {"normalize_host": "S", "code_of": "S", "step_defs": "S", "route_saved": "M"}
CODES = (
    "missing-binary",
    "unsupported-platform",
    "download-failed",
    "digest-mismatch",
    "binary-broken",
    "login-running",
    "login-timeout",
    "login-cancelled",
    "login-failed",
    "login-needed",
    "cert-invalid",
    "no-zone",
    "zone-unknown",
    "name-invalid",
    "name-taken",
    "dns-conflict",
    "permission",
    "network",
    "api-failed",
    "create-failed",
    "route-failed",
    "token-invalid",
    "token-storage-unavailable",
    "token-locked",
    "edge-down",
    "door-off",
    "public-unreachable",
    "public-protected",
    "delete-busy",
    "delete-failed",
    "dns-cleanup-failed",
    "target-changed",
    "busy",
    "guest-mode",
    "failed",
)
MODES = ("token", "named")
STAGES = ("none", "created", "routed")
STATES = ("stopped", "starting", "ready", "retrying", "failed")
CHECKS = ("unknown", "checking", "ok", "protected", "unreachable")
BOOL = (False, True)
VIAS = (None, "cloudflare", "other")
HOSTS = (None, "", "edge.example")
COUNTS = ("0", "1", str(2**31), str(2**63 - 1), "-1", str(-(2**63)))
SPACES = ("\t", "\n", "\v", "\f", "\r", " ", "\u00a0", "\u1680",
          *(chr(i) for i in range(0x2000, 0x200B)), "\u2028", "\u2029",
          "\u202f", "\u205f", "\u3000", "\ufeff")


def code_rows():
    unknown = (None, "", "x", "__proto__", "constructor", "toString", "hasOwnProperty",
               "MISSING-BINARY", "missing-binary ", " login-needed", "failed\0")
    for raw in (*CODES, *unknown):
        yield "code_of", dict(raw=raw)


def host_rows():
    # Exercise actual input sizes 0..256, with valid names up to the DNS limit.
    for size in range(257):
        parts = []
        left = size
        while left > 64:
            parts.append("a" * 63)
            left -= 64
        parts.append("a" * (left - 2) + ".b" if left > 2 and not parts else "a" * left)
        yield "normalize_host", dict(raw=".".join(parts))

    names = ("a.b", "0.9", "a-.b", "-a.b", "a..b", "a.b.", ".a.b", "a.b:443",
             "A.B", "a_b.test", "a.b\n", "a.b\u2028", "xn--bcher-kva.example", "bücher.example",
             "İ.example", "É.example", "K.example", "😀.example", "a" * 63 + ".b",
             "a" * 64 + ".b", ".".join(["a" * 63] * 3 + ["b" * 61]),
             ".".join(["a" * 63] * 3 + ["b" * 62]))
    for raw in names:
        yield "normalize_host", dict(raw=raw, kd="K" in raw)
        yield "public_host", dict(raw=raw)
    for scheme, suffix in product(("", "http://", "https://", "HTTP://", "hTtPs://", "https:/"),
                                  ("", "/path", "?q", "#f", " /path", "/path\ninside",
                                   "?a\u2028b", "#a\u2029b", "/a\rb", "/a\n")):
        yield "normalize_host", dict(raw=scheme + "ExAmPlE.Test" + suffix, kd=suffix in (
            "/path\ninside", "?a\u2028b", "#a\u2029b", "/a\rb"))
    for space in SPACES:
        for raw in (space + "a.b" + space, space, "a.b" + space + "/tail", "a." + space + "b"):
            yield "normalize_host", dict(raw=raw)
    for nonspace in ("\u0085", "\u180e", "\u200b", "\u2060", "\0"):
        yield "normalize_host", dict(raw=nonspace + "a.b" + nonspace)


def route_rows():
    host = "edge.example"
    for n in range(257):
        addresses = [f"https://other{i}.example" for i in range(n)]
        if n % 2:
            addresses[-1] = f"https://{host}"
        yield "route_saved", dict(enabled=True, via=None, addresses=addresses, host=host)
    for match in (0, 127, 255):
        addresses = ["https://other.example"] * 256
        addresses[match] = f"https://{host}"
        yield "route_saved", dict(enabled=True, via="cloudflare", addresses=addresses, host=host)
    for enabled, via, host, candidate in product(
        BOOL, VIAS, ("", "edge.example", "에지.example"), ("", "https://{}", "http://{}",
        "https://{}/", "https://x{}", "HTTPS://{}", "https://{}.extra")
    ):
        yield "route_saved", dict(enabled=enabled, via=via, host=host, addresses=[candidate.format(host)])


def step_rows():
    def row(branch, cf, host, off, enabled, via, waiting, exact=True):
        return "step_defs", dict(branch=branch, cf=cf, host=host, doorOff=off,
                                 enabled=enabled, via=via, waiting=waiting,
                                 addresses=["https://edge.example"] if exact else ["http://edge.example"])

    for branch, off, enabled, via, waiting in product(MODES, BOOL, BOOL, VIAS, BOOL):
        yield row(branch, None, None, off, enabled, via, waiting)
    rng = Random(0x6E0D8B40)
    for mode, stage, run, check, found, logged, saved in product(
        (None, *MODES), STAGES, STATES, CHECKS, BOOL, BOOL, BOOL
    ):
        cf = dict(mode=mode, stage=stage, run=run, check=check, found=found, loggedIn=logged,
                  tokenSaved=saved, connections=rng.choice(COUNTS))
        for branch in MODES:
            yield row(branch, cf, "edge.example", False, True, None, False)
            yield row(branch, cf, rng.choice(HOSTS), rng.choice(BOOL), rng.choice(BOOL),
                      rng.choice(VIAS), rng.choice(BOOL), rng.choice(BOOL))
    for mode, branch, host, off, enabled, via, waiting, exact in product(
        (None, *MODES), MODES, HOSTS, BOOL, BOOL, VIAS, BOOL, BOOL
    ):
        cf = dict(mode=mode, stage="routed", run="ready", check="ok",
                  found=True, loggedIn=False, tokenSaved=True, connections="1")
        yield row(branch, cf, host, off, enabled, via, waiting, exact)


def cases():
    yield from code_rows()
    for blocked in (None, *CODES):
        yield "retry_kind", dict(blocked=blocked)
    for blocked, login, domain, rename, code in product((None, *CODES), BOOL, BOOL, BOOL, CODES):
        yield "block_flags", dict(blocked=blocked, login=login, domain=domain, rename=rename, code=code)
    yield from route_rows()
    yield from step_rows()
    yield from host_rows()
    for mode, branch in product((None, *MODES), MODES):
        yield "other_mode", dict(mode=mode, branch=branch)
    for mode, saved, present, raw in product((None, *MODES), BOOL, BOOL,
                                              ("", "localhost", "HTTPS://A.B?x", "\ufeffA.B\u00a0", "K.test")):
        yield "token_inputs_ready", dict(mode=mode, saved=saved, present=present, raw=raw, kd="K" in raw)
    for check in (None, *CHECKS):
        yield "checked_ok", dict(check=check)
        if check is not None:
            yield "check_settled", dict(check=check)
    for branch, domain, rename, mode, stage in product(MODES, BOOL, BOOL, (None, *MODES), STAGES):
        yield "create_fields_in_row", dict(branch=branch, domain=domain, rename=rename, mode=mode, stage=stage)
    for run, connections in product(STATES, COUNTS):
        yield "run_line", dict(run=run, connections=connections)


def replace(source, old, new, count=1):
    if source.count(old) != count:
        raise ValueError(f"stale mutant anchor ({count} expected): {old}")
    return source.replace(old, new)


def mutants(source):
    for code in CODES[:-1]:
        variant = "".join(part.title() for part in code.split("-"))
        old = f'if string_eq(raw, "{code}") {{ return CfCode::{variant}; }}'
        yield f"code_{code}", replace(source, old, old.replace(f"CfCode::{variant}", "CfCode::Failed"))
    swaps = (
        ("wrong_default", "\n  return CfCode::Failed;\n}", "\n  return CfCode::Busy;\n}"),
        ("swap_retry_sets", "if login_code(code) { return RetryKind::Login; }\n      if rename_code(code) { return RetryKind::Rename; }",
         "if rename_code(code) { return RetryKind::Login; }\n      if login_code(code) { return RetryKind::Rename; }"),
        ("drop_domain", "domain_needed: flags.domain_needed || code == CfCode::ZoneUnknown",
         "domain_needed: flags.domain_needed"),
        ("login_and_routed", "(state.logged_in || routed)", "(state.logged_in && routed)"),
        ("strip_short", "i = i + 8;", "i = i + 7;"),
        ("only_https", 'else if prefix_at(value, i, "http://", true)', 'else if prefix_at(value, i, "https://", true)'),
        ("only_slash", "byte == 47 || byte == 63 || byte == 35", "byte == 47"),
        ("forget_hash", "byte == 47 || byte == 63 || byte == 35", "byte == 47 || byte == 63"),
        ("wrong_mine", "Some(other) => { mine = false; }", "Some(other) => { mine = true; }"),
        ("wrong_routed", "state.stage == Stage::Routed;", "state.stage == Stage::Created;"),
        ("drop_ready_payload", "return RunLine::Ready(connections);", "return RunLine::Ready(0);"),
        ("route_case_fold", "prefix_at(address, 0, \"https://\", false)", "prefix_at(address, 0, \"https://\", true)"),
    )
    # Bypass just the clause that would reject these wrong implementations at proof time.
    # The baseline retains all contracts, and verifier/build errors never count as kills.
    omit = {
        "swap_retry_sets": (
            "  ensures is_some(blocked) ==> ((result == RetryKind::Login) ==",
            "  ensures is_some(blocked) ==> ((result == RetryKind::Rename) ==",
        ),
        "drop_domain": ("  ensures result.domain_needed ==",),
        "drop_ready_payload": ("  ensures is_variant(result, RunLine::Ready) ==> variant_field(",),
    }
    for name, old, new in swaps:
        changed = replace(source, old, new)
        for clause in omit.get(name, ()):
            lines = changed.split("\n")
            hit = [i for i, line in enumerate(lines) if line.startswith(clause)]
            if len(hit) != 1:
                raise ValueError(f"stale mutant clause: {clause}")
            del lines[hit[0]]
            changed = "\n".join(lines)
        yield name, changed


def run(args, *, payload=None, check=True):
    result = subprocess.run(list(map(str, args)), input=payload, text=True, encoding="utf-8", capture_output=True)
    if check and result.returncode:
        raise RuntimeError(f"{args[0]} exited {result.returncode}\n{result.stdout}{result.stderr}")
    return result


def judge(*args, **kwargs):
    return run(["node", HERE / "judge.mjs", *args], **kwargs)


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
    run(command)

    extra = []
    cfg = []
    if backend == "llvm":
        plan = llvm_lto.plan(rustc, clang)
        mode = f"ThinLTO ({plan['clang']})" if "clang" in plan else f"objects ({plan['reason']})"
        print(f"rs/llvm link: {mode}", flush=True)
        extra = llvm_lto.bench_link_args(clang, ir, REPO / "pruvc/runtime.c", rustc=rustc)
        cfg = ["--cfg", "pruv_llvm"]

    main = folder / "main.rs"
    main.write_text((HERE / "harness.rs").read_text(encoding="utf-8")
                    .replace("@SOL@", str(binding))
                    .replace("@HAND@", str(HERE / "hand/cfwizard.rs")), encoding="utf-8")
    executable = folder / "runner"
    run([rustc, "--edition=2021", "-O", *cfg, main, "-o", executable, *extra])
    return executable



def pinned_source(copy, scratch):
    if copy is not None:
        return copy.resolve()
    lair = Path(os.environ.get("LAIR_REPO", Path.home() / "Projects/lair"))
    directory = scratch / "lair"
    for path in SOURCES:
        target = directory / path
        target.parent.mkdir(parents=True, exist_ok=True)
        result = run(["git", "-C", lair, "show", f"{COMMIT}:{path}"], check=False)
        if result.returncode:
            raise RuntimeError(f"git show failed for {path}; use --lair-copy DIR\n{result.stderr}")
        target.write_text(result.stdout, encoding="utf-8")
    return directory


def differential(args, scratch, status):
    inputs = scratch / "inputs.json"
    corpus = list(cases())
    inputs.write_text(json.dumps(corpus), encoding="utf-8")
    oracle = scratch / "oracle.json"
    directory = pinned_source(args.lair_copy, scratch)
    oracle.write_text(judge("oracle", HERE / "lair-lines.json", directory, inputs).stdout, encoding="utf-8")
    source = (HERE / "root.pruv").read_text(encoding="utf-8")
    failed = False
    for backend in BACKENDS:
        baseline = build(backend, scratch / backend)
        result = json.loads(judge("compare", oracle, baseline).stdout)
        status.append(f"rs/{backend} cases: {len(corpus)}, hand {result['hand']}, "
                      f"Pruv {result['pruv']}, KD {result['kd']}")
        if result["hand"] or result["pruv"]:
            print(json.dumps(result["examples"], ensure_ascii=False), flush=True)
            failed = True
            continue
        if args.mode == "mutants":
            killed = total = 0
            for name, changed in mutants(source):
                total += 1
                try:
                    runner = build(backend, scratch / f"{backend}-{name}", changed)
                    result = json.loads(judge("compare", oracle, runner).stdout)
                    dead = result["pruv"] > 0 and result["hand"] == 0
                    killed += dead
                    outcome = f"killed by {result['pruv']} cases" if dead else f"unexpected result {result}"
                except (RuntimeError, OSError) as error:
                    outcome = f"build/runner error (uncounted): {error}"
                print(f"rs/{backend} {name}: {outcome}", flush=True)
            assert total >= 25
            status.append(f"rs/{backend} mutants: killed {killed}/{total}")
            failed |= killed != total
    return int(failed)


def perf(args, scratch, status):
    rss = args.rss and sys.platform.startswith("linux") and Path("/usr/bin/time").is_file()
    if args.rss and not rss:
        status.append("max RSS unavailable (requires Linux /usr/bin/time -v)")
    fixtures = dict(normalize_host=host_rows, code_of=code_rows, step_defs=step_rows, route_saved=route_rows)
    for backend in (args.backend,) if args.backend else BACKENDS:
        runner = build(backend, scratch / backend)
        for cell in (args.cell,) if args.cell else CELLS:
            data = scratch / "perf.json"
            rows = [row for row in fixtures[cell]() if row[0] == cell]
            data.write_text(json.dumps(rows), encoding="utf-8")
            payload = judge("pack", data).stdout
            times = {"hand": [], "pruv": []}
            residents = {"hand": [], "pruv": []}
            for round_index in range(args.rounds):
                order = ("hand", "pruv") if round_index % 2 == 0 else ("pruv", "hand")
                for lane in order:
                    command = [runner, "perf", cell, lane]
                    if rss:
                        command = ["/usr/bin/time", "-v", *command]
                    measurement = run(command, payload=payload)
                    times[lane].append(int(measurement.stdout))
                    if rss:
                        residents[lane].append(next(int(line.split()[-1]) for line in measurement.stderr.splitlines()
                                                    if "Maximum resident set size" in line))
            hand, pruv = (median(times[lane]) for lane in ("hand", "pruv"))
            gate = " off-gate (GAPFIX-5c / LMAPGC-P1)" if backend == "llvm" and cell in ("step_defs", "route_saved") else ""
            row = (f"rs/{backend} {cell} {CELLS[cell]} smoke, loaded{gate}: "
                   f"{hand:g}/{pruv:g} ns hand/Pruv per sweep, {pruv / max(hand, 1):.2f}x")
            if rss:
                hand_rss, pruv_rss = (max(residents[lane]) for lane in ("hand", "pruv"))
                row += f", {hand_rss}/{pruv_rss} KiB max RSS, {pruv_rss / max(hand_rss, 1):.2f}x"
            status.append(row)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("mode", choices=("cases", "mutants", "perf"))
    parser.add_argument("--lair-copy", type=Path)
    parser.add_argument("--rounds", type=int, default=7)
    parser.add_argument("--rss", action="store_true")
    parser.add_argument("--backend", choices=BACKENDS)
    parser.add_argument("--cell", choices=CELLS)
    args = parser.parse_args()
    if args.rounds < 1:
        parser.error("--rounds must be positive")
    if args.mode != "perf" and any((args.rss, args.backend, args.cell)):
        parser.error("--rss, --backend and --cell select perf runs")
    status = []
    with tempfile.TemporaryDirectory(prefix="work-", dir=HERE) as temp:
        scratch = Path(temp) / "work"
        scratch.mkdir()
        os.environ["TMPDIR"] = str(scratch)
        os.environ["LC_ALL"] = "C"
        tempfile.tempdir = str(scratch)
        try:
            if args.mode == "perf":
                perf(args, scratch, status)
                return 0
            return differential(args, scratch, status)
        finally:
            print("\n## cfwizard status")
            for line in status:
                print(f"- {line}")


if __name__ == "__main__":
    sys.exit(main())
