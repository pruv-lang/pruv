#!/usr/bin/env python3
"""Run the async reply display benchmark (LMAP-XI: parseAsyncReply / asyncReplyDisplay of Lair src/shared/async-reply.ts) on rs/rust and rs/llvm."""
import argparse
from collections import Counter
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys
import tempfile

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
WORK = HERE / "work"
LAIR_COMMIT = "dc75b4738"
BACKENDS = ("rust", "llvm")
sys.dont_write_bytecode = True

# Each edit must match one source fragment.
MUTANTS = (
    ('lead_unit', 'text[0] > 32', 'text[0] > 31'),
    ('space_tab', 'if c == 32 || (c >= 9 && c <= 13) { return 1; }', 'if c == 32 || (c >= 10 && c <= 13) { return 1; }'),
    ('space_nbsp', 'if k + 1 < end && t[k + 1] == 160 { return 2; }', 'if k + 1 < end && t[k + 1] == 161 { return 2; }'),
    ('space_range', 'e >= 128 && e <= 138', 'e >= 128 && e <= 139'),
    ('space_ideographic', 'if c == 227 && d == 128 && e == 128 { return 3; }', 'if c == 227 && d == 128 && e == 129 { return 3; }'),
    ('trim_end_two', 'space_len(t, end - 2, end) == 2 { end = end - 2; }', 'space_len(t, end - 2, end) == 3 { end = end - 2; }'),
    ('key_last_wins', 'Field::Answer => { answer = Some(j + 1); }', 'Field::Answer => { match answer { None => { answer = Some(j + 1); } Some(x) => {} } }'),
    ('key_item', 'if string_eq(name, "questionItemId") { return Field::ItemId; }', 'if string_eq(name, "questionItemID") { return Field::ItemId; }'),
    ('item_type', 'if doc.tape[6 * i] != 4 { return None; }', ''),
    ('field_types', 'if doc.tape[6 * a] != 4 || doc.tape[6 * q] != 4 { return None; }', 'if doc.tape[6 * a] != 4 { return None; }'),
    ('id_count', 'if element_next(doc, 0, third, stop) != stop { return; }', ''),
    ('id_kind_type', 'if !is_item_kind(id_text, doc, 1) { return; }', ''),
    ('int_fraction', '    } else if d != 0 {\n      return None;\n    }', '    }'),
    ('int_negative', 'if negative { return None; }', ''),
    ('int_zero', 'if v == 0 { return Some(usize(0)); }', ''),
    ('int_max', '      v = v * 10 + d;\n      if v > SAFE_MAX { return None; }', '      v = v * 10 + d;\n      if v > SAFE_MAX { return Some(usize(0)); }'),
    ('int_exp_sign', 'if down { exp = -exp; }', ''),
    ('empty_list', 'if len(rows) == 0 { return None; }\n      return Some', 'return Some'),
    ('row_sep', 'if i > 0 { s = string_push_str(move s, "\\n\\n"); }', 'if i > 0 { s = string_push_str(move s, "\\n"); }'),
    ('lang_en', 's = string_push_str(move s, "\\nAnswer: ");', 's = string_push_str(move s, "\\nanswer: ");'),
    ('break_single', 'if at + 1 < len(text) && text[at + 1] == 10 { return at; }', 'if at < len(text) { return at; }'),
    ('break_step', 'start = end + 2;\n  }', 'start = end + 1;\n  }'),
    ('part_copy', 'copied = end;', 'copied = start;'),
    ('part_prefix', 'if starts_open(part) {', 'if len(part) > 0 {'),
    ('escape_decode', 'else if e == 116 { c = 9; }', 'else if e == 116 { c = 32; }'),
    ('surrogate_join', 'cp = 65536 + (hi - 55296) * 1024 + (lo - 56320);', 'cp = 65536 + (hi - 55296) * 1024;'),
)


def run(cmd, env, *, payload=None, check=True, timeout=600):
    result = subprocess.run(list(map(str, cmd)), cwd=HERE, env=env, input=payload,
                            capture_output=True, text=True, encoding="utf-8", timeout=timeout)
    if check and result.returncode:
        raise RuntimeError(f"{cmd[0]} exited {result.returncode}\n{result.stdout}{result.stderr}")
    return result


