#!/usr/bin/env python3
"""Pinned differential cases, judge-killed mutants and loaded smoke (LMAP-SO)."""
import argparse
from itertools import product
import json
import os
from pathlib import Path
import shutil
from statistics import median
import subprocess
import sys
import tempfile

sys.dont_write_bytecode = True
HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
sys.path.insert(0, str(REPO / "tests"))
import llvm_lto

COMMIT = "6e0d8b40"
SOURCES = ("src/renderer/org-settings.ts",)
BACKENDS = ("rust", "llvm")
CELLS = {"action_line": "S", "detail_line": "M", "non_sign_in_devices": "M", "tail6": "tiny"}
ACTIONS = {
    "remote": ("enable", "disable", "view-outside-file"),
    "device": ("register", "revoke", "revoke-all", "rename", "permission", "expire"),
    "invite": ("create", "revoke", "use"),
    "person": ("set-role", "set-run", "remove-project", "remove", "identity-bind", "identity-clear"),
    "policy": ("change",),
    "oidc": ("configure", "update", "remove"),
    "signin": ("oidc", "failed"),
    "run": ("start", "end"),
    "share": ("create", "revoke", "expire", "remove"),
}
DETAIL_KEYS = (
    "reason", "role", "path", "permission", "engine", "via", "turns",
    "run", "retryAt", "purpose", "mode", "masked", "kind", "issuer",
    "hasSecret", "files", "email", "domains", "days", "count", "clientId",
    "before", "changed", "result", "person", "project",
)
ACTORS = ("owner-window", "owner-device", "participant", "system", "anonymous")
NAMES = (None, "", "name")
BOOL = (False, True)


def tail_rows():
    for raw in ("", "a", "12345", "123456", "1234567", "abc-device-123", "x" * 64):
        yield "tail6", dict(raw=raw)


def limit_rows():
    for raw in ("", " 3", "1e2", "x", "0", "-1", "  ", "\t\v", "+12", "-0", "001",
                "2E+3", "9e15", "9007199254740991", "-9007199254740991"):
        yield "limit_value", dict(raw=raw)
    for raw in ("3.5", "3.0", "0x10", "0b11", "0o10", "Infinity", "-Infinity", "1e30",
                "9007199254740992", "100e-1", "1e-2", "\u00a0", "\u3000", "\ufeff3"):
        yield "limit_value", dict(raw=raw, kd="number")
    for value in (None, 0, -1, 100, 9007199254740991, -9007199254740991):
        yield "limit_text", dict(value=value)


def provider_rows():
    for issuer, revision in product(("", "https://sso.example", "https://é.example"), ("", "1", "rev:2")):
        yield "provider_key", dict(oidc=dict(issuer=issuer, revision=revision))
    yield "provider_key", dict(oidc=None)

    clean = dict(issuer="", clientId="", secret="", label="", domains="")
    base = dict(issuer="https://sso.example", revision=2, label="saved")
    for status, matches in product((None, {}, {"oidc": {**base, "domains": []}},
                                    {"oidc": {**base, "domains": ["a.test", "b.test"]}}), BOOL):
        saved = status and status.get("oidc")
        key = f"{saved['issuer']}:{saved['revision']}" if saved else "none"
        form_for = key if matches else "stale"
        initial = dict(clean)
        if saved:
            initial.update(label=saved["label"], domains=", ".join(saved["domains"]))
        for patch in ({}, *({key: value} for key, value in product(clean, ("", " \t\v ", "x"))),
                      {"domains": "a.test,b.test"}, {"domains": "b.test, a.test"}):
            yield "provider_dirty", dict(status=status, formFor=form_for, form={**initial, **patch})
    for field, space in product(("issuer", "clientId", "label", "domains"), ("\u00a0", "\u3000", "\ufeff")):
        yield "provider_dirty", dict(status={}, formFor="none", form={**clean, field: space}, kd="trim")


def device_rows():
    pattern = [
        dict(revokedAt=revoked, personId=person, signIn=sign_in)
        for revoked, person, sign_in in product((None, "", "2025-01-01"), (None, "", "p"), (None, {"via": "oidc"}))
    ]
    sizes = sorted({*range(0, 40), 7, 15, 31, 63, 127, 255, 511, 1023, 2047, 4095, 4096,
                    *range(8, 4097, 128), *(2**i for i in range(13))})
    for n in sizes:
        yield "non_sign_in_devices", dict(devices=[pattern[i % len(pattern)] for i in range(n)])


