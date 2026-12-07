"""Run the direct-delegation Node oracle, Pruv differentials, mutations and smoke cells."""
import argparse
from itertools import product
import json
import os
from pathlib import Path
import random
import shutil
import subprocess
import sys

sys.dont_write_bytecode = True
HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
WORK = HERE / "work"
COMMIT = "13c1c163"
SOURCE = "src/renderer/direct-delegation.ts"
PIN = HERE / "WORKER_SOURCE_direct-delegation_1-160.ts.txt"
RANGES = ((20, 20), (23, 23), (30, 55), (57, 68), (104, 104), (132, 137), (140, 144))
SPEC_EDITS = (
    ("account && account !== 'default'", "account !== undefined && account !== 'default'"),
    ("if (target.engine && !supports(target.engine)) { delete target.engine; delete target.model; delete target.effort; delete target.account; }",
     "if (target.engine !== undefined && !supports(target.engine)) { delete target.engine; delete target.model; delete target.effort; delete target.account; delete target.speed; }"),
)
MODES = ("research", "generate", "write", "check")
ROLES = ("research", "design", "implement", "verify", "review", "chores", "debate", "docs", "translate")
RESOLVED = ("target", "role", "mode-role", "auto", "setting")
STATES = ("checking", "ready", "missing", "unsupported-version", "login-required", "usage-limit", "unknown")
BITS = (False, True)
FIELDS = ("engine", "model", "effort", "account", "speed")
INSTALLS = [None] + [dict(action_update=a, waiting=w) for a, w in product(BITS, repeat=2)]

# (entry, size label, fixture count)
SMOKE_CELLS = (
    ("prefill_of", "M", 256),
    ("models_of", "S", 81),
    ("mode_changed", "tiny", 4),
    ("open_block", "tiny", 4),
    ("engine_ready", "tiny", 4),
    ("timeout_default", "tiny", 4),
)

MUTANTS = (
    ("requested_precedence",
     "timeout = prefer_timeout(timeout, d.timeout);",
     "timeout = prefer_timeout(d.timeout, timeout);"),
    ("command_mode_kept", "DelegMode::Command => { return None; }",
     "DelegMode::Command => { return Some(WorkerModeValue { value: WorkerMode::Research }); }"),
    ("empty_folder_dropped",
     "folder = copy_text(r.folder);",
     "folder = truthy(r.folder);"),
    ("from_run_missed", "timeout: item.timeout_minutes, from_run: true",
     "timeout: item.timeout_minutes, from_run: false"),
    ("default_model_kept", 'if !string_eq(id, "default") {\n      out =',
     'if true {\n      out ='),
    ("write_timeout", "if mode == WorkerMode::Write { return 30; }",
     "if mode == WorkerMode::Write { return 15; }"),
    ("install_busy_flipped", "return !(i.action_update && i.waiting);",
     "return i.action_update && i.waiting;"),
    ("supported_ignored", "if !supported {", "if true {"),
    ("blocked_order",
     "  if f.participant { return Some(OpenBlock::Participant); }\n  if !f.input_open { return Some(OpenBlock::InputClosed); }",
     "  if !f.input_open { return Some(OpenBlock::InputClosed); }\n  if f.participant { return Some(OpenBlock::Participant); }"),
)


def pin_lines(name, actual, expected, start):
    if len(actual) != len(expected):
        raise ValueError(f"{name}: line count {len(actual)} != {len(expected)}")
    for line, (a, b) in enumerate(zip(actual, expected), start):
        if a != b:
            raise ValueError(f"{name}:{line}: source line differs from the {COMMIT} pin")


def judge_source(copy):
    excerpt = (HERE / "lair.ts").read_text().splitlines()

    def verify(lines):
        offset = 0
        for lo, hi in RANGES:
            count = hi - lo + 1
            pin_lines(SOURCE, lines[lo-1:hi], excerpt[offset:offset+count], lo)
            offset += count
        if offset != len(excerpt):
            raise ValueError("lair.ts contains lines outside the pinned ranges")

    if PIN.exists():
        verify(PIN.read_text().splitlines())
    if copy:
        verify((copy / SOURCE).read_text().splitlines())
    elif os.environ.get("LAIR_REPO"):
        verify(subprocess.check_output(
            ["git", "-C", os.environ["LAIR_REPO"], "show", f"{COMMIT}:{SOURCE}"], text=True,
        ).splitlines())
    rules = "\n".join(excerpt) + "\n"
    for old, new in SPEC_EDITS:
        if rules.count(old) != 1:
            raise ValueError(f"spec edit is ambiguous: {old}")
        rules = rules.replace(old, new)
    pin_lines("spec.ts", (HERE / "spec.ts").read_text().splitlines(), rules.splitlines(), 1)
    labels = "src/renderer/engine-label.ts"
    if copy and (copy / labels).is_file():
        label_lines = (copy / labels).read_text().splitlines()[17:21]
        pin_lines(labels, label_lines, (HERE / "engine-label.ts").read_text().splitlines(), 18)
    elif not copy and os.environ.get("LAIR_REPO"):
        label_lines = subprocess.check_output(
            ["git", "-C", os.environ["LAIR_REPO"], "show", f"{COMMIT}:{labels}"], text=True,
        ).splitlines()[17:21]
        pin_lines(labels, label_lines, (HERE / "engine-label.ts").read_text().splitlines(), 18)


