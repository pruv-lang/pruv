#!/usr/bin/env python3
"""Run the pinned theme-target benchmark."""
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
from statistics import median

sys.dont_write_bytecode = True
HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
sys.path.insert(0, str(REPO / "tests"))
import llvm_lto

CELLS = ("key", "has", "receive", "ids", "gone", "sets")
KINDS = ("set", "session")
IDS = ("", "a", "A", "a:b", "set:", "한글", "🎨", "é", "e\u0301", "a\x00b", "\n\t", " ")

MUTANTS = (
    ("key_wrong_set", 'string_from("set:")', 'string_from("set")'),
    ("key_wrong_session", 'string_from("session:")', 'string_from("Session:")'),
    ("key_drops_id", "string_push_str(move out, id)", "string_push_str(move out, \"\" )"),
    ("has_none", "None => { return false; }", "None => { return has_image; }"),
    ("has_empty", "len(value) > 0 && has_image", "has_image"),
    ("has_ignores_image", "len(value) > 0 && has_image", "len(value) > 0"),
    ("receive_rejects_equal", "revision < kept", "revision <= kept"),
    ("receive_accepts_old", "revision < kept", "revision > kept"),
    ("receive_ignores_host", "item.has_image && string_eq(item.host, host)", "item.has_image"),
    ("receive_ignores_image", "item.has_image && string_eq(item.host, host)", "string_eq(item.host, host)"),
    ("receive_accepts_empty_host", "if len(host) == 0 { return Received::Keep(move out); }", ""),
    ("receive_first_wins", "move out, index", "move out, i64(i)"),
    ("receive_last_position", "if set_insert::<String>(inout seen, move key)", "if index == i64(i)"),
    ("ids_swaps_kind", 'prefix_len(key, "set:") } else { prefix_len(key, "session:")', 'prefix_len(key, "session:") } else { prefix_len(key, "set:")'),
    ("ids_keeps_prefix", "subview(key, cut, len(key))", "subview(key, 0, len(key))"),
    ("ids_drops_exact_prefix", "0 < cut && cut <= len(key)", "0 < cut && cut < len(key)"),
    ("ids_ignores_last_prefix_byte", "if k[i] != b[i]", "if i64(i) + 1 < len(b) && k[i] != b[i]"),
    ("gone_ignores_live", "present = insert_ids(move present, live, 0);", ""),
    ("sets_ignores_confirmed", "present = insert_ids(move present, confirmed, 0);", ""),
    ("sets_ignores_listed", "present = insert_ids(move present, listed, start);", ""),
    ("sets_ignores_empty_confirmation", "if len(confirmed) == 0 { return vec_new::<String>(); }", ""),
)


def run(command, **kwargs):
    result = subprocess.run(list(map(str, command)), cwd=HERE, capture_output=True,
                            text=True, encoding="utf-8", timeout=180, **kwargs)
    if result.returncode:
        raise RuntimeError(f"{command} (exit {result.returncode})\n{result.stdout}{result.stderr}")
    return result


