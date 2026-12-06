#!/usr/bin/env python3
"""LMAP-QV judge, mutant checks and time / max-RSS smoke."""
import argparse
from collections import Counter
import hashlib
import json
import os
from pathlib import Path
import random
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
import llvm_lto

COMMIT = "5f14b25b"
SOURCE = Path("src/backend/store-delegations.ts")
PINNED = REPO / ".lair-delegation-notes/qtquqv/lair/store-delegations.ts"
RANGES = (
    ((62, 67), "00a67e6a45a47ad58824d3a5b6a9cfb6c1a68931a4cf20400f5c1a9fa8385eae"),
    ((75, 76), "b938d154055c6f11c37c768c854dd08e19ba060cf3aa29f0c3bc5f5f93a00313"),
    ((80, 80), "acb0ddebd50d856578e01611ccdddb7b1a046451ee0deefb11f71e3d203e08c9"),
    ((83, 92), "67205e62d3fcfdb6635717e05ecb47f88b49ec9fec40922eb16b75dc09b3fb98"),
    ((99, 104), "66be0ad8c8981dedd920b60e56c8f2ca3ea42e07f2104ddb56c452fe732f739c"),
    ((163, 170), "179c997531a60efa7b083296aa890d4c5e320aef22948bc1e1dab666994d7435"),
    ((176, 200), "2bb60d5b8c5b4e8491be90ec9c05d6cd7a13a2b1797c6bab8485b90b07386704"),
    ((203, 209), "dc8cbbb71a8036017599cfbd50d32cd016f2ae7e81e3108037caaa6d3e104c8f"),
    ((259, 272), "e7e52bfb2294659321df170950ef8de34bad65a9cbe3b256d6bacdc445c3f157"),
)
FIELDS = ("description", "task", "result", "partialResult", "error", "turnId", "completedAt")
MUTANTS = (
    ("new-row-emits", "None => {}", "None => { return current; }"),
    ("empty-group-uses-head", "if has_group { return !has_id; }", "if has_group && has_id { return false; }"),
    ("array-is-record", "return host_object && !host_array;", "return host_object;"),
    ("keeps-secret", 'return string_eq(key, "id")', 'return string_eq(key, "secret") || string_eq(key, "id")'),
    ("ignores-newline", "if first_line && b == 10 { return i; }", ""),
    ("accept-running", 'if string_eq(status, "completed") {',
     'if string_eq(status, "completed") || string_eq(status, "running") {'),
)
BACKENDS = ("rust", "llvm")


def dump(obj):
    return json.dumps(obj, ensure_ascii=False, separators=(",", ":"))


def invoke(cmd, env, payload=None, check=True):
    result = subprocess.run(list(map(str, cmd)), text=True, input=payload, capture_output=True,
                            cwd=HERE, env=env, timeout=240)
    if check and result.returncode:
        raise RuntimeError(f"{cmd[0]} ({result.returncode})\n{result.stdout}{result.stderr}")
    return result


def judge_source(copy, scratch, env):
    if copy:
        candidate = copy / SOURCE
        if not candidate.is_file():
            candidate = copy / SOURCE.name
        src = candidate.read_text(encoding="utf-8")
    elif PINNED.is_file():
        src = PINNED.read_text(encoding="utf-8")
    else:
        repo = os.environ.get("LAIR_REPO", Path.home() / "Projects/lair")
        src = invoke(["git", "-C", repo, "show", f"{COMMIT}:{SOURCE}"], env).stdout
    lines = src.split("\n")
    chunks = []
    for (first, last), digest in RANGES:
        chunk = "\n".join(lines[first - 1:last])
        if hashlib.sha256(chunk.encode()).hexdigest() != digest:
            raise ValueError(f"Lair {COMMIT} source mismatch at {first}..{last}")
        chunks.append(chunk)
    pinned = scratch / "lair.ts"
    pinned.write_text("\n".join(chunks) + "\n", encoding="utf-8")
    assert pinned.read_text(encoding="utf-8").splitlines() == [
        line for (first, last), _ in RANGES for line in lines[first - 1:last]
    ]
    with_exports = "\nexport { settledInfo, settledOf, plainRecord, removedRecordOf };\n"
    exact = scratch / "exact.ts"
    exact.write_text(pinned.read_text(encoding="utf-8") + with_exports, encoding="utf-8")
    spec = exact.read_text(encoding="utf-8")
    for cap in ("SETTLED_TITLE_MAX", "SETTLED_EXCERPT_MAX"):
        assert spec.count(f".slice(0, {cap})") == 1
        spec = spec.replace(f".slice(0, {cap})", f".slice(0, {cap}).replace(/[\\uD800-\\uDBFF]$/, '')")
    adjusted = scratch / "spec.ts"
    adjusted.write_text(spec, encoding="utf-8")
    return exact, adjusted


