#!/usr/bin/env python3
"""주소창 후보 포트의 오라클 비교, 변이 검사, 성능 스모크."""
import argparse
from collections import Counter
import json
from pathlib import Path
from random import Random
import os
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

SOURCE = "src/renderer/browser-suggest.ts"


def run(args, *, payload=None, check=True):
    result = subprocess.run(list(map(str, args)), cwd=HERE, input=payload,
                            text=True, capture_output=True, timeout=240)
    if check and result.returncode:
        raise RuntimeError(f"{args[0]} ({result.returncode})\n{result.stdout}{result.stderr}")
    return result


def row(url, title="", **facts):
    return dict(url=url, title=title, **facts)


def suggest(typed, *, tabs=(), marks=(), history=(), local=(), fresh=True, available=True, **extras):
    if len(tabs) and any(t.get("shown") for t in tabs):
        assert sum(t.get("shown", False) for t in tabs) == 1
    return dict(op="S", typed=typed, tabs=[dict(t, id=i) for i, t in enumerate(tabs)],
                marks=list(marks), history=list(history), local=list(local),
                fresh=fresh, available=available, **extras)


def generate(random_count):
    cases = [
        dict(op="C", text=text, typed=typed) for text, typed in [
            ("", ""), ("", "x"), ("AB", "ab"), ("A", "a"), ("Z", "z"), ("@", "a"),
            ("[", "z"), ("a", "a"), ("xxX", "x"), ("xaBC", "abc"), ("xa", "xx"),
            ("AbabaBAB", "ababab"), ("a", "aa"), ("\t\x00A\n", "\x00a"), ("éABC", "éa"),
        ]
    ]
    for text, typed in (("É", "é"), ("ΟΣ", "ος"), ("İ", "i\u0307"), ("K", "k")):
        cases.append(dict(op="C", text=text, typed=typed, kd=True))
    cases += [
        dict(op="G", typed="", local=[[], ["X", "X", ""], ["X", "x", ""]]),
        dict(op="G", typed="x", local=[["X", "XA", "xA", "y"], [], ["XA", "xB"]]),
        dict(op="G", typed="", local=[["a"], ["b"], ["c", "a", "b"]]),
        dict(op="G", typed="é", local=[["https://É.A"], [], []], kd=True),
        suggest("k", marks=[row("same", "K")], kd=True),
        suggest("", tabs=[row("x")], marks=[row("x")] * 5 + [row("z")], history=[row("h")]),
        suggest("x", tabs=[row("x", shown=True), row("", "X"), row("about:blank", "X"),
                           row("ABOUT:BLANK", "X"), row("y", "X"), row("X"), row("X")],
                marks=[row("y", "X"), row("z"), row("z", "X"), row("X")], history=[row("X"), row("h"), row("h")]),
        suggest("x", marks=[row("x")], history=[row("h")], fresh=False, available=False),
        suggest("x", local=[[f"x{i}" for i in range(6)], ["x5", "x6"], ["x7"]]),
        suggest("x", local=[["X", "x0", "x0", "x1"], ["x0", "x2"]]),
        suggest("x", history=[row(str(i)) for i in range(7)]),
        suggest("x", tabs=[row(f"x{i}") for i in range(7)],
                marks=[row(f"x{i}") for i in range(4, 12)], history=[row(f"h{i}") for i in range(7)]),
        suggest("", local=[[str(i) for i in range(j, j + 6)] for j in (0, 10, 20)]),
        suggest("x", marks=[row("x0"), row("x0"), row("x1")], local=[["x0", "x1", "x2"]]),
        suggest("x", local=[[], [], []]),
        suggest(""),
    ]
    cases.extend(smoke().values())
    rng = Random(324)
    pool = ["", "about:blank", "http://X", "http://x", "x", "X", "xy", "http://localhost:3000", "Y", "é", "한글"]
    for i in range(random_count):
        typed = rng.choice(["", "x", "http", "3000", "blank", "y", "é", "한글", "absent"])
        if i % 3 == 0:
            text = "".join(rng.choices(pool, k=rng.randrange(5)))
            cases.append(dict(op="C", text=text, typed=typed))
            continue
        local = [rng.choices(pool, k=rng.randrange(14)) for _ in range(3)]
        if i % 3 == 1:
            cases.append(dict(op="G", typed=typed, local=local))
            continue
        urls = pool + [f"x{n}" for n in range(30)]
        tabs = [row(rng.choice(urls), rng.choice(pool), shown=(j == 2 and i % 2 == 0))
                for j in range(rng.randrange(26))]
        marks = [row(rng.choice(urls), rng.choice(pool)) for _ in range(rng.randrange(26))]
        history = [row(rng.choice(urls)) for _ in range(rng.randrange(18))]
        cases.append(suggest(typed, tabs=tabs, marks=marks, history=history, local=local,
                             fresh=rng.random() < .8, available=rng.random() < .8))
    return cases


