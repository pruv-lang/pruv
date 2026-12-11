"""Compare the pinned Lair host with the hand and Pruv lanes."""
import argparse
from collections import Counter
from itertools import product
import json
import os
from pathlib import Path
import random
import re
import shutil
import subprocess
import sys
from statistics import median
import tempfile
import os as _os, sys as _sys
_sys.path.insert(0, _os.path.join(_os.path.dirname(_os.path.abspath(__file__)), '..', '..', '..', 'tests'))
import llvm_lto  # noqa: E402

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
LAIR = Path(os.environ.get("LAIR_REPO", str(Path.home() / "Projects/lair")))
SOURCE = Path("src/desktop/remote-routes/tailscale-host.ts")
SHARED = Path("src/remote/shared.ts")
COMMIT = "fc7754176"
GUARD_MUTANTS = {
    "allow_reserved_on": ("if port == 8448 { return RequestDecision::Reserved; }",
                          "if port == 8448 { return RequestDecision::On; }", "reserved_on"),
    "reject_reserved_off": ("if !on { return RequestDecision::Off; }\n    if let Some(port) = requested {\n"
                            "        if port == 8448 { return RequestDecision::Reserved; }\n    }",
                            "if let Some(port) = requested {\n"
                            "        if port == 8448 { return RequestDecision::Reserved; }\n    }\n"
                            "    if !on { return RequestDecision::Off; }", "reserved_off"),
}
Q_MUTANTS = (
    ("serve_gate", "if !running { return 0; }", "if !running { return 2; }"),
    ("off_save", "if origin_present && phase_ready && listed { return 1; }", "if origin_present && phase_ready && listed { return 0; }"),
    ("moving_stage", "if port_given && mark_present && mark_port_differs { return 1; }", "if port_given && mark_present && mark_port_differs { return 0; }"),
    ("moving_verdict", "if old_phase == 6 && old_owned { return 1; }", "if old_phase == 6 && old_owned { return 3; }"),
    ("peek_verdict", "if moving && peek_phase != 7 { return 1; }", "if moving && peek_phase != 7 { return 0; }"),
    ("close_verdict", "if closed_phase == 7 { return 0; }", "if closed_phase == 7 { return 2; }"),
    ("reopen_needed", "if moved && served_phase != 6 { return 1; }", "if moved && served_phase != 6 { return 0; }"),
    ("reopen_verdict", "if back_phase != 6 && old_origin_listed { return 2; }", "if back_phase != 6 && old_origin_listed { return 1; }"),
    ("open_ok", "if served_phase == 6 && origin_present { return 1; }", "if served_phase == 6 && origin_present { return 0; }"),
    ("patch_no_web", "plan = plan + 32", "plan = plan + 0"),
    ("replace_no_dedupe", "if vec_get::<i64>(out, i64(j)) == value { seen = true; }", "if vec_get::<i64>(out, i64(j)) == value { seen = false; }"),
    ("replace_skips_late_target", "if !seen { out = vec_push::<i64>(move out, value); }",
     "if !seen && (i == 0 || value != to) { out = vec_push::<i64>(move out, value); }"),
    ("bindings_no_dedupe", "if tailscale_flags[j] != 0 && earlier == value { code = 0; }", "if tailscale_flags[j] != 0 && earlier == value { code = 1; }"),
)


def command(args, **kwargs):
    return subprocess.run(list(map(str, args)), text=True, capture_output=True, timeout=180, **kwargs)


def checked(args, **kwargs):
    res = command(args, **kwargs)
    if res.returncode:
        raise RuntimeError(f"{args[0]} exited {res.returncode}\n{res.stdout}{res.stderr}")
    return res.stdout


