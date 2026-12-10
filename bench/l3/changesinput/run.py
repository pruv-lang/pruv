"""Compare changesinput against the pinned Lair lines on both rs backends.

Judged: `identifier` (src/backend/requests/common.ts), `fits`, `idSchema`, `plainObjectSchema`, `noNulTextSchema`
(src/backend/inputs/common.ts) and the module-private schemas and readers `folderOnly`, `folderAndPath`,
`readGeneratedCommon`, `readIssueNumber`, `readFileVersion`, `readWrite`, `readPush`, `readStageAll`,
`readStageFiles` (src/backend/inputs/changes.ts)."""
import argparse
import hashlib
import importlib.util
import json
import os
from pathlib import Path
import re
import subprocess
import sys

sys.dont_write_bytecode = True
HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
WORK = HERE / "work"
ROOT = HERE / "root.pruv"
HAND = HERE / "hand" / "changesinput.rs"
MANIFEST = HERE / "pruv.json"
LAIR = Path(os.environ.get("LAIR_REPO", Path.home() / "Projects/lair"))
LAIR_COMMIT = 'dc75b4738'
REQUESTS = "src/backend/requests/common.ts"
COMMON = "src/backend/inputs/common.ts"
CHANGES = "src/backend/inputs/changes.ts"
SOURCES = [REQUESTS, COMMON, CHANGES]

# The judged lines, in the order the oracle module needs them: (path, first, last, sha256 of the lines joined by '\n').
RANGES = [
    (REQUESTS, 71, 71, "183ae81f8d47c853975466302679e53398a8a480e5c5627408e88e64cdec1cc3"),
    (COMMON, 89, 91, "ad73dcb4400823c5b5ab69dd5c680237e3ba53e5e80fdb3519c25401c056afac"),
    (COMMON, 94, 94, "747c1421c69404edb154fe82145e8701b4dd90a66d1f16093124b66ab940cb71"),
    (COMMON, 113, 113, "97137e3e640ba28bc29533a39cb83e554845e7f14db46e72ee693a6f06cdbaf3"),
    (COMMON, 123, 123, "13fe36f036d51d75f65eb166ca8d71f2483eb8b4d431b80e6cd9532190f88dff"),
    (CHANGES, 15, 27, "01e1756178a2003186d0d012bbd0e36b80314b22102638e022c4dae927457940"),
    (CHANGES, 33, 33, "9fe368d42f16fb318fd0533158d78812760f4768c1477764982dd362d101dd74"),
    (CHANGES, 35, 35, "4b499480279ccccfb10be9eb89876997f1c656af1f415effa4cb87e1f8b72972"),
    (CHANGES, 37, 37, "8d85f4fbcc60406061dbca8b092c143eb27e7f8e341c42b71850038f63742275"),
    (CHANGES, 43, 43, "bf304124c8a0146b5f16ef5709f259c3e43b664e2724b1230c33b658c0257385"),
    (CHANGES, 46, 51, "886c3c6300f0a133e716cb6b9b8f4965f58703c1e1e9d220217b9d36ba79af64"),
    (CHANGES, 87, 87, "4be55c04cff514aee9605a9c220931d45ed7f5f03b17f78a1e3c4cbad93e06e9"),
    (CHANGES, 106, 106, "4b82b97652879a4b68826cc825d6c1bdbaae128f34486be510fe3a15f3aa5b38"),
    (CHANGES, 108, 113, "a8481d04eefd397779a248d738c35a5a16fb79a12de3e4a31df3a318af1e114d"),
    (CHANGES, 124, 129, "e0c993bb9f41c901728eb5c373fd89edf2a5691f8540017b2506e6402fb440ca"),
    (CHANGES, 132, 193, "0c47917ea41ea75085d19ddc65fcaa72fe7bc45489e17f05ed3c2065060503c1"),
]

# String edits of root.pruv; each must be rejected by the verifier or change a judged case.
MUTANTS = [
    ("allow_nul", "if b == 0 || (ban_newline", "if b == 1 || (ban_newline"),
    ("allow_dash_remote", "&& r[0] != 45)", "&& r[0] != 46)"),
    ("relax_stage_all_cap", "entries_ok(entries, 5000)", "entries_ok(entries, 5001)"),
    ("base_wrong_ok", "TextField::Wrong => { return None; }", "TextField::Wrong => { return Some(FileVersionRead::Plain); }"),
    ("save_needs_target", "    match kind {\n        GeneratedKind::Save",
     "    if !id_field(target_session_id) { return None; }\n    match kind {\n        GeneratedKind::Save"),
    ("urls_cap", "list_ok(u, ListKind::Url, 0, 32)", "list_ok(u, ListKind::Url, 0, 33)"),
    ("stage_files_min", "list_ok(p, ListKind::Path, 1, 2000)", "list_ok(p, ListKind::Path, 0, 2000)"),
    ("version_len", "if !version_or_empty_ok(v) { return false; }",
     "if len(v) == 0 || !version_or_empty_ok(v) { return false; }"),
    ("target_absent_rejects", "None => { return Some(PushRead::Plain); }", "None => { return None; }"),
]