def sample(op, n):
    ids = [f"id:{i}" for i in range(n)]
    if op == "key":
        return [op, "session", "한:🎨"]
    if op == "has":
        return [op, "한:🎨", True]
    if op == "receive":
        return [op, 1, 1, "local", [["local", KINDS[i % 2], f"id:{i // 4}", i % 11 != 0] for i in range(n)]]
    if op == "ids":
        return [op, "set", [f"{KINDS[i % 2]}:{id}" for i, id in enumerate(ids)]]
    live = [f"id:{i}" for i in range(n // 2, n + n // 2)]
    if op == "gone":
        return [op, ids, live]
    return [op, ids, live, [f"id:{i}" for i in range(n // 4, n + n // 4)]]


def generate():
    rng = Random(32487)
    items = [["local", "set", "a", True], ["local", "session", "a", True],
             ["local", "set", "a", True], ["remote", "set", "a", True],
             ["local", "set", "a", False], ["", "set", "a", True]]
    yield from (["key", kind, id] for kind in KINDS for id in IDS)
    yield from (["has", id, image] for id in (None, *IDS) for image in (False, True))
    for host in (None, "", "local", "remote", "LOCAL", "missing"):
        for rev, kept in ((-2, -1), (-1, -1), (0, -1), (2**53 - 2, 2**53 - 1)):
            yield ["receive", rev, kept, host, items]
    yield ["ids", "set", ["set:", "setx", "set:한", "set:한", "session:a", "Set:bad", "set", "セット:x"]]
    yield ["ids", "session", ["session:", "session:🎨", "session🎨", "sessionsx", "set:session:"]]
    yield ["gone", ["", "a", "a", "b", "c"], ["b", "b"]]
    yield ["sets", ["", "a", "a", "b", "c"], ["b"], ["a"]]
    yield ["sets", ["orphan"], [], ["listed"]]
    for op in CELLS[2:]:
        for n in (0, 1, 2, 63, 1999, 2000):
            yield sample(op, n)
    for _ in range(660):
        value = lambda: rng.choice(IDS)
        values = lambda: [value() for _ in range(rng.randrange(25))]
        host = rng.choice(("local", "remote", "", None))
        kept = rng.randrange(-1, 20)
        yield ["key", rng.choice(KINDS), value()]
        yield ["has", rng.choice((None, value())), rng.choice((True, False))]
        yield ["receive", kept + rng.choice((-1, 0, 1)), kept, host,
               [[rng.choice(("local", "remote", "")), rng.choice(KINDS), value(), rng.random() < .75]
                for _ in range(rng.randrange(35))]]
        yield ["ids", rng.choice(KINDS),
               [rng.choice(("set:", "session:", "setx", "", "Session:")) + id for id in values()]]
        yield ["gone", values(), values()]
        yield ["sets", values(), values(), values()]


def token(value):
    return "-" if value is None else "s" + value.encode().hex()


def packet(case):
    op, *args = case
    def strings(values):
        return [len(values), *(token(s) for s in values)]

    if op == "key":
        kind, id = args
        fields = [kind, token(id)]
    elif op == "has":
        id, image = args
        fields = [token(id), int(image)]
    elif op == "receive":
        rev, kept, host, items = args
        fields = [rev, kept, token(host), len(items)]
        for item_host, kind, id, image in items:
            fields.extend((token(item_host), kind, token(id), int(image)))
    elif op == "ids":
        fields = [args[0], *strings(args[1])]
    else:
        fields = [field for values in args for field in strings(values)]
    return " ".join(map(str, [op, *fields]))


def expected_packet(op, value):
    if op == "key":
        return token(value)
    if op == "has":
        return str(int(value))
    if op == "receive":
        return "-" if value is None else ",".join(map(str, value))
    return ",".join(map(token, value))


def oracle(scratch, copy):
    cases = list(generate())
    path = scratch / "cases.json"
    path.write_text(json.dumps(cases), encoding="utf-8")
    result = run(["node", HERE / "judge.mjs", HERE / "lair-lines.json", copy, path])
    outputs = [json.loads(line) for line in result.stdout.splitlines()]
    assert len(cases) == len(outputs)
    expected = [expected_packet(case[0], value) for case, value in zip(cases, outputs)]
    return cases, expected, "\n".join(map(packet, cases)) + "\n"


def build(backend, folder, mutant=None):
    folder.mkdir()
    root = HERE / "root.pruv"
    if mutant is not None:
        root = folder / "root.pruv"
        root.write_text(mutant, encoding="utf-8")
        shutil.copyfile(HERE / "pruv.json", folder / "pruv.json")
    compiler = os.environ.get("PRUVC_RS") or REPO / "pruvc-rs/target/release/pruvc"
    rustc = os.environ.get("RUSTC") or shutil.which("rustc") or Path.home() / ".cargo/bin/rustc"
    clang = os.environ.get("CLANG", "clang")
    binding = folder / "solution.rs"
    ir = folder / "solution.ll"
    args = ["--emit", "rs", "-o", binding]
    if backend == "llvm":
        args = ["--emit", "ll", "-o", ir, "--rust-bindings", binding]
    run([compiler, root, "--manifest", root.with_name("pruv.json"), "--backend", backend, *args])
    extra = []
    if backend == "llvm":
        extra = ["--cfg", "pruv_llvm", *llvm_lto.bench_link_args(clang, ir, REPO / "pruvc/runtime.c", rustc=rustc)]
    main = folder / "main.rs"
    source = (HERE / "harness.rs").read_text(encoding="utf-8")
    for marker, path in (("@HAND@", HERE / "hand/themeprune.rs"), ("@SOL@", binding)):
        source = source.replace(marker, str(path).replace("\\", "\\\\").replace('"', '\\"'))
    main.write_text(source, encoding="utf-8")
    executable = folder / ("runner.exe" if os.name == "nt" else "runner")
    run([rustc, "--edition=2021", "-O", main, "-o", executable, *extra])
    return executable


def compare(executable, data):
    cases, expected, payload = data
    result = run([executable, "cases"], input=payload)
    hand, port = [], []
    assert len(cases) == len(result.stdout.splitlines())
    for case, want, row in zip(cases, expected, result.stdout.splitlines()):
        h, p = row.split("\t")
        if h != want:
            hand.append((case[0], want[:160], h[:160]))
        if p != want:
            port.append((case[0], want[:160], p[:160]))
    return hand, port


def cases_mode(scratch, data):
    print(dict(Counter(case[0] for case in data[0])), flush=True)
    failed = False
    for backend in ("rust", "llvm"):
        try:
            executable = build(backend, scratch / backend)
            hand, port = compare(executable, data)
            print(f"rs/{backend}: {len(data[0])} hand, {len(data[0])} port; differences hand={len(hand)} port={len(port)}", flush=True)
            for diff in (*hand[:3], *port[:3]):
                print(diff)
            failed |= bool(hand or port)
        except (RuntimeError, OSError, ValueError) as error:
            print(f"rs/{backend}: {error}", flush=True)
            failed = True
    return int(failed)


def mutants_mode(scratch, data):
    hand, port = compare(build("rust", scratch / "baseline"), data)
    if hand or port:
        raise RuntimeError("mutants require a matching baseline")
    source = (HERE / "root.pruv").read_text(encoding="utf-8")
    killed = 0
    for name, old, new in MUTANTS:
        if source.count(old) != 1:
            raise ValueError(f"stale mutant {name}")
        try:
            executable = build("rust", scratch / name, source.replace(old, new, 1))
            _, diff = compare(executable, data)
            status = f"killed by {len(diff)} cases" if diff else "SURVIVED"
            killed += bool(diff)
        except (RuntimeError, OSError, ValueError) as error:
            diagnostics = []
            for line in str(error).splitlines():
                try:
                    diagnostics.append(json.loads(line))
                except ValueError:
                    continue
            proof = next((d for d in diagnostics if isinstance(d, dict) and d.get("stage") == "verify"), None)
            killed += proof is not None
            status = f"killed by proof ({proof['code']})" if proof else f"uncounted failure: {error}"
        print(f"{name}: {status}", flush=True)
    print(f"Mutants killed: {killed}/{len(MUTANTS)}")
    return int(killed != len(MUTANTS))


def measure(exe, lane, payload, repetitions, rss):
    command = [exe, "perf", lane, repetitions]
    if rss:
        command = ["/usr/bin/time", "-v", *command]
    result = run(command, input=payload)
    ns, alloc = map(int, result.stdout.split())
    peak = 0
    if rss:
        peak = int(next(line.rsplit(":", 1)[1] for line in result.stderr.splitlines()
                        if "Maximum resident set size" in line))
    return ns, alloc, peak


def ratio(port, hand):
    return f"{port / hand:.3f}x" if hand else ("inf" if port else "1.000x")


def perf_mode(scratch, rounds, rss):
    for backend in ("rust", "llvm"):
        exe = build(backend, scratch / backend)
        for op in CELLS:
            sizes = (0, 1, 16, 128, 512, 2000) if op in CELLS[2:] else (1,)
            payload = "\n".join(packet(sample(op, n)) for n in sizes) + "\n"
            check = run([exe, "cases"], input=payload).stdout.splitlines()
            if len(check) != len(sizes) or any(h != p for h, p in (line.split("\t") for line in check)):
                raise RuntimeError(f"smoke mismatch: {backend}/{op}")
            repeats = 100 if op in CELLS[2:] else 100_000
            hand, port = [], []
            for _ in range(rounds):
                hand.append(measure(exe, "hand", payload, repeats, rss))
                port.append(measure(exe, "port", payload, repeats, rss))
            for label, h, p in zip(("ns", "allocations", "RSS KiB"), zip(*hand), zip(*port)):
                if label == "RSS KiB" and not rss:
                    continue
                print(f"rs/{backend} {op} {label}: {median(h):g} / {median(p):g} ({ratio(median(p), median(h))})")
    return 0


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("mode", choices=("cases", "mutants", "perf"))
    parser.add_argument("--lair-copy", type=Path, default=HERE / "_lair")
    parser.add_argument("--rounds", type=int, default=7)
    parser.add_argument("--rss", action="store_true", help="use GNU /usr/bin/time -v")
    args = parser.parse_args()
    if args.rounds < 1:
        parser.error("--rounds must be positive")
    with tempfile.TemporaryDirectory(prefix=".themeprune-", dir=HERE) as temp:
        scratch = Path(temp)
        os.environ.update(TMPDIR=temp, TEMP=temp, TMP=temp, LC_ALL="C")
        tempfile.tempdir = temp
        if args.mode == "perf":
            return perf_mode(scratch, args.rounds, args.rss)
        data = oracle(scratch, args.lair_copy.resolve())
        return (cases_mode if args.mode == "cases" else mutants_mode)(scratch, data)


if __name__ == "__main__":
    sys.exit(main())
