"""Compare sessrunin (session-run input readers) with the pinned Lair lines on the hand, rs/rust and rs/llvm lanes.

Lair paths: src/backend/requests/common.ts (`identifier`), src/shared/contracts.ts (`REQUEST_MODES`),
src/shared/schedule-lists.ts (`BROWSER_ORIGIN_SCOPES`, `BUDGET_SIZES`), src/shared/session-run.ts
(`ATTACHMENTS_PER_REQUEST`), src/backend/accounts.ts (`validAccountId`), src/backend/inputs/common.ts (`validId`,
`BY_MAX`, `TEXT_MAX`, `FILE_PATH_MAX`, `fits`, `idSchema`, `sessionSchema`, `modeSchema`),
src/backend/inputs/session-run.ts (`RESTART_DOCUMENT_LIMIT`, `SESSION_RUN_INPUTS`).
"""
import argparse
import importlib.util
import json
import os
from pathlib import Path
import platform
import re
import shutil
import subprocess
import sys
import tempfile

sys.dont_write_bytecode = True
HERE = Path(__file__).resolve().parent
LAIR_COMMIT = "dc75b4738"
LAIR = Path(os.environ.get("LAIR_REPO", Path.home() / "Projects/lair"))
RANGES = (
    ("src/backend/requests/common.ts", 71, 71,
     "183ae81f8d47c853975466302679e53398a8a480e5c5627408e88e64cdec1cc3"),
    ("src/shared/contracts.ts", 135, 135,
     "b09cfc061a043a3d0ae619eb4361f94ea74dcf3d0c861ff105a74f3eb9a54592"),
    ("src/shared/schedule-lists.ts", 27, 27,
     "72075c92c7903371f3144e7376854501a7e696dc146c904d7205c8458f0c27ba"),
    ("src/shared/schedule-lists.ts", 35, 35,
     "0f0a28af1763eed866d364616a285a34212f700fd4e0f7938d9a3ad6ad213d37"),
    ("src/shared/session-run.ts", 7, 7,
     "2683eba66640e3af0faac68cef505c87477ecf4d7b8b486d00d539be7405f06e"),
    ("src/backend/accounts.ts", 10, 10,
     "45be5b8c7109f11ad7c91c90c310440f0637188edd99e4cd82e355df9de41af1"),
    ("src/backend/accounts.ts", 13, 13,
     "fb363bae53fb067cd90838aad0e0259b59430a5b64700f6f643f64c31e2608a6"),
    ("src/backend/inputs/common.ts", 28, 28,
     "f188a4b3bbc1b0531dfe61afeb44aa469c8de74de41594957c57c5d0a7297db3"),
    ("src/backend/inputs/common.ts", 33, 33,
     "873b0ff9bf0840301dec95e687414a0815868d54a567495dd8e5d4dbde5d1065"),
    ("src/backend/inputs/common.ts", 39, 39,
     "83a92267f34d1e407a2c9cdc475f36b49e0224f764ae32e1cd0538311d35cbb8"),
    ("src/backend/inputs/common.ts", 42, 42,
     "ef2908a64cecd41e14e120af095e4ada0d6551a448c8a3bd14944a6ba6356430"),
    ("src/backend/inputs/common.ts", 89, 91,
     "ad73dcb4400823c5b5ab69dd5c680237e3ba53e5e80fdb3519c25401c056afac"),
    ("src/backend/inputs/common.ts", 94, 94,
     "747c1421c69404edb154fe82145e8701b4dd90a66d1f16093124b66ab940cb71"),
    ("src/backend/inputs/common.ts", 96, 96,
     "43a05723d554e7875b87543a7659e195837cbbe8a85eac2c8ad37dee25a0b5eb"),
    ("src/backend/inputs/common.ts", 105, 105,
     "31385690e373f3e17a1b69dc027db2b8d7a50e9911c655e176e54d43a1c17951"),
    ("src/backend/inputs/session-run.ts", 17, 17,
     "8f7b4e5eadf9136fcf544b5c437bbb6fef96d14ae15ce5b2ea8396049112eb67"),
    ("src/backend/inputs/session-run.ts", 19, 89,
     "18073ea184771b7e2c61dc6838683364428e7df71adb6baa29f4a35cc66025b8"),
    ("src/backend/inputs/session-run.ts", 91, 195,
     "b7c7330d8065368f84448ed5e84163d8433ff767dc9fc6f436c6ebfbd810e136"),
)
SOURCES = tuple(dict.fromkeys(path for path, *_ in RANGES))
VALIBOT = "node_modules/valibot/dist/index.mjs"