def tests(seed, count):
    rows = [{"id": "a", "status": "running"}, {"id": "a", "task": "문😀\n"}]
    output = [{"op": "rows"}, {"op": "rows", "rows": []}, {"op": "rows", "rows": rows}]
    for text in (None, "", "{broken", "null", "[]", "[{}]", "42", '"s"', "{}", '{"x":null}'):
        output.append({"op": "plain", "text": text})
    record = {
        "id": "a", "status": "failed", "usage": {"nested": [1, None]}, "secret": "drop",
        "priorUsage": [None, {"engine": "e", "secret": 1}, [], {}],
        "mainApply": {"attempt": 1, "state": "done", "detail": None, "path": "drop"},
        "write": {"outcome": "done", "attemptsRequested": 2, "secret": 1,
                  "attempts": [None, {"id": "u", "usage": 3, "files": [None, {"path": "private"}],
                                      "priorUsage": [{"costUsd": 0, "path": "drop"}]}],
                  "ops": [{"id": "old"}, {"id": "last", "stage": "done", "files": [1, {"result": None, "path": "drop"}]}]},
    }
    for value in ({}, record, {"write": {"attempts": 1, "ops": [{"id": "old"}, None]}},
                  {"priorUsage": [], "mainApply": [], "write": {"ops": [{}]}}):
        output.append({"op": "removed", "record": value})
    def info(value, **extra):
        return {"op": "info", "session": "세션", "id": "a", "value": value, **extra}
    for status in ("completed", "failed", "running", "Completed", "", None):
        for before in (None, {}, {"status": "completed"}, {"status": "running"}, {"status": None}):
            output.append(info({"status": status, "description": "one\nsecond", "result": "r"}, op="emit", before=before))
        output.append(info({"status": status, "description": "\nempty", "task": "fallback", "partialResult": "partial"}))
    for n in (0, 1, 198, 199, 200, 201):
        output.append(info({"status": "completed", "task": "x" * n + "😀z",
                            "result": "a" * (n + 1800) + "😀z", "turnId": "t", "completedAt": "now"}))
    output.extend(info(v) for v in (
        {'status': 'completed', 'task': 'a' * 199 + '😀'},
        {'status': 'completed', 'result': 'a' * 1999 + '😀'},
        {"status": "failed", "description": 9, "task": "문", "result": False, "partialResult": "", "error": "오류"},
        {"status": "failed", "result": "\n", "description": "\r\nfirst"},
    ))
    output.append({"op": "prune", "rows": [["a", "1"], ["b", "1"], ["c", "1"], ["d", "1"], ["d", "2"]],
                   "heads": ["a", "b", "d"], "keep": {"a": [], "d": ["2"]}})
    output.append({"op": "prune", "rows": [], "heads": [], "keep": {}})
    rng = random.Random(seed)
    for _ in range(count):
        s = rng.choice(["completed", "failed", "running", None])
        v = {"status": s}
        for field in FIELDS:
            if rng.randrange(3):
                v[field] = rng.choice([False, "", None, "hi", "🟢", "문\nsecond", "a" * rng.randrange(199, 203)])
        output.append(info(v))
        sessions, ids = "abc문", "123😀"
        output.append({"op": "prune",
                       "rows": [[rng.choice(sessions), rng.choice(ids)] for _ in range(rng.randrange(24))],
                       "heads": rng.sample(list(sessions), rng.randrange(5)),
                       "keep": {session: rng.sample(list(ids), rng.randrange(5))
                                for session in rng.sample(list(sessions), rng.randrange(5))}})
        shuffled = {key: val for key, val in record.items() if rng.randrange(2)}
        output.append({"op": "removed", "record": shuffled})
    return output


def token(value):
    return "x" + value.encode().hex()


