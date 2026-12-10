"""Compare foldersin against the pinned Lair lines on both rs backends."""
import argparse
import hashlib
import importlib.util
import json
import os
from itertools import zip_longest
from pathlib import Path
import platform
import re
import shutil
import subprocess
import sys

sys.dont_write_bytecode = True
HERE = Path(__file__).resolve().parent
WORK = HERE / "work"
ROOT = HERE / "root.pruv"
HAND = HERE / "hand" / "foldersin.rs"
MANIFEST = HERE / "pruv.json"
LAIR = Path(os.environ.get("LAIR_REPO", Path.home() / "Projects/lair"))
LAIR_COMMIT = "dc75b4738"

# The judged lines at LAIR_COMMIT: (path, first line, last line, sha256 of the lines joined by '\n').
RANGES = [
    ("src/backend/requests/common.ts", 71, 71, "183ae81f8d47c853975466302679e53398a8a480e5c5627408e88e64cdec1cc3"),
    ("src/shared/input-limits.ts", 3, 3, "4a4279c547718ac4cd6fe7375454b117d9052046f69e963d313198c6b4a93085"),
    ("src/shared/project.ts", 9, 9, "5114bf16252957804f3f281dab8d2d99514d54b47ea5dbb0f67655ea43fbc45b"),
    ("src/backend/inputs/common.ts", 26, 26, "a25129699a0ff50596dba5572409960ad48e147eb4d30894c5b38c5258fa962e"),
    ("src/backend/inputs/common.ts", 28, 28, "f188a4b3bbc1b0531dfe61afeb44aa469c8de74de41594957c57c5d0a7297db3"),
    ("src/backend/inputs/common.ts", 89, 91, "ad73dcb4400823c5b5ab69dd5c680237e3ba53e5e80fdb3519c25401c056afac"),
    ("src/backend/inputs/common.ts", 94, 94, "747c1421c69404edb154fe82145e8701b4dd90a66d1f16093124b66ab940cb71"),
    ("src/backend/inputs/common.ts", 103, 103, "4f1f7f9d24a2892c7d2884d42e3db51c20792119b7bc012c9a605a777c3f6f1e"),
    ("src/backend/inputs/common.ts", 121, 121, "32df0badae642b9aa5782b461b7344b40d4b163d86e814811f0631369c3ba08b"),
    ("src/backend/inputs/folders.ts", 12, 162, "335dcc4f23cc2ce65c03c2c4577db400a5a3f2a875b9d9a796de0a94cac3bffe"),
]
VALIBOT_SHA256 = "cc7a8f7551082a19178f8e553e34fd23bea774113e3bcc4b914abc91f19a5cd0"

# Applied to root.pruv; a mutant is dead when verification rejects it or a case differs.
MUTANTS = [
    ("allow_line_separator", "bytes[k + 2] == 168", "bytes[k + 2] == 167"),
    ("allow_large_reorder", "n > 1000", "n > 1001"),
    ("allow_large_path", "{ return 8192; }", "{ return 8193; }"),
    ("allow_false_dry_run", "    return true_only(dry_run);\n", "    return dry_run != OptFlag::Invalid;\n"),
    ("id_dash_position", "i == 18 || i == 23", "i == 18 || i == 24"),
    ("control_drops_9f", "bytes[k + 1] <= 159", "bytes[k + 1] <= 158"),
    ("name_length_61", "trimmed == 0 || trimmed > 60", "trimmed == 0 || trimmed > 61"),
    ("place_accepts_absent", "    if kind == PlaceKind::New { return Ok(()); }",
     "    if kind == PlaceKind::New || kind == PlaceKind::Absent { return Ok(()); }"),
    ("broad_accepts_false", "true_only(trust) && true_only(broad) && true_only(dry_run);",
     "true_only(trust) && broad != OptFlag::Invalid && true_only(dry_run);"),
    ("import_rejects_holes", """            Slot::Hole => {}
            Slot::Object => {
                let id: ref str""", """            Slot::Hole => { return false; }
            Slot::Object => {
                let id: ref str"""),
    ("project_limit_9", "{ return 8; }", "{ return 9; }"),
    ("session_without_path", "return no_folder == OptFlag::True || path_kind != OptValue::Absent;",
     "return true;"),
    ("nullable_accepts_non_id", "(kind == OptValue::Value && id_ok(id));", "kind == OptValue::Value;"),
]