def actor_rows():
    for kind, via, ns in product(ACTORS, ("web", "desktop"), product(NAMES, repeat=4)):
        actor = dict(kind=kind, via=via, deviceId="device-123456") if kind == "owner-device" else dict(
            kind=kind, via=via, personId="person-abcdef")
        yield "actor_text", dict(actor=actor, names=dict(zip(("actor", "device", "person", "project"), ns)))
    yield "actor_text", dict(actor=dict(kind="participant", personId="짧은-ID"), names={})


def audit_row(category, action, *, names=None, target=None, detail=None, **extras):
    return "action_line", dict(category=category, action=action, names=names or {},
                               target=target, detail=detail, **extras)


def action_rows():
    ids = dict(personId="person-123456", deviceId="device-654321", projectId="project-abcdef")
    named = dict(person=" Pat ", device="Laptop", project="Docs")
    empty = dict(person="", device="", project="")
    for category, actions in ACTIONS.items():
        for action in actions:
            for names, target in (({}, None), ({}, ids), (named, ids), (empty, ids)):
                yield audit_row(category, action, names=names, target=target)
    for category, action in (("", ""), ("remote", "unknown"), ("Remote", "enable"),
                             ("ré mote", "enable"), ("device", "renamé"), ("other", "end")):
        yield audit_row(category, action)
    yield audit_row("invite", "create", names=named, target={"personId": "", "projectId": "project-1"})
    yield audit_row("person", "remove", names={"person": " \t\v "}, target=ids)
    yield audit_row("person", "remove", names={"person": "\u00a0"}, kd="trim")

    from_rows = ({}, {"from": "editor", "before": "shadowed"}, {"before": "viewer"},
                 {"from": "", "before": ["custom", "role"]}, {"from": " "})
    to_rows = ({}, {"to": "viewer", "after": "shadowed", "role": "shadowed"}, {"after": "editor"},
               {"to": "", "after": [], "role": "viewer"}, {"to": "custom"})
    for before, after in product(from_rows, to_rows):
        yield audit_row("person", "set-role", target=ids, detail={**before, **after})
    for run in (None, True, False, "true", "false", "TRUE", "", ["true"]):
        yield audit_row("person", "set-run", target=ids, detail={"run": run})
    for value in (None, "", [], ["policy", "other"], " ", "changed", 0, False):
        yield audit_row("policy", "change", detail={"changed": value})
        yield audit_row("signin", "failed", detail={"reason": value})
    for result in ("completed", "failed", "stopped", "interrupted", "unknown", "extra", "", None):
        yield audit_row("run", "end", names=named, target=ids, detail={"result": result})


def detail_rows():
    for key in (*DETAIL_KEYS, "extra", "", "__proto__", "rôle", "结果"):
        for value in (True, False, None, "editor", "viewer", [], ["editor", "viewer", "owner"],
                      [True, "custom", False, 10], ["", "a, b"], "line\n\0\"\\"):
            yield "detail_line", dict(key=key, value=value)
    for key in ("role", "extra", "reason"):
        for value in ("true", "false", ["true", True, "false", False]):
            yield "detail_line", dict(key=key, value=value, kd="boolean-text")


def detail_perf_rows():
    for size in range(65):
        for key in ("role", "reason", "extra"):
            base = ("editor", False, "text", "viewer", True) if key != "extra" else ("editor", "custom")
            yield "detail_line", dict(key=key, value=[base[i % len(base)] for i in range(size)])


def cases():
    yield from tail_rows()
    yield "tail6", dict(raw="abcdefgh😀xyz", kd="utf16")
    yield "tail6", dict(raw="😀12345", kd="utf16")
    yield "tail6", dict(raw="ab한글cdef", kd="utf16")
    yield from limit_rows()
    yield from provider_rows()
    yield from device_rows()
    yield from actor_rows()
    yield from action_rows()
    yield from detail_rows()
    yield from detail_perf_rows()


def replace(source, old, new):
    if source.count(old) != 1:
        raise ValueError(f"stale mutant anchor: {old}")
    return source.replace(old, new)


