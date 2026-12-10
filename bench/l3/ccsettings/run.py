#!/usr/bin/env python3
"""Compare completion settings with Lair and measure PC Linux smoke cells."""
import argparse
import importlib.util
import itertools
import json
import os
from pathlib import Path
import random
import re
import shutil
import subprocess
import sys

sys.dont_write_bytecode = True
HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
WORK = HERE / "work"
LAIR = Path(os.environ.get("LAIR_REPO", str(Path.home() / "Projects/lair")))
COMMIT = "512ea1d47"
SOURCES = ("src/renderer/completion-settings.ts", "src/shared/code-completion.ts")
FORMATS = ("suffix", "qwen", "codellama", "deepseek", "starcoder")
ENGINES = ("codex", "grok", "claude")
SPACES = ["", *map(chr, range(9, 14)), " ", "\xa0", "\u1680", *map(chr, range(0x2000, 0x200b)),
          "\u2028", "\u2029", "\u202f", "\u205f", "\u3000", "\ufeff"]
TEXTS = ["", "a", "b", "address", " model ", " 가😀 ", "\x00", "\x85", "\u180e", "\u200b"]
PATHS = ["", "/", "a", "a.txt", "dir/.ENV.local", "d\\.dev.vars", "secrets.YML", "dir/",
         "x.PEM", "x.KEY", "x.CERT", "x.CRT", "x.Key", ".dev.varsx", "secrets.yml.bak", "dir/.env/x"]
BITS = (False, True)


def case(kind, **fields):
    return dict(k=kind, **fields)


def setting(**fields):
    return dict(dict(has=True, account=False, id="acc", url=" url ", sm=" model ", sf="suffix",
                     provider="address", address="url", model="model", format="suffix", edited=True), **fields)


def draft_grid():
    return [case("dirty", **setting(has=has, account=account, edited=edited,
                                   provider=provider, address=url, model=model, format=fmt))
            for has, account, edited, provider, url, model, fmt in itertools.product(
                BITS, BITS, BITS, ("address", "acc", "gone"), (" url ", "\u3000", "other"),
                (" model ", "", "other"), ("suffix", "qwen"))]


def boundaries():
    yield case("address")
    for path in PATHS:
        yield case("blocked", path=path)
        for op, ready, enabled in itertools.product(BITS, repeat=3):
            yield case("active", open=op, ready=ready, enabled=enabled, path=path)
            for failure in (None, "", "oops"):
                for problem in (None, "", "not ready"):
                    yield case("mark", open=op, ready=ready, enabled=enabled, path=path,
                               failure=failure, problem=problem, host="서버", sm="model")
    for a, b, c, d in itertools.product(BITS, repeat=4):
        yield case("shown", local=a, remote=b, supports=c, view=d)
        yield case("disabled", snapshot=a, backend=b, busy=c, input=d)
    for a, b, c in itertools.product(BITS, repeat=3):
        yield case("open", local=a, shown=b, input=c)
    yield case("accounts", accounts=[])
    yield case("accounts", accounts=[
        [engine, f"{engine}-{kind}-{messages}", kind, messages, ["m"]]
        for engine, kind, messages in itertools.product(
            reversed(ENGINES), ("absent", "other", "custom", "local"), BITS)])
    for fmt, ac in itertools.product(FORMATS, BITS):
        yield case("form", **setting(account=ac, sf=fmt))
        for has in BITS:
            yield case("discard", **setting(has=has, account=ac, sf=fmt))
    yield from draft_grid()
    for space in SPACES + TEXTS:
        yield case("current", **setting(model=space, address="ok"))
        yield case("current", **setting(model="ok", address=space))
        yield case("current", **setting(model=space + "a" + space, address=space + "url" + space))
        yield case("dirty", **setting(model=space + "model" + space, address=space + "url" + space))
        for locked in BITS:
            yield case("load", disabled=locked, address=space)
    for provider, ids in itertools.product(("address", "g", "gone", ""), ([], ["g"], ["b", "a", "a"])):
        yield case("providers", provider=provider, ids=ids)
    for model, listed in itertools.product((None, "", "a", " ", "c"), ([], ["a"], ["b", "a", "a"])):
        yield case("models", model=model, listed=listed)
    for status, enabled, ready, problem in itertools.product(("", "status", " "), BITS, BITS, (None, "", "problem")):
        yield case("status", status=status, enabled=enabled, ready=ready, problem=problem)


