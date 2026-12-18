#!/usr/bin/env python3
"""Run the sync push / pull / folder name (LMAP-UY) benchmark on rs/rust and rs/llvm."""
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
LAIR_COMMIT = "8abc683d7"
BACKENDS = ("rust", "llvm")
sys.dont_write_bytecode = True

# Each edit must match one source fragment. Boundaries in judge.mjs exercise these
# even when no random cases are requested.
MUTANTS = (
    ('wa_setting', 'return match kind { Kind::Setting => settings, _ => records };', 'return match kind { Kind::Setting => records, _ => settings };'),
    ('ns_kind', 'return kind == Kind::Session && wanted(kind, false, records) && live && !synced;', 'return kind == Kind::Folder && wanted(kind, false, records) && live && !synced;'),
    ('ns_live', '&& live && !synced;', '&& !live && !synced;'),
    ('ns_synced', '&& live && !synced;', '&& live && synced;'),
    ('ns_records', 'wanted(kind, false, records)', 'wanted(kind, false, true)'),
    ('pa_hold_and', 'if row.reconciling && row.vault_has {', 'if row.reconciling || row.vault_has {'),
    ('pa_hold_vault', 'if row.reconciling && row.vault_has {', 'if row.reconciling {'),
    ('pa_skip_none', 'None => { return Act::Skip; },\n      Some(_) => {}', 'None => {},\n      Some(_) => { return Act::Skip; }'),
    ('pa_present', 'if !row.present {\n    return Act::Done;', 'if row.present {\n    return Act::Done;'),
    ('pa_same_eq', 'if string_eq(c, h) {\n            return Act::Same;', 'if !string_eq(c, h) {\n            return Act::Same;'),
    ('pa_hash_none', '        },\n        None => {}\n      }\n    },', '        },\n        None => { return Act::Same; }\n      }\n    },'),
    ('pa_cur_none', '    },\n    None => {}\n  }\n  return Act::Bump;', '    },\n    None => { return Act::Same; }\n  }\n  return Act::Bump;'),
    ('pa_bump', '  return Act::Bump;\n}', '  return Act::Same;\n}'),
    ('pb_kind', 'return kind == Kind::Session && attachments && live;', 'return kind == Kind::Folder && attachments && live;'),
    ('pb_att', 'kind == Kind::Session && attachments && live;', 'kind == Kind::Session && attachments || live;'),
    ('pb_live', 'kind == Kind::Session && attachments && live;', 'kind == Kind::Session && attachments;'),
    ('vb_sat', 'if n < 9007199254740991 { n = n + 1; }', 'n = n + 1;'),
    ('vb_sat_le', 'if n < 9007199254740991 { n = n + 1; }', 'if n < 9007199254740990 { n = n + 1; }'),
    ('vb_found', 'if string_eq(e.device, me) {\n        found = true;', 'if !string_eq(e.device, me) {\n        found = true;'),
    ('vb_new', 'Ver { device: own(me), n: 1 }', 'Ver { device: own(me), n: 2 }'),
    ('vb_not_found', '  if !found {', '  if found {'),
    ('vb_copy', 'out = vec_push::<Ver>(move out, copy_ver(vec_get::<Ver>(l, i)));', 'out = vec_push::<Ver>(move out, Ver { device: own(me), n: 0 });'),
    ('ex_len', 'if len(mine) != len(config) {\n    return false;', 'if len(mine) < len(config) {\n    return false;'),
    ('ex_cmp', 'if !string_eq(vec_get::<String>(mine, i), vec_get::<String>(config, i)) {', 'if string_eq(vec_get::<String>(mine, i), vec_get::<String>(config, i)) {'),
    ('md_bumped', 'return bumped > 0 || stale', 'return bumped > 1 || stale'),
    ('md_stale', '|| stale || !has_mine', '|| !has_mine'),
    ('md_mine', '|| !has_mine || !name_same', '|| has_mine || !name_same'),
    ('md_name', '|| !name_same || !excluded_ok;', '|| name_same || !excluded_ok;'),
    ('md_excl', '|| !excluded_ok;', '|| excluded_ok;'),
    ('lp_and', 'return bumped > 0 || done > 0;', 'return bumped > 0 && done > 0;'),
    ('lp_done', 'return bumped > 0 || done > 0;', 'return bumped > 0 || done > 1;'),
    ('rk_order', 'Kind::Setting => 0, Kind::Folder => 1, Kind::Session => 2 };', 'Kind::Setting => 0, Kind::Folder => 2, Kind::Session => 1 };'),
    ('rk_setting', 'Kind::Setting => 0, Kind::Folder => 1,', 'Kind::Setting => 3, Kind::Folder => 1,'),
    ('bk_rank', 'if ra < rb { return -1; }', 'if ra > rb { return -1; }'),
    ('bk_id', 'if ra > rb { return 1; }\n  return str_cmp(a.id, b.id);', 'if ra > rb { return 1; }\n  return str_cmp(b.id, a.id);'),
    ('wi_len', 'if n != len(w) {\n    return false;', 'if n < len(w) {\n    return false;'),
    ('wi_byte', 'if t[i] != w[i] {', 'if t[i] == w[i] {'),
    ('ka_folder', 'if word_is(t, n, "folder") { return Some(Kind::Folder); }', 'if word_is(t, n, "folder") { return Some(Kind::Session); }'),
    ('ka_setting', 'word_is(t, n, "setting")', 'word_is(t, n, "settings")'),
    ('ka_session', 'if word_is(t, n, "session") { return Some(Kind::Session); }', 'if word_is(t, n, "session") { return Some(Kind::Folder); }'),
    ('ib_digit', '(c >= 48 && c <= 57)', '(c >= 49 && c <= 57)'),
    ('ib_upper', '(c >= 65 && c <= 90)', '(c >= 65 && c <= 89)'),
    ('ib_lower', '(c >= 97 && c <= 122)', '(c >= 97 && c <= 121)'),
    ('ib_underscore', 'c == 95 ||', 'c == 94 ||'),
    ('ib_dash', '|| c == 45;', '|| c == 44;'),
    ('sid_min', 'if n < 1 || n > 64 {', 'if n < 0 || n > 64 {'),
    ('sid_max', 'if n < 1 || n > 64 {', 'if n < 1 || n > 65 {'),
    ('sid_from', 'session_id_ok(e, at + 1)', 'session_id_ok(e, at)'),
    ('po_find', 'find_byte(e, 58, 0, n)', 'find_byte(e, 59, 0, n)'),
    ('po_kind', '(k != Kind::Session || session_id_ok(e, at + 1))', '(k != Kind::Folder || session_id_ok(e, at + 1))'),
    ('po_wanted', 'if wanted(k, settings, records) &&', 'if wanted(k, records, settings) &&'),
    ('po_id', 'Key { kind: k, id: own(subview(e, at + 1, n)) }', 'Key { kind: k, id: own(subview(e, at, n)) }'),
    ('po_sort', 'vec_sort_by::<Key>(inout out, by_key);', 'let _s: i64 = 0;'),
    ('sd_cmp', 'return str_cmp(a.device, b.device);', 'return str_cmp(b.device, a.device);'),
    ('sd_sort', 'vec_sort_by::<Cand>(inout out, by_device);', 'let _s: i64 = 0;'),
    ('lw_off', 'string_push_char(move out, s[i] + 32);', 'string_push_char(move out, s[i] + 33);'),
    ('lw_hi', 's[i] <= 90 {', 's[i] <= 89 {'),
    ('lw_lo', 's[i] >= 65 &&', 's[i] >= 66 &&'),
    ('lw_tail', 'out = string_push_str(move out, subview(s, start, n));', 'out = string_push_str(move out, subview(s, 0, 0));'),
    ('fn_start', 'let mut n: i64 = 2;\n  let mut out: String = string_new();', 'let mut n: i64 = 3;\n  let mut out: String = string_new();'),
    ('fn_width', 'if n < 10 { 2 }', 'if n < 10 { 3 }'),
    ('fn_trim', 'let end: i64 = trim_end(name, 0, cut);', 'let end: i64 = cut;'),
    ('fn_cut', '60 - width', '61 - width'),
    ('fn_space', 'string_push_char(move out, 32);', 'string_push_char(move out, 95);'),
    ('fn_taken', 'if !set_contains::<String>(taken, string_to_str(low)) {', 'if true {'),
    ('ff_auto', 'if !f.auto && len(f.name) <= 1073741824 {', 'if len(f.name) <= 1073741824 {'),
    ('ff_group', 'own(string_to_str(low)), next);\n          next = next + 1;', 'own(string_to_str(low)), next);\n          next = next + 0;'),
    ('ff_taken', 'let _fresh: bool = set_insert::<String>(inout taken, move low);', 'let _fresh: bool = false;'),
    ('ff_sort', 'vec_sort_by::<Item>(inout items, by_item);', 'let _s: i64 = 0;'),
    ('bi_group', 'if a.g < b.g { return -1; }', 'if a.g > b.g { return -1; }'),
    ('bi_id', 'if a.g > b.g { return 1; }\n  return str_cmp(a.id, b.id);', 'if a.g > b.g { return 1; }\n  return str_cmp(b.id, a.id);'),
    ('ff_first', 'let mut e: usize = k + 1;', 'let mut e: usize = k;'),
    ('ff_added', 'let _fresh: bool = set_insert::<String>(inout taken, own(string_to_str(lower(string_to_str(name)))));', 'let _fresh: bool = false;'),
    ('ff_run', 'vec_get::<Item>(items, e).g == g\n', 'vec_get::<Item>(items, e).g >= g\n'),
    ('cu_lead', 'if c >= 240 { return 2; }', 'if c >= 241 { return 2; }'),
    ('cu_cont', 'if c >= 128 && c < 192 { return 0; }', 'if c >= 128 && c < 160 { return 0; }'),
    ('cu_over', 'if units > max {\n        return cut;', 'if units >= max {\n        return cut;'),
    ('cu_end', 'if units <= max {\n    return to;', 'if units < max {\n    return to;'),
    ('js_space_set', 'return c == 32 || (c >= 9 && c <= 13);', 'return c == 32 || (c >= 9 && c <= 12);'),
    ('trim_end_space', 'while i > from && js_space(raw[i - 1])', 'while i > from && raw[i - 1] == 32'),
)