# name -> (text in root.pruv that occurs once, replacement)
MUTANTS = {
    "forget_bom": ("c == 239 && d == 187 && e == 191", "c == 239 && d == 187 && e == 190"),
    "allow_duplicate_attachment": ("if !set_insert::<ref str>(inout seen, id) { return false; }",
                                   "if !set_insert::<ref str>(inout seen, id) && false { return false; }"),
    "allow_prepared_mismatch": ("if !string_eq(value, request) { return false; }",
                                "if !string_eq(value, request) && false { return false; }"),
    "relax_restart_limit": ("{ return 120; }", "{ return 121; }"),
    "raise_with_scope": ("|| text_present(scope) ", ""),
    "budget_three": ("if n == 4 { return Some(BudgetSize::Four); }",
                     "if n == 4 || n == 3 { return Some(BudgetSize::Four); }"),
    "account_null_rejected": ("AccountField::Null => { return true; }", "AccountField::Null => { return false; }"),
    "request_ids_last_dup": ("if set_insert::<ref str>(inout seen, vec_get::<String>(ids, i64(i))) { out = vec_push::<usize>(move out, i); }",
                             "if set_insert::<ref str>(inout seen, vec_get::<String>(ids, i64(n - 1 - i))) { out = vec_push::<usize>(move out, n - 1 - i); }"),
    "topic_upper": ("if n < 1 || n > 40 || !lower_alpha(u8(s[0])) { return false; }",
                    "if n < 1 || n > 40 || !(lower_alpha(u8(s[0])) || (s[0] >= 65 && s[0] <= 90)) { return false; }"),
    "doc_relative": ("if !document.absolute || ", "if "),
    "answers_five": ("if n > 4 { return false; }\n    let mut i: usize = 0;", "if n > 5 { return false; }\n    let mut i: usize = 0;"),
}


def run(command):
    process = subprocess.run([str(arg) for arg in command], capture_output=True, text=True, timeout=900)
    if process.returncode:
        raise RuntimeError(f"{command[0]} exited {process.returncode}\n{process.stdout}\n{process.stderr}")
    return process.stdout


def lair_checkout_copy(copy):
    """Copy the pinned sources and the checkout's Valibot."""
    for source in SOURCES:
        (copy / source).parent.mkdir(parents=True, exist_ok=True)
        (copy / source).write_text(run(["git", "-C", LAIR, "show", f"{LAIR_COMMIT}:{source}"]), encoding="utf-8")
    (copy / "valibot").mkdir(exist_ok=True)
    shutil.copyfile(LAIR / VALIBOT, copy / "valibot/index.mjs")
    return copy


def prepare(work, args):
    """(lair copy, ranges file); judge.mjs asserts every range hash. A --lair-copy may keep Valibot at its checkout path."""
    if args.lair_copy:
        copy = args.lair_copy.resolve()
        if not (copy / "valibot/index.mjs").exists():
            staged = work / "lair"
            for source in SOURCES:
                (staged / source).parent.mkdir(parents=True, exist_ok=True)
                shutil.copyfile(copy / source, staged / source)
            (staged / "valibot").mkdir()
            shutil.copyfile(copy / VALIBOT, staged / "valibot/index.mjs")
            copy = staged
    else:
        copy = lair_checkout_copy(work / "lair")
    ranges = work / "ranges.json"
    ranges.write_text(json.dumps(RANGES), encoding="utf-8")
    return copy, ranges


def types_of(source):
    out = []
    for kind, name, body in re.findall(r"^(?:pub )?(struct|enum) (\w+) \{(.*?)\}", source, re.M | re.S):
        members = [re.sub(r"\b\w+: ", "", m.strip().removeprefix("pub ")) for m in body.split(",") if m.strip()]
        out.append((kind, name, tuple(members)))
    return out