def stored(**values):
    return {"task": "작업", "mode": "research", "directory": "/repo", **values}


def prefills():
    runs = [
        stored(mode=m, resolved={"by": by} if by else None, engine=e, model="", effort="high",
               speed="", account={"id": ""}, directory=d, timeoutMinutes=t)
        for m, by, e, d, t in product(
            (*MODES, "command"), (*RESOLVED, None), (None, "", "codex"), ("", "/repo"), (None, 0))
    ]
    explicit = [
        stored(requested={}, engine="codex", timeoutMinutes=99, resolved={"by": "target"}),
        stored(direct={"task": "", "role": "verify", "folder": "", "timeoutMinutes": 0}),
        stored(requested={"mode": "check", "role": "review", "folder": "", "timeoutMinutes": 0, "target": {}},
               direct={"task": "", "mode": "write", "role": "design", "folder": "직접", "timeoutMinutes": 22,
                       "target": {"engine": "codex", "speed": "fast"}}),
        stored(requested={"role": "review"}, direct={"task": "보완", "mode": "generate", "folder": "", "timeoutMinutes": 0}),
    ]
    return [("prefill_of", item) for item in [*explicit, *runs]]


def model_case(account, rows, models):
    return ("models_of", account, [dict(id=i, models=m) for i, m in rows], models)


def boundaries():
    yield from prefills()
    yield from (("timeout_default", m) for m in MODES)
    yield from (
        ("open_block", dict(zip(("participant", "input_open", "has_chat", "temporary"), flags)))
        for flags in product(BITS, repeat=4))
    yield from (
        ("engine_ready", dict(worker=w, state=s, install=i)) for w, s, i in product(BITS, STATES, INSTALLS))
    yield from (
        ("mode_changed", {**({"engine": engine} if engine is not None else {}), "model": "", "effort": "high", "account": "a", "speed": "fast"}, s, t, m)
        for engine, s, t, m in product((None, "", "codex"), BITS, BITS, MODES))
    for account in (None, "", "default", "a", "missing"):
        for rows in ([], [("", ["빈 계정"]), ("default", ["base"]), ("a", ["m", "default", "m"])],
                     [("a", []), ("a", ["second"])], [("a", ["default"])]):
            yield model_case(account, rows, ["default", "engine", "", "engine"])
    yield model_case("7", [(str(i), ["default"] + ["한글"] * 63) for i in range(8)], [])
    yield model_case(None, [], [])


def random_cases(rng, count):
    texts = (None, "", "default", "a", "한글 🐈", "a b\t\n")
    timeouts = (None, 0, 1, 15, 30, 120)
    choose = rng.choice

    def target():
        return {key: value for key in FIELDS if (value := choose(texts)) is not None}

    def selection():
        return {key: value for key, value in {
            "mode": choose((*MODES, None)), "role": choose((*ROLES, None)),
            "folder": choose(texts), "timeoutMinutes": choose(timeouts),
            "target": target() if choose(BITS) else None,
        }.items() if value is not None}

    def models():
        return [choose(texts[1:]) for _ in range(rng.randrange(65))]

    for _ in range(count):
        item = stored(task=choose(texts[1:]), mode=choose((*MODES, "command")), directory=choose(texts[1:]),
                      resolved={"by": choose(RESOLVED)} if choose(BITS) else None,
                      account={"id": choose(texts[1:])} if choose(BITS) else None,
                      requested=selection() if choose(BITS) else None,
                      direct=dict(selection(), task=choose(texts[1:])) if choose(BITS) else None)
        item.update({key: value for key in ("engine", "model", "effort", "speed", "timeoutMinutes")
                     if (value := choose(timeouts if key == "timeoutMinutes" else texts)) is not None})
        yield ("prefill_of", item)
        yield model_case(choose(texts), [(choose(texts[1:]), models()) for _ in range(rng.randrange(9))], models())
        yield ("mode_changed", target(), choose(BITS), choose(BITS), choose(MODES))