def build(compiler, backend, source, work):
    work.mkdir()
    rs, ir = work / "generated.rs", work / "generated.ll"
    flags = (["--emit", "rs", "-o", rs] if backend == "rust" else
             ["--backend", "llvm", "--emit", "ll", "--rust-bindings", rs, "-o", ir])
    res = command([compiler, source, "--manifest", source.with_name("pruv.json"), *flags])
    if res.returncode:
        diagnostics = [json.loads(line) for line in (res.stdout + res.stderr).splitlines()
                       if line.startswith("{")]
        if diagnostics and all(item.get("stage") == "verify" for item in diagnostics):
            return None, diagnostics
        raise RuntimeError(res.stdout + res.stderr)
    link = []
    if backend == "llvm":
        clang = os.getenv("CLANG", "clang")
        link.extend(llvm_lto.bench_link_args(clang, ir, REPO / "pruvc/runtime.c"))
    harness = work / "main.rs"
    harness.write_text((HERE / "harness.rs").read_text().replace("@SOL@", str(rs))
                       .replace("@HAND@", str(HERE / "hand/tshostrun.rs")))
    exe = work / "runner"
    rustc = os.getenv("RUSTC") or shutil.which("rustc") or Path.home() / ".cargo/bin/rustc"
    checked([rustc, "-O", "--edition", "2021", harness, "-o", exe, *link])
    return exe, None


def csv(values):
    return ",".join(map(str, values)) or "-"


def view(ids=(), enabled=1, port=-1, flags=(), origins=(), present=1):
    return ":".join(map(csv, [(port, enabled, present), ids, flags, origins]))


def scenario(kind="M", on=1, port=8443, force=0, maximum=3, other_on=1, other_port=8443,
             mark=443, old=(6, 1, 1), peek=(7, 2, 0), closed=(7, 1, 0),
             served=(6, 2, 1), back=(1, 0, 0), views=None, retry=0):
    if views is None:
        views = [view([1])] * 8
    fields = [(on, port, force, maximum, other_on, other_port, mark, retry),
              old, peek, closed, served, back]
    return "\t".join([kind, *map(csv, fields), *views])


def lists(pair, ids, flags, origins):
    return "\t".join(["L", *map(csv, [pair, ids, flags, origins])])


def fixtures(seed, count):
    rows = []
    # The same omitted port compares equal. Force differs across the concurrent calls.
    for on, port, same_on, same_port in product(range(2), [-1, 0, 8443], range(2), range(2)):
        rows.append(scenario("G", on=on, force=1, port=port, other_on=on if same_on else 1-on,
                             other_port=port if same_port else 443))
    for phase, present, listed, force in product(range(10), range(2), range(2), range(2)):
        rows.append(scenario("F", on=0, force=force, closed=(phase, present, 0),
                             views=[view(port=443), view([1] if listed else [3]), view([2, 1, 1])]))
    for port, mark in product([-1, 0, 1, 443, 8443, 65535, 65536], [-1, 443, 8443]):
        rows.append(scenario(port=port, mark=mark))
    for phase, flag in product(range(10), range(2)):
        rows.extend([
            scenario(old=(phase, 1, flag)),
            scenario(peek=(phase, 2 * flag, 0)),
            scenario(closed=(phase, flag, 0)),
            scenario(served=(phase, 2 * flag, 0)),
            scenario(served=(phase, 2 * flag, 0), mark=-1),
            scenario(served=(8, 2, 0), back=(phase, 1, 0),
                     views=[view([1])] * 6 + [view([1] if flag else [3]), view([1, 3, 1])]),
        ])

    for moving, present, in_list, replaces, delta in product(range(2), range(2), range(2), range(2), [-1, 0, 1]):
        ids = ([2] if in_list else []) + ([1] if replaces else [])
        ids += [3] * (3 + delta - len(ids))
        rows.append(scenario(old=(6, 1, moving), peek=(7, 2 * present, 0), views=[view(ids)] * 8))

    for old_listed, has_new, enabled, differs, hits, delta in product(*([range(2)] * 5), [-1, 0, 1]):
        ids = ([1] if old_listed else []) + ([2] if has_new else [])
        ids += [3] * (3 + delta - len(ids))
        final = view(ids, enabled, 443 if differs else 8443,
                     [1, 1, 0, 1], [2, 1 if hits else 4, 1, 2])
        rows.append(scenario(views=[view([1], port=i + 440) for i in range(5)] + [final]))
    rows.extend([
        scenario(views=[view([1])] * 2 + [view([1, 2]), view([1]), view([2]),
                                         view([], present=0)]),
        scenario(port=443, mark=-1, views=[view([2])] * 8),
        scenario(old=(6, 0, 1), served=(8, 2, 0)),
        lists([1, 2], [], [], []),
        lists([1, 2], [1, 2, 3, 1, 3], [1, 0, 1, 1], [2, 2, 1, 3]),
        lists([1, 2], [2, 1, -1, 1], [0, 1, 1, 0, 1], [1, 1, 2, 2, 3]),
        lists([1, 1], [1, 1, 2, 2], [1, 1, 1, 0], [1, 1, 2, 1]),
    ])

    named = {
        "reserved_on": scenario(port=8448),
        "reserved_off": scenario("F", on=0, port=8448),
        "implicit_8448": scenario(port=-1, views=[view([1], port=8448)] * 8),
        "neighbor_8447": scenario(port=8447),
        "neighbor_8449": scenario(port=8449),
        "invalid_off": scenario("F", on=0, port=0),
        "reserved_same_then_retry": scenario("G", port=8448, other_port=8448, retry=1),
        "reserved_busy_then_retry": scenario("G", port=8448, other_port=8447, retry=1),
    }
    named_indices = {name: len(rows) + i for i, name in enumerate(named)}
    rows.extend(named.values())
    fixed = len(rows)
    rng = random.Random(seed)
    for i in range(count):
        if i % 4 == 0:
            ids = [rng.randrange(-3, 5) for _ in range(rng.randrange(25))]
            flags = [rng.randrange(2) for _ in ids]
            rows.append(lists([rng.randrange(-3, 5), rng.randrange(-3, 5)], ids, flags, ids[::-1]))
            continue
        views = []
        for _ in range(8):
            ids = [rng.randrange(1, 7) for _ in range(rng.randrange(7))]
            flags = [rng.randrange(2) for _ in ids]
            views.append(view(ids, rng.randrange(2), rng.choice([-1, 443, 8443, 8448]),
                              flags, ids[::-1], rng.randrange(2)))
        states = [(rng.randrange(10), rng.randrange(4), rng.randrange(2)) for _ in range(5)]
        rows.append(scenario("F" if i % 4 == 1 else "M", on=int(i % 4 != 1),
                             port=rng.choice([-1, 443, 8443, 8448]), force=rng.randrange(2),
                             maximum=rng.randrange(7), mark=rng.choice([-1, 443, 8443, 8448]),
                             **dict(zip(("old", "peek", "closed", "served", "back"), states)),
                             views=views))
    return rows, fixed, named_indices