def mutants(source):
    for key in DETAIL_KEYS:
        old = f'  if string_eq(key, "{key}") {{ return true; }}'
        yield f"detail_key_{key}", replace(source, old, old.replace("return true", "return false"))
    swaps = (
        ("remote_enable", "return ActionLine::RemoteEnable;", "return ActionLine::RemoteDisable;"),
        ("invite_target", "if field_len(row, Field::PersonId) != 0 {", "if field_len(row, Field::PersonId) == 0 {"),
        ("role_from", "if field_len(row, from) == 0 { from = Field::Before; }",
         "if field_len(row, from) != 0 { from = Field::Before; }"),
        ("role_to", "if field_len(row, to) == 0 { to = Field::After; }",
         "if field_len(row, to) != 0 { to = Field::After; }"),
        ("role_last", "if field_len(row, to) == 0 { to = Field::Role; }",
         "if field_len(row, to) != 0 { to = Field::Role; }"),
        ("run_true", 'field_is(row, Field::Run, "true")', 'field_is(row, Field::Run, "TRUE")'),
        ("provider_stale", "if !p.form_for_matches { return false; }",
         "if !p.form_for_matches { return true; }"),
        ("device_sign_in", "row.person && !row.sign_in", "row.person && row.sign_in"),
        ("device_revoked", "!row.revoked && row.person", "row.revoked && row.person"),
        ("actor_anonymous", "if a.via == Via::Web", "if a.via == Via::Desktop"),
        ("result_stopped", "return ResultKind::Stopped;", "return ResultKind::Unknown;"),
        ("provider_absent_key", 'if !has_oidc { return string_from("none"); }',
         'if !has_oidc { return string_from(""); }'),
        ("tail_short", "start > 0 && chars < 6", "start > 0 && chars < 5"),
        ("limit_null", "return LimitValue::Unset;", "return LimitValue::Value(0);"),
    )
    # Remove only the baseline clause that directly rejects the changed branch.
    omit = {"provider_absent_key": ("  ensures !has_oidc ==> string_eq(result,",)}
    for name, old, new in swaps:
        changed = replace(source, old, new)
        for prefix in omit.get(name, ()):
            lines = changed.splitlines(keepends=True)
            hits = [i for i, line in enumerate(lines) if line.startswith(prefix)]
            if len(hits) != 1:
                raise ValueError(f"stale mutant contract: {prefix}")
            del lines[hits[0]]
            changed = "".join(lines)
        yield name, changed


def run(args, *, payload=None, check=True):
    result = subprocess.run(list(map(str, args)), input=payload, text=True, encoding="utf-8", capture_output=True)
    if check and result.returncode:
        raise RuntimeError(f"{args[0]} exited {result.returncode}\n{result.stdout}{result.stderr}")
    return result


def judge(*args, **kwargs):
    return run(["node", HERE / "judge.mjs", *args], **kwargs)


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
    command = [compiler, root, "--manifest", root.with_name("pruv.json"), "--backend", backend,
               "--proof-cache", folder.parent / "proof", "--module-cache", folder.parent / "modules"]
    if backend == "llvm":
        command.extend(["--emit", "ll", "-o", ir, "--rust-bindings", binding])
    else:
        command.extend(["--emit", "rs", "-o", binding])
    run(command)

    extra = []
    cfg = []
    if backend == "llvm":
        plan = llvm_lto.plan(rustc, clang)
        mode = f"ThinLTO ({plan['clang']})" if "clang" in plan else f"objects ({plan['reason']})"
        print(f"rs/llvm link: {mode}", flush=True)
        extra = llvm_lto.bench_link_args(clang, ir, REPO / "pruvc/runtime.c", rustc=rustc)
        cfg = ["--cfg", "pruv_llvm"]

    main = folder / "main.rs"
    main.write_text((HERE / "harness.rs").read_text(encoding="utf-8")
                    .replace("@SOL@", str(binding))
                    .replace("@HAND@", str(HERE / "hand/orgaudit.rs")), encoding="utf-8")
    executable = folder / "runner"
    run([rustc, "--edition=2021", "-O", *cfg, main, "-o", executable, *extra])
    return executable



def pinned_source(copy, scratch):
    if copy is not None:
        return copy.resolve()
    lair = Path(os.environ.get("LAIR_REPO", Path.home() / "Projects/lair"))
    directory = scratch / "lair"
    for path in SOURCES:
        target = directory / path
        target.parent.mkdir(parents=True, exist_ok=True)
        result = run(["git", "-C", lair, "show", f"{COMMIT}:{path}"], check=False)
        if result.returncode:
            raise RuntimeError(f"git show failed for {path}; use --lair-copy DIR\n{result.stderr}")
        target.write_text(result.stdout, encoding="utf-8")
    return directory