def random_cases(seed, count):
    rng = random.Random(seed)
    draw = rng.choice

    def string():
        return draw(SPACES) + draw(TEXTS) + draw(SPACES) if draw(BITS) else draw(TEXTS)

    def saved():
        return setting(has=draw(BITS), account=draw(BITS), id=string(),
                       url=draw([None, string()]), sm=string(), sf=draw(FORMATS), edited=draw(BITS),
                       provider=draw(["address", string()]), address=string(), model=string(), format=draw(FORMATS))

    kinds = ("address", "blocked", "shown", "open", "active", "mark", "accounts", "form",
             "dirty", "current", "providers", "models", "disabled", "load", "status", "discard")
    for _ in range(count):
        k = draw(kinds)
        if k == "address":
            yield case(k)
        elif k == "blocked":
            yield case(k, path=draw(PATHS + [string()]))
        elif k == "shown":
            yield case(k, local=draw(BITS), remote=draw(BITS), supports=draw(BITS), view=draw(BITS))
        elif k == "open":
            yield case(k, local=draw(BITS), shown=draw(BITS), input=draw(BITS))
        elif k in ("active", "mark"):
            yield case(k, open=draw(BITS), enabled=draw(BITS), ready=draw(BITS), path=draw(PATHS + [string()]),
                       host=string(), sm=string(), failure=draw([None, string()]), problem=draw([None, string()]))
        elif k == "accounts":
            yield case(k, accounts=[
                [draw(ENGINES), string(), draw(("local", "custom", "other", "absent")), draw(BITS), [string()]]
                for _ in range(rng.randint(0, 64))])
        elif k in ("form", "discard", "dirty", "current"):
            fields = saved()
            if k == "form":
                fields["has"] = True
            yield case(k, **fields)
        elif k == "providers":
            ids = [string() for _ in range(rng.randint(0, 64))]
            yield case(k, provider=draw(ids + ["address", string()]), ids=ids)
        elif k == "models":
            listed = [string() for _ in range(rng.randint(0, 256))]
            yield case(k, model=draw(listed + [None, string()]), listed=listed)
        elif k == "disabled":
            yield case(k, snapshot=draw(BITS), backend=draw(BITS), busy=draw(BITS), input=draw(BITS))
        elif k == "load":
            yield case(k, disabled=draw(BITS), address=string())
        else:
            yield case(k, status=string(), enabled=draw(BITS), ready=draw(BITS), problem=draw([None, string()]))


def structure():
    pattern = r"^(pub )?fn (\w+)"
    pruv = re.findall(pattern, (HERE / "root.pruv").read_text(), re.M)
    hand = re.findall(pattern, (HERE / "hand/ccsettings.rs").read_text(), re.M)
    print(f"structure: {len(pruv)} functions, {sum(bool(pub) for pub, _ in pruv)} pub, diff = {int(pruv != hand)}")
    if pruv != hand:
        print(f"pruv {pruv}\nhand {hand}")
    return pruv != hand


def lair_copy(path):
    if path:
        return path.resolve()
    target = WORK / "lair"
    for source in SOURCES:
        result = subprocess.run(["git", "-C", LAIR, "show", f"{COMMIT}:{source}"],
                                check=True, capture_output=True)
        file = target / source
        file.parent.mkdir(parents=True, exist_ok=True)
        file.write_bytes(result.stdout)
    return target


