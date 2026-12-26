#!/usr/bin/env python3
"""Decide which CI jobs run. The only place for the job lists and for the "related change" rule of Windows.

In CI (step of the `gate` job in ci.yml, no arguments): writes `linux=`, `macos=`, `windows=` and `tree=` to
$GITHUB_OUTPUT. The first three are `none` or {"build", "unit", "shards": [{"name", "parts"}]} for ci-os.yml.

Locally: python3 tools/ci/plan.py [--kind pr|merge|nightly|manual|branch] PATH...    plan for those changed paths

pr      Linux (nothing for a documentation-only change); Windows build, unit, proc and napi for a related change.
merge   a push to main: Linux, the macOS runtime rows, Windows engineimport and host, and the Windows jobs of `pr` when
        the change is related (their fallback when the pull request could not run them).
nightly everything on every OS.
manual  like nightly. branch (a ci/** push): everything but the nightly job.
merge and nightly leave out jobs that already succeeded on the same tree.
"""
import json
import os
import re
import subprocess
import sys


def shards(*pairs):
    return [{"name": name, "parts": parts} for name, parts in pairs]


# `parts` name the steps of the shard job in ci-os.yml.
LINUX = shards(("runtime-rust", "run-rust"), ("runtime-llvm", "run-llvm"), ("run-all-rest", "run-rest"),
               ("trace", "trace-default trace-infer"), ("m3-rest", "m3-rest"), ("engineimport", "engineimport"),
               ("host", "host napi"))
NIGHTLY = shards(("nightly", "nightly"))
# GitHub runs at most five macOS jobs at a time, so macOS has fewer, longer shards.
MACOS = shards(("runtime-rust", "run-rust"), ("runtime-llvm", "run-llvm"),
               ("m3", "trace-default trace-infer m3-rest"), ("rest", "run-rest engineimport host"))
WINDOWS = shards(("trace", "trace-default"), ("trace-infer", "trace-infer"), ("engineimport", "engineimport"),
                 ("rest", "m3-rest reject"), ("proc", "proc"), ("host", "host"), ("napi", "napi"))
MACOS_MERGE = {"runtime-rust", "runtime-llvm"}
WINDOWS_PR = {"proc", "napi"}
WINDOWS_MERGE = {"engineimport", "host"}

# Changed paths that cannot affect what the Windows jobs of a pull request are for: code generated for processes, async
# and Node-API, foreign linking, the runtime, Windows setup and the build. Any path not listed here runs them.
NOT_WINDOWS = re.compile("|".join((
    r"LICENSE-(?:MIT|APACHE)", r"\.gitignore", r"\.githooks/.*",
    r"examples/.*", r"pkgs/.*", r"bridge/(?:collate|ocr|regex|text|wasm)/.*",
    r"bench/(?!l0/decode_adapter/).*",  # bridge/node, which the napi job builds, links the decode adapter
    r"pruvc/[^/]*\.py",  # the frozen Python compiler; runtime.c and pruv_owned.h next to it are compiled in
    r"tests/(?:golden|g3|g4|g4b|g5|g6|g7|g8|g9|g10|g10_net|s5|l3|inference|vacuity)/.*",
    r"tests/(?:parse_edge|check_edge|shim_edges|standalone|resident|abi)/.*",
    r"tools/(?:quality|qfuzz|testdata)/.*", r"tools/(?:check_clean\.sh|merge_check\.py|perf_gate\.py)",
    r"tools/(?:release_notices\.py|build_local_z3\.sh)",
    # Front end and verifier logic: no code generation and nothing that depends on the OS.
    r"pruvc-rs/crates/pruv-core/src/(?:lexer\.rs|parser\.rs|parser/.*|diagnostic\.rs)",
    r"pruvc-rs/crates/pruv-proof/src/(?:symbolic\.rs|symbolic/.*|infer\.rs|obligation\.rs|model\.rs|samples\.rs)",
)))
# Unrelated by their folder, but read by the `unit` job (pruv-proof/tests/jobs_determinism.rs).
UNIT_READS = {"tests/g3/proof/p01_identity.pruv", "tests/g9/proof/p25_generic_mutual.pruv",
              "tests/inference/g3_acc_sibling_counts.pruv"}

# These change the key of the z3 library or of every compiled dependency. Windows would build from nothing (over 30
# minutes), so the pull request leaves Windows to the run after the merge, which builds next to ci-cache.yml. A change of
# Cargo.lock does so only with another z3-src version: otherwise the Cargo cache restores the other dependencies.
NO_WINDOWS_CACHE = {"pruvc-rs/rust-toolchain.toml", "pruvc-rs/.cargo/config.toml", "tools/ci/z3_windows.sh",
                    ".github/actions/z3-cache/action.yml"}
LOCK = "pruvc-rs/Cargo.lock"


def is_doc(path):
    return path.endswith(".md") or path.startswith("docs/")


def z3_version(lock):
    found = re.search(r'name = "z3-src"\s+version = "([^"]+)"', lock)
    return found and found.group(1)


def windows_change(paths, new_z3=False):
    """"run", "skip" or "later" for the changed paths; None or nothing (the diff is unknown) runs."""
    if not paths:
        return "run"
    if new_z3 or NO_WINDOWS_CACHE.intersection(paths):
        return "later"
    if all(is_doc(p) or (NOT_WINDOWS.fullmatch(p) and p not in UNIT_READS) for p in paths):
        return "skip"
    return "run"