def tree(value):
    if isinstance(value, dict):
        return ["o", str(len(value)), *(word for key, item in value.items() for word in [token(key), *tree(item)])]
    if isinstance(value, list):
        return ["a", str(len(value)), *(word for item in value for word in tree(item))]
    return ["s", token(dump(value))]


def text(value):
    return value if isinstance(value, str) else ""


def packet(case):
    op = case["op"]
    words = [op]
    if op == "rows":
        words.append(str(int("rows" in case)))
        for row in case.get("rows", []):
            raw = dump(row)
            words.extend(map(token, (row["id"], raw, str(len(raw.encode())), raw)))
    elif op in ("info", "emit"):
        item = case["value"]
        before = case.get("before")
        words.extend([str(int(before is not None)), token(text((before or {}).get("status"))),
                      token(case["session"]), token(case["id"]), token(text(item.get("status")))])
        for field in FIELDS:
            value = item.get(field)
            words.extend([str(int(isinstance(value, str))), token(text(value))])
    elif op == "plain":
        try:
            value = json.loads(case["text"])
            words.extend(["1", *tree(value)])
        except (TypeError, ValueError):
            words.append("0")
    elif op == "removed":
        words.extend(tree(case["record"]))
    elif op == "prune":
        words.append(str(len(case["rows"])))
        for session, ident in case["rows"]:
            words.extend((token(session), token(ident), str(int(session in case["heads"]))))
        words.append(str(len(case["keep"])))
        for session, ids in sorted(case["keep"].items()):
            words.extend([token(session), str(len(ids)), *map(token, sorted(ids))])
    return " ".join(words) + "\n"


def build(out, env, backend=None, compiler=None, root=None):
    out.mkdir()
    rustc = env.get("RUSTC") or shutil.which("rustc") or Path.home() / ".cargo/bin/rustc"
    exe = out / "runner"
    rust_args = []
    env = env.copy()
    if backend:
        binding = out / "solution.rs"
        llvm = backend == "llvm"
        emitted = out / "solution.ll" if llvm else binding
        cmd = [compiler, root, "--manifest", root.with_name("pruv.json"), "--backend", backend,
               "--proof-cache", out.parent / "proof", "--module-cache", out.parent / "modules",
               "--emit", "ll" if llvm else "rs", "-o", emitted]
        if llvm:
            cmd.extend(["--rust-bindings", binding])
        verification = invoke(cmd, env, check=False)
        if verification.returncode:
            return None, verification.stdout + verification.stderr
        if llvm:
            clang = env.get("CLANG") or shutil.which("clang")
            rust_args.extend(llvm_lto.bench_link_args(clang, emitted, REPO / "pruvc/runtime.c", rustc=str(rustc)))
        rust_args.extend(["--cfg", "port"])
        env["DELROWKEEP_BINDINGS"] = str(binding)
    invoke([rustc, "--edition", "2021", "-O", HERE / "harness.rs", "-o", exe, *rust_args], env)
    return exe, ""


def compare(exe, lane, payload, expected, env):
    lines = invoke([exe, lane], env, payload).stdout.splitlines()
    if len(lines) != len(expected):
        raise RuntimeError(f"{lane}: {len(lines)} output lines, expected {len(expected)}")
    return [i for i, (line, want) in enumerate(zip(lines, expected)) if json.loads(line) != want]


def measure(exe, lane, cell, env):
    with subprocess.Popen([exe, lane, cell], cwd=HERE, env=env,
                          text=True, stdout=subprocess.PIPE) as process:
        _, status, usage = os.wait4(process.pid, 0)
        process.returncode = os.waitstatus_to_exitcode(status)
        if process.returncode:
            raise RuntimeError(f"{cell}/{lane} exited {process.returncode}")
        return int(process.stdout.read()), usage.ru_maxrss * (1 if sys.platform == "darwin" else 1024)