def judge(copy, cases, name):
    payload = WORK / f"{name}.json"
    payload.write_text(json.dumps(cases), encoding="utf-8")
    result = subprocess.run(["node", HERE / "judge.mjs", copy, payload],
                            check=True, capture_output=True, text=True)
    rows = [row.split("\t") for row in result.stdout.splitlines()]
    if len(rows) != len(cases) or any(len(row) != 3 for row in rows):
        raise RuntimeError("malformed judge output")
    kd = 0
    for item, (spec, lair, _) in zip(cases, rows):
        if spec != lair:
            if item["k"] not in {"blocked", "mark", "active"}:
                raise RuntimeError(f"unexpected oracle difference: {item}")
            kd += 1
    print(f"{name}: {len(cases)} cases, KD-2={kd}")
    packets = WORK / f"{name}.txt"
    packets.write_text("".join(packet + "\n" for _, _, packet in rows), encoding="ascii")
    return packets, [spec for spec, _, _ in rows]


def check_cuts(copy):
    result = subprocess.run(["node", HERE / "judge.mjs", copy, "-", "--print-cuts"],
                            check=True, capture_output=True, text=True)
    cuts = json.loads(result.stdout)
    sources = [(copy / path).read_text(encoding="utf-8").split("\n") for path in SOURCES]
    for piece in cuts:
        lines = piece.split("\n")
        assert any(source[i:i + len(lines)] == lines for source in sources for i in range(len(source))), lines[0]
    print(f"LMAP-O: {len(cuts)} cuts of consecutive lines at {COMMIT}")


def build(g, backend, root, tag):
    import llvm_lto

    folder = WORK / tag
    folder.mkdir(exist_ok=True)
    built = g.compile_pruv("rs", str(root), str(folder), backend, ["--manifest", str(root.with_name("pruv.json"))])
    if built["rc"] < 0:
        raise RuntimeError(f"compiler failed to complete for {tag}: {built['stderr']}")
    if built["rc"]:
        return None, built["errors"] or built["stderr"]
    llvm_args = []
    if backend == "llvm":
        clang = os.environ.get("CLANG") or shutil.which("clang") or "clang"
        llvm_args = ["--cfg", "llvm", *llvm_lto.bench_link_args(
            clang, built["ll"], REPO / "pruvc/runtime.c", rustc=g.RUSTC)]
    main = folder / "main.rs"
    main.write_text((HERE / "harness.rs").read_text().replace("@SOL@", built["rs"])
                    .replace("@HAND@", str(HERE / "hand/ccsettings.rs")))
    binary = folder / "runner"
    subprocess.run([g.RUSTC, "-O", "--edition", "2021", main, "-o", binary, *llvm_args],
                   check=True, timeout=240)
    return binary, None


def compare(binary, packets, expected, lanes=(0, 1)):
    result = subprocess.run([binary, "cases", packets], capture_output=True, text=True, timeout=600)
    if result.returncode:
        raise RuntimeError(result.stderr[-2000:])
    rows = [line.split("|") for line in result.stdout.splitlines()]
    if len(rows) != len(expected) or any(len(row) != 2 for row in rows):
        raise RuntimeError("wrong number or shape of harness answers")
    return [(i, ("hand", "pruv")[lane], want, row[lane])
            for i, (row, want) in enumerate(zip(rows, expected))
            for lane in lanes if row[lane] != want]


