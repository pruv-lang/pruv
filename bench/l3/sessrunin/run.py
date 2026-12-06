"""Compare sessrunin against the pinned Lair lines on both rs backends."""
import argparse
import importlib.util
import json
import os
from itertools import zip_longest
from pathlib import Path
import platform
import re
import subprocess
import sys

sys.dont_write_bytecode = True
HERE = Path(__file__).resolve().parent
WORK = HERE / "work"
ROOT = HERE / "root.pruv"
HAND = HERE / "hand" / "sessrunin.rs"
MANIFEST = HERE / "pruv.json"
LAIR = Path("/Users/spica4345/Projects/lair")
COMMIT = "8bd72631"
SOURCES = [
    "src/backend/requests/common.ts",
    "src/shared/contracts.ts",
    "src/shared/schedule-lists.ts",
    "src/shared/session-run.ts",
    "src/backend/accounts.ts",
    "src/backend/inputs/common.ts",
    "src/backend/inputs/session-run.ts",
]

MUTANTS = [
    ("forget_bom", "c == 239 && d == 187 && e == 191", "c == 239 && d == 187 && e == 190"),
    ("allow_duplicate_attachment", "!seen.insert(id) {", "!seen.insert(id) && false {"),
    ("allow_prepared_mismatch", "prepared_t != 0 && prepared != request", "false"),
    ("relax_restart_limit", "return 120;", "return 121;"),
]


def execute(command):
    proc = subprocess.run([str(arg) for arg in command], capture_output=True, text=True, timeout=600)
    if proc.returncode:
        raise RuntimeError(f"{command[0]} exited {proc.returncode}\n{proc.stdout}\n{proc.stderr}")
    return proc.stdout


def lair_checkout_copy(copy=WORK / "lair"):
    """Copy pinned sources and Valibot from the local checkout."""
    for source in SOURCES:
        (copy / source).parent.mkdir(parents=True, exist_ok=True)
        (copy / source).write_text(execute(["git", "-C", LAIR, "show", f"{COMMIT}:{source}"]))
    (copy / "valibot").mkdir(exist_ok=True)
    (copy / "valibot/index.mjs").write_bytes((LAIR / "node_modules/valibot/dist/index.mjs").read_bytes())
    return copy


def shape(path):
    source = re.sub(r"^(?:pub )?pred fn .*?^}\n", "", path.read_text(), flags=re.M | re.S)
    source = re.sub(r"^ +(?:ensures|requires|invariant|decreases) .*\n", "", source, flags=re.M)
    items = re.split(r"^(pub )?fn (\w+)\(", source, flags=re.M)
    result = []
    for public, name, definition in zip(items[1::3], items[2::3], items[3::3]):
        if path.suffix == ".rs" and name in ("str_len", "byte"):
            continue  # Rust adapters for Pruv len and byte indexing.
        params, definition = definition.split(") -> ", 1)
        returned, body = definition.split("{", 1)
        params = re.sub(r"\s+", " ", params.strip())
        params = params.replace("&[String]", "Vec<String>").replace("&[i64]", "[i64]").replace("&str", "str")
        params = re.sub(r"\b(?:u8|usize)\b", "i64", params)
        returned = re.sub(r"\s*! alloc\s*$", "", returned).strip().replace("usize", "i64")
        kinds = {"HashSet::new": "set", "set_new": "set", "Vec::new": "vec",
                 "vec_new": "vec", ".push(": "push", "vec_push": "push"}
        events = re.findall(
            r"\b(?:if|while|return)\b|HashSet::new|set_new|Vec::new|vec_new|\.push\(|vec_push"
            r"|\b(?:String::new|to_string|clone)\b", body
        )
        result.append((bool(public), name, params, returned, [kinds.get(x, x) for x in events]))
    return result


OUTIMPL = "impl Ints for compiled::pruv_owned::PruvOwned<i64> { fn ints(&self) -> &[i64] { self.as_slice() } }"