def execute(command):
    proc = subprocess.run([str(arg) for arg in command], capture_output=True, text=True, timeout=1800)
    if proc.returncode:
        raise RuntimeError(f"{command[0]} exited {proc.returncode}\n{proc.stdout}\n{proc.stderr}")
    return proc.stdout


def lair_checkout_copy():
    """Without --lair-copy: the pinned sources and valibot from the local Lair checkout, under work/."""
    copy = WORK / "lair"
    for source in SOURCES:
        (copy / source).parent.mkdir(parents=True, exist_ok=True)
        (copy / source).write_text(execute(["git", "-C", LAIR, "show", f"{LAIR_COMMIT}:{source}"]))
    (copy / "valibot").mkdir(exist_ok=True)
    (copy / "valibot/index.mjs").write_bytes((LAIR / "node_modules/valibot/dist/index.mjs").read_bytes())
    return copy


def oracle_lines(copy):
    """Cut the judged lines out of the copy; each range is asserted by number and hash."""
    parts, count = [], 0
    for source, first, last, digest in RANGES:
        text = "\n".join((copy / source).read_text().split("\n")[first - 1:last])
        assert hashlib.sha256(text.encode()).hexdigest() == digest, (source, first, last)
        parts.append(text)
        count += last - first + 1
    path = WORK / "oracle_lines.ts"
    path.write_text("\n".join(parts) + "\n")
    print(f"source: {count} lines in {len(RANGES)} ranges match {LAIR_COMMIT} (number, sha256)", flush=True)
    return path


def squeeze(text):
    return re.sub(r"\s+", "", text)


def shape(path):
    """Types (kind, name, fields / variants) and, per fn, visibility, signature and the control flow and calls of the
    body, with the spellings the two languages must differ in removed."""
    source = re.sub(r"//[^\n]*", "", path.read_text())
    types = []
    for kind, name, body in re.findall(r"^pub (struct|enum) (\w+) \{(.*?)\}[ \t]*$", source, flags=re.M):
        body = re.sub(r"\bpub ", "", body)
        if kind == "enum":
            body = re.sub(r"\(\w+: ", "(", body)
        types.append((kind, name, squeeze(body).rstrip(",")))
    source = re.sub(r"^pub pred fn .*?^}\n", "", source, flags=re.M | re.S)
    source = re.sub(r"^\s*(?:assert|invariant|decreases|requires|ensures) [^\n]*\n", "", source, flags=re.M)
    heads = list(re.finditer(r"^(pub )?fn (\w+)\((.*?)\) -> ([^\n{]+?)\s*(?:\{[ \t]*)?$", source, flags=re.M))
    names = {m[2] for m in heads}
    functions = []
    for m in heads:
        params = m[3].replace("&", "")
        params = re.sub(r"\[(\w+)\]", r"Vec<\1>", params)
        body = source[m.end():source.index("\n}", m.end())]
        control = re.findall(r"\b(?:if|while|for|match|return)\b", body)
        calls = [c for c in re.findall(r"(?<![.\w])(\w+)\(", body) if c in names]
        functions.append((bool(m[1]), m[2], squeeze(params), squeeze(m[4]), control, calls))
    return types, functions


def run_structure():
    (hand_types, hand_fns), (pruv_types, pruv_fns) = shape(HAND), shape(ROOT)
    differences = 0
    for label, h, p in (("type", hand_types, pruv_types), ("fn", hand_fns, pruv_fns)):
        differences += abs(len(h) - len(p))
        for a, b in zip(h, p):
            if a != b:
                print(f"{label} differs:\n  hand {a}\n  pruv {b}")
                differences += 1
    print(f"structure diff vs hand: {differences} (over {len(hand_types)} types, {len(hand_fns)} fns)", flush=True)
    return bool(differences)


def rust_runner(gate, out, compiled=None, extra=()):
    out.mkdir(parents=True, exist_ok=True)
    source = (HERE / "harness.rs").read_text().replace("@HAND@", str(HAND))
    flags = []
    if compiled:
        source = source.replace("@SOL@", str(compiled))
        flags = ["--cfg", "pruv"]
    main = out / "main.rs"
    main.write_text(source)
    runner = out / "runner"
    execute([gate.RUSTC, "-O", "--edition", "2021", *flags, main, "-o", runner, *extra])
    return runner