def judged_cases(args, scratch, env):
    tail = [args.lair_copy] if args.lair_copy else []
    result = run(["node", HERE / "judge.mjs", "--seed", args.seed, "--random", args.random, *tail], env)
    print(f"judge: Lair {LAIR_COMMIT}, {result.stderr.strip()}")
    expected, inputs = [], []
    known = Counter()
    # Split only on LF. JSON strings can contain U+2028 or U+2029.
    for row in result.stdout.rstrip("\n").split("\n"):
        spec, lair, packet = row.split("\t")
        spec, lair = json.loads(spec), json.loads(lair)
        tag, packet = packet.split(" ", 1)
        # KD-1 / KD-3: the spec lane differs from Lair only past the tape reader limits or past an exact 2^53 - 1 index.
        if spec != lair:
            known["KD"] += 1
        expected.append(spec)
        inputs.append(packet)
    path = scratch / "cases.txt"
    path.write_text("\n".join(inputs) + "\n", encoding="ascii")
    print(f"judge: {len(expected)} cases, known differences {dict(known)}")
    return path, expected, inputs


def signatures(path):
    functions = {}
    for match in re.finditer(r"^(pub )?fn (\w+)(?:<[^>]*>)?\(([^)]*)\)", path.read_text(), re.M):
        public, name, params = match.groups()
        # Normalize borrowing conventions across the source languages.
        params = re.sub(r"(^|,)\s*(take|mut)\s+", r"\1", params)
        params = re.sub(r":\s*ref\s+", ":", params)
        params = re.sub(r"\s+|&", "", params)
        params = re.sub(r"Vec<([^<>]*)>", r"[\1]", params)
        params = re.sub(r"(^|,)_", r"\1", params)
        functions[name] = (bool(public), params)
    return functions


def structure():
    pruv = signatures(HERE / "root.pruv")
    hand = signatures(HERE / "hand/asyncdisp.rs")
    public = lambda fns: [(name, params) for name, (pub, params) in fns.items() if pub]
    pruv_public, hand_public = public(pruv), public(hand)
    shared = pruv.keys() & hand.keys()
    pruv_order = [name for name in pruv if name in shared]
    hand_order = [name for name in hand if name in shared]
    # Internal helpers are language-specific. Keep their differences visible.
    private_diffs = [name for name in dict.fromkeys([*pruv, *hand])
                     if pruv.get(name) != hand.get(name) and
                     not (pruv.get(name, (False,))[0] or hand.get(name, (False,))[0])]
    diff = int(pruv_public != hand_public or pruv_order != hand_order)
    print(f"structure: {len(pruv_public)} public signatures, diff vs hand = {diff} "
          f"(public signatures and shared function order); private differences {private_diffs}")
    if diff:
        print(f"Pruv {pruv_public} / {pruv_order}\nhand {hand_public} / {hand_order}")
    return not diff


def build(root, backend, out, cache, env):
    out.mkdir()
    llvm = backend == "llvm"
    binding, ir = out / "solution.rs", out / "solution.ll"
    compiler = env.get("PRUVC_RS") or shutil.which("pruvc") or REPO / "pruvc-rs/target/release/pruvc"
    rustc = env.get("RUSTC") or shutil.which("rustc") or Path.home() / ".cargo/bin/rustc"
    cmd = [compiler, root, "--manifest", root.with_name("pruv.json"), "--backend", backend,
           "--proof-cache", cache / "proof", "--module-cache", cache / "modules",
           "--emit", "ll" if llvm else "rs", "-o", ir if llvm else binding]
    if llvm:
        cmd += ["--rust-bindings", binding]
    result = run(cmd, env, check=False)
    if result.returncode:
        return None, (result.stdout + result.stderr).strip()

    link, cfg = [], []
    if llvm:
        sys.path.insert(0, str(REPO / "tests"))
        import llvm_lto
        clang = env.get("CLANG") or env.get("PRUV_CLANG") or "clang"
        link = llvm_lto.bench_link_args(clang, ir, REPO / "pruvc/runtime.c", rustc=rustc)
        cfg = ["--cfg", "llvm"]
    harness = out / "main.rs"
    template = (HERE / "harness.rs").read_text()
    harness.write_text(template.replace("@SOL@", str(binding)).replace("@HAND@", str(HERE / "hand/asyncdisp.rs")))
    exe = out / "runner"
    run([rustc, "--edition=2021", "-O", *cfg, harness, "-o", exe, *link], env)
    return exe, ""


