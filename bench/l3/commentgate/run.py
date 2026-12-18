#!/usr/bin/env python3
"""Run the pinned Lair oracle against the QU entry points."""
import argparse
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile

sys.dont_write_bytecode = True
HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
sys.path.insert(0, str(REPO / "tests"))
from llvm_lto import bench_link_args

BACKENDS = ("rust", "llvm")
HAND = HERE / "hand/commentgate.rs"
ROOT = HERE / "root.pruv"
MUTANTS = (
    ("uuid-separator", "matches!(i, 8 | 13 | 18 | 23)", "matches!(i, 8 | 13 | 18 | 24)",
     "&& b == 45", "&& b == 95"),
    ("count-cap", "value <= 1_000_000_000", "value < 1_000_000_000",
     "return 0 <= value && value <= 1000000000;", "return 0 <= value && value < 1000000000;"),
    ("page-budget", "index < total && used <= budget", "index < total && used < budget",
     "return index < total && used <= budget;", "return index < total && used < budget;"),
    ("body-cap", "text_ok(body, BODY_MAX)", "text_ok(body, BODY_MAX - 1)",
     "return text_ok(value, 4000);", "return text_ok(value, 3999);"),
    ("actor-cap", "raw.iter().take(1000)", "raw.iter().take(1001)", None, None),
    ("last-role", "access.iter().find", "access.iter().rev().find", None, None),
    ("document-zero-line", "line: line.max(1)", "line", "return 1;", "return 0;"),
    ("preview-deleted", ".find(|item| !item.deleted)", ".next()", None, None),
)


def run(cmd, env, *, payload=None, check=True):
    result = subprocess.run(list(map(str, cmd)), cwd=HERE, env=env, input=payload,
                            text=True, capture_output=True, timeout=240)
    if check and result.returncode:
        raise RuntimeError(f"{cmd[0]} ({result.returncode})\n{result.stderr}\n{result.stdout}")
    return result


def tool(name):
    fallback = Path.home() / ".cargo/bin" / name
    return os.environ.get(name.upper()) or shutil.which(name) or str(fallback)


def source_copy(explicit, scratch):
    if explicit:
        return explicit.resolve()
    pinned = REPO / ".lair-delegation-notes/qtquqv/lair/comments.ts"
    target = scratch / "lair/src/backend/comments.ts"
    target.parent.mkdir(parents=True)
    shutil.copyfile(pinned, target)
    return scratch / "lair"


def compiler_path():
    candidates = [REPO / "pruvc-rs/target/release/pruvc", HERE / ".build/target/release/pruvc"]
    if "PRUVC_RS" in os.environ:
        return Path(os.environ["PRUVC_RS"]).resolve()
    return next((path for path in candidates if path.is_file()), candidates[0])


def json_link(scratch, env):
    dep = scratch / "json"
    dep.mkdir()
    (dep / "Cargo.toml").write_text(
        '[package]\nname="qu-json"\nversion="0.0.0"\nedition="2021"\n'
        '[lib]\npath="lib.rs"\n[dependencies]\nserde_json="=1.0.154"\n')
    (dep / "lib.rs").write_text("pub use serde_json::*;\n")
    lock = REPO / "pruvc-rs/Cargo.lock"
    shutil.copyfile(lock, dep / "Cargo.lock")
    target = dep / "target"
    run([tool("cargo"), "build", "--release", "--offline", "--manifest-path", dep / "Cargo.toml",
         "--target-dir", target], env)
    deps = target / "release/deps"
    (serde,) = deps.glob("libserde_json-*.rlib")
    return ["-L", f"dependency={deps}", "--extern", f"serde_json={serde}"]


def build(out, env, json_args, *, hand=HAND, root=ROOT, backend=None):
    out.mkdir()
    binding = out / "solution.rs"
    link = []
    if backend:
        llvm = backend == "llvm"
        ir = out / "solution.ll"
        cmd = [compiler_path(), root, "--manifest", root.with_name("pruv.json"), "--backend", backend,
               "--proof-cache", out.parent / "proof", "--module-cache", out.parent / "modules",
               "--emit", "ll" if llvm else "rs", "-o", ir if llvm else binding]
        if llvm:
            cmd += ["--rust-bindings", binding]
        emitted = run(cmd, env, check=False)
        if emitted.returncode:
            return None, emitted.stdout + emitted.stderr
        link = ["--cfg", "pruv"]
        if llvm:
            saved_temp = tempfile.tempdir
            saved_tmpdir = os.environ.get("TMPDIR")
            tempfile.tempdir = out
            os.environ["TMPDIR"] = str(out)
            try:
                link += ["--cfg", "llvm", *bench_link_args(
                    env.get("CLANG", "clang"), ir, REPO / "pruvc/runtime.c", rustc=tool("rustc"))]
            except RuntimeError as exc:
                return None, str(exc)
            finally:
                tempfile.tempdir = saved_temp
                if saved_tmpdir is None:
                    del os.environ["TMPDIR"]
                else:
                    os.environ["TMPDIR"] = saved_tmpdir
    main = out / "main.rs"
    main.write_text((HERE / "harness.rs").read_text().replace("@HAND@", str(hand)).replace("@SOL@", str(binding)))
    exe = out / "runner"
    built = run([tool("rustc"), "--edition=2021", "-A", "dead_code", "-A", "unused_variables",
                 "-O", main, "-o", exe, *json_args, *link], env, check=False)
    if built.returncode:
        return None, built.stdout + built.stderr
    return exe, ""