def jobs(system, wanted, unit, done):
    left = [s for s in wanted if f"{system} / {s['name']}" not in done]
    unit = unit and f"{system} / unit" not in done
    # Shards need the binaries of `build`, even when `build` itself already succeeded on this tree.
    build = bool(left) or f"{system} / build" not in done
    return {"build": build, "unit": unit, "shards": left} if build or unit else "none"


def only(all_shards, names):
    return [s for s in all_shards if s["name"] in names]


def plan(kind, paths=None, done=(), new_z3=False):
    """The jobs of each OS. `done` holds the names of jobs that already succeeded on the tree ("linux / host")."""
    if kind == "pr":
        docs = bool(paths) and all(map(is_doc, paths))
        windows = not docs and windows_change(paths, new_z3) == "run"
        return {"linux": "none" if docs else jobs("linux", LINUX, True, done), "macos": "none",
                "windows": jobs("windows", only(WINDOWS, WINDOWS_PR), True, done) if windows else "none"}
    if kind == "merge":
        related = windows_change(paths, new_z3) != "skip"
        names = WINDOWS_MERGE | (WINDOWS_PR if related else set())
        return {"linux": jobs("linux", LINUX, True, done),
                "macos": jobs("macos", only(MACOS, MACOS_MERGE), False, done),
                "windows": jobs("windows", only(WINDOWS, names), related, done)}
    linux = LINUX + NIGHTLY if kind in ("nightly", "manual") else LINUX
    return {"linux": jobs("linux", linux, True, done), "macos": jobs("macos", MACOS, True, done),
            "windows": jobs("windows", WINDOWS, True, done)}


def run_kind(event, ref):
    if event == "pull_request":
        return "pr"
    if event == "push":
        return "merge" if ref == "refs/heads/main" else "branch"
    return "nightly" if event == "schedule" else "manual"


def output(*command):
    return subprocess.run(command, check=True, stdout=subprocess.PIPE, encoding="utf-8").stdout


def changes(kind):
    """(the paths a pull request or a push to main changes, whether the z3-src version changes); (None, False) when that
    cannot be told."""
    try:
        if kind == "pr":
            output("git", "rev-parse", "--verify", "HEAD^2")  # the checkout is the merge commit of the pull request
            base = "HEAD^1"
        else:
            with open(os.environ["GITHUB_EVENT_PATH"], encoding="utf-8") as event:
                base = json.load(event)["before"]
            output("git", "fetch", "--no-tags", "--depth=1", "origin", base)
        paths = [p for p in output("git", "diff", "--name-only", "--no-renames", "-z", base, "HEAD").split("\0") if p]
        old, new = (z3_version(output("git", "show", f"{at}:{LOCK}")) if LOCK in paths else None for at in (base, "HEAD"))
        return paths, old != new
    except (subprocess.CalledProcessError, OSError, KeyError, ValueError, TypeError) as error:
        print(f"cannot tell the changed paths, running as if related: {error}")
        return None, False


def succeeded_jobs(repo, tree):
    """{job name: run id} of the jobs of ci.yml that succeeded on `tree` in runs of this repository (not forks)."""
    def api(path, jq):
        return output("gh", "api", "--paginate", f"repos/{repo}/actions/{path}", "--jq", jq).split("\n")[:-1]

    done = {}
    try:
        for run in set(api(f"artifacts?name=tested-tree-{tree}&per_page=100",
                           ".artifacts[].workflow_run | select(.head_repository_id == .repository_id) | .id")):
            if api(f"runs/{run}", '.path | split("@")[0]') == [".github/workflows/ci.yml"]:
                for name in api(f"runs/{run}/jobs?per_page=100", '.jobs[] | select(.conclusion == "success") | .name'):
                    done[name] = run
    except (subprocess.CalledProcessError, OSError) as error:
        print(f"cannot look up earlier runs, running every job: {error}")
        return {}
    return done


def main(argv):
    if argv:
        kind = "pr"
        if argv[0] == "--kind":
            kind, argv = argv[1], argv[2:]
        print(f"windows change: {windows_change(argv)}")
        print(json.dumps(plan(kind, argv), indent=1))
        return
    repo = os.environ["GITHUB_REPOSITORY"]
    kind = run_kind(os.environ["GITHUB_EVENT_NAME"], os.environ["GITHUB_REF"])
    paths, new_z3 = changes(kind) if kind in ("pr", "merge") else (None, False)
    tree = output("git", "rev-parse", "HEAD^{tree}").strip()
    done = succeeded_jobs(repo, tree) if kind in ("merge", "nightly") else {}
    result = plan(kind, paths, done, new_z3)
    lines = [f"tree={tree}"] + [f"{system}={value if value == 'none' else json.dumps(value)}"
                                for system, value in result.items()]
    with open(os.environ["GITHUB_OUTPUT"], "a", encoding="utf-8") as out:
        out.write("\n".join(lines) + "\n")
    report = [f"run: {kind}, changed paths: {'not needed or unknown' if paths is None else len(paths)}"]
    if kind in ("pr", "merge"):
        report.append(f"windows change: {windows_change(paths, new_z3)}")
    report += lines[1:]
    report += [f"already succeeded on this tree: {name} "
               f"(https://github.com/{repo}/actions/runs/{run})" for name, run in sorted(done.items())]
    print("\n".join(report))
    with open(os.environ["GITHUB_STEP_SUMMARY"], "a", encoding="utf-8") as summary:
        summary.write("".join(f"- {line}\n" for line in report))


if __name__ == "__main__":
    main(sys.argv[1:])