def differences(exe, case_data, env, lanes=("hand", "pruv")):
    packet, expected, inputs = case_data
    answers = run([exe, "cases", packet], env).stdout.splitlines()
    if len(answers) != len(expected):
        raise RuntimeError(f"Expected {len(expected)} answers, got {len(answers)}")
    for i, (expect, answer) in enumerate(zip(expected, answers), 1):
        left, right = answer.split("|")
        for lane, value in (("hand", left), ("pruv", right)):
            if lane in lanes and value != expect:
                yield i, inputs[i - 1][:120], lane, expect, value


def unhex(text):
    return re.sub(r"(?:[0-9a-f]{2}){2,}", lambda m: repr(bytes.fromhex(m[0]).decode("utf-8", "replace")), text)


def rejection(log):
    diagnostics = []
    for line in log.splitlines():
        try:
            entry = json.loads(line)
        except json.JSONDecodeError:
            continue
        if isinstance(entry, dict):
            diagnostics.append(entry)
    return next((d["code"] for d in diagnostics if d.get("code") not in (None, "verify_unknown", "verify_resource_limit", "verify_timeout")
                 and d.get("stage") in {"parse", "resolve", "type", "typecheck", "ownership", "verify"}), None)


def mutants(case_data, scratch, env, only=None):
    survivors = []
    chosen = [m for m in MUTANTS if not only or m[0] in only]
    for name, old, new in chosen:
        text = (HERE / "root.pruv").read_text()
        if text.count(old) != 1:
            raise RuntimeError(f"Stale mutant {name}: expected one occurrence of {old!r}")
        directory = scratch / name
        directory.mkdir()
        (directory / "root.pruv").write_text(text.replace(old, new, 1))
        # Package paths are relative to the manifest, so rewrite them for the mutant folder.
        manifest = json.loads((HERE / "pruv.json").read_text())
        for dep in manifest["dependencies"].values():
            dep["path"] = os.path.relpath((HERE / dep["path"]).resolve(), directory.resolve())
        (directory / "pruv.json").write_text(json.dumps(manifest))
        root = directory / "root.pruv"
        exe, log = build(root, "rust", directory / "rust", scratch, env)
        if exe:
            hit = next(differences(exe, case_data, env, lanes=("pruv",)), None)
            status = f"killed by case {hit[0]}" if hit else "SURVIVED"
        else:
            code = rejection(log)
            status = f"killed by compiler ({code})" if code else f"UNRESOLVED compiler failure: {log[:500]}"
        if not status.startswith("killed"):
            survivors.append(name)
        print(f"mutant {name}: {status}", flush=True)
    print(f"mutants: {len(chosen) - len(survivors)}/{len(chosen)} killed; survivors/unresolved {survivors}")
    return not survivors


CELLS = (("display-S", 1000000), ("display-M", 100000), ("display-L", 10000), ("parse-M", 100000))


def cell_packets(args, scratch, env):
    """One packet file per perf cell, from the judge (or --cells-file: the judge's --print-cells output made elsewhere)."""
    if args.cells_file:
        text = args.cells_file.read_text()
    else:
        tail = [args.lair_copy] if args.lair_copy else []
        text = run(["node", HERE / "judge.mjs", "--print-cells", *tail], env).stdout
    paths = {}
    for (cell, _), row in zip(CELLS, text.rstrip("\n").split("\n")):
        paths[cell] = scratch / f"{cell}.txt"
        paths[cell].write_text(row.split("\t")[2].split(" ", 1)[1] + "\n", encoding="ascii")
    return paths


