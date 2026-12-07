#!/usr/bin/env python3
"""Check the pinned Lair login-capture origin list, own-origin and rate window (login-capture.ts) and run proof mutants and perf smoke."""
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
CELLS = ("origins_in", "sync_key", "allowed_rate", "concrete")


def mutants(source):
    for name, old, new in (
        ("concrete_empty_ok", "  if len(origin) == 0 { return false; }\n  let bytes: ref [u8] = str_bytes(origin);", "  let bytes: ref [u8] = str_bytes(origin);"),
        ("concrete_null_ok", "if len(bytes) == 4 && same(bytes, \"null\") { return false; }", "if len(bytes) == 5 && same(bytes, \"null\") { return false; }"),
        ("concrete_ignores_reparse", "  return reparsed_same;\n}", "  return true;\n}"),
        ("concrete_inverted_reparse", "  return reparsed_same;\n}", "  return !reparsed_same;\n}"),
        ("own_origin_always", "if concrete(origin, reparsed_same) { return string_from(origin); }", "if len(origin) > 0 { return string_from(origin); }"),
        ("own_origin_never", "if concrete(origin, reparsed_same) { return string_from(origin); }", "if concrete(origin, reparsed_same) { return string_new(); }"),
        ("storable_http_only", "return prefix(bytes, \"http://\") || prefix(bytes, \"https://\");", "return prefix(bytes, \"http://\");"),
        ("storable_https_only", "return prefix(bytes, \"http://\") || prefix(bytes, \"https://\");", "return prefix(bytes, \"https://\");"),
        ("storable_any_scheme", "return prefix(bytes, \"http://\") || prefix(bytes, \"https://\");", "return len(bytes) > 0;"),
        ("storable_upper_scheme", "return prefix(bytes, \"http://\") || prefix(bytes, \"https://\");", "return prefix(bytes, \"HTTP://\") || prefix(bytes, \"https://\");"),
        ("origins_keeps_duplicates", "str_cmp(vec_get::<String>(list, i), vec_get::<String>(out, round - 1)) > 0", "str_cmp(vec_get::<String>(list, i), vec_get::<String>(out, round - 1)) >= 0"),
        ("origins_descending", "str_cmp(vec_get::<String>(list, i), vec_get::<String>(list, best)) < 0", "str_cmp(vec_get::<String>(list, i), vec_get::<String>(list, best)) > 0"),
        ("origins_unfiltered", "ok = vec_push::<bool>(move ok, storable(vec_get::<String>(list, k)));", "ok = vec_push::<bool>(move ok, true);"),
        ("origins_mark_inverted", "if vec_get::<bool>(ok, i) {", "if !vec_get::<bool>(ok, i) {"),
        ("origins_first_wins", "if !found || str_cmp(vec_get::<String>(list, i), vec_get::<String>(list, best)) < 0 {", "if !found {"),
        ("origins_after_first_loose", "if round == 0 || str_cmp(", "if round <= 1 || str_cmp("),
        ("sync_leading_newline", "if i > 0 { out = newline(move out); }", "out = newline(move out);"),
        ("sync_no_separator", "if i > 0 { out = newline(move out); }", ""),
        ("sync_comma", "o = string_push_char(move o, 10);", "o = string_push_char(move o, 44);"),
        ("rate_window_exclusive", "now - at >= 1000", "now - at > 1000"),
        ("rate_window_short", "now - at >= 1000", "now - at >= 999"),
        ("rate_limit_strict", "allowed: count2 <= 5", "allowed: count2 < 5"),
        ("rate_limit_loose", "allowed: count2 <= 5", "allowed: count2 <= 6"),
        ("rate_reset_count_one", "count2 = 0;", "count2 = 1;"),
        ("rate_reset_keeps_at", "    at2 = now;\n", ""),
        ("rate_count_stuck", "count2 = count2 + 1;", "count2 = count2 + 0;"),
    ):
        yield name, old, new


def run(command, *, payload=None, check=True):
    result = subprocess.run(list(map(str, command)), cwd=HERE, input=payload,
                            text=True, capture_output=True, timeout=240)
    if check and result.returncode:
        raise RuntimeError(f"{command}\n{result.stdout}\n{result.stderr}")
    return result