def fns_of(source, pruv):
    """(name, params, result, body form) per fn; contracts and preds are Pruv-only text."""
    if pruv:
        source = re.sub(r"^(?:pub )?pred fn .*?^}\n", "", source, flags=re.M | re.S)
        source = re.sub(r"^ +(?:ensures|requires|invariant|decreases) .*\n", "", source, flags=re.M)
    out = []
    for name, params, result, body in re.findall(
            r"^(?:pub )?fn (\w+)\((.*?)\) -> ([^\n{]+?)\s*\{(.*?)\}$(?=\n\n|\n*\Z)", source, re.M | re.S):
        params = re.sub(r"&\[(\w+)\]", r"Vec<\1>", params).replace("&", "")
        params = re.sub(r"\s+", " ", params).strip()
        result = re.sub(r"\s*! alloc$", "", result.strip())
        form = [len(re.findall(p, body)) for p in (r"\bwhile\b", r"\bif\b", r"\bmatch\b", r"=>", r"\breturn\b",
                                                  r"&&", r"\|\|", r'string_eq\(|s == "|\.as_str\(\) != ')]
        out.append((name, params, result.strip(), tuple(form)))
    return out


def check_structure():
    """root.pruv against the hand: the same types (with payload types) and fns (signatures, `&` aside) in file order,
    and per fn the same count of loops, ifs, matches, arms, returns, && / || and text comparisons."""
    hand = re.sub(r"(?m)^[ \t]*//.*\n", "", (HERE / "hand/sessrunin.rs").read_text())
    root = re.sub(r"(?m)^[ \t]*//.*\n", "", (HERE / "root.pruv").read_text())
    differences = 0
    counts = []
    for label, h, p in (("types", types_of(hand), types_of(root)), ("fns", fns_of(hand, False), fns_of(root, True))):
        counts.append(len(h))
        for index in range(max(len(h), len(p))):
            a = h[index] if index < len(h) else None
            b = p[index] if index < len(p) else None
            if a != b:
                differences += 1
                print(f"{label} differ: hand {a}\n  root {b}")
    declared = len(re.findall(r"^(?:pub )?fn ", hand, re.M))
    if counts[1] != declared:
        differences += 1
        print(f"fn parser read {counts[1]} of {declared}")
    print(f"structure diff vs hand: {differences} ({counts[0]} types, {counts[1]} fns)", flush=True)
    return differences == 0


def harness():
    return (HERE / "harness.rs").read_text().replace(
        '"hand/sessrunin.rs"', json.dumps(str(HERE / "hand/sessrunin.rs"), ensure_ascii=False)
    )


def compare(exe, fixture, label, lanes=("hand", "pruv"), args=None):
    copy, ranges = fixture
    differences = []
    for lane in lanes:
        report = json.loads(run([
            os.environ.get("SESSRUNIN_NODE", "node"), "--disable-warning=ExperimentalWarning",
            HERE / "judge.mjs", copy, ranges, exe, lane, args.seed, args.random,
        ]))
        differences.append(report["differences"])
        print(f"{label}/{lane}: {report['cases']} cases ({report['fixed']} fixed), {differences[-1]} unexplained, "
              f"known {report['known']}", flush=True)
        if report["first"] and not label.startswith("mutant "):
            print(json.dumps(report["first"], ensure_ascii=True)[:650])
    return differences


CELLS = ("text_fits L", "attachment_ids_ok M", "attachment_ids_ok L", "request_ids L", "terminal_signal tiny",
         "restart M", "respond_approval tiny")


def max_rss(exe):
    """Max RSS of one process per cell and lane (ru_maxrss: KiB on Linux, bytes on macOS)."""
    if not hasattr(os, "wait4"):
        return
    unit = 1 if platform.system() == "Darwin" else 1024
    for cell in CELLS:
        sizes = []
        for lane in ("hand", "pruv"):
            process = subprocess.Popen([str(exe), "rss", cell, lane])
            _, status, usage = os.wait4(process.pid, 0)
            process.returncode = os.waitstatus_to_exitcode(status)
            if process.returncode:
                raise RuntimeError(f"rss {cell} {lane}: exit {process.returncode}")
            sizes.append(usage.ru_maxrss * unit)
        print(f"{cell} max RSS: hand {sizes[0]} Pruv {sizes[1]} {sizes[1] / sizes[0]:.3f}x", flush=True)


