#!/usr/bin/env python3
"""Run the chain trail / step title / blocked reasons (LMAP-WW: claim trail, stepTitle, engineTitle, blocked-plan reasons) benchmark on rs/rust and rs/llvm."""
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

# Each edit must match one source fragment; judge.mjs boundaries plus seeded random cases kill them.
MUTANTS = (
 ('line_card_ko', r'''len(p.card_title_ko) + 80 <= 100000000 { o = push_step_title(move o, p.card_title_ko, p.merge, lang)''', r'''len(p.card_title_en) + 80 <= 100000000 { o = push_step_title(move o, p.card_title_en, p.merge, lang)'''),
 ('line_card_en', r'''len(p.card_title_en) + 80 <= 100000000 { o = push_step_title(move o, p.card_title_en, p.merge, lang)''', r'''len(p.card_title_ko) + 80 <= 100000000 { o = push_step_title(move o, p.card_title_ko, p.merge, lang)'''),
 ('line_text_ko', r'''len(p.text_ko) + 3 <= 100000000 { o = push_clipped(move o, p.text_ko, 160)''', r'''len(p.text_en) + 3 <= 100000000 { o = push_clipped(move o, p.text_en, 160)'''),
 ('line_text_en', r'''len(p.text_en) + 3 <= 100000000 { o = push_clipped(move o, p.text_en, 160)''', r'''len(p.text_ko) + 3 <= 100000000 { o = push_clipped(move o, p.text_ko, 160)'''),
 ('line_colon_en', '''string_push_str(move o, ": "); }
        if len(o) + len(p.text_en)''', '''string_push_str(move o, ":"); }
        if len(o) + len(p.text_en)'''),
 ('line_merge_en', r'''push_step_title(move o, p.card_title_en, p.merge, lang)''', r'''push_step_title(move o, p.card_title_en, None, lang)'''),
 ('trim_vt_ff', r'''(9 <= a && a <= 13) || a == 32''', r'''(9 <= a && a <= 10) || a == 32'''),
 ('last_empty', r'''if n == 0 { return true; }''', r'''if n == 0 { return false; }'''),
 ('last_neg', r'''return !string_eq(vec_get::<String>(trail, i64(n - 1)), s);''', r'''return string_eq(vec_get::<String>(trail, i64(n - 1)), s);'''),
 ('last_index', r'''vec_get::<String>(trail, i64(n - 1)), s)''', r'''vec_get::<String>(trail, i64(0)), s)'''),
 ('prev_index', r'''own(vec_get::<String>(v, i64(j)))''', r'''own(vec_get::<String>(v, i64(0)))'''),
 ('ai_clip', r'''clip(t, 60)''', r'''clip(t, 61)'''),
 ('here_clip', r'''here = clip(subview(session_title, start, end), 60);''', r'''here = clip(subview(session_title, start, end), 61);'''),
 ('here_notrim_start', r'''let start: usize = trim_start(session_title, 0, n, false);''', r'''let start: usize = 0;'''),
 ('here_notrim_end', r'''let end: usize = trim_end(session_title, start, n, false);''', r'''let end: usize = n;'''),
 ('here_id_clip', r'''let mut here: String = clip(session_id, 60);''', r'''let mut here: String = clip(session_id, 59);'''),
 ('here_empty_gate', r'''if start < end { here =''', r'''if start <= end { here ='''),
 ('there_clip', r'''let there: String = clip(target_title, 60);''', r'''let there: String = clip(target_title, 61);'''),
 ('here_gate', r'''if last_differs(trail, here) &&''', r'''if true &&'''),
 ('there_gate', r'''if last_differs(trail, there) &&''', r'''if true &&'''),
 ('keep_gate', r'''if count > 8 {''', r'''if count > 9 {'''),
 ('keep_cut', r'''i64(count - 8))''', r'''i64(count - 7))'''),
 ('sent_clip', r'''return clip(title, 120);''', r'''return clip(title, 121);'''),
 ('step_merge_ko', r'''"작업트리 합치기"''', r'''"작업트리 합침"'''),
 ('step_merge_en', r'''"Merge worktree"''', r'''"Merge the worktree"'''),
 ('step_sync_ko', r'''"기준 받기"''', r'''"기준 받음"'''),
 ('step_sync_en', r'''"Pull base"''', r'''"Pull the base"'''),
 ('step_clean_ko', r'''"작업트리 정리"''', r'''"작업트리 정리하기"'''),
 ('step_clean_en', r'''"Clean up worktree"''', r'''"Clean worktree"'''),
 ('step_recheck_ko', r'''"합치기 복구 다시 확인"''', r'''"합치기 복구 확인"'''),
 ('step_recheck_en', r'''"Recheck merge recovery"''', r'''"Recheck merge"'''),
 ('step_clip', r'''return push_clipped(move out, card_title, 60);''', r'''return push_clipped(move out, card_title, 61);'''),
 ('engine_same', r'''if t.same_lang { return own(t.title); }''', r'''if t.same_lang { return own(t.title_ko); }'''),
 ('engine_add_gate', r'''if t.add_project_evidence {''', r'''if !t.add_project_evidence {'''),
 ('engine_add_ko', r'''string_from("프로젝트 등록")''', r'''string_from("프로젝트 추가")'''),
 ('engine_add_en', r'''string_from("Register project")''', r'''string_from("Register a project")'''),
 ('engine_ko', r'''Lang::Ko => { return own(t.title_ko); },''', r'''Lang::Ko => { return own(t.title_en); },'''),
 ('engine_en', r'''Lang::En => { return own(t.title_en); },''', r'''Lang::En => { return own(t.title_ko); },'''),
 ('line_sep', r'''o = string_push_str(move o, " / ");''', r'''o = string_push_str(move o, "/");'''),
 ('line_n', r'''string_push_int(move o, i64(p.n))''', r'''string_push_int(move o, i64(k + 1))'''),
 ('line_dot', r'''string_push_str(move o, ". ");''', r'''string_push_str(move o, ".");'''),
 ('line_colon_ko', r'''if len(o) + 2 <= 100000000 { o = string_push_str(move o, ": "); }
        if len(o) + len(p.text_ko)''', r'''if len(o) + 2 <= 100000000 { o = string_push_str(move o, ":"); }
        if len(o) + len(p.text_ko)'''),
 ('line_clip_ko', r'''push_clipped(move o, p.text_ko, 160)''', r'''push_clipped(move o, p.text_ko, 161)'''),
 ('line_clip_en', r'''push_clipped(move o, p.text_en, 160)''', r'''push_clipped(move o, p.text_en, 161)'''),
 ('line_merge', r'''push_step_title(move o, p.card_title_ko, p.merge, lang)''', r'''push_step_title(move o, p.card_title_ko, None, lang)'''),
 ('blocked_empty', r'''if len(ps) == 0 || !all_i18n(ps) { return None; }''', r'''if !all_i18n(ps) { return None; }'''),
 ('blocked_i18n', r'''if len(ps) == 0 || !all_i18n(ps) { return None; }''', r'''if len(ps) == 0 { return None; }'''),
 ('i18n_first', r'''if !p.has_i18n { return false; }''', r'''if !p.has_i18n && k == 0 { return false; }'''),
 ('i18n_neg', r'''if !p.has_i18n { return false; }''', r'''if p.has_i18n { return false; }'''),
 ('whole_ko', r'''clip(view(ko_all), 300)''', r'''clip(view(ko_all), 301)'''),
 ('whole_en', r'''clip(view(en_all), 300)''', r'''clip(view(en_all), 301)'''),
 ('clip_cut', r'''if max > 0 { cut = max - 1; }''', r'''if max > 0 { cut = max; }'''),
 ('clip_astral_over', r'''if c >= 240 { units = units + 2; } else { units = units + 1; }''', r'''units = units + 1;'''),
 ('clip_astral_prefix', r'''let w: usize = if c >= 240 { 2 } else { 1 };''', r'''let w: usize = 1;'''),
 ('trim_nbsp', r'''a == 194 && b[i + 1] == 160''', r'''a == 194 && b[i + 1] == 161'''),
 ('trim_bom', r'''|| (a == 239 && middle == 187 && c == 191) { return 3; }''', r'''|| false { return 3; }'''),
 ('trim_ideo', r'''(a == 227 && middle == 128 && c == 128)''', r'''(a == 227 && middle == 128 && c == 129)'''),
 ('trim_end_space', r'''let width: usize = space_before(text, lo, end, wide);
        if width == 0 { break; }''', r'''let width: usize = 0;
        if width == 0 { break; }'''),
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
    expected, inputs, pruv_off = [], [], []
    kinds, known = Counter(), Counter()
    # Split only on LF. JSON strings can contain U+2028 or U+2029.
    for row in result.stdout.rstrip("\n").split("\n"):
        spec, lair, packet = row.split("\t")
        spec, lair = json.loads(spec), json.loads(lair)
        tag, kind, _ = (packet + " ").split(" ", 2)
        # KD-clip (a clip cut inside an astral pair: Lair keeps a lone high surrogate, the port drops the char): the spec lane cuts at a
        # whole character; every other row must agree.
        tags = [] if tag == "-" else tag.split(",")
        if (spec != lair) != bool(tags) or any(t != "KD-clip" for t in tags):
            raise RuntimeError(f"Unexplained spec/Lair difference at row {len(expected) + 1} (tag {tag})")
        for t in tags:
            known[t] += 1
        expected.append("x" + spec.encode("utf-8").hex())
        inputs.append(packet.split(" ", 1)[1])
        pruv_off.append(False)
        kinds[kind] += 1
    path = scratch / "cases.txt"
    path.write_text("\n".join(inputs) + "\n", encoding="ascii")
    print(f"judge: {len(expected)} cases {dict(kinds)}, known differences {dict(known)}")
    return path, expected, inputs, pruv_off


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
    hand = signatures(HERE / "hand/chaintrail.rs")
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
    harness.write_text(template.replace("@SOL@", str(binding)).replace("@HAND@", str(HERE / "hand/chaintrail.rs")))
    exe = out / "runner"
    run([rustc, "--edition=2021", "-O", *cfg, harness, "-o", exe, *link], env)
    return exe, ""


def differences(exe, case_data, env, lanes=("hand", "pruv")):
    packet, expected, inputs, pruv_off = case_data
    answers = run([exe, "cases", packet], env).stdout.splitlines()
    if len(answers) != len(expected):
        raise RuntimeError(f"Expected {len(expected)} answers, got {len(answers)}")
    for i, (expect, answer) in enumerate(zip(expected, answers), 1):
        left, right = answer.split("|")
        for lane, value in (("hand", left), ("pruv", right)):
            if lane in lanes and value != expect and not (lane == "pruv" and pruv_off[i - 1]):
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
            hit = next(differences(exe, case_data, env, lanes=("pruv",)), None)
            status = f"killed by case {hit[0]}" if hit else "SURVIVED"
        else:
            code = rejection(log)
            status = f"killed by compiler ({code})" if code else f"UNRESOLVED compiler failure: {log[:500]}"
        if not status.startswith("killed"):
            survivors.append(name)
        print(f"mutant {name}: {status}", flush=True)
    print(f"mutants: {len(MUTANTS) - len(survivors)}/{len(MUTANTS)} killed; survivors/unresolved {survivors}")
    return not survivors


CELLS = (("chain_trail_S", 1000000), ("chain_trail_M", 100000), ("step_title_S", 1000000), ("engine_title_S", 1000000),
         ("blocked_reasons_M", 10000), ("blocked_reasons_L", 1000))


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
    parser.add_argument("--lair-copy", type=Path, help="checkout or directory containing the pinned src/backend/app-actions.ts")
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