ORIGINS = [
    "http://a.example", "https://a.example", "http://a.example:8080", "https://a.example:8443", "https://b.example",
    "https://[::1]:3000", "http://localhost", "http://127.0.0.1:5173", "https://zeta.test", "https://alpha.test",
    "http://a.example:80", "https://a.example:443", "HTTPS://A.EXAMPLE", "https://a.example/", "https://a.example/x",
    "https://user@a.example", "https://a.example?q=1", "https://a.example#h", "ftp://a.example", "ws://a.example",
    "wss://a.example", "file://", "file:///tmp/x", "about:blank", "about:srcdoc", "chrome://settings", "blob:https://a.example/1",
    "data:text/html,x", "null", "NULL", "nul", "", " ", "https://", "http:/a.example", "https:a.example", "javascript:0",
    "https://\u00e9.example", "https://xn--9ca.example", "https://a b.example", "http://0x7f.1", "http://1.2.3.4:65535",
    "http://a.example:65536", "https://A.example", "https://a.example:0", "http://a-b.example", "http://a.example.",
]


def random_origin(rng):
    scheme = rng.choice(("http", "https", "https", "ftp"))
    host = rng.choice(("a", "b", "alpha", "zeta", "m1", "m10", "m2", "Z", "ab", "a-b", "x.y", "localhost", "[::1]", "1.2.3.4"))
    port = rng.choice(("", "", "", ":80", ":443", ":3000", ":3001", ":65535", ":9"))
    suffix = rng.choice(("", "", "", "", "/", "/p"))
    return f"{scheme}://{host}.example{port}{suffix}" if host[0] != "[" and host[0] != "1" else f"{scheme}://{host}{port}{suffix}"


def generate():
    rng = Random(5503117)
    cases = []
    for text in ORIGINS:
        cases.append({"op": "C", "args": {"text": text}})
        cases.append({"op": "W", "args": {"text": text}})
        cases.append({"op": "O", "args": {"texts": [text]}})
    for a in ORIGINS:
        for b in ORIGINS[:30]:
            cases.append({"op": "O", "args": {"texts": [a, b]}})
    for text in ("", "null", "NULL", "nul", "x", "https://a.example", "http://a.example/p", "ftp://a.example"):
        for force in (0, 1):
            cases.append({"op": "C", "args": {"text": text, "force": force}})
            cases.append({"op": "W", "args": {"text": text, "force": force}})
    cases.append({"op": "O", "args": {"texts": []}})
    cases.append({"op": "S", "args": {"texts": []}})
    for text in ORIGINS:
        cases.append({"op": "S", "args": {"texts": [text, "https://m.example", text]}})
    for _ in range(1500):
        n = rng.choice((0, 1, 2, 3, 5, 8, 16, 33, 64))
        pool = [rng.choice(ORIGINS) if rng.random() < 0.6 else random_origin(rng) for _ in range(rng.randrange(1, 7))]
        texts = [rng.choice(pool) for _ in range(n)]
        cases.append({"op": rng.choice("OS"), "args": {"texts": texts}})
    # rate window: around the 1000 ms edge, counts around the limit, a clock that moved back, large times
    for at in (0, 1, 999, 1000, 5000, 2**32, 2**53 - 5000):
        for delta in (-2000, -1, 0, 1, 998, 999, 1000, 1001, 2000):
            now = at + delta
            if now < 0:
                continue
            for count in (0, 1, 4, 5, 6, 100, 2**32 - 2):
                cases.append({"op": "R", "args": {"at": at, "count": count, "now": now}})
    for _ in range(2000):
        at = rng.randrange(0, 10**13)
        cases.append({"op": "R", "args": {"at": at, "count": rng.randrange(0, 9), "now": max(0, at + rng.choice((-5, 0, 500, 999, 1000, 1500)))}})
    return cases


def token(text):
    return "s" + text