def differential(args, scratch, status):
    inputs = scratch / "inputs.json"
    corpus = list(cases())
    inputs.write_text(json.dumps(corpus), encoding="utf-8")
    oracle = scratch / "oracle.json"
    directory = pinned_source(args.lair_copy, scratch)
    oracle.write_text(judge("oracle", HERE / "lair-lines.json", directory, inputs).stdout, encoding="utf-8")
    source = (HERE / "root.pruv").read_text(encoding="utf-8")
    failed = False
    for backend in BACKENDS:
        baseline = build(backend, scratch / backend)
        result = json.loads(judge("compare", oracle, baseline).stdout)
        status.append(f"rs/{backend} cases: {len(corpus)}, hand {result['hand']}, "
                      f"Pruv {result['pruv']}, KD {result['kd']}")
        if result["hand"] or result["pruv"]:
            print(json.dumps(result["examples"], ensure_ascii=False), flush=True)
            failed = True
            continue
        if args.mode == "mutants":
            killed = total = 0
            for name, changed in mutants(source):
                total += 1
                try:
                    runner = build(backend, scratch / f"{backend}-{name}", changed)
                    result = json.loads(judge("compare", oracle, runner).stdout)
                    dead = result["pruv"] > 0 and result["hand"] == 0
                    killed += dead
                    outcome = f"killed by {result['pruv']} cases" if dead else f"unexpected result {result}"
                except (RuntimeError, OSError) as error:
                    outcome = f"build/runner error (uncounted): {error}"
                print(f"rs/{backend} {name}: {outcome}", flush=True)
            assert total >= 30
            status.append(f"rs/{backend} mutants: killed {killed}/{total}")
            failed |= killed != total
    return int(failed)


def perf(args, scratch, status):
    rss_flag = {"linux": "-v", "darwin": "-l"}.get(sys.platform)
    rss = args.rss and rss_flag and Path("/usr/bin/time").is_file()
    if args.rss and not rss:
        status.append("max RSS unavailable (requires Linux or macOS /usr/bin/time)")
    fixtures = dict(action_line=action_rows, detail_line=detail_perf_rows,
                    non_sign_in_devices=device_rows, tail6=tail_rows)
    for backend in (args.backend,) if args.backend else BACKENDS:
        runner = build(backend, scratch / backend)
        for cell in (args.cell,) if args.cell else CELLS:
            data = scratch / "perf.json"
            rows = [row for row in fixtures[cell]() if row[0] == cell]
            data.write_text(json.dumps(rows), encoding="utf-8")
            payload = judge("pack", data).stdout
            times = {"hand": [], "pruv": []}
            residents = {"hand": [], "pruv": []}
            for round_index in range(args.rounds):
                order = ("hand", "pruv") if round_index % 2 == 0 else ("pruv", "hand")
                for lane in order:
                    command = [runner, "perf", cell, lane]
                    if rss:
                        command = ["/usr/bin/time", rss_flag, *command]
                    measurement = run(command, payload=payload)
                    times[lane].append(int(measurement.stdout))
                    if rss:
                        lines = measurement.stderr.splitlines()
                        if rss_flag == "-l":
                            resident = next(int(line.split()[0]) for line in lines if "maximum resident set size" in line)
                            residents[lane].append((resident + 1023) // 1024)
                        else:
                            residents[lane].append(next(int(line.split()[-1]) for line in lines
                                                        if "Maximum resident set size" in line))
            hand, pruv = (median(times[lane]) for lane in ("hand", "pruv"))
            gate = " off-gate (GAPFIX-5c)" if backend == "llvm" and cell == "non_sign_in_devices" else ""
            row = (f"rs/{backend} {cell} {CELLS[cell]} smoke, loaded{gate}: "
                   f"{hand:g}/{pruv:g} ns hand/Pruv per sweep, {pruv / max(hand, 1):.2f}x")
            if rss:
                hand_rss, pruv_rss = (max(residents[lane]) for lane in ("hand", "pruv"))
                row += f", {hand_rss}/{pruv_rss} KiB max RSS, {pruv_rss / max(hand_rss, 1):.2f}x"
            status.append(row)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("mode", choices=("cases", "mutants", "perf"))
    parser.add_argument("--lair-copy", type=Path)
    parser.add_argument("--rounds", type=int, default=7)
    parser.add_argument("--rss", action="store_true")
    parser.add_argument("--backend", choices=BACKENDS)
    parser.add_argument("--cell", choices=CELLS)
    args = parser.parse_args()
    if args.rounds < 1:
        parser.error("--rounds must be positive")
    if args.mode != "perf" and any((args.rss, args.backend, args.cell)):
        parser.error("--rss, --backend and --cell select perf runs")
    status = []
    with tempfile.TemporaryDirectory(prefix="work-", dir=HERE) as temp:
        scratch = Path(temp) / "work"
        scratch.mkdir()
        os.environ["TMPDIR"] = str(scratch)
        os.environ["LC_ALL"] = "C"
        tempfile.tempdir = str(scratch)
        try:
            if args.mode == "perf":
                perf(args, scratch, status)
                return 0
            return differential(args, scratch, status)
        finally:
            print("\n## orgaudit status")
            for line in status:
                print(f"- {line}")


if __name__ == "__main__":
    sys.exit(main())