def rust_runner(gate, out, hand=HAND, compiled=None, extra=()):
    out.mkdir(parents=True, exist_ok=True)
    source = (HERE / "harness.rs").read_text().replace("@HAND@", str(hand))
    flags = []
    if compiled:
        source = source.replace("@SOL@", str(compiled))
        flags = ["--cfg", "pruv"]
    source = source.replace("@OUTIMPL@", OUTIMPL if extra else "")
    main = out / "main.rs"
    main.write_text(source)
    runner = out / "runner"
    execute([gate.RUSTC, "-O", "--edition", "2021", *flags, main, "-o", runner, *extra])
    return runner


def compile_backend(gate, backend):
    out = WORK / backend
    out.mkdir(exist_ok=True)
    built = gate.compile_pruv("rs", str(ROOT), str(out), backend,
                              ["--manifest", str(MANIFEST), "--proof-cache", str(out / "proof"),
                               "--module-cache", str(out / "module")])
    if built["rc"]:
        raise RuntimeError(f"rs/{backend} compile/verify: {built['errors'] or built['stderr']}")
    extra = []
    if built["ll"]:
        extra, error = gate.build_llvm_objects(built["ll"], backend, str(out))
        if error:
            raise RuntimeError(error)
    return rust_runner(gate, out, compiled=built["rs"], extra=extra)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--lair-copy", type=Path)
    parser.add_argument("--only", choices=["cases", "mutants", "structure", "perf"])
    parser.add_argument("--seed", type=int, default=1)
    parser.add_argument("--random", type=int, default=1000)
    args = parser.parse_args()
    if args.random < 0:
        parser.error("--random must be nonnegative")
    if args.only == "perf" and platform.system() != "Linux":
        parser.error("perf smoke requires PC Linux")

    if args.only in (None, "structure"):
        hand_shape, pruv_shape = shape(HAND), shape(ROOT)
        if hand_shape != pruv_shape:
            for h, p in zip_longest(hand_shape, pruv_shape):
                if h != p:
                    print("structure mismatch:", h, p)
            raise RuntimeError("structure mismatch")
        print(f"structure: {len(hand_shape)} matching functions, 0 differences", flush=True)
        if args.only == "structure":
            return 0

    spec = importlib.util.spec_from_file_location("sessrunin_support", HERE.parent / "supervisor/common.py")
    support = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(support)
    gate, _ = support.configure(WORK)
    lair = args.lair_copy.resolve() if args.lair_copy else None
    if lair is None and args.only != "perf":
        lair = lair_checkout_copy()

    def judge(label, runner):
        result = json.loads(execute([
            os.environ.get("SESSRUNIN_NODE", "node"), "--disable-warning=ExperimentalWarning",
            HERE / "judge.mjs", lair.resolve(), runner, args.seed, args.random,
        ]))
        print(f"{label}: {result['cases']} cases, {result['differences']} unexplained differences, "
              f"known {result['known']}", flush=True)
        if result["first"] and not label.startswith("mutant "):
            print(result["first"], flush=True)
        return result["differences"]

    failed = False
    if args.only in (None, "cases", "mutants"):
        failed = bool(judge("hand", rust_runner(gate, WORK / "hand")))
    if args.only in (None, "cases", "perf"):
        for _, backend in support.PAIRS:
            runner = compile_backend(gate, backend)
            if args.only == "perf":
                print(f"smoke, PC Linux, rs/{backend}", flush=True)
                print(execute([runner, "perf"]), end="")
            else:
                failed |= bool(judge(f"rs/{backend}", runner))
                if args.only is None:
                    print(f"smoke, PC Linux, rs/{backend}", flush=True)
                    print(execute([runner, "perf"]), end="")
    if args.only in (None, "mutants"):
        source = HAND.read_text()
        for name, old, new in MUTANTS:
            assert source.count(old) == 1, old
            out = WORK / name
            out.mkdir(exist_ok=True)
            mutant = out / HAND.name
            mutant.write_text(source.replace(old, new))
            differences = judge("mutant " + name, rust_runner(gate, out, hand=mutant))
            print(f"{name}: {'killed' if differences else 'survived'}", flush=True)
            failed |= differences == 0
    return int(failed)


if __name__ == "__main__":
    sys.exit(main())