def compile_backend(gate, backend, tag=None, root=ROOT):
    """Returns (runner, None) or (None, compile / verify diagnostics)."""
    out = WORK / (tag or backend)
    out.mkdir(exist_ok=True)
    built = gate.compile_pruv("rs", str(root), str(out), backend,
                              ["--manifest", str(MANIFEST), "--proof-cache", str(out / "proof"),
                               "--module-cache", str(out / "module")] if root == ROOT else [])
    if built["rc"]:
        return None, built["errors"] or built["stderr"]
    extra = []
    if built["ll"]:
        spec = importlib.util.spec_from_file_location("llvm_lto", REPO / "tests/llvm_lto.py")
        lto = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(lto)
        clang = os.environ.get("PRUV_CLANG") or "clang"
        extra = lto.bench_link_args(clang, built["ll"], REPO / "pruvc/runtime.c", rustc=gate.RUSTC)
    return rust_runner(gate, out, compiled=built["rs"], extra=extra), None


def max_rss_kb(command):
    process = subprocess.Popen([str(arg) for arg in command], stdout=subprocess.DEVNULL)
    _, status, usage = os.wait4(process.pid, 0)
    process.returncode = os.waitstatus_to_exitcode(status)
    assert process.returncode == 0, command
    return usage.ru_maxrss // 1024 if sys.platform == "darwin" else usage.ru_maxrss


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--lair-copy", type=Path)
    parser.add_argument("--only", choices=["cases", "mutants", "structure", "perf"])
    parser.add_argument("--seed", type=int, default=1)
    parser.add_argument("--random", type=int, default=1000)
    args = parser.parse_args()
    if args.random < 0:
        parser.error("--random must be nonnegative")

    failed = False
    if args.only in (None, "structure"):
        failed |= run_structure()
        if args.only == "structure":
            return int(failed)

    spec = importlib.util.spec_from_file_location("changesinput_support", HERE.parent / "supervisor/common.py")
    support = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(support)
    gate, _ = support.configure(WORK)

    def build(backend, tag=None, root=ROOT):
        runner, error = compile_backend(gate, backend, tag, root)
        if error and root == ROOT:
            raise RuntimeError(f"rs/{backend} compile/verify: {error}")
        return runner, error

    if args.only != "perf":
        copy = (args.lair_copy or lair_checkout_copy()).resolve()
        lines = oracle_lines(copy)

    def judge(label, runner):
        result = json.loads(execute([
            os.environ.get("CHANGESINPUT_NODE", "node"), "--disable-warning=ExperimentalWarning",
            HERE / "judge.mjs", copy, lines, runner, args.seed, args.random,
        ]))
        print(f"{label}: {result['cases']} cases ({result['fixed']} fixed), "
              f"{result['differences']} unexplained differences, known {result['known']}", flush=True)
        if result["first"] and not label.startswith("mutant "):
            print(result["first"], flush=True)
        return result["differences"]

    if args.only in (None, "cases"):
        failed |= bool(judge("hand", rust_runner(gate, WORK / "hand")))
        for _, backend in support.PAIRS:
            failed |= bool(judge(f"rs/{backend}", build(backend)[0]))
    if args.only in (None, "mutants"):
        source = ROOT.read_text()
        for name, old, new in MUTANTS:
            assert source.count(old) == 1, name
            root = WORK / "mutants" / name / "root.pruv"
            root.parent.mkdir(parents=True, exist_ok=True)
            root.write_text(source.replace(old, new))
            runner, error = build("rust", f"mutant_{name}", root)
            if error:
                # only a verifier diagnostic counts; a compiler that did not run is not a kill
                code = error[0].get("code") if isinstance(error, list) and error else None
                status = f"rejected ({code})" if code else f"BROKEN ({str(error)[:200]})"
            else:
                status = "detected by cases" if judge("mutant " + name, runner) else "SURVIVED"
            print(f"mutant {name}: {status}", flush=True)
            failed |= status == "SURVIVED" or status.startswith("BROKEN")
    if args.only == "perf":
        for _, backend in support.PAIRS:
            runner = build(backend)[0]
            print(f"smoke rs/{backend}", flush=True)
            print(execute([runner, "perf"]), end="", flush=True)
            for cell in ("text_ok_L", "stage_all_M", "stage_all_L", "push_tiny"):
                rss = [max_rss_kb([runner, "mem", cell, side]) for side in ("hand", "pruv")]
                print(f"{cell}: max RSS KB hand {rss[0]} Pruv {rss[1]}", flush=True)
    return int(failed)


if __name__ == "__main__":
    sys.exit(main())