def run(cmd, env, *, payload=None, check=True, timeout=600):
    result = subprocess.run(list(map(str, cmd)), cwd=HERE, env=env, input=payload,
                            capture_output=True, text=True, encoding="utf-8", timeout=timeout)
    if check and result.returncode:
        raise RuntimeError(f"{cmd[0]} exited {result.returncode}\n{result.stdout}{result.stderr}")
    return result


def source_text(copy, path, env):
    if copy:
        return (copy / path).read_text(encoding="utf-8")
    repo = env.get("LAIR_REPO", Path.home() / "Projects/lair")
    return run(["git", "-C", repo, "show", f"{LAIR_COMMIT}:{path}"], env).stdout


def judged_cases(args, scratch, env):
    judge = ["node", HERE / "judge.mjs"]
    tail = [args.lair_copy] if args.lair_copy else []
    cuts = json.loads(run([*judge, "--print-cuts", *tail], env).stdout)
    files = {}
    for path, cut in cuts:
        lines = files.setdefault(path, source_text(args.lair_copy, path, env).split("\n"))
        piece = cut.split("\n")
        if not cut or not any(lines[i:i + len(piece)] == piece for i in range(len(lines))):
            raise RuntimeError(f"Nonconsecutive Lair cut {piece[0]!r}")
    print(f"judge: {len(cuts)} consecutive cuts from Lair {LAIR_COMMIT}")

    result = run([*judge, "--seed", args.seed, "--random", args.random, *tail], env)
    expected, inputs = [], []
    kinds, known = Counter(), Counter()
    # Split only on LF. JSON strings can contain U+2028 or U+2029.
    for row in result.stdout.rstrip("\n").split("\n"):
        spec, lair, packet = row.split("\t")
        spec, lair = json.loads(spec), json.loads(lair)
        tag, kind, _ = (packet + " ").split(" ", 2)
        if (spec != lair) != (tag != "-"):
            raise RuntimeError(f"Unexplained spec/Lair difference at row {len(expected) + 1} (tag {tag})")
        if tag != "-":
            known[tag] += 1
        expected.append("x" + spec.encode("utf-8").hex())
        inputs.append(packet.split(" ", 1)[1])
        kinds[kind] += 1
    path = scratch / "cases.txt"
    path.write_text("\n".join(inputs) + "\n", encoding="ascii")
    print(f"judge: {len(expected)} cases {dict(kinds)}, known differences {dict(known)}")
    return path, expected, inputs