def execute(command):
    proc = subprocess.run([str(arg) for arg in command], capture_output=True, text=True, timeout=600)
    if proc.returncode:
        raise RuntimeError(f"{command[0]} exited {proc.returncode}\n{proc.stdout}\n{proc.stderr}")
    return proc.stdout


def lair_copy(source=None):
    """Cut the judged lines (from --lair-copy DIR, else `git show`) and copy Valibot into a scratch directory."""
    copy = WORK / "lair"
    (copy / "valibot").mkdir(parents=True, exist_ok=True)
    texts, blocks = {}, []
    for path, first, last, digest in RANGES:
        if path not in texts:
            texts[path] = (source / path).read_text() if source else execute(
                ["git", "-C", LAIR, "show", f"{LAIR_COMMIT}:{path}"])
        block = "\n".join(texts[path].split("\n")[first - 1:last])
        assert hashlib.sha256(block.encode()).hexdigest() == digest, (path, first, last)
        blocks.append(block)
    (copy / "judged.ts").write_text("\n".join(blocks))
    valibot = source / "valibot/index.mjs" if source and (source / "valibot/index.mjs").exists() \
        else LAIR / "node_modules/valibot/dist/index.mjs"
    data = valibot.read_bytes()
    assert hashlib.sha256(data).hexdigest() == VALIBOT_SHA256, valibot
    (copy / "valibot/index.mjs").write_bytes(data)
    return copy


# The only language-forced difference: the name entries return NameCheck instead of Result<NameRange, Reject>
# (GAPS LMAPPLAN169-G1).
NAME_ENTRIES = {"folder_name", "create_session_folder", "rename_session_folder"}


def shape(path):
    """(types, fns) in file order: types with member names and types; per fn the signature and control events."""
    source = re.sub(r"//[^\n]*", "", path.read_text())
    source = re.sub(r"^#\[.*\n", "", source, flags=re.M)
    source = re.sub(r"^(?:pub )?pred fn .*?^}\n", "", source, flags=re.M | re.S)
    source = re.sub(r"^ +(?:ensures|requires|invariant|decreases) .*\n", "", source, flags=re.M)

    def norm(text):
        text = re.sub(r"\s+", " ", text).strip().replace("pub ", "")
        text = text.replace("&[String]", "Vec<String>").replace("&str", "str")
        return re.sub(r"&\[(\w+)\]", r"Vec<\1>", text)

    types = []
    for kind, name, body in re.findall(r"^(?:pub )?(struct|enum) (\w+) \{(.*?)\}", source, re.M | re.S):
        types.append((kind, name, tuple(norm(m) for m in body.split(",") if m.strip())))
    fns = []
    items = re.split(r"^(pub )?fn (\w+)\(", source, flags=re.M)
    for public, name, definition in zip(items[1::3], items[2::3], items[3::3]):
        params, definition = definition.split(") -> ", 1)
        returned, body = definition.split("{", 1)
        body = body.split("\n}\n")[0] if "\n}\n" in body else body
        body = re.split(r"^(?:pub )?(?:struct|enum) ", body, flags=re.M)[0]
        events = re.findall(r"\b(?:if|while|return|match)\b|Vec::new|vec_new|\.push\(|vec_push|to_string|clone", body)
        fns.append((bool(public), name, norm(params), norm(returned), events))
    return types, fns


def check_structure():
    (hand_types, hand_fns), (pruv_types, pruv_fns) = shape(HAND), shape(ROOT)
    assert "NameCheck" in [t[1] for t in pruv_types]
    pruv_types = [t for t in pruv_types if t[1] != "NameCheck"]
    pruv_fns = [(p, n, a, "Result<NameRange, Reject>" if n in NAME_ENTRIES and r == "NameCheck" else r, e)
                for p, n, a, r, e in pruv_fns]
    differences = 0
    for hand, pruv in ((hand_types, pruv_types), (hand_fns, pruv_fns)):
        for h, p in zip_longest(hand, pruv):
            if h != p:
                differences += 1
                print("structure mismatch:", h, p)
    print(f"structure: {len(hand_fns)} fns, {len(hand_types)} types, {differences} differences "
          "(listed: NameCheck results of 3 name entries, LMAPPLAN169-G1)", flush=True)
    return differences