def judged(cases):
    payload = "".join(json.dumps(c, ensure_ascii=False) + "\n" for c in cases)
    lines = subprocess.check_output(["node", HERE / "judge.mjs", HERE], input=payload, text=True).splitlines()
    if len(lines) != len(cases):
        raise RuntimeError(f"Node returned {len(lines)} rows for {len(cases)} cases")
    rows = [tuple(line.split("\t")) for line in lines]
    allowed = {"models_of", "mode_changed"}
    if any(raw != spec and case[0] not in allowed for case, (_, raw, spec) in zip(cases, rows)):
        raise RuntimeError("unexpected rule-copy difference")
    return rows


def command(args, **kwargs):
    return subprocess.run(args, check=True, text=True, capture_output=True, **kwargs).stdout


def harness_source(sol, llvm=False):
    glue = (HERE / ("glue_llvm.rs" if llvm else "glue_rust.rs")).read_text() if sol else ""
    return ((HERE / "harness.rs").read_text().replace("@HAND@", (HERE / "hand/delegprefill.rs").as_posix())
            .replace("@SOL@", str(sol or "unused.rs")).replace("@SOLGLUE@", glue))


def input_file(path, rows):
    path.write_text("".join(line + "\n" for line, _, _ in rows))
    return path


def compare(exe, payload, rows, lane=None):
    got = command([exe, "cases", payload]).splitlines()
    if len(got) != len(rows):
        raise RuntimeError(f"harness returned {len(got)} rows for {len(rows)} cases")
    mismatches = []
    for n, (actual, (inp, _, expected)) in enumerate(zip(got, rows)):
        hand, pruv = actual.split("\t")
        for name, value in (("hand", hand), ("pruv", pruv)):
            if (lane is None or name == lane) and value != expected:
                mismatches.append((n, name, inp, expected, value))
    return mismatches


def configure():
    import importlib.util
    sys.path.insert(0, str(REPO / "tests"))
    import llvm_lto
    spec = importlib.util.spec_from_file_location("super_common", HERE.parent / "supervisor/common.py")
    common = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(common)
    g, _ = common.configure(WORK)
    return g, llvm_lto


def build(g, llvm_lto, backend, tag, root=HERE / "root.pruv"):
    out = WORK / tag
    out.mkdir(exist_ok=True)
    sol = g.compile_pruv("rs", str(root), str(out), backend,
                         ["--manifest", str(root.with_name("pruv.json")), "--proof-cache", str(WORK / "proof"),
                          "--module-cache", str(WORK / "modules")])
    if sol["rc"]:
        return None, sol["errors"] or sol["stderr"]
    extra = []
    if sol["ll"]:
        extra = llvm_lto.bench_link_args(g.CLANG, sol["ll"], REPO / "pruvc/runtime.c", "gen")
    harness = out / "main.rs"
    harness.write_text(harness_source(sol["rs"], bool(sol["ll"])))
    exe = out / "runner"
    command([g.RUSTC, "-O", "--edition", "2021", harness, "-o", exe, *extra])
    return exe, None