def signatures(path):
    functions = {}
    for match in re.finditer(r"^(pub )?fn (\w+)\(([^)]*)\)", path.read_text(), re.M):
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
    hand = signatures(HERE / "hand/syncpush.rs")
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
    harness.write_text(template.replace("@SOL@", str(binding)).replace("@HAND@", str(HERE / "hand/syncpush.rs")))
    exe = out / "runner"
    run([rustc, "--edition=2021", "-O", *cfg, harness, "-o", exe, *link], env)
    return exe, ""


def differences(exe, case_data, env, lanes=("hand", "pruv"), timeout=600):
    packet, expected, inputs = case_data
    answers = run([exe, "cases", packet], env, timeout=timeout).stdout.splitlines()
    if len(answers) != len(expected):
        raise RuntimeError(f"Expected {len(expected)} answers, got {len(answers)}")
    for i, (expect, answer) in enumerate(zip(expected, answers), 1):
        left, right = answer.split("|")
        for lane, value in (("hand", left), ("pruv", right)):
            if lane in lanes and value != expect:
                yield i, inputs[i - 1][:120], lane, expect, value


def unhex(text):
    return bytes.fromhex(text[1:]).decode("utf-8", "replace") if text.startswith("x") else text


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


def mutants(case_data, scratch, env):
    source = (HERE / "root.pruv").read_text()
    survivors = []
    for name, old, new in MUTANTS:
        if source.count(old) != 1:
            raise RuntimeError(f"Stale mutant {name}: expected one occurrence of {old!r}")
        directory = scratch / name
        directory.mkdir()
        root = directory / "root.pruv"
        root.write_text(source.replace(old, new, 1))
        shutil.copyfile(HERE / "pruv.json", directory / "pruv.json")
        exe, log = build(root, "rust", directory / "rust", scratch, env)
        if exe:
            try:
                hit = next(differences(exe, case_data, env, lanes=("pruv",), timeout=90), None)
                status = f"killed by case {hit[0]}" if hit else "SURVIVED"
            except RuntimeError as crash:
                status = f"killed by crash ({str(crash).splitlines()[0][:80]})"
            except subprocess.TimeoutExpired:
                status = "killed by timeout (the mutant never finishes a case the original answers at once)"
        else:
            code = rejection(log)
            status = f"killed by compiler ({code})" if code else f"UNRESOLVED compiler failure: {log[:500]}"
        if not status.startswith("killed"):
            survivors.append(name)
        print(f"mutant {name}: {status}", flush=True)
    print(f"mutants: {len(MUTANTS) - len(survivors)}/{len(MUTANTS)} killed; survivors/unresolved {survivors}")
    return not survivors


