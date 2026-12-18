#!/usr/bin/env python3
"""Compare the hand and Pruv implementations to the pinned Lair methods."""
import argparse
from collections import Counter
import io
import itertools
import json
import os
from pathlib import Path
import platform
import random
import shutil
import statistics
import subprocess
import sys
import tempfile

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
sys.dont_write_bytecode = True
sys.path.insert(0, str(REPO / "tests"))
import llvm_lto

OPTIONS = ("rust", "llvm")
DEFAULT_LAIR = REPO / ".lair-delegation-notes/qtquqv/lair"
MAX_LINE = 8 * 1024 * 1024
REUSE_FLAGS = ("closed", "closing", "broken", "lost", "sink", "exited", "signalled")
MUTANTS = (
    ("skip_delimiter", "if buf[i] == 10", "if buf[i] == 13"),
    ("drop_request", "return Line::Request;", "return Line::Ignore;"),
    ("reject_200", "if id_units == 0 || id_units > 200", "if id_units == 0 || id_units >= 200"),
    ("deny_active_call", "return Mcp::Forward;", "return Mcp::Deny;"),
    ("reuse_closed", "return !closed && !closing", "return !closing"),
)


def run(cmd, *, data=None, check=True):
    return subprocess.run([str(arg) for arg in cmd], cwd=HERE, input=data, capture_output=True,
                          check=check, timeout=180)