def packet(c):
    def hexstr(value):
        return value.encode().hex()

    fields = [c["op"], hexstr(c["typed"])]
    if c["op"] == "C":
        fields += [hexstr(c["text"])]
    else:
        if c["op"] == "S":
            for name, enabled in [("tabs", True), ("marks", c["available"]), ("history", c["fresh"])]:
                rows = c[name] if enabled else []
                fields.append(len(rows))
                for item in rows:
                    if name == "tabs":
                        fields.append(int(item.get("shown", False)))
                    fields += [hexstr(item["title"]), hexstr(item["url"])]
        fields.append(len(c["local"]))
        for group in c["local"]:
            fields.extend([len(group), *map(hexstr, group)])
    return "\t".join(map(str, fields)) + "\n"


def encoded(op, value):
    if op == "C":
        return str(int(value))
    if op == "G":
        return ";".join(f"{kind}:" + ",".join(url.encode().hex() for url in urls) for kind, urls in value)
    return ",".join(f"{kind}:{index}" for kind, index in value)


def judge(scratch, source, cases):
    path = scratch / "cases.json"
    path.write_text(json.dumps(cases), encoding="utf-8")
    scored = [json.loads(line) for line in run(["node", HERE / "judge.mjs", HERE / "lair-lines.json", source, path]).stdout.splitlines()]
    if len(scored) != len(cases):
        raise RuntimeError(f"judge: {len(scored)} rows for {len(cases)} cases")
    print(f"cases={len(cases)} by entry={dict(Counter(c['op'] for c in cases))} KD={sum(r['kd'] for r in scored)}", flush=True)
    return [encoded(c["op"], r["expected"]) for c, r in zip(cases, scored)], "".join(map(packet, cases))


def build(backend, folder, mutant=None):
    folder.mkdir()
    root = HERE / "root.pruv"
    if mutant is not None:
        root = folder / "root.pruv"
        root.write_text(mutant, encoding="utf-8")
        shutil.copyfile(HERE / "pruv.json", root.with_name("pruv.json"))
    local_compiler = HERE / ".build/target/release/pruvc"
    compiler = os.environ.get("PRUVC_RS", local_compiler if local_compiler.exists()
                              else REPO / "pruvc-rs/target/release/pruvc")
    rustc = os.environ.get("RUSTC", shutil.which("rustc") or Path.home() / ".cargo/bin/rustc")
    clang = os.environ.get("CLANG", "clang")
    binding, ir = folder / "solution.rs", folder / "solution.ll"
    flags = ["--emit", "rs", "-o", binding] if backend == "rust" else [
        "--emit", "ll", "-o", ir, "--rust-bindings", binding]
    if not Path(compiler).is_file() and not shutil.which(compiler):
        raise RuntimeError(f"Pruv compiler missing: {compiler}")
    result = run([compiler, root, "--manifest", root.with_name("pruv.json"),
                  "--backend", backend, *flags], check=False)
    if result.returncode:
        return None, result.stdout + result.stderr
    extra = llvm_lto.bench_link_args(clang, ir, REPO / "pruvc/runtime.c", rustc=rustc) if backend == "llvm" else []
    main = folder / "main.rs"
    main.write_text((HERE / "harness.rs").read_text(encoding="utf-8")
                    .replace("@SOL@", str(binding))
                    .replace("@HAND@", str(HERE / "hand/addrsuggest.rs")), encoding="utf-8")
    binary = folder / "runner"
    cfg = ["--cfg", "pruv_llvm"] if backend == "llvm" else []
    run([rustc, "--edition=2021", "-O", *cfg, main, "-o", binary, *extra])
    return binary, ""