def mutate(common, compiler, compiler_run, work, fixture, args):
    root = (HERE / "root.pruv").read_text()
    killed = 0
    for index, (name, (before, after)) in enumerate(MUTANTS.items()):
        if root.count(before) != 1:
            raise RuntimeError(f"mutation anchor must be unique: {name}")
        directory = work / f"mutant-{index}"
        directory.mkdir()
        source = directory / "root.pruv"
        source.write_text(root.replace(before, after, 1))
        manifest = directory / "pruv.json"
        shutil.copyfile(HERE / "pruv.json", manifest)
        try:
            exe = common.build(compiler, compiler_run, "rs", "rust", source, directory,
                               harness(), "sessrunin", ["--manifest", str(manifest)])
        except RuntimeError as error:
            if "'stage': 'verify'" in str(error) and "timeout" not in str(error).lower():
                print(f"mutant {name}: killed by verifier")
                killed += 1
                continue
            raise
        hand, pruv = compare(exe, fixture, f"mutant {name}", args=args)
        killed += int(hand == 0 and pruv > 0)
    print(f"mutants: {killed}/{len(MUTANTS)} killed")
    return killed == len(MUTANTS)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--lair-copy", type=Path, help=f"tree with the seven pinned sources at {LAIR_COMMIT} and Valibot")
    parser.add_argument("--only", choices=("cases", "mutants", "perf", "structure"))
    parser.add_argument("--hand-only", action="store_true", help="use rustc and Node only")
    parser.add_argument("--seed", type=int, default=1)
    parser.add_argument("--random", type=int, default=1000)
    parser.add_argument("--rounds", type=int, default=5)
    args = parser.parse_args()
    if args.random < 0 or args.rounds < 1:
        parser.error("--random must be nonnegative and --rounds positive")
    if args.hand_only and args.only != "cases":
        parser.error("--hand-only requires --only cases")
    structure_ok = True
    if args.only in (None, "structure"):
        structure_ok = check_structure()
        if args.only == "structure":
            return int(not structure_ok)
    with tempfile.TemporaryDirectory(prefix=".run-", dir=HERE) as temp:
        work = Path(temp)
        os.environ["TMPDIR"] = str(work)
        fixture = prepare(work, args) if args.only != "perf" else None
        if args.hand_only:
            main_rs = work / "main.rs"
            main_rs.write_text(harness())
            exe = work / "runner"
            rustc = os.getenv("RUSTC") or shutil.which("rustc") or Path.home() / ".cargo/bin/rustc"
            run([rustc, "--edition", "2021", "-O", "--cfg", "hand_only", main_rs, "-o", exe])
            return int(any(compare(exe, fixture, "hand-only", ("hand",), args)))

        module = importlib.util.spec_from_file_location("l3_common", HERE.parent / "supervisor/common.py")
        common = importlib.util.module_from_spec(module)
        module.loader.exec_module(common)
        compiler, compiler_run = common.configure(work)
        flags = ["--manifest", str(HERE / "pruv.json")]
        failed = not structure_ok
        rust_clean = False
        for backend in ("rust",) if args.only == "mutants" else ("rust", "llvm"):
            directory = work / backend
            label = f"rs/{backend}"
            try:
                exe = common.build(compiler, compiler_run, "rs", backend, HERE / "root.pruv",
                                   directory, harness(), "sessrunin", flags)
                if fixture:
                    clean = not any(compare(exe, fixture, label, args=args))
                    failed |= not clean
                    if backend == "rust":
                        rust_clean = clean
                if args.only in (None, "perf"):
                    print(label, flush=True)
                    print(run([exe, "perf", args.rounds]), end="")
                    max_rss(exe)
            except RuntimeError as error:
                print(f"{label}: {error}", file=sys.stderr)
                failed = True
        if args.only in (None, "mutants"):
            if rust_clean:
                failed |= not mutate(common, compiler, compiler_run, work, fixture, args)
            else:
                print("mutants: blocked by rs/rust baseline", file=sys.stderr)
                failed = True
        return int(failed)


if __name__ == "__main__":
    try:
        sys.exit(main())
    except (RuntimeError, OSError, subprocess.SubprocessError) as error:
        sys.exit(str(error))