def oracle(scratch, lair_copy):
    cases = generate()
    path = scratch / "cases.json"
    path.write_text(json.dumps(cases, allow_nan=False), encoding="utf-8")
    judged = [json.loads(line) for line in run(["node", HERE / "judge.mjs", PIN, lair_copy, path]).stdout.splitlines()]
    if len(judged) != len(cases):
        raise RuntimeError(f"Judge returned {len(judged)} results for {len(cases)} cases")
    expected, lines = [], []
    for case, item in zip(cases, judged):
        op, args = case["op"], case["args"]
        out = item["out"]
        expected.append(str(out).replace("\n", "\\n") if op == "S" else str(out))
        flag = lambda value: int(bool(value))
        if op in ("C", "W"):
            fields = [token(args["text"]), flag(item["same"])]
        elif op in ("O", "S"):
            fields = [len(args["texts"])]
            for text, same in zip(args["texts"], item["same"]):
                fields += [token(text), flag(same)]
        else:
            fields = [args["at"], args["count"], args["now"]]
        line = "\t".join(map(str, [op, *fields]))
        lines.append(line)
        case["line"] = line
    return cases, expected, "\n".join(lines) + "\n"


def diagnostics(error):
    for line in error.splitlines():
        try:
            item = json.loads(line)
        except ValueError:
            continue
        if isinstance(item, dict):
            yield item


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

    def compile_pruv(path):
        command = [compiler, path, "--manifest", path.with_name("pruv.json"), "--backend", backend]
        if backend == "llvm":
            command.extend(["--emit", "ll", "-o", ir, "--rust-bindings", binding])
        else:
            command.extend(["--emit", "rs", "-o", binding])
        return run(command, check=False)

    geometry = True
    result = compile_pruv(root)
    if result.returncode:
        return None, geometry, result.stdout + result.stderr

    extra = []
    if backend == "llvm":
        plan = llvm_lto.plan(rustc, clang)
        print("rs/llvm link: " + (f"ThinLTO ({plan['clang']})" if "clang" in plan
                                 else f"objects ({plan['reason']})"), flush=True)
        extra = llvm_lto.bench_link_args(clang, ir, REPO / "pruvc/runtime.c", rustc=rustc)
    main = folder / "main.rs"
    main.write_text((HERE / "harness.rs").read_text(encoding="utf-8")
                    .replace("@SOL@", str(binding))
                    .replace("@HAND@", str(HERE / "hand/loginorigin.rs")), encoding="utf-8")
    executable = folder / "runner"
    cfg = ["--cfg", "pruv_llvm"] if backend == "llvm" else []
    run([rustc, "--edition=2021", "-O", *cfg, main, "-o", executable, *extra])
    return executable, geometry, ""


def compare(executable, geometry, data, *, mutant=False):
    cases, expected, payload = data
    actual = run([executable, "cases"], payload=payload).stdout.splitlines()
    if len(actual) != len(cases):
        raise RuntimeError(f"Runner returned {len(actual)} results for {len(cases)} cases")
    differences = []
    for case, want, line in zip(cases, expected, actual):
        hand, pruv = line.split("\t")
        if not mutant and hand != want:
            differences.append(("hand", case["line"], want, hand))
        if pruv != want:
            differences.append(("pruv", case["line"], want, pruv))
    return differences


def cases_mode(scratch, data):
    cases, expected, _ = data
    counts = Counter(case['op'] for case in cases)
    failed = False
    for backend in ("rust", "llvm"):
        executable, geometry, error = build(backend, scratch / backend)
        if error:
            raise RuntimeError(error)
        diff = compare(executable, geometry, data)
        print(f"rs/{backend}: {len(cases)} hand, {len(cases)} port, 0 hand-only, {len(diff)} unexplained differences", flush=True)
        for item in diff[:8]:
            print(item, flush=True)
        failed |= bool(diff)
    print("Cases by op (C concrete, W own_origin, O origins_in, S sync key, R rate):", dict(sorted(counts.items())))
    print("Non-empty O/S results:", sum(1 for c, e in zip(cases, expected) if c["op"] in "OS" and e), "of", sum(counts[o] for o in "OS"))
    return failed