def performance(lanes, env, rounds):
    print("smoke, loaded — median elapsed ns / max RSS bytes")
    for cell in ("prune-L", "settled-L", "plain-M", "state-tiny"):
        samples = {label: [] for label, _, _ in lanes}
        for round_num in range(rounds):
            for label, exe, lane in lanes[::1 if round_num % 2 == 0 else -1]:
                samples[label].append(measure(exe, lane, cell, env))
        baseline = None
        for label, results in samples.items():
            elapsed = statistics.median(t for t, _ in results)
            rss = max(m for _, m in results)
            baseline = baseline or (elapsed, rss)
            print(f"{cell:12} {label:8} {elapsed:12g} {rss:12d}  {elapsed / baseline[0]:.3f}x / {rss / baseline[1]:.3f}x")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--only", choices=("cases", "mutants", "perf"), default="cases")
    parser.add_argument("--lair-copy", type=Path)
    parser.add_argument("--seed", type=int, default=1)
    parser.add_argument("--random", type=int, default=128)
    parser.add_argument("--rounds", type=int, default=3)
    args = parser.parse_args()
    if args.random < 0 or args.rounds < 1:
        parser.error("--random must be nonnegative and --rounds positive")
    compiler = next((str(p) for p in (
        HERE / ".build/cargo/release/pruvc", REPO / "pruvc-rs/target/release/pruvc",
    ) if p.is_file()), None)
    compiler = os.environ.get("PRUVC_RS") or compiler
    failed = False
    with tempfile.TemporaryDirectory(dir=HERE, prefix="qv-") as temp:
        scratch = Path(temp)
        env = dict(os.environ, TMPDIR=str(scratch), PYTHONDONTWRITEBYTECODE="1")
        if args.only != "perf":
            suite = tests(args.seed, args.random)
            exact, adjusted = judge_source(args.lair_copy, scratch, env)
            expected, raw = [
                [json.loads(line) for line in invoke(["node", HERE / "judge.mjs", src], env, dump(suite)).stdout.splitlines()]
                for src in (adjusted, exact)
            ]
            assert len(expected) == len(raw) == len(suite)
            payload = "".join(map(packet, suite))
            print(f"Node {len(suite)} cases {dict(Counter(c['op'] for c in suite))}, KD-1 {sum(a != b for a, b in zip(raw, expected))}", flush=True)
        hand_exe, _ = build(scratch / "hand", env)
        lanes = [("hand", hand_exe, "hand")]
        if args.only != "perf":
            differences = compare(hand_exe, "hand", payload, expected, env)
            print(f"hand: {len(suite) - len(differences)}/{len(suite)}; differences {differences[:12]}", flush=True)
            if differences:
                return 1
        if not compiler:
            print("PRUVC_RS missing. rs/rust, rs/llvm and Pruv mutants not run", file=sys.stderr)
            return 1
        for backend in BACKENDS:
            try:
                exe, error = build(scratch / backend, env, backend, compiler, HERE / "root.pruv")
                if not exe:
                    raise RuntimeError(error)
                lanes.append((backend, exe, "port"))
                if args.only != "perf":
                    differences = compare(exe, "port", payload, expected, env)
                    print(f"rs/{backend}: {len(suite) - len(differences)}/{len(suite)}; differences {differences[:12]}", flush=True)
                    failed |= bool(differences)
            except (RuntimeError, OSError, subprocess.SubprocessError) as error:
                print(f"rs/{backend} run failed\n{error}", file=sys.stderr, flush=True)
                failed = True
        if args.only == "perf":
            performance(lanes, env, args.rounds)
        if args.only == "mutants":
            killed = 0
            baseline = next((exe for name, exe, _ in lanes if name == "rust"), None)
            if baseline is None or compare(baseline, "port", payload, expected, env):
                print(f"mutants: not run 0/{len(MUTANTS)} (rs/rust baseline failed)")
                return 1
            src = (HERE / "root.pruv").read_text(encoding="utf-8")
            for name, old, new in MUTANTS:
                assert old in src, name
                mutant = scratch / name
                mutant.mkdir()
                root = mutant / "root.pruv"
                root.write_text(src.replace(old, new, 1), encoding="utf-8")
                shutil.copyfile(HERE / "pruv.json", mutant / "pruv.json")
                exe, error = build(mutant / "bin", env, "rust", compiler, root)
                if not exe:
                    if not re.search(r"(postcondition|ensures|verify/)", error, re.I):
                        print(f"{name}: build failure\n{error}")
                        continue
                    print(f"{name}: killed by verification")
                    killed += 1
                    continue
                differences = compare(exe, "port", payload, expected, env)
                print(f"{name}: {'killed by case ' + str(differences[0]) if differences else 'survived'}")
                killed += bool(differences)
            print(f"mutants: {killed}/{len(MUTANTS)} killed")
            failed |= killed != len(MUTANTS)
    return int(failed)


if __name__ == "__main__":
    sys.exit(main())