CELLS = (("push_act_M", 100), ("bump_M", 200000), ("order_M", 50), ("order_L", 5), ("folders_M", 20), ("due_tiny", 1000000))


def perf(exe, backend, rounds, env, only=None):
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
                command = [exe, "perf", cell, 1, calls, lane]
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
    parser.add_argument("--rounds", type=int, default=9)
    parser.add_argument("--cells", help="comma separated perf cells (default all)")
    parser.add_argument("--lair-copy", type=Path, help="checkout or directory containing the pinned src/backend/sync-engine.ts")
    args = parser.parse_args()
    if args.random < 0 or args.rounds < 1:
        parser.error("random must be nonnegative and rounds must be positive")
    if args.lair_copy:
        args.lair_copy = args.lair_copy.resolve()

    ok = structure() if args.only in (None, "structure") else True
    if args.only == "structure":
        return 0 if ok else 1
    WORK.mkdir(exist_ok=True)
    scratch = Path(tempfile.mkdtemp(prefix="run-", dir=WORK))
    env = {**os.environ, "TMPDIR": str(scratch), "PYTHONDONTWRITEBYTECODE": "1"}
    tempfile.tempdir = str(scratch)
    case_data = judged_cases(args, scratch, env) if args.only != "perf" else None
    if args.only in (None, "cases", "perf"):
        for backend in BACKENDS:
            try:
                exe, log = build(HERE / "root.pruv", backend, scratch / backend, scratch, env)
                if exe is None:
                    raise RuntimeError(log)
                if args.only == "perf":
                    perf(exe, backend, args.rounds, env, args.cells.split(",") if args.cells else None)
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
        ok &= mutants(case_data, scratch, env)
    return 0 if ok else 1


if __name__ == "__main__":
    try:
        sys.exit(main())
    except (RuntimeError, OSError, subprocess.TimeoutExpired) as error:
        sys.exit(str(error))
