#!/usr/bin/env python3
"""Run the provider-config benchmark on rs/rust and rs/llvm."""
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
LAIR_COMMIT = "b5bfc4fc3"
BACKENDS = ("rust", "llvm")
sys.dont_write_bytecode = True

# Each edit must match one source fragment. Boundaries in judge.mjs exercise these
# even when no random cases are requested.
MUTANTS = (
    ("url_length", "units_over(t, lo, hi, 2048)", "units_over(t, lo, hi, 2049)"),
    ("url_space", "if b <= 32 || b == 127", "if b <= 31 || b == 127"),
    ("url_delete", "|| b == 127 ||", "||"),
    ("url_c1_low", "t[k + 1] >= 128 &&", "t[k + 1] >= 129 &&"),
    ("url_c1_high", "t[k + 1] <= 159", "t[k + 1] <= 158"),
    ("url_no_query", "if t[k] == 63 || t[k] == 35 {", "if t[k] == 35 {"),
    ("url_no_hash", "if t[k] == 63 || t[k] == 35 {", "if t[k] == 63 {"),
    ("out_http", 'string_eq(p.protocol, "http:")', 'string_eq(p.protocol, "http")'),
    ("out_https", 'string_eq(p.protocol, "https:")', 'string_eq(p.protocol, "https")'),
    ("out_user", "if p.has_user || p.has_password", "if p.has_password"),
    ("out_hash", " || p.has_hash {", " {"),
    ("out_hostname", "len(p.hostname) == 0", "len(p.hostname) == 1"),
    ("out_slash", "if t[hi - 1] != 47 { break; }", "if t[hi - 1] != 46 { break; }"),
    ("out_separator", 'string_push_str(move out, "//")', 'string_push_str(move out, "/")'),
    ("local_v", "path[hi - 2] == 118", "path[hi - 2] == 119"),
    ("local_one", "path[hi - 1] == 49", "path[hi - 1] == 50"),
    ("models_max", "if len(models) > 32", "if len(models) > 33"),
    ("models_duplicate", "string_eq(vec_get::<String>(models, j), vec_get::<String>(models, i))", "string_eq(vec_get::<String>(models, j), vec_get::<String>(models, j))"),
    ("build_apikey_models", " || input.models_n > 0", ""),
    ("build_base_given", "(kind == Kind::Custom || input.base_given) && input.address_bad", "kind == Kind::Custom && input.address_bad"),
    ("build_auth_engine", "engine == Engine::Claude && kind == Kind::Custom && auth_some", "engine == Engine::Claude && kind == Kind::Custom"),
    ("build_api_engine", "engine == Engine::Grok && kind == Kind::Custom && api_some", "engine == Engine::Codex && kind == Kind::Custom && api_some"),
    ("head_needs_key", "needs_key: kind == Kind::Custom && input.needs_key", "needs_key: input.needs_key"),
    ("head_default_url", 'let base: String = match input.base_url { None => string_from("http://localhost:11434")', 'let base: String = match input.base_url { None => string_from("http://localhost:11435")'),
    ("read_local", " || (head.kind == Kind::Local && s)", ""),
    ("kind_custom", 'out = cat(move out, "사용자 지정 주소");', 'out = cat(move out, "이 컴퓨터 모델");'),
    ("ids_grok", "if grok {", "if !grok {"),
    ("names_start", "let mut n: i64 = 2;", "let mut n: i64 = 3;"),
    ("names_next", "n + 1);", "n + 2);"),
    ("toml_quote", "if code == 34 {", "if code == 35 {"),
    ("toml_separator", '"\\\\u2029"', '"\\\\u2028"'),
    ("toml_ctl", "} else if code < 32 {", "} else if code < 31 {"),
    ("toml_hex", "if d <= 9 { return 48 + d; }", "if d <= 9 { return 49 + d; }"),
    ("claude_local_token", '"ANTHROPIC_AUTH_TOKEN", "ollama"', '"ANTHROPIC_AUTH_TOKEN", "olama"'),
    ("claude_xapi", "if x_api { env = env_add(move env, \"ANTHROPIC_API_KEY\", k); }", "if !x_api { env = env_add(move env, \"ANTHROPIC_API_KEY\", k); }"),
    ("claude_context_order", '    env = env_add(move env, "MAX_MCP_OUTPUT_TOKENS", tool);\n    env = env_add(move env, "CLAUDE_CODE_FILE_READ_MAX_OUTPUT_TOKENS", tool);', '    env = env_add(move env, "CLAUDE_CODE_FILE_READ_MAX_OUTPUT_TOKENS", tool);\n    env = env_add(move env, "MAX_MCP_OUTPUT_TOKENS", tool);'),
    ("claude_bash", "tool_burst(context) * 3", "tool_burst(context) * 4"),
    ("codex_local_v1", "if link.kind == Kind::Local { url = cat(move url, \"/v1\"); }\n  let url_arg", "if link.kind == Kind::Custom { url = cat(move url, \"/v1\"); }\n  let url_arg"),
    ("codex_limit", "engine_compact_at(1, context)", "engine_compact_at(0, context)"),
    ("grok_context_model", "None => string_eq(vec_get::<String>(link.models, 0), vec_get::<String>(link.models, i)),", "None => false,"),
    ("grok_session", "num(move session, compact_percent_of(known))", "num(move session, compact_percent_of(known) + 1)"),
    ("grok_default", 'toml = toml_into(move toml, vec_get::<String>(ids, 0));', 'toml = toml_into(move toml, vec_get::<String>(link.models, 0));'),
    ("grok_key_default", '"LAIR_PROVIDER_KEY", "ollama"', '"LAIR_PROVIDER_KEY", "olama"'),
    ("murl_local", "if c.kind == Kind::Local || claude {", "if c.kind == Kind::Local && claude {"),
    ("local_compact", "{ return context * 13 / 20; }", "{ return context * 13 / 21; }"),
    ("local_output", "max(256, context / 8)", "max(255, context / 8)"),
    ("light_limit", "local_compact(context) - 21000 < 8000", "local_compact(context) - 21000 < 8001"),
    ("percent_floor", "if n < 0 { return -1 - (-1 - n) / d; }", "if n < 0 { return n / d; }"),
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
        if spec != lair:
            raise RuntimeError(f"Unexplained spec/Lair difference at row {len(expected) + 1}")
        if tag != "-":
            raise RuntimeError(f"Unexpected KD tag {tag}")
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
        params = re.sub(r"\s+|&", "", params)
        functions[name] = (bool(public), params)
    return functions


def structure():
    pruv = signatures(HERE / "root.pruv")
    hand = signatures(HERE / "hand/providercfg.rs")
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
    harness.write_text(template.replace("@SOL@", str(binding)).replace("@HAND@", str(HERE / "hand/providercfg.rs")))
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


CELLS = (("toml_M", 20000), ("grok_M", 20000), ("verdict_M", 200000), ("verdict_L", 200000), ("url_M", 20000),
         ("names_M", 20000), ("claude_M", 200000), ("codex_M", 200000), ("url_tiny", 200000), ("build_tiny", 200000),
         ("host_tiny", 200000), ("murl_tiny", 200000))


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
    parser.add_argument("--lair-copy", type=Path, help="checkout or directory containing the pinned provider-accounts.ts and local-context.ts")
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
                    for diff in diffs[:12]:
                        print(repr(diff)[:500])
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