def smoke_cases(entry, count):
    if entry == "prefill_of":
        fixture = prefills()
        # Sample across the run matrix, retaining every explicit-record witness.
        return fixture[:4] + [fixture[4 + i * (len(fixture) - 4) // (count - 4)] for i in range(count - 4)]
    if entry == "models_of":
        return [model_case(str(n-1), [(str(i), ["default" if j % 4 == 0 else f"model-{j}" for j in range(m)])
                                      for i in range(n)], ["engine", "default"])
                for n, m in product(range(9), (0, 1, 2, 4, 8, 16, 32, 63, 64))]
    cases = [c for c in boundaries() if c[0] == entry]
    if entry == "mode_changed":
        return [("mode_changed", {"engine": "codex", "speed": "fast"}, s, t, MODES[i])
                for i, (s, t) in enumerate(product(BITS, repeat=2))]
    if entry == "open_block":
        return [cases[i] for i in (0, 5, 7, 8)]
    if entry == "engine_ready":
        return [cases[i] for i in (35, 36, 39, 45)]
    return cases[:count]


def perf(exes, args):
    report = []
    for entry, size, count in SMOKE_CELLS:
        rows = judged(smoke_cases(entry, count))
        assert len(rows) == count
        payload = input_file(WORK / f"perf-{entry}.txt", rows)
        lanes = [("hand", exes["rust"], "hand"), ("rs/rust", exes["rust"], "pruv"),
                 ("rs/llvm", exes["llvm"], "pruv")]
        samples = {name: [] for name, _, _ in lanes}
        for rep in range(args.k):
            for name, exe, lane in lanes[rep % 3:] + lanes[:rep % 3]:
                run = command([exe, "perf", payload, str(args.rounds), lane], timeout=60)
                samples[name].append(json.loads(run))
        for name, values in samples.items():
            row = sorted(values, key=lambda v: v["median_ns"])[len(values) // 2].copy()
            row["max_rss_raw"] = max(v["max_rss_raw"] for v in values)
            report.append(dict(row, entry=entry, size=size, count=count, lane=name))
            print(json.dumps(report[-1]), flush=True)
    (WORK / "perf.json").write_text(json.dumps(report, indent=2) + "\n")


def mutants(g, llvm_lto, rows, payload, selected):
    src = (HERE / "root.pruv").read_text()
    report = []
    failed = False
    for name, old, new in MUTANTS:
        if selected and name not in selected:
            continue
        if src.count(old) != 1:
            raise ValueError(f"{name}: mutation anchor is missing or ambiguous")
        directory = WORK / "mutants" / name
        directory.mkdir(parents=True, exist_ok=True)
        root = directory / "root.pruv"
        root.write_text(src.replace(old, new))
        shutil.copyfile(HERE / "pruv.json", directory / "pruv.json")
        exe, err = build(g, llvm_lto, "rust", f"mut-{name}", root)
        if err:
            proof_failed = isinstance(err, list) and bool(err) and all(
                isinstance(e, dict) and e.get("stage") == "verify" for e in err)
            status = "proof-rejected" if proof_failed else "build-error"
        else:
            status = "detected" if compare(exe, payload, rows, "pruv") else "survived"
        report.append(dict(name=name, status=status, diagnostics=err))
        print(f"{name}: {status}", flush=True)
        failed |= status in ("survived", "build-error")
    (WORK / "mutants.json").write_text(json.dumps(report, indent=2) + "\n")
    return failed


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--only", choices=("cases", "mutants", "perf", "oracle"))
    parser.add_argument("--seed", type=int, default=1)
    parser.add_argument("--random", type=int, default=1000)
    parser.add_argument("--rounds", type=int, default=9)
    parser.add_argument("--k", type=int, default=3)
    parser.add_argument("--mutant", action="append", choices=[m[0] for m in MUTANTS])
    parser.add_argument("--lair-copy", type=Path, metavar="DIR")
    args = parser.parse_args()
    if args.rounds < 1 or args.k < 1 or args.random < 0:
        parser.error("rounds and k must be positive and random must be nonnegative")
    WORK.mkdir(exist_ok=True)
    os.environ["TMPDIR"] = str(WORK)
    judge_source(args.lair_copy)
    failed = False
    if args.only != "perf":
        rows = judged([*boundaries(), *random_cases(random.Random(args.seed), args.random)])
        payload = input_file(WORK / "cases.txt", rows)
        print(f"{len(rows)} oracle cases, {sum(raw != spec for _, raw, spec in rows)} rule-copy differences", flush=True)
    if args.only == "oracle":
        rustc = os.environ.get("RUSTC") or shutil.which("rustc") or Path.home() / ".cargo/bin/rustc"
        rs = WORK / "hand.rs"
        rs.write_text(harness_source(None))
        exe = WORK / "hand-runner"
        command([rustc, "--edition", "2021", "--cfg", "hand_only", rs, "-o", exe])
        diffs = compare(exe, payload, rows, "hand")
        for diff in diffs[:10]:
            print(diff)
        print(f"hand: {len(diffs)} mismatches")
        return int(bool(diffs))

    g, llvm_lto = configure()
    backends = ("rust",) if args.only == "mutants" else ("rust", "llvm")
    exes = {}
    for backend in backends:
        exe, err = build(g, llvm_lto, backend, f"rs-{backend}")
        if err:
            raise RuntimeError(f"rs/{backend} baseline: {err}")
        exes[backend] = exe
        if args.only != "perf":
            diffs = compare(exe, payload, rows)
            for diff in diffs[:10]:
                print(diff)
            print(f"rs/{backend}: {len(diffs)} mismatches")
            failed |= bool(diffs)
    if args.only in (None, "mutants") and not failed:
        failed |= mutants(g, llvm_lto, rows, payload, args.mutant)
    if args.only in (None, "perf"):
        perf(exes, args)
    return int(failed)


if __name__ == "__main__":
    try:
        sys.exit(main())
    except subprocess.CalledProcessError as exc:
        sys.exit(exc.stderr or str(exc))