def mutants_mode(scratch, data):
    source = (HERE / "root.pruv").read_text(encoding="utf-8")
    killed = total = 0
    for name, old, new in mutants(source):
        total += 1
        if source.count(old) != 1:
            raise RuntimeError(f"Stale mutant {name}")
        executable, geometry, error = build("rust", scratch / name, source.replace(old, new, 1))
        if any(d.get("stage") == "verify" and d.get("code") == "ensures" for d in diagnostics(error)):
            status = "killed by postcondition"
            killed += 1
        elif error:
            status = f"build failure (uncounted): {error}"
        else:
            diff = compare(executable, geometry, data, mutant=True)
            status = f"killed by {len(diff)} cases" if diff else "SURVIVED"
            killed += bool(diff)
        print(f"{name}: {status}", flush=True)
    print(f"Mutants killed: {killed}/{total}")
    return killed != total


def ratio(hand, pruv):
    return f"{pruv / hand:.6f}x" if hand else "1.000000x" if not pruv else "inf"


def smoke_sample(executable, cell, lane, rounds):
    command = [executable, "perf", cell, lane, rounds]
    if RSS:
        command = ["/usr/bin/time", "-v", *command]
    result = run(command)
    if RSS:
        rss = [l.split()[-1] for l in result.stderr.splitlines() if "Maximum resident" in l]
        print(f"{cell} {lane}: max RSS {rss[0]} KB", flush=True)
    return tuple(map(int, result.stdout.split()))


def perf_mode(scratch, rounds, selected_backend, selected_cell, selected_lane):
    print(f"Perf smoke: {rounds} rounds, 100k calls/round (origins_in, sync_key) or 1M (allowed_rate, concrete); Pruv/hand; ns and Rust allocation count")
    for backend in (selected_backend,) if selected_backend else ("rust", "llvm"):
        executable, geometry, error = build(backend, scratch / backend)
        if error:
            raise RuntimeError(error)
        for cell in (selected_cell,) if selected_cell else CELLS:
            if selected_lane:
                ns, allocs, checksum = smoke_sample(executable, cell, selected_lane, rounds)
                print(f"rs/{backend} {cell} {selected_lane}: {ns} ns/{allocs} allocs; checksum={checksum}")
                continue
            h_ns, h_alloc, h_check = smoke_sample(executable, cell, "hand", rounds)
            p_ns, p_alloc, p_check = smoke_sample(executable, cell, "pruv", rounds)
            if h_check != p_check:
                raise RuntimeError(f"Smoke checksum mismatch: {backend}/{cell}: {h_check} != {p_check}")
            print(f"rs/{backend} {cell}: time={ratio(h_ns, p_ns)} ({h_ns}/{p_ns} ns hand/Pruv), "
                  f"memory={ratio(h_alloc, p_alloc)} ({h_alloc}/{p_alloc} allocs hand/Pruv)", flush=True)


RSS = False


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("mode", choices=("cases", "mutants", "perf"))
    parser.add_argument("--lair-copy", type=lambda value: Path(value).resolve(), default=HERE / "_lair")
    parser.add_argument("--rounds", type=int, default=7)
    parser.add_argument("--backend", choices=("rust", "llvm"))
    parser.add_argument("--cell", choices=CELLS)
    parser.add_argument("--lane", choices=("hand", "pruv"))
    parser.add_argument("--rss", action="store_true", help="measure the harness with GNU /usr/bin/time -v")
    args = parser.parse_args()
    global RSS
    RSS = args.rss
    if args.mode != "perf" and any((args.backend, args.cell, args.lane, args.rss)):
        parser.error("--backend, --cell and --lane select perf runs")
    if args.lane and not (args.backend and args.cell):
        parser.error("--lane requires --backend and --cell")
    if args.rounds < 1:
        parser.error("--rounds must be positive")
    with tempfile.TemporaryDirectory(prefix=".loginorigin-", dir=HERE) as temp:
        scratch = Path(temp)
        os.environ["TMPDIR"] = temp
        os.environ["LC_ALL"] = "C"
        tempfile.tempdir = temp
        if args.mode == "perf":
            return perf_mode(scratch, args.rounds, args.backend, args.cell, args.lane)
        data = oracle(scratch, args.lair_copy)
        return cases_mode(scratch, data) if args.mode == "cases" else mutants_mode(scratch, data)


if __name__ == "__main__":
    sys.exit(main())