def compare(binary, data, *, mutant=False):
    expected, payload = data
    actual = run([binary, "cases"], payload=payload).stdout.splitlines()
    if len(actual) != len(expected):
        raise RuntimeError(f"runner: {len(actual)} rows for {len(expected)} cases")
    differences = []
    for i, (want, line) in enumerate(zip(expected, actual)):
        hand, pruv = line.split("\t")
        for lane, found in [("hand", hand), ("port", pruv)]:
            if found != want and (lane == "port" or not mutant):
                differences.append((i, lane, want, found))
    return differences


MUTANTS = [
    ("fold_never", "if 65 <= byte && byte <= 90", "if false"),
    ("fold_a_missing", "if 65 <= byte", "if 65 < byte"),
    ("fold_z_missing", "&& byte <= 90 {", "&& byte < 90 {"),
    ("skip_last_start", "while start <= usize(len(bytes) - len(needle))", "while start < usize(len(bytes) - len(needle))"),
    ("skip_first_start", "let mut start: usize = 0;", "let mut start: usize = 1;"),
    ("candidate_all", "&& keep_local(url, typed) {\n        let added", "{\n        let added"),
    ("candidate_dedup_removed", "if added { urls =", "if true { urls ="),
    ("candidate_empty_groups", "if len(urls) > 0 {", "if len(urls) >= 0 {"),
    ("local_allow_exact", "(len(url) != len(typed) && contains_ci(url, typed))", "contains_ci(url, typed)"),
    ("tab_no_shown_check", "!tab.shown && ", ""),
    ("tab_empty_url", "&& len(tab.url) > 0 && !string_eq", "&& !string_eq"),
    ("tab_blank_url", ' && !string_eq(tab.url, "about:blank")', ""),
    ("tab_without_url_match", "contains_ci(tab.title, typed) || contains_ci(tab.url, typed)", "contains_ci(tab.title, typed)"),
    ("tab_when_empty", "while len(typed) > 0 && t", "while t"),
    ("tab_cap_four", "t < len(tabs) && len(out) < 5", "t < len(tabs) && len(out) < 4"),
    ("bookmark_cap_four", "len(out) - mark_start < 5", "len(out) - mark_start < 4"),
    ("bookmark_refill_recent", " && (len(typed) > 0 || m < 5)", ""),
    ("bookmark_without_title_match", "contains_ci(mark.title, typed) || contains_ci(mark.url, typed)", "contains_ci(mark.url, typed)"),
    ("history_when_empty", "while len(typed) > 0 && h", "while h"),
    ("history_cap_four", "len(out) - history_start < 5", "len(out) - history_start < 4"),
    ("total_eleven_history", "len(out) - history_start < 5 && len(out) < 12", "len(out) - history_start < 5 && len(out) < 11"),
    ("total_eleven_local", "if len(out) >= 12 || offset", "if len(out) >= 11 || offset"),
    ("local_cap_four", "if first_local && len(out) - start < 5", "if first_local && len(out) - start < 4"),
    ("local_claim_after_cap", "if keep_local(url, typed) {\n        let first_local", "if keep_local(url, typed) && len(out) - start < 5 {\n        let first_local"),
    ("local_reset_source", "source: u32(offset + i)", "source: u32(i)"),
]


def mutants(scratch, data):
    source = (HERE / "root.pruv").read_text(encoding="utf-8")
    killed = 0
    for name, old, new in MUTANTS:
        if source.count(old) != 1:
            raise RuntimeError(f"stale mutant: {name}")
        binary, error = build("rust", scratch / name, source.replace(old, new, 1))
        if error:
            diagnostics = []
            for line in error.splitlines():
                try:
                    diagnostics.append(json.loads(line))
                except ValueError:
                    pass
            proof = any(isinstance(d, dict) and d.get("stage") == "verify" for d in diagnostics)
            status = "killed by proof" if proof else f"uncounted build failure: {error}"
            killed += proof
        else:
            diff = compare(binary, data, mutant=True)
            killed += bool(diff)
            status = f"killed by {len(diff)} cases" if diff else "SURVIVED"
        print(f"{name}: {status}", flush=True)
    print(f"Mutants killed: {killed}/{len(MUTANTS)}")
    return killed != len(MUTANTS)