MUTANTS = (
    ("shown_no_view", "return local || (remote && supports && has_view);", "return local || (remote && supports);"),
    ("open_requires_input", "return local || (shown && input_open);", "return (local || shown) && input_open;"),
    ("active_ignore_path", "&& !completion_blocked_name(path);", ";"),
    ("mark_ready_inverted", "if !ready {", "if ready {"),
    ("mark_drop_failure", "MarkKind::Failure, problem: Some(string_from(text))", "MarkKind::Fine, problem: Some(string_from(text))"),
    ("accounts_allow_claude", "account.custom && account.engine != Engine::Claude", "account.custom"),
    ("accounts_allow_grok_messages", "&& !(account.engine == Engine::Grok && account.messages)", "&& true"),
    ("accounts_swap_order", "if pass == 1 { engine = Engine::Grok; }", "if pass == 0 { engine = Engine::Grok; }"),
    ("form_keep_account_url", "provider: string_from(account_id), base_url: string_new()", "provider: string_from(account_id), base_url: string_from(base_url)"),
    ("dirty_ignore_url", "return !string_eq(actual_url, saved_url);", "return false;"),
    ("current_keep_spaces", "return Cur::Address(string_from(url));", "return Cur::Address(string_from(address));"),
    ("providers_drop_missing", 'if !string_eq(provider, "address") && !contains(ids, provider) {', "if false {"),
    ("models_duplicate_current", "if len(text) > 0 && !contains(m.listed, text) {", "if len(text) > 0 {"),
    ("disabled_ignore_busy", "return !has_snapshot || backend_unavailable || busy || !input_open;", "return !has_snapshot || backend_unavailable || !input_open;"),
    ("load_ignore_blank", "return len(url) == 0;", "return false;"),
    ("status_take_empty", "if len(text) > 0 { return Some(string_from(text)); }", "return Some(string_from(text));"),
    ("discard_keep_saved", "if has_setting { return form_of_setting", "if true { return form_of_setting"),
)


def mutants(g, packets, expected):
    baseline, error = build(g, "rust", HERE / "root.pruv", "rs_rust")
    if error:
        raise RuntimeError(f"baseline compile/verify failed: {error}")
    if compare(baseline, packets, expected):
        raise RuntimeError("baseline differs from oracle")
    source = (HERE / "root.pruv").read_text()
    survivors = []
    results = {}
    for name, old, new in MUTANTS:
        assert source.count(old) == 1, (name, source.count(old))
        folder = WORK / "mutants" / name
        folder.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(HERE / "pruv.json", folder / "pruv.json")
        root = folder / "root.pruv"
        root.write_text(source.replace(old, new))
        binary, error = build(g, "rust", root, f"mut_{name}")
        if error:
            result = f"rejected ({str(error)[:220]})"
        else:
            differences = compare(binary, packets, expected, lanes=(1,))
            result = f"detected ({len(differences)} differences)" if differences else "SURVIVED"
            if not differences:
                survivors.append(name)
        results[name] = result
        print(f"{name}: {result}")
    print("survivors:", survivors)
    (WORK / "mutants.json").write_text(json.dumps(dict(results=results, survivors=survivors), indent=2))
    return bool(survivors)