def compare(exe, lane, data, expected, verbose=False):
    actual = checked([exe, lane], input=data).splitlines()
    if len(actual) != len(expected):
        raise RuntimeError(f"{lane}: expected {len(expected)} results, got {len(actual)}")
    differences = [i for i, (a, b) in enumerate(zip(actual, expected)) if a != b]
    print(f"{lane}: {len(expected)} fixtures, {len(differences)} unexplained differences", flush=True)
    if differences and verbose:
        for i in differences[:3]:
            print(f"case {i}: expected {expected[i]}\nactual {actual[i]}")
    return not differences


def performance(exe, rounds):
    timer = ["/usr/bin/time", "-l"] if sys.platform == "darwin" else ["/usr/bin/time", "-f", "%M"]
    for cell in ("patch_plan", "replace_origin", "serve_gate", "request_decision"):
        samples = {"hand": [], "pruv": []}
        for i in range(rounds):
            for lane in (("hand", "pruv") if i % 2 == 0 else ("pruv", "hand")):
                res = command([*timer, exe, "perf", lane, cell])
                if res.returncode:
                    raise RuntimeError(res.stdout + res.stderr)
                vals = tuple(map(int, res.stdout.split()))
                rss = (int(re.search(r"(\d+)\s+maximum resident set size", res.stderr)[1]) // 1024
                       if sys.platform == "darwin" else int(res.stderr.strip()))
                samples[lane].append((*vals, rss))
        assert len({sample[3] for lane in samples.values() for sample in lane}) == 1
        summary = {lane: [median(row[i] for row in vals) for i in (0, 1, 2, 4)]
                   for lane, vals in samples.items()}
        print(f"smoke {cell} K={rounds} (ns, allocations, peak B, RSS KiB): {summary}", flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--lair-copy", type=Path)
    parser.add_argument("--seed", type=int, default=2026)
    parser.add_argument("--random", type=int, default=20_000)
    parser.add_argument("--perf", action="store_true")
    parser.add_argument("--rounds", type=int, default=9)
    args = parser.parse_args()
    if (args.perf and args.rounds < 5) or args.random < 0:
        parser.error("performance requires at least five rounds; random must be nonnegative")

    root = HERE / "root.pruv"
    original = root.read_text()
    pattern = r"^((?:pub )?)fn (\w+)"
    if re.findall(pattern, original, re.M) != re.findall(pattern, (HERE / "hand/tshostrun.rs").read_text(), re.M):
        raise RuntimeError("hand and Pruv function order or visibility differs")
    local = REPO / "pruvc-rs/target/release/pruvc"
    installed = LAIR.parent / "pruv/pruvc-rs/target/release/pruvc"
    compiler = Path(os.getenv("PRUVC_RS") or (local if local.is_file() else installed)).resolve()
    bundled = HERE / "lair-copy"
    rows, fixed, named = fixtures(args.seed, args.random)
    data = "\n".join(rows) + "\n"
    with tempfile.TemporaryDirectory(prefix="aeij_tshostrun-", dir="/tmp") as tmp:
        work = Path(tmp)
        os.environ["TMPDIR"] = tmp
        lair = args.lair_copy.resolve() if args.lair_copy else work / "lair-copy"
        if not args.lair_copy:
            for source in (SOURCE, SHARED):
                dest = lair / source
                dest.parent.mkdir(parents=True, exist_ok=True)
                if (bundled / source).is_file():
                    shutil.copyfile(bundled / source, dest)
                else:
                    res = subprocess.run(["git", "-C", LAIR, "show", f"{COMMIT}:{source}"],
                                         check=True, capture_output=True)
                    dest.write_bytes(res.stdout)
        cases = work / "cases.tsv"
        cases.write_text(data)
        expected = checked([os.getenv("NODE", "node"), HERE / "judge.mjs", lair, cases]).splitlines()
        if len(expected) != len(rows):
            raise RuntimeError(f"Node returned {len(expected)} results for {len(rows)} fixtures")
        fixed_kinds = Counter(row[0] for row in rows[:fixed])
        random_kinds = Counter(row[0] for row in rows[fixed:])
        print(f"Node: {fixed} fixed + {args.random} random (seed {args.seed})"
              f"; fixed {dict(sorted(fixed_kinds.items()))}; random {dict(sorted(random_kinds.items()))}",
              flush=True)
        mutants = {}
        for name, before, after in (*Q_MUTANTS, *((name, before, after)
                for name, (before, after, _) in GUARD_MUTANTS.items())):
            if original.count(before) != 1:
                raise RuntimeError(f"non-unique mutation anchor: {name}")
            source = work / name / "root.pruv"
            source.parent.mkdir()
            source.write_text(original.replace(before, after))
            shutil.copyfile(HERE / "pruv.json", source.with_name("pruv.json"))
            mutants[name] = source

        failed = False
        for backend in ("rust", "llvm"):
            try:
                directory = work / backend
                directory.mkdir()
                exe, errors = build(compiler, backend, root, directory / "baseline")
                if errors:
                    raise RuntimeError(f"baseline verification failed: {errors}")
                print(f"rs/{backend}", flush=True)
                hand_ok = compare(exe, "hand", data, expected, verbose=True)
                pruv_ok = compare(exe, "pruv", data, expected, verbose=True)
                failed |= not (hand_ok and pruv_ok)
                if args.perf and hand_ok and pruv_ok:
                    performance(exe, args.rounds)
                killed = 0
                for name, source in mutants.items():
                    mutant, errors = build(compiler, backend, source, directory / name)
                    if name in GUARD_MUTANTS:
                        fixture = GUARD_MUTANTS[name][2]
                        index = named[fixture]
                        if errors:
                            raise RuntimeError(f"{name} must compile to test {fixture}: {errors}")
                        print(f"{name}: named fixed case {fixture}", flush=True)
                        killed += not compare(mutant, "pruv", rows[index] + "\n", [expected[index]])
                    elif errors:
                        print(f"{name}: killed by verification", flush=True)
                        killed += 1
                    else:
                        print(f"{name}: judge", flush=True)
                        killed += not compare(mutant, "pruv", data, expected)
                print(f"rs/{backend}: {killed}/{len(mutants)} mutants killed", flush=True)
                failed |= killed != len(mutants)
            except (OSError, RuntimeError, subprocess.SubprocessError) as exc:
                print(f"rs/{backend}: {exc}", flush=True)
                failed = True
    return int(failed)


if __name__ == "__main__":
    raise SystemExit(main())