def rust_runner(rustc, out, hand=HAND, compiled=None, extra=()):
    out.mkdir(parents=True, exist_ok=True)
    source = (HERE / "harness.rs").read_text().replace("@HAND@", str(hand))
    flags = []
    if compiled:
        source = source.replace("@SOL@", str(compiled))
        flags = ["--cfg", "pruv"]
    main = out / "main.rs"
    main.write_text(source)
    runner = out / "runner"
    execute([rustc, "-O", "--edition", "2021", *flags, main, "-o", runner, *extra])
    return runner


def compile_backend(gate, backend, root=ROOT, out=None):
    out = out or WORK / backend
    out.mkdir(exist_ok=True)
    built = gate.compile_pruv("rs", str(root), str(out), backend,
                              ["--manifest", str(root.parent / "pruv.json"), "--proof-cache", str(out / "proof"),
                               "--module-cache", str(out / "module")])
    if built["rc"]:
        raise RuntimeError(f"rs/{backend} compile/verify: {built['errors'] or built['stderr']}")
    extra = []
    if built["ll"]:
        extra, error = gate.build_llvm_objects(built["ll"], backend, str(out))
        if error:
            raise RuntimeError(error)
    return rust_runner(gate.RUSTC, out, compiled=built["rs"], extra=extra)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--lair-copy", type=Path)
    parser.add_argument("--only", choices=["cases", "mutants", "structure", "perf"])
    parser.add_argument("--seed", type=int, default=1)
    parser.add_argument("--random", type=int, default=1000)
    args = parser.parse_args()
    if args.random < 0:
        parser.error("--random must be nonnegative")

    if args.only in (None, "structure"):
        if check_structure():
            return 1
        if args.only == "structure":
            return 0

    WORK.mkdir(exist_ok=True)
    os.environ["TMPDIR"] = str(WORK)
    rustc = os.environ.get("RUSTC") or shutil.which("rustc") or str(Path.home() / ".cargo/bin/rustc")
    spec = importlib.util.spec_from_file_location("foldersin_support", HERE.parent / "supervisor/common.py")
    support = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(support)
    lair = None
    if args.only != "perf":
        lair = lair_copy(args.lair_copy.resolve() if args.lair_copy else None)

    def judge(label, runner):
        result = json.loads(execute([
            os.environ.get("FOLDERSIN_NODE", "node"), "--disable-warning=ExperimentalWarning",
            HERE / "judge.mjs", lair.resolve(), runner, args.seed, args.random,
        ]))
        print(f"{label}: {result['cases']} cases ({result['fixed']} fixed), {result['differences']} unexplained differences, "
              f"known {result['known']}", flush=True)
        if result["first"] and not label.startswith("mutant "):
            print(result["first"], flush=True)
        return result["differences"]

    failed = False
    if args.only in (None, "cases", "perf", "mutants"):
        gate, _ = support.configure(WORK)
        gate.RUSTC = rustc
    if args.only in (None, "cases"):
        failed = bool(judge("hand", rust_runner(rustc, WORK / "hand")))
    if args.only in (None, "cases", "perf"):
        for _, backend in support.PAIRS:
            runner = compile_backend(gate, backend)
            if args.only != "perf":
                failed |= bool(judge(f"rs/{backend}", runner))
            if args.only == "perf" or platform.system() == "Linux" and args.only is None:
                print(f"smoke, {platform.system()}, rs/{backend}", flush=True)
                print(execute([runner, "perf"]), end="")
                if platform.system() == "Linux":
                    for side in ("hand", "pruv"):
                        print(execute([runner, "rss", side]), end="")
    if args.only in (None, "mutants"):
        source = ROOT.read_text()
        backend = support.PAIRS[0][1]
        dead = 0
        for name, old, new in MUTANTS:
            assert source.count(old) == 1, (name, old)
            out = WORK / ("mutant_" + name)
            out.mkdir(exist_ok=True)
            (out / "pruv.json").write_text(MANIFEST.read_text())
            (out / "root.pruv").write_text(source.replace(old, new))
            try:
                runner = compile_backend(gate, backend, out / "root.pruv", out / "build")
            except RuntimeError as error:
                text = str(error)
                assert "compile/verify" in text, text
                print(f"{name}: rejected by verification: {text[:200]}", flush=True)
                dead += 1
                continue
            differences = judge("mutant " + name, runner)
            print(f"{name}: {'killed' if differences else 'survived'}", flush=True)
            dead += bool(differences)
        print(f"mutants: {dead}/{len(MUTANTS)} dead", flush=True)
        failed |= dead != len(MUTANTS)
    return int(failed)


if __name__ == "__main__":
    sys.exit(main())