def differences(exe, cases, env):
    payload = "".join(json.dumps({"op": c["op"], "args": c["args"]}, ensure_ascii=False) + "\n" for c in cases)
    lines = run([exe], env, payload=payload).stdout.split("\n")
    assert lines[-1] == "" and len(lines) == len(cases) + 1, "runner output line count"
    return [case["label"] for line, case in zip(lines, cases) if json.loads(line) != case["expected"]]


def mutate(path, out, old, new):
    source = path.read_text()
    if source.count(old) != 1:
        raise RuntimeError(f"stale mutation in {path}: {old}")
    out.write_text(source.replace(old, new))
    return out


def verify_rejected(data):
    for line in data.splitlines():
        try:
            diag = json.loads(line)
        except ValueError:
            continue
        if isinstance(diag, dict) and diag.get("stage") == "verify" and diag.get("code") not in ("verify_unknown", "verify_resource_limit", "verify_timeout"):
            return True
    return False


def mutations(cases, shared, scratch, env, json_args, baseline):
    scores = {lane: [0, 0] for lane in baseline}
    for name, hand_old, hand_new, pruv_old, pruv_new in MUTANTS:
        folder = scratch / name
        folder.mkdir()
        hand = mutate(HAND, folder / HAND.name, hand_old, hand_new)
        root = None
        if pruv_old:
            root = mutate(ROOT, folder / ROOT.name, pruv_old, pruv_new)
            shutil.copyfile(HERE / "pruv.json", folder / "pruv.json")
        for lane in baseline:
            if lane != "hand" and root is None:
                continue
            scores[lane][1] += 1
            exe, diagnostic = build(folder / lane, env, json_args, hand=hand, root=root,
                                    backend=None if lane == "hand" else lane)
            if exe:
                diff = differences(exe, cases if lane == "hand" else shared, env)
                outcome = "killed by " + diff[0] if diff else "survived"
                killed = bool(diff)
            else:
                killed = lane != "hand" and verify_rejected(diagnostic)
                outcome = "proof rejected" if killed else f"build failed\n{diagnostic}"
            scores[lane][0] += killed
            print(f"{lane}/{name}: {outcome}", flush=True)
    for lane, (killed, total) in scores.items():
        print(f"{lane}: {killed}/{total} mutants killed")
    return all(killed == total for killed, total in scores.values())


def performance(exes, env):
    print("Smoke only, loaded. Ratios owed to REMEAS-n.")
    for cell, iterations in [("id", 200000), ("body", 96), ("page", 1000000), ("actor", 500)]:
        samples = {}
        for lane, exe in exes.items():
            if cell == "actor" and lane != "hand":
                continue
            # A fresh parent keeps RUSAGE_CHILDREN scoped to this one runner.
            probe = (
                "import json,resource,subprocess,sys;"
                "result=subprocess.check_output(sys.argv[1:],text=True);"
                "rss=resource.getrusage(resource.RUSAGE_CHILDREN).ru_maxrss;"
                "print(json.dumps([int(result),rss]))"
            )
            measured = run([sys.executable, "-c", probe, exe, "perf", cell, iterations], env)
            elapsed, rss = json.loads(measured.stdout)
            ns = elapsed / iterations
            rss_bytes = rss * (1 if sys.platform == "darwin" else 1024)
            samples[lane] = (ns, rss_bytes)
            hand_ns, hand_rss = samples["hand"]
            print(f"{cell}/{lane}: {ns:.1f} ns/call, max RSS {rss_bytes} bytes "
                  f"({ns / hand_ns:.2f}x time, {rss_bytes / hand_rss:.2f}x RSS)")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--only", choices=("cases", "mutants", "perf"), default="cases")
    parser.add_argument("--lair-copy", type=Path)
    opts = parser.parse_args()
    with tempfile.TemporaryDirectory(dir=HERE, prefix=".qu-") as directory:
        scratch = Path(directory)
        env = dict(os.environ, TMPDIR=directory, PYTHONDONTWRITEBYTECODE="1")
        env["PATH"] = str(Path(tool("rustc")).parent) + os.pathsep + env["PATH"]
        cases = json.loads(run(["node", HERE / "judge.mjs", source_copy(opts.lair_copy, scratch)], env).stdout)
        shared = [case for case in cases if case["shared"]]
        print(f"oracle: {len(cases)} cases, {len(shared)} shared, {len(cases) - len(shared)} hand-only", flush=True)
        json_args = json_link(scratch, env)
        exes = {}
        ok = True
        for lane in ("hand", *BACKENDS):
            if lane != "hand" and not compiler_path().is_file():
                print(f"{lane}: unrun (compiler absent: {compiler_path()})", flush=True)
                ok = False
                continue
            exe, error = build(scratch / lane, env, json_args, backend=None if lane == "hand" else lane)
            if exe is None:
                print(f"{lane}: build failed\n{error}", flush=True)
                ok = False
                continue
            target = cases if lane == "hand" else shared
            diff = differences(exe, target, env)
            print(f"{lane}: {len(target) - len(diff)}/{len(target)} cases matched", flush=True)
            if diff:
                print("differences:", ", ".join(diff))
                ok = False
            else:
                exes[lane] = exe
        if opts.only == "mutants":
            ok = mutations(cases, shared, scratch, env, json_args, exes) and ok
        elif opts.only == "perf" and "hand" in exes:
            performance(exes, env)
        return 0 if ok else 1


if __name__ == "__main__":
    try:
        sys.exit(main())
    except (OSError, RuntimeError, subprocess.TimeoutExpired) as exc:
        sys.exit(str(exc))