def smoke():
    local = [[f"http://localhost:{3000 + i % 42}/{j}" for i in range(80)] for j in range(3)]
    return {
        "contains_ci": dict(op="C", typed="needle/final", text="http://localhost:3000/" + "NOISE/" * 16 + "NEEDLE/FINAL"),
        "candidate_groups": dict(op="G", typed="localhost", local=local),
        "suggest_groups": suggest("localhost", tabs=[row(f"miss{i}") for i in range(199)] + [row("one", "LOCALHOST")],
                                  marks=[row(f"miss{i}") for i in range(1999)] + [row("two", "LOCALHOST")],
                                  history=[row(f"history{i % 3}") for i in range(500)], local=local),
    }


def perf(binary, args, cell, fixture):
    samples = {"hand": [], "pruv": []}
    for n in range(args.rounds):
        for lane in (("hand", "pruv") if n % 2 == 0 else ("pruv", "hand")):
            cmd = [binary, "perf", lane, "2000"]
            result = run(["/usr/bin/time", "-v", *cmd] if args.rss else cmd, payload=packet(fixture))
            timing, alloc, check = map(int, result.stdout.split())
            rss = next(int(line.rsplit(":", 1)[1]) for line in result.stderr.splitlines()
                       if "Maximum resident set size" in line) if args.rss else None
            samples[lane].append((timing, alloc, check, rss))
    if len({s[2] for lane in samples.values() for s in lane}) != 1:
        raise RuntimeError(f"smoke checksum mismatch: {cell}")
    stats = [(label, index, aggregate) for label, index, aggregate in [
        ("ns", 0, statistics.median), ("alloc", 1, statistics.median), ("max RSS KiB", 3, max)
    ] if index != 3 or args.rss]
    for label, index, aggregate in stats:
        hand, port = [aggregate(s[index] for s in samples[lane]) for lane in ("hand", "pruv")]
        ratio = port / hand if hand else (float("inf") if port else 1)
        print(f"  {cell} {label}: {hand:g}/{port:g} hand/port ({ratio:.3f}x)")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("mode", choices=["cases", "mutants", "perf"])
    parser.add_argument("--lair-copy", type=Path)
    parser.add_argument("--random", type=int, default=3600)
    parser.add_argument("--rounds", type=int, default=7)
    parser.add_argument("--rss", action="store_true")
    parser.add_argument("--backend", choices=["rust", "llvm"])
    parser.add_argument("--cell", choices=list(smoke()))
    args = parser.parse_args()
    if args.random < 0 or args.rounds < 1:
        parser.error("--random >= 0, --rounds >= 1")
    if args.mode != "perf" and (args.rss or args.cell):
        parser.error("--rss and --cell are perf options")
    source = args.lair_copy.resolve() if args.lair_copy else REPO / ".lair-delegation-notes/browser-suggest.ts"
    if source.is_dir():
        source /= SOURCE
    with tempfile.TemporaryDirectory(prefix=".addrsuggest-", dir=HERE) as temp:
        scratch = Path(temp)
        os.environ["TMPDIR"] = temp
        os.environ["LC_ALL"] = "C"
        if args.mode != "perf":
            data = judge(scratch, source, generate(args.random))
        if args.mode == "mutants":
            return mutants(scratch, data)
        failed = False
        for backend in [args.backend] if args.backend else ["rust", "llvm"]:
            try:
                binary, error = build(backend, scratch / backend)
                if error:
                    raise RuntimeError(error)
                if args.mode == "cases":
                    diff = compare(binary, data)
                    failed |= bool(diff)
                    print(f"rs/{backend}: {len(data[0])} hand, {len(data[0])} port, {len(diff)} unexplained differences")
                    for item in diff[:8]:
                        print(item)
                else:
                    print(f"rs/{backend}: {args.rounds} rounds, 2000 calls/round")
                    for cell, fixture in smoke().items():
                        if not args.cell or args.cell == cell:
                            perf(binary, args, cell, fixture)
            except (OSError, RuntimeError, subprocess.TimeoutExpired) as error:
                failed = True
                print(f"rs/{backend}: {error}", file=sys.stderr, flush=True)
        return failed


if __name__ == "__main__":
    sys.exit(main())