def perf_cells():
    return {
        "usable_accounts-S": [case("accounts", accounts=[
            [ENGINES[i % 3], f"id-{i}", ("local", "custom", "other")[i % 3], i % 2 == 0, ["m"]]
            for i in range(n)]) for n in range(65)],
        "draft_dirty-grid": draft_grid(),
        "current_setting-S": [case("current", **setting(
            provider=provider, model=model, address=url))
            for n in (0, 1, 8, 64, 256, 512, 1023, 1024)
            for provider in ("address", "acc")
            for model, url in ((" " * n, " " * n), (" " * (n // 2) + "m" + " " * max(0, n - n // 2 - 1),
                                                    " " * (n // 2) + "u" + " " * max(0, n - n // 2 - 1)))],
        "model_list-S": [case("models", model=current, listed=[f"m{i}" for i in range(n)])
                         for n in range(257) for current in (None, "m0", "missing")],
    }


def measure(binary, rounds, calls, cell, lane):
    output = WORK / "perf-result.json"
    with output.open("w") as stream:
        pid = os.fork()
        if pid == 0:
            try:
                os.chdir(WORK)
                os.dup2(stream.fileno(), 1)
                os.execv(binary, [str(binary), "perf", str(rounds), str(calls), cell, lane])
            finally:
                os._exit(127)
        _, status, usage = os.wait4(pid, 0)
    if os.waitstatus_to_exitcode(status):
        raise RuntimeError(f"smoke child failed: {cell}/{lane}, status {status}")
    return dict(json.loads(output.read_text()), max_rss_kib=usage.ru_maxrss)


def perf(g, copy, rounds, calls):
    if not sys.platform.startswith("linux"):
        raise RuntimeError("smoke RSS measurement runs on PC Linux")
    binaries = {}
    for backend in ("rust", "llvm"):
        binary, error = build(g, backend, HERE / "root.pruv", f"rs_{backend}")
        if error:
            raise RuntimeError(f"rs/{backend}: {error}")
        binaries[backend] = binary
    print("smoke, PC Linux")
    rows = {}
    over = []
    failed = False
    for cell, cases in perf_cells().items():
        judge(copy, cases, f"perf-{cell}")
        hand = measure(binaries["rust"], rounds, calls, cell, "hand")
        rows[cell] = {"hand": hand}
        print(cell, "hand", json.dumps(hand))
        for backend, binary in binaries.items():
            lane = f"rs/{backend}"
            row = measure(binary, rounds, calls, cell, "pruv")
            keys = ("median_ns", "allocs_per_round", "max_rss_kib")
            ratios = {key: row[key] / hand[key] if hand[key] else (None if row[key] else 1.0)
                      for key in keys}
            match = row["check"] == hand["check"]
            failed |= not match
            exceeded = [key for key, ratio in ratios.items()
                        if (ratio is not None and ratio > 1.0) or (ratio is None and row[key] > 0)]
            if exceeded:
                over.append((cell, lane, exceeded))
            rows[cell][lane] = dict(row, ratios=ratios, check_matches=match)
            print(cell, lane, json.dumps(rows[cell][lane]))
    print("over 1.0x:", over)
    (WORK / "perf.json").write_text(json.dumps(dict(cells=rows, over=over), indent=2))
    return failed


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--only", choices=("structure", "cases", "mutants", "perf"))
    parser.add_argument("--lair-copy", type=Path)
    parser.add_argument("--seed", type=int, default=1)
    parser.add_argument("--random", type=int, default=4000)
    parser.add_argument("--rounds", type=int, default=9)
    parser.add_argument("--calls", type=int, default=10000)
    args = parser.parse_args()
    if args.random < 0 or args.rounds < 1 or args.calls < 1:
        parser.error("--random must be nonnegative, --rounds and --calls positive")
    failed = structure() if args.only in (None, "structure") else False
    if args.only == "structure":
        return failed

    sys.path.insert(0, str(REPO / "tests"))
    spec = importlib.util.spec_from_file_location("super_common", HERE.parent / "supervisor/common.py")
    common = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(common)
    g, _ = common.configure(WORK)
    copy = lair_copy(args.lair_copy)
    check_cuts(copy)
    if args.only in (None, "cases", "mutants"):
        cases = list(boundaries()) + list(random_cases(args.seed, args.random))
        packets, expected = judge(copy, cases, "cases")
        if args.only in (None, "cases"):
            for _, backend in common.PAIRS:
                binary, error = build(g, backend, HERE / "root.pruv", f"rs_{backend}")
                if error:
                    print(f"rs/{backend}: compile/verify failed: {error}")
                    failed = True
                    continue
                differences = compare(binary, packets, expected)
                print(f"rs/{backend}: {len(cases)} cases, {len(differences)} differences")
                for i, lane, want, got in differences[:12]:
                    print(lane, cases[i], "expected", want, "got", got)
                failed |= bool(differences)
        if args.only in (None, "mutants"):
            failed |= mutants(g, packets, expected)
    if args.only in (None, "perf"):
        failed |= perf(g, copy, args.rounds, args.calls)
    return failed


if __name__ == "__main__":
    try:
        sys.exit(main())
    except subprocess.CalledProcessError as error:
        if error.stderr:
            print(error.stderr, file=sys.stderr)
        raise