def cases():
    out = []

    def frame(chunks, *, closing=False, stop=0, flush=True):
        out.append(dict(op="frame", chunks=chunks, closing=closing, stop=stop, flush=flush))

    frame([])
    frame(["", "\n", "\r\n", "🙂", "한\n", "tail"])
    frame(["a\nsecond\nthird", "ignored"], stop=2)
    frame(["ignored"], closing=True)
    frame(["carry"], flush=False)
    frame(["a" * MAX_LINE, "\n"])
    frame(["a" * MAX_LINE, "b"])
    frame(["a" * (MAX_LINE + 1) + "\nleft"], flush=False)
    frame([" " * (MAX_LINE + 1) + "\nok\n"])
    frame(["é" * (MAX_LINE // 2) + "\n"])
    rng = random.Random(54)
    for _ in range(90):
        chunks = ["".join(rng.choices("a🙂한\r\n\0", k=rng.randrange(30))) for _ in range(rng.randrange(8))]
        frame(chunks, closing=rng.randrange(9) == 0, stop=rng.randrange(10), flush=rng.choice([True, False]))

    for raw in ["", "\ufeff\u2029", "[]", "null", "1", '"system"', "{invalid", " " * MAX_LINE + "a"]:
        out.append(dict(op="line", raw=raw, sink=True))
    for kind, subtype, sink, pending in itertools.product(
        ["control_request", "control_response", "system", "other", None, []],
        ["success", "failure", "init", None], [False, True], [False, True],
    ):
        message = dict(type=kind, subtype=subtype, response=dict(request_id="pending", subtype=subtype))
        out.append(dict(op="line", raw=json.dumps(message), sink=sink, pending=pending))
    for response in [None, [], {}, {"request_id": ""}, {"request_id": 5}, {"request_id": "unmatched"}]:
        out.append(dict(op="line", raw=json.dumps(dict(type="control_response", response=response)), pending=True))

    for request_id, subtype, (sdk, app, sink) in itertools.product(
        [None, [], "", "x", "x" * 199, "x" * 200, "x" * 201, "🙂" * 100, "🙂" * 100 + "x"],
        ["can_use_tool", "mcp_message", "other", None],
        itertools.product([False, True], repeat=3),
    ):
        request = dict(subtype=subtype, server_name="lair_app" if app else "external")
        out.append(dict(op="request", message=dict(request_id=request_id, request=request), sdk=sdk, sink=sink))
    for request in [None, [], "can_use_tool", {}]:
        out.append(dict(op="request", message=dict(request_id="id", request=request), sdk=True, sink=True))

    rpc = [None, [], {}, {"id": None}, {"method": "tools/call"}]
    rpc += [dict(method=method, id=ident, params=params)
            for method, ident, params in itertools.product(
                ["initialize", "tools/list", "tools/call", "unknown", None, []],
                [0, "", False, "rpc"], [None, {"protocolVersion": "custom"}])]
    for message, (sink, closing, closed) in itertools.product(rpc, itertools.product([False, True], repeat=3)):
        out.append(dict(op="mcp", message=message, sink=sink, closing=closing, closed=closed))
    for flags in itertools.product([False, True], repeat=len(REUSE_FLAGS)):
        out.append(dict(op="reuse", **dict(zip(REUSE_FLAGS, flags))))
    return out


def encode(fields):
    packet = bytearray()
    for field in fields:
        value = (str(field).lower() if isinstance(field, bool) else str(field)).encode()
        packet.extend(str(len(value)).encode() + b"\n")
        packet.extend(value)
    return packet


def compare(exe, lane, rows):
    data = b"".join(encode(facts) for facts, _ in rows)
    stream = io.BytesIO(run([exe, lane], data=data).stdout)
    errors = []
    for index, (facts, expected) in enumerate(rows):
        count = int(stream.readline())
        actual = [stream.read(int(stream.readline())).decode() for _ in range(count)]
        if actual != expected:
            errors.append((index, facts[0], [x[:80] for x in expected[:6]], [x[:80] for x in actual[:6]]))
    if stream.read(1):
        raise RuntimeError("Unexpected trailing harness output")
    return errors


def rustc_path():
    return os.environ.get("RUSTC") or shutil.which("rustc") or Path.home() / ".cargo/bin/rustc"


def build(out, backend, root=HERE / "root.pruv"):
    out.mkdir()
    binding = out / "solution.rs"
    extra = []
    if backend == "hand":
        extra = ["--cfg", "hand_only"]
    else:
        compiler = os.environ.get("PRUVC_RS") or REPO / "pruvc-rs/target/release/pruvc"
        llvm = backend == "llvm"
        ir = out / "solution.ll"
        emit = ["--emit", "ll", "-o", ir, "--rust-bindings", binding] if llvm else ["--emit", "rs", "-o", binding]
        result = run([compiler, root, "--manifest", root.with_name("pruv.json"), "--backend", backend,
                      "--proof-cache", out.parent / "proof", "--module-cache", out.parent / "modules", *emit],
                     check=False)
        if result.returncode:
            return None, (result.stdout + result.stderr).decode()
        if llvm:
            clang = os.environ.get("CLANG", "clang")
            extra = ["--cfg", "pruv_llvm", *llvm_lto.bench_link_args(clang, ir, REPO / "pruvc/runtime.c", rustc=rustc_path())]
    main = out / "main.rs"
    main.write_text((HERE / "harness.rs").read_text()
                    .replace("@SOL@", str(binding)).replace("@HAND@", str(HERE / "hand/claudeframe.rs")))
    exe = out / "runner"
    run([rustc_path(), "--edition=2021", "-O", main, "-o", exe, *extra])
    return exe, ""


def proof_kill(diagnostics):
    for line in diagnostics.splitlines():
        try:
            diagnostic = json.loads(line)
        except ValueError:
            continue
        if diagnostic.get("stage") == "verify" and diagnostic.get("code") not in ("verify_unknown", "verify_resource_limit", "verify_timeout"):
            return True
    return False


def mutants(scratch, rows):
    killed = 0
    source = (HERE / "root.pruv").read_text()
    for name, before, after in MUTANTS:
        if source.count(before) != 1:
            raise RuntimeError(f"Stale mutant {name}")
        work = scratch / name
        work.mkdir()
        shutil.copyfile(HERE / "pruv.json", work / "pruv.json")
        root = work / "root.pruv"
        root.write_text(source.replace(before, after))
        exe, error = build(work / "rust", "rust", root)
        if proof_kill(error):
            print(f"{name}: killed by proof")
            killed += 1
        elif error:
            print(f"{name}: invalid mutant\n{error}")
        elif compare(exe, "pruv", rows):
            print(f"{name}: killed by Lair cases")
            killed += 1
        else:
            print(f"{name}: survived")
    print(f"mutants: {killed}/{len(MUTANTS)} killed")
    return killed == len(MUTANTS)


def measure(exe, lane, cell):
    system = platform.system()
    if system not in ("Linux", "Darwin"):
        raise RuntimeError(f"Max RSS measurement is unavailable on {system}")
    # wait4 reports only this sample's child. Darwin reports bytes and Linux reports KiB.
    with subprocess.Popen([exe, lane, cell], cwd=HERE, stdout=subprocess.PIPE) as process:
        output = process.stdout.read()
        _, status, usage = os.wait4(process.pid, 0)
        process.returncode = os.waitstatus_to_exitcode(status)
        if process.returncode:
            raise RuntimeError(f"{lane}/{cell} exited {process.returncode}")
    return int(output), usage.ru_maxrss * (1024 if system == "Linux" else 1)


def perf(scratch, rounds):
    binaries = {}
    for backend in ("hand", *OPTIONS):
        exe, error = build(scratch / backend, backend)
        if error:
            raise RuntimeError(error)
        binaries[backend] = exe
    print("smoke, loaded (median elapsed ns and max RSS bytes; relative to hand)")
    for cell in ("frame", "line", "mcp", "reuse"):
        samples = {backend: [] for backend in binaries}
        for _ in range(rounds):
            for backend, exe in binaries.items():
                samples[backend].append(measure(exe, "hand" if backend == "hand" else "pruv", cell))
        base_ns, base_rss = map(statistics.median, zip(*samples["hand"]))
        for backend, measurements in samples.items():
            ns, rss = map(statistics.median, zip(*measurements))
            print(f"{cell} {backend}: {ns} ns {rss} B; {ns/base_ns:.4f}x time {rss/base_rss:.4f}x RSS")
    return True


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--only", choices=("cases", "mutants", "perf"), default="cases")
    parser.add_argument("--lair-copy", type=Path, default=DEFAULT_LAIR)
    parser.add_argument("--rounds", type=int, default=3)
    args = parser.parse_args()
    if args.rounds < 1:
        parser.error("--rounds must be positive")

    with tempfile.TemporaryDirectory(prefix=".run-", dir=HERE) as tmp:
        scratch = Path(tmp)
        os.environ["TMPDIR"] = tmp
        tempfile.tempdir = tmp
        if args.only == "perf":
            return perf(scratch, args.rounds)
        copied = args.lair_copy.resolve()
        if not (copied / "claude-connection.ts").is_file():
            copied = copied / "src/backend"
        case_file = scratch / "cases.json"
        case_file.write_text(json.dumps(cases()))
        rows = json.loads(run(["node", HERE / "judge.mjs", copied, case_file]).stdout)
        counts = Counter(facts[0] for facts, _ in rows)
        print(f"Lair cases: {len(rows)} ({dict(counts)})", flush=True)
        if args.only == "mutants":
            return mutants(scratch, rows)
        ok = True
        for backend in ("hand", *OPTIONS):
            try:
                exe, error = build(scratch / backend, backend)
                if error:
                    raise RuntimeError(error)
                diff = compare(exe, "hand" if backend == "hand" else "pruv", rows)
                print(f"{backend}: {len(rows) - len(diff)}/{len(rows)} match")
                for record in diff[:5]:
                    print(record)
                ok &= not diff
            except (OSError, RuntimeError, subprocess.SubprocessError) as error:
                print(f"{backend}: blocked: {describe(error)}", file=sys.stderr)
                ok = False
        return ok


def describe(error):
    if isinstance(error, subprocess.CalledProcessError):
        return f"{error}\n{(error.stdout + error.stderr).decode()[-4000:]}"
    return str(error)


if __name__ == "__main__":
    try:
        sys.exit(0 if main() else 1)
    except (OSError, RuntimeError, subprocess.SubprocessError) as error:
        sys.exit(describe(error))