def perf(exe, backend, rounds, env, packets, only=None):
    """Smoke only. Hand and Pruv alternate one measured round per process; each process has its own Linux max RSS."""
    supervisor = (
        "import resource, subprocess, sys; "
        "child = subprocess.run(sys.argv[1:]); "
        "print(resource.getrusage(resource.RUSAGE_CHILDREN).ru_maxrss, file=sys.stderr); "
        "sys.exit(child.returncode)"
    )
    linux = sys.platform == "linux"
    for cell, calls in CELLS:
        if only and cell not in only:
            continue
        rows = {"hand": [], "pruv": []}
        rss = {"hand": 0, "pruv": 0}
        for _ in range(rounds):
            for lane in ("hand", "pruv"):
                command = [exe, "perf", cell, 1, calls, lane, packets[cell]]
                result = run([sys.executable, "-c", supervisor, *command] if linux else command, env, timeout=1800)
                rows[lane].append(json.loads(result.stdout))
                if linux:
                    rss[lane] = max(rss[lane], int(result.stderr.splitlines()[-1]) * 1024)
        metrics = {}
        for lane, data in rows.items():
            times = sorted(r["median_ns"] for r in data)
            metrics[lane] = {"median_ns": times[len(times) // 2], "allocs_per_round": data[-1]["allocs_per_round"],
                             "peak_heap_bytes": max(r["peak_heap_bytes"] for r in data), "max_rss_bytes": rss[lane] or None}
        print(json.dumps({"backend": f"rs/{backend}", "cell": cell, "calls": calls, "rounds": rounds,
                          "ratio_pruv_over_hand": metrics["pruv"]["median_ns"] / max(1, metrics["hand"]["median_ns"]), **metrics}),
              flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--only", choices=("structure", "cases", "mutants", "perf"))
    parser.add_argument("--seed", type=int, default=1)
    parser.add_argument("--random", type=int, default=3000)
    parser.add_argument("--mutant", action="append", help="run only this mutant (repeatable)")
    parser.add_argument("--rounds", type=int, default=9)
    parser.add_argument("--cells", help="comma separated perf cells (default all)")
    parser.add_argument("--lair-copy", type=Path, help="directory containing the pinned Lair src/ tree")
    parser.add_argument("--cells-file", type=Path, help="perf inputs: saved output of `node judge.mjs --print-cells`")
    args = parser.parse_args()
    if args.random < 0 or args.rounds < 1:
        parser.error("random must be nonnegative and rounds must be positive")
    if args.lair_copy:
        args.lair_copy = args.lair_copy.resolve()
    if args.cells_file:
        args.cells_file = args.cells_file.resolve()

    ok = structure() if args.only in (None, "structure") else True
    if args.only == "structure":
        return 0 if ok else 1
    WORK.mkdir(exist_ok=True)
    scratch = Path(tempfile.mkdtemp(prefix="run-", dir=WORK))
    env = {**os.environ, "TMPDIR": str(scratch), "PYTHONDONTWRITEBYTECODE": "1"}
    tempfile.tempdir = str(scratch)
    case_data = judged_cases(args, scratch, env) if args.only != "perf" else None
    packets = cell_packets(args, scratch, env) if args.only == "perf" else None
    if args.only in (None, "cases", "perf"):
        for backend in BACKENDS:
            try:
                exe, log = build(HERE / "root.pruv", backend, scratch / backend, scratch, env)
                if exe is None:
                    raise RuntimeError(log)
                if args.only == "perf":
                    perf(exe, backend, args.rounds, env, packets, args.cells.split(",") if args.cells else None)
                else:
                    diffs = list(differences(exe, case_data, env))
                    print(f"rs/{backend}: {len(case_data[1])} cases, {len(diffs)} unexplained differences")
                    for i, packet, lane, expect, value in diffs[:12]:
                        print(f"case {i} {lane}: {packet[:80]!r}\n  spec  {unhex(expect)[:600]!r}\n  {lane:5} {unhex(value)[:600]!r}")
                    ok &= not diffs
            except (RuntimeError, OSError, subprocess.TimeoutExpired) as exc:
                print(f"rs/{backend}: {exc}", file=sys.stderr)
                ok = False
    if args.only in (None, "mutants"):
        ok &= mutants(case_data, scratch, env, args.mutant)
    return 0 if ok else 1


if __name__ == "__main__":
    try:
        sys.exit(main())
    except (RuntimeError, OSError, subprocess.TimeoutExpired) as error:
        sys.exit(str(error))
