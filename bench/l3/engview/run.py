#!/usr/bin/env python3
"""Run the phone engine status projection (LMAP-WR: putLogoutNote, engineOf, enginesOf) benchmark on rs/rust and rs/llvm."""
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

# Each edit must match one source fragment. Boundaries in judge.mjs exercise these
# even when no random cases are requested.
MUTANTS = (
    ('avail_true', 'if e.available { o = lit(move o, "true"); } else { o = lit(move o, "false"); }', 'if !e.available { o = lit(move o, "true"); } else { o = lit(move o, "false"); }'),
    ('detail_scrub', 'o = scrubbed_val(move o, e.detail);', 'o = text_val(move o, e.detail);'),
    ('detail_key', 'o = lit(move o, ",\\"detail\\":");\n  o = scrubbed_val', 'o = lit(move o, ",\\"details\\":");\n  o = scrubbed_val'),
    ('min_version', 'o = text_val(move o, e.minimum_version);', 'o = text_val(move o, e.detail);'),
    ('detail_i18n_scrub', 'o = put_i18n(move o, ",\\"detailI18n\\":", e.detail_i18n, true);', 'o = put_i18n(move o, ",\\"detailI18n\\":", e.detail_i18n, false);'),
    ('detail_i18n_drop', '  o = put_i18n(move o, ",\\"detailI18n\\":", e.detail_i18n, true);\n', ''),
    ('logout_scrub', 'o = scrubbed_val(move o, t);\n    o = put_i18n(move o, ",\\"logoutNoteI18n\\":", i18n, true);', 'o = text_val(move o, t);\n    o = put_i18n(move o, ",\\"logoutNoteI18n\\":", i18n, true);'),
    ('logout_i18n_scrub', 'o = put_i18n(move o, ",\\"logoutNoteI18n\\":", i18n, true);', 'o = put_i18n(move o, ",\\"logoutNoteI18n\\":", i18n, false);'),
    ('logout_engine_order', '  o = put_logout_note(move o, e.logout_note, e.logout_note_i18n);\n  o = put(move o, ",\\"version\\":", e.version);', '  o = put(move o, ",\\"version\\":", e.version);\n  o = put_logout_note(move o, e.logout_note, e.logout_note_i18n);'),
    ('version_put', 'o = put(move o, ",\\"version\\":", e.version);', 'o = put_scrubbed(move o, ",\\"version\\":", e.version);'),
    ('account_raw', 'o = put_raw(move o, ",\\"account\\":", e.account_json);', 'o = put(move o, ",\\"account\\":", e.account_json);'),
    ('models_key', 'o = put_raw(move o, ",\\"models\\":", e.models_json);', 'o = put_raw(move o, ",\\"model\\":", e.models_json);'),
    ('default_model', 'o = put(move o, ",\\"defaultModel\\":", e.default_model);', 'o = put(move o, ",\\"defaultModel\\":", e.version);'),
    ('capabilities', 'o = put_raw(move o, ",\\"capabilities\\":", e.capabilities_json);', 'o = put_raw(move o, ",\\"capabilities\\":", e.limits_json);'),
    ('limit_resets', 'o = put(move o, ",\\"limitResetsAt\\":", e.limit_resets_at);', 'o = put(move o, ",\\"limitResetsAt\\":", e.checked_at);'),
    ('checked_at', 'o = put(move o, ",\\"checkedAt\\":", e.checked_at);', 'o = put_scrubbed(move o, ",\\"checkedAt\\":", e.checked_at);'),
    ('limits', 'o = put_raw(move o, ",\\"limits\\":", e.limits_json);', 'o = put_raw(move o, ",\\"limits\\":", e.capabilities_json);'),
    ('app_login', 'o = put_opt_bool(move o, ",\\"appLogin\\":", e.app_login);', ''),
    ('login_raw', 'o = put_raw(move o, ",\\"login\\":", e.login_json);\n  if let Some(a) = e.accounts', 'o = put(move o, ",\\"login\\":", e.login_json);\n  if let Some(a) = e.accounts'),
    ('accounts_gate', 'if let Some(a) = e.accounts { o = push_accounts(move o, a.items); }', 'if let Some(a) = e.accounts { if len(a.items) > 0 { o = push_accounts(move o, a.items); } }'),
    ('accounts_comma', 'o = lit(move o, ",\\"accounts\\":[");\n  for i in 0..len(items)\n    invariant len(o) >= len(out) && len(o) <= 549755813888\n  {\n    if i > 0 { o = lit(move o, ","); }', 'o = lit(move o, ",\\"accounts\\":[");\n  for i in 0..len(items)\n    invariant len(o) >= len(out) && len(o) <= 549755813888\n  {'),
    ('version_full', 'o = put(move o, ",\\"versionFull\\":", e.version_full);', 'o = put(move o, ",\\"versionFull\\":", e.version);'),
    ('channel_key', 'o = lit(move o, ",\\"channel\\":");', 'o = lit(move o, ",\\"chan\\":");'),
    ('order_sandbox', 'if let Some(s) = e.sandbox { o = push_sandbox(move o, s); }\n  if let Some(s) = e.source { o = push_source(move o, s); }', 'if let Some(s) = e.source { o = push_source(move o, s); }\n  if let Some(s) = e.sandbox { o = push_sandbox(move o, s); }'),
    ('install_drop', 'if let Some(i) = e.install { o = push_install(move o, i); }', ''),
    ('binary_drop', 'if let Some(b) = e.binary_path { o = push_binary_path(move o, b); }', ''),
    ('acc_detail_scrub', 'o = lit(move o, ",\\"detail\\":");\n  o = text_val(move o, a.detail);', 'o = lit(move o, ",\\"detail\\":");\n  o = scrubbed_val(move o, a.detail);'),
    ('acc_detail_i18n_scrub', 'o = put_i18n(move o, ",\\"detailI18n\\":", a.detail_i18n, false);', 'o = put_i18n(move o, ",\\"detailI18n\\":", a.detail_i18n, true);'),
    ('acc_used_by', 'o = uint_val(move o, a.used_by);', 'o = uint_val(move o, 0);'),
    ('acc_engine', 'o = text_val(move o, a.engine);', 'o = text_val(move o, a.id);'),
    ('acc_created', 'o = text_val(move o, a.created_at);', 'o = text_val(move o, a.name);'),
    ('acc_available', 'o = put_bool(move o, ",\\"available\\":", a.available);', 'o = put_bool(move o, ",\\"available\\":", !a.available);'),
    ('acc_email', 'o = put(move o, ",\\"email\\":", a.email);', 'o = put(move o, ",\\"email\\":", a.plan);'),
    ('acc_models', 'o = put_raw(move o, ",\\"models\\":", a.models_json);', 'o = put_raw(move o, ",\\"models\\":", a.limits_json);'),
    ('acc_checked', 'o = put(move o, ",\\"checkedAt\\":", a.checked_at);', 'o = put(move o, ",\\"checkedAt\\":", a.limit_resets_at);'),
    ('acc_login', 'o = put_raw(move o, ",\\"login\\":", a.login_json);', ''),
    ('acc_provider_before_login', 'if let Some(p) = a.provider { o = push_provider(move o, p); }\n  o = put_opt_bool', 'o = put_opt_bool'),
    ('acc_has_key', 'o = put_opt_bool(move o, ",\\"hasKey\\":", a.has_key);', 'if let Some(b) = a.has_key { if b { o = lit(move o, ",\\"hasKey\\":true"); } }'),
    ('acc_credit', 'if a.credit_use { o = lit(move o, ",\\"creditUse\\":true"); }', 'if !a.credit_use { o = lit(move o, ",\\"creditUse\\":true"); }'),
    ('prov_base_url', 'o = put(move o, ",\\"baseUrl\\":", p.base_url);', 'o = put_scrubbed(move o, ",\\"baseUrl\\":", p.base_url);'),
    ('prov_auth', 'o = lit(move o, ",\\"auth\\":");\n    o = push_pauth(move o, a);', 'o = lit(move o, ",\\"auth\\":");\n    o = lit(move o, "\\"bearer\\"");'),
    ('prov_api_key', 'o = lit(move o, ",\\"api\\":");', 'o = lit(move o, ",\\"apiKind\\":");'),
    ('prov_models_comma', 'if i > 0 { o = lit(move o, ","); }\n    o = text_val(move o, vec_get::<ModelName>(p.models, i).name);', 'o = text_val(move o, vec_get::<ModelName>(p.models, i).name);'),
    ('prov_needs_key', 'o = put_bool(move o, ",\\"needsKey\\":", p.needs_key);', 'o = put_bool(move o, ",\\"needsKey\\":", !p.needs_key);'),
    ('latest_version_comma', 'o = text_val(move o, t);\n    o = lit(move o, ",");\n  }\n  o = put_bool(move o, "\\"newer\\":"', 'o = text_val(move o, t);\n  }\n  o = put_bool(move o, "\\"newer\\":"'),
    ('latest_newer', 'o = put_bool(move o, "\\"newer\\":", l.newer);', 'o = put_bool(move o, "\\"newer\\":", !l.newer);'),
    ('latest_checked', 'o = text_val(move o, l.checked_at);', 'o = text_val(move o, "");'),
    ('latest_problem_scrub', 'o = put_scrubbed(move o, ",\\"problem\\":", l.problem);', 'o = put(move o, ",\\"problem\\":", l.problem);'),
    ('latest_problem_i18n_scrub', 'o = put_i18n(move o, ",\\"problemI18n\\":", l.problem_i18n, true);', 'o = put_i18n(move o, ",\\"problemI18n\\":", l.problem_i18n, false);'),
    ('latest_problem_gate', 'match l.problem {\n    Some(t) => { o = put_i18n(move o, ",\\"problemI18n\\":"', 'match l.version {\n    Some(t) => { o = put_i18n(move o, ",\\"problemI18n\\":"'),
    ('update_ok', 'o = put_bool(move o, ",\\"update\\":{\\"ok\\":", u.ok);', 'o = put_bool(move o, ",\\"update\\":{\\"ok\\":", !u.ok);'),
    ('update_text_scrub', 'o = scrubbed_val(move o, u.text);', 'o = text_val(move o, u.text);'),
    ('update_i18n_scrub', 'o = put_i18n(move o, ",\\"textI18n\\":", u.text_i18n, true);', 'o = put_i18n(move o, ",\\"textI18n\\":", u.text_i18n, false);'),
    ('update_from', 'o = put(move o, ",\\"from\\":", u.from);', 'o = put_scrubbed(move o, ",\\"from\\":", u.from);'),
    ('update_to', 'o = put(move o, ",\\"to\\":", u.to);', 'o = put(move o, ",\\"to\\":", u.from);'),
    ('sandbox_cause', 'o = push_sb_cause(move o, s.cause);', 'o = push_sb_cause(move o, SbCause::OtherCause);'),
    ('sandbox_scrub', 'o = lit(move o, ",\\"text\\":");\n  o = scrubbed_val(move o, s.text);', 'o = lit(move o, ",\\"text\\":");\n  o = text_val(move o, s.text);'),
    ('sandbox_i18n_scrub', 'o = put_i18n(move o, ",\\"textI18n\\":", s.text_i18n, true);', 'o = put_i18n(move o, ",\\"textI18n\\":", s.text_i18n, false);'),
    ('source_label_scrub', 'o = lit(move o, ",\\"label\\":");\n  o = text_val(move o, s.label);', 'o = lit(move o, ",\\"label\\":");\n  o = scrubbed_val(move o, s.label);'),
    ('source_i18n_scrub', 'o = put_i18n(move o, ",\\"labelI18n\\":", s.label_i18n, false);', 'o = put_i18n(move o, ",\\"labelI18n\\":", s.label_i18n, true);'),
    ('source_by', 'o = push_by(move o, s.by);', 'o = push_by(move o, By::App);'),
    ('bin_from', 'o = push_bin_from(move o, b.from);', 'o = push_bin_from(move o, BinFrom::Auto);'),
    ('bin_path_scrub', 'o = text_val(move o, b.path);', 'o = scrubbed_val(move o, b.path);'),
    ('install_action', 'if i.update { o = lit(move o, ",\\"action\\":\\"update\\""); }', 'if !i.update { o = lit(move o, ",\\"action\\":\\"update\\""); }'),
    ('install_job', 'o = text_val(move o, i.job_id);', 'o = text_val(move o, "");'),
    ('entries_comma', 'if i > 0 { o = lit(move o, ","); }\n    o = push_entry(', 'o = push_entry('),
    ('entries_colon', 'o = text_val(move o, en.id);\n  o = lit(move o, ":");', 'o = text_val(move o, en.id);\n  o = lit(move o, ": ");'),
    ('state_usage', 'EState::UsageLimit => { o = lit(move o, "\\"usage-limit\\""); },', 'EState::UsageLimit => { o = lit(move o, "\\"usage_limit\\""); },'),
    ('state_unsupported', 'EState::UnsupportedVersion => { o = lit(move o, "\\"unsupported-version\\""); },', 'EState::UnsupportedVersion => { o = lit(move o, "\\"unsupported\\""); },'),
    ('pkind_api', 'PKind::ApiKey => { o = lit(move o, "\\"api-key\\""); },', 'PKind::ApiKey => { o = lit(move o, "\\"api_key\\""); },'),
    ('pauth_x', 'PAuth::XApiKey => { o = lit(move o, "\\"x-api-key\\""); },', 'PAuth::XApiKey => { o = lit(move o, "\\"bearer\\""); },'),
    ('papi_chat', 'PApi::ChatCompletions => { o = lit(move o, "\\"chat_completions\\""); },', 'PApi::ChatCompletions => { o = lit(move o, "\\"chat-completions\\""); },'),
    ('cause_maybe', 'SbCause::AppArmorUsernsMaybe => { o = lit(move o, "\\"apparmor-userns-maybe\\""); },', 'SbCause::AppArmorUsernsMaybe => { o = lit(move o, "\\"apparmor-userns\\""); },'),
    ('cause_other', 'SbCause::OtherCause => { o = lit(move o, "\\"other\\""); },', 'SbCause::OtherCause => { o = lit(move o, "\\"unknown\\""); },'),
    ('src_desktop', 'SrcKind::DesktopApp => { o = lit(move o, "\\"desktop-app\\""); },', 'SrcKind::DesktopApp => { o = lit(move o, "\\"desktop\\""); },'),
    ('iphase_checking', 'IPhase::CheckingPhase => { o = lit(move o, "\\"checking\\""); },', 'IPhase::CheckingPhase => { o = lit(move o, "\\"check\\""); },'),
    ('lit_guard', 'if len(o) + len(s) <= 549755813888 { o = string_push_str(move o, s); }', 'if len(o) + len(s) < 549755813888 { o = string_push_str(move o, s); }'),
    ('wire_len', 'units(w.key) > 200', 'units(w.key) > 199'),
    ('wire_empty', 'if len(w.key) == 0 || units', 'if units'),
    ('wire_num', 'ArgVal::Num(t) => { if !finite(t) { return false; } },', 'ArgVal::Num(t) => {},'),
    ('wire_other', 'ArgVal::Other => { return false; },', 'ArgVal::Other => {},'),
    ('esc_quote', 'if c == 34 { s = string_push_str(move s, "\\\\\\""); }', 'if c == 34 { s = string_push_str(move s, "\\""); }'),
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
        # KD-TN1 (a cut inside a surrogate pair: Lair keeps a lone surrogate, UTF-8 text writes U+FFFD): the spec lane is the
        # well-formed text; every other row must agree.
        tags = [] if tag == "-" else tag.split(",")
        if (spec != lair) != bool(tags) or any(t != "KD-TN1" for t in tags):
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
    hand = signatures(HERE / "hand/engview.rs")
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
    harness.write_text(template.replace("@SOL@", str(binding)).replace("@HAND@", str(HERE / "hand/engview.rs")))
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


CELLS = (("engine_of_S", 1000000), ("engine_of_M", 10000), ("engines_of_L", 100))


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
    parser.add_argument("--lair-copy", type=Path, help="checkout or directory containing the pinned src/remote/phone-shapes.ts and src/shared/i18n/wire.ts")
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
