"""Compare the worktree / branch / copy input readers with pinned Lair; structure, mutation and timing smoke lanes.

Judged Lair lines (by number and sha256, RANGES below): WORKTREES_INPUTS (the whole of
src/backend/inputs/worktrees.ts), identifier (src/backend/requests/common.ts), PATH_MAX (src/shared/input-limits.ts),
FILE_PATH_MAX, fits, idSchema, sha256Schema, filePathSchema and noNulTextSchema (src/backend/inputs/common.ts).
"""
import argparse
import hashlib
import importlib.util
import json
import os
from pathlib import Path
import platform
import random
import re
import shutil
import subprocess
import sys
import tempfile

sys.dont_write_bytecode = True
HERE = Path(__file__).resolve().parent
LAIR_COMMIT = "dc75b4738"
LAIR = Path(os.environ.get("LAIR_REPO", Path.home() / "Projects/lair"))
COMMON = "src/backend/inputs/common.ts"
READERS = "src/backend/inputs/worktrees.ts"
RANGES = (
    ("src/shared/input-limits.ts", 3, 3, "4a4279c547718ac4cd6fe7375454b117d9052046f69e963d313198c6b4a93085"),
    ("src/backend/requests/common.ts", 71, 71, "183ae81f8d47c853975466302679e53398a8a480e5c5627408e88e64cdec1cc3"),
    (COMMON, 42, 42, "ef2908a64cecd41e14e120af095e4ada0d6551a448c8a3bd14944a6ba6356430"),
    (COMMON, 89, 91, "ad73dcb4400823c5b5ab69dd5c680237e3ba53e5e80fdb3519c25401c056afac"),
    (COMMON, 94, 94, "747c1421c69404edb154fe82145e8701b4dd90a66d1f16093124b66ab940cb71"),
    (COMMON, 115, 115, "c7e9a243405a3277521f370d9618344dac83266bef79a87fcbffc5ae318d92c4"),
    (COMMON, 117, 117, "24e40821e32962c8742d384bf7ae9c301b5a1279103302e84ce9d5729603a145"),
    (COMMON, 123, 123, "13fe36f036d51d75f65eb166ca8d71f2483eb8b4d431b80e6cd9532190f88dff"),
    (READERS, 1, 129, "50c5eae4f3e9b1bbb46238e52a4ce6a51f5733aa327caf974fad4d8d2c84f71c"),
)
ID = "abcdef00-1234-abcd-5678-0123456789ab"
SHA = "a1" * 32
STEP = "A0-" * 12
BASES = (
    ("worktree-status", dict(worktreeId=ID)),
    ("worktree-prep-view", dict(action="settings", sourceRoot="relative")),
    ("worktree-prep-view", dict(action="preview", sourceRoot=".")),
    ("worktree-prep-view", dict(action="output", worktreeId=ID)),
    ("worktree-prep-view", dict(action="env", cwd="/cwd")),
    ("worktree-prep", dict(action="save-command", sourceRoot="/src", command="")),
    ("worktree-prep", dict(action="approve", sourceRoot="/src", hash=SHA)),
    ("worktree-prep", dict(action="rerun", worktreeId=ID)),
    ("worktree-prep", dict(action="skip", worktreeId=ID)),
    ("worktree-merge-view", dict(action="merge", worktreeId=ID)),
    ("worktree-merge-view", dict(action="clean", worktreeId=ID)),
    ("worktree-merge", dict(action="merge", worktreeId=ID, method="squash", message="", expectHead="A" * 40)),
    ("worktree-merge", dict(action="sync-base", worktreeId=ID)),
    ("worktree-merge", dict(action="recheck", worktreeId=ID)),
    ("worktree-merge", dict(action="clean", worktreeId=ID, discard=False, deleteBranch=True)),
    ("copy-view", dict(action="apply", worktreeId=ID)),
    ("copy-view", dict(action="clean", worktreeId=ID)),
    ("copy-change", dict(action="apply", worktreeId=ID, expect=SHA)),
    ("copy-change", dict(action="clean", worktreeId=ID, discard=False)),
    ("branch-view", dict(action="list", folder="/repo")),
    ("branch-view", dict(action="base-files", worktreeId=ID)),
    ("branch-view", dict(action="base-file", worktreeId=ID, path="file")),
    ("branch-view", dict(action="compare-files", sessionId=ID)),
    ("branch-view", dict(action="compare-file", sessionId=ID, after=ID, path="file")),
    ("branch-view", dict(action="delegation-files", sessionId=ID, delegationId=ID, attemptId=ID)),
    ("branch-view", dict(action="delegation-file", sessionId=ID, delegationId=ID, attemptId=ID, path="file")),
    ("branch-change", dict(action="create", folder="/repo", name="")),
    ("branch-change", dict(action="switch", folder="/repo", name="main")),
    ("branch-change", dict(action="rename", folder="/repo", name="new")),
)
MUTANTS = {
    "shift identifier hyphen": ("if i == 8 || i == 13", "if i == 9 || i == 13"),
    "allow uppercase SHA": ("if !lower_hex(s[i])", "if !lower_hex(s[i]) && s[i] != 65"),
    "raise folder path limit": ("return 8192;", "return 8193;"),
    "reject empty command": ("if command_ok(text) {", "if len(text) > 0 && command_ok(text) {"),
    "lower minimum head size": ("n < head_min()", "n < head_min() - 1"),
    "reject NUL in file path": ("utf16_fits(s, file_path_max());", "utf16_fits(s, file_path_max()) && no_nul(s);"),
    "drop turnId": ("return Some(BranchView::CompareFiles(keep));", "return Some(BranchView::CompareFiles(false));"),
    "drop rename from": ("return Some(BranchChange::Rename(keep));", "return Some(BranchChange::Rename(false));"),
    "count astral as one unit": ("if c >= 240 { return 2; }", "if c >= 240 { return 1; }"),
    "action_alias": ('    if string_eq(s, "recheck") {',
                     '    if string_eq(s, "sync_base") { return Some(Action::SyncBase); }\n    if string_eq(s, "recheck") {'),
    "clean_needs_bool": ("""Some(_delete) => { return Some(MergeRead::Clean(step_kept(step))); }
                        None => {}""", """Some(_delete) => { return Some(MergeRead::Clean(step_kept(step))); }
                        None => { return Some(MergeRead::Clean(step_kept(step))); }"""),
    "merge_method_any": ("""return Some(MergeMethod::Merge); }
    return None;""", """return Some(MergeMethod::Merge); }
    return Some(MergeMethod::Merge);"""),
    "step_keep_always": ("Some(text) => { return step_token_ok(text); }", "Some(_text) => { return true; }"),
}


def run(command):
    result = subprocess.run(list(map(str, command)), capture_output=True, text=True, timeout=600)
    if result.returncode:
        raise RuntimeError(f"{command}: exit {result.returncode}\n{result.stdout}\n{result.stderr}")
    return result.stdout


def full(kind, base):
    """A base record with every optional field present."""
    fields = dict(base)
    if kind == "worktree-merge":
        fields["planStepToken"] = STEP
    if base.get("action") == "compare-files":
        fields["turnId"] = ID
    if base.get("action") == "rename":
        fields["from"] = "old"
    return fields


def fixed_cases():
    """Inputs the random generators rarely make."""
    bases = [(kind, full(kind, base)) for kind, base in BASES]
    # Every text field with each of U+0000-U+001F.
    for kind, fields in bases:
        for key, value in fields.items():
            if isinstance(value, str):
                for c in range(32):
                    yield kind, dict(fields, **{key: value + chr(c)})
    for kind, fields in bases:
        for key in fields:
            # Empty command / message / name pass; empty sourceRoot / folder / path fail.
            if key in ("command", "message", "name", "from", "sourceRoot", "folder", "path", "cwd"):
                yield kind, dict(fields, **{key: ""})
            if key in ("sourceRoot", "cwd", "folder", "path"):
                limit = 4096 if key == "path" else 8192
                for n in (limit, limit + 1):
                    for text in ("x" * n, "\u00e9" * n, "\u524d" * n, "\U0001f600" * (n // 2) + "x" * (n % 2)):
                        yield kind, dict(fields, **{key: text})
            if key in ("worktreeId", "sessionId", "turnId", "after", "delegationId", "attemptId"):
                for text in (ID[:35], ID, ID + "a", "A" + ID[1:], ID[:-1] + "F"):
                    yield kind, dict(fields, **{key: text})
            if key == "expectHead":
                for n in (39, 40, 64, 65):
                    for c in ("a", "A", "F"):
                        yield kind, dict(fields, **{key: c * n})
            if key == "planStepToken":
                for text in (STEP[:35], STEP, STEP + "-", STEP.upper(), STEP.lower(), None, 5):
                    yield kind, dict(fields, **{key: text})
            if key in ("turnId", "from"):
                yield kind, {k: v for k, v in fields.items() if k != key}
                for sample in (None, ID, "not an id", 5, ""):
                    yield kind, dict(fields, **{key: sample})
    clean = dict(action="clean", worktreeId=ID, discard=False, deleteBranch=True)
    for kind in ("worktree-merge", "copy-change"):
        for key in ("discard", "deleteBranch"):
            for sample in (True, False, "true", 1, None):
                yield kind, dict(clean, **{key: sample})
            yield kind, {k: v for k, v in clean.items() if k != key}
    # Every action string (and near misses) sent to every reader.
    actions = ("settings", "preview", "output", "env", "save-command", "approve", "rerun", "skip", "apply", "clean",
               "merge", "sync-base", "recheck", "list", "base-files", "base-file", "compare-files", "compare-file",
               "delegation-files", "delegation-file", "create", "switch", "rename", "sync_base", "Merge", "")
    everything = dict(worktreeId=ID, sourceRoot="/src", cwd="/cwd", command="", hash=SHA, method="merge", message="",
                      expectHead="f" * 40, planStepToken=STEP, discard=False, deleteBranch=True, expect=SHA,
                      folder="/repo", path="file", sessionId=ID, turnId=ID, after=ID, delegationId=ID, attemptId=ID,
                      name="main", **{"from": "old"})
    for kind in dict(BASES):
        for action in actions:
            yield kind, dict(everything, action=action)
            if kind == "worktree-merge":
                for method in ("squash", "rebase", None):
                    yield kind, dict(everything, action=action, method=method)


def cases(seed, random_count):
    malformed = (None, [], {}, 7, True, False, "", "\0", "\n", "😀", "한", "\ud800")
    limits = dict(sourceRoot=8192, cwd=8192, folder=8192, path=4096,
                  command=10000, message=4000, name=300, **{"from": 300})

    def lengths(limit):
        for n in (limit - 1, limit, limit + 1):
            yield "x" * n
            yield "한" * n
            yield "😀" * (n // 2) + "x" * (n % 2)

    def variants(key, value):
        yield from malformed
        if key in limits:
            yield from lengths(limits[key])
            yield "x\0y"
            yield "x\n"
        if key in ("worktreeId", "sessionId", "turnId", "after", "delegationId", "attemptId", "hash", "expect"):
            yield from (value, value.upper(), value[:-1], value + "a", value + "\n",
                        value.replace("-", "a", 1), "g" + value[1:])
        if key == "expectHead":
            for n in (39, 40, 41, 63, 64, 65):
                yield "A" * n
                yield "f" * n
            yield from ("G" + "a" * 39, "a" * 40 + "\n", "a" * 39 + "\0")
        if key == "planStepToken":
            yield from (STEP[:-1], STEP, STEP + "-", STEP.lower(), STEP + "\n", "-" * 36, "g" + STEP[1:])
        if key == "method":
            yield from ("merge", "squash", "SQUASH", "rebase")

    for kind, base in BASES:
        yield kind, base
        fields = full(kind, base)
        for key, value in fields.items():
            yield kind, {k: v for k, v in fields.items() if k != key}
            for sample in variants(key, value):
                yield kind, dict(fields, **{key: sample})

    # Shared action names across readers with enough fields for all related shapes.
    overlap = dict(worktreeId=ID, method="merge", message="", expectHead="f" * 40,
                   planStepToken=STEP, discard=False, deleteBranch=True, expect=SHA)
    for action in ("apply", "clean", "merge"):
        for kind in ("worktree-merge", "worktree-merge-view", "copy-change", "copy-view"):
            yield kind, dict(overlap, action=action)
            yield kind, dict(overlap, action=action, worktreeId=None)
    yield "branch-change", dict(action="switch", folder="/repo", name="", **{"from": 7})
    for kind in dict(BASES):
        yield kind, {}
        yield kind, []

    rng = random.Random(seed)
    for _ in range(random_count):
        kind, base = rng.choice(BASES)
        sample = dict(base)
        key = rng.choice([*base, "planStepToken", "turnId", "from", "extra"])
        value = sample.get(key, rng.choice((ID, SHA, STEP)))
        if rng.randrange(4) == 0:
            sample.pop(key, None)
        elif isinstance(value, str) and rng.randrange(2) == 0:
            i = rng.randrange(len(value) + 1)
            sample[key] = value[:i] + rng.choice(("", "-", "A", "0", "\0", "\n", "😀")) + value[i + 1:]
        else:
            sample[key] = rng.choice((*malformed, ID, SHA, STEP))
        yield kind, sample


def lines_of(lair, source):
    return (lair / source).read_text(encoding="utf-8").splitlines()


def prepare(work, args):
    lair = args.lair_copy
    if lair is None:
        lair = work / "lair"
        for source in sorted({r[0] for r in RANGES}):
            target = lair / source
            target.parent.mkdir(parents=True, exist_ok=True)
            target.write_text(run(["git", "-C", LAIR, "show", f"{LAIR_COMMIT}:{source}"]), encoding="utf-8")
    for source, first, last, digest in RANGES:
        cut = "\n".join(lines_of(lair, source)[first - 1:last])
        if hashlib.sha256(cut.encode()).hexdigest() != digest:
            raise RuntimeError(f"pinned Lair lines changed: {source}:{first}-{last}")
    ranges = work / "ranges.json"
    ranges.write_text(json.dumps(RANGES))
    generated = list(cases(args.seed, args.random))
    fixed = list(fixed_cases())
    fixtures = generated + fixed
    print(f"cases: {len(generated)} generated + {len(fixed)} fixed", flush=True)
    fixture = work / "cases.json"
    fixture.write_text(json.dumps(fixtures), encoding="ascii")
    wire = work / "cases.txt"
    judge = [os.getenv("NODE", "node"), HERE / "judge.mjs", lair, ranges, fixture]
    run([*judge, "--wire", wire])
    return judge, wire, len(fixtures)


def types_of(source):
    out = []
    for kind, name, body in re.findall(r"^(?:pub )?(struct|enum) (\w+) \{(.*?)\}", source, re.M | re.S):
        members = [re.sub(r"\b\w+: ", "", m.strip()) for m in body.split(",") if m.strip()]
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
        params = params.replace("&", "")
        form = [len(re.findall(p, body)) for p in (r"\bwhile\b", r"\bif\b", r"\bmatch\b", r"=>", r"\breturn\b",
                                                  r"&&", r"\|\|", r'string_eq\(s, "|s == "')]
        out.append((name, params, result.strip(), tuple(form)))
    return out


def check_structure():
    """root.pruv against the hand: the same types (with payload types) and fns (signatures, `&` aside) in file order,
    and per fn the same count of loops, ifs, matches, arms, returns, && / || and text comparisons."""
    hand = re.sub(r"(?m)^[ \t]*//.*\n", "", (HERE / "hand/worktreein.rs").read_text())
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
        '"hand/worktreein.rs"', json.dumps(str(HERE / "hand/worktreein.rs"), ensure_ascii=False)
    )


def compare(exe, fixture, directory, label, hand_only=False):
    judge, wire, count = fixture
    lanes = ("hand",) if hand_only else ("hand", "pruv")
    outputs = []
    for lane in lanes:
        output = directory / f"{lane}.jsonl"
        output.write_text(run([exe, lane, wire]), encoding="ascii")
        outputs.append(output)
    reports = json.loads(run([*judge, *outputs]))
    differences = []
    for lane, report in zip(lanes, reports):
        differences.append(report["differences"])
        print(f"{label}/{lane}: {count} cases, {differences[-1]} unexplained", flush=True)
        for example in report["examples"]:
            print(json.dumps(example, ensure_ascii=True)[:650])
    return differences


def max_rss(exe):
    """Max RSS of one process per cell and lane (ru_maxrss: KiB on Linux, bytes on macOS)."""
    if not hasattr(os, "wait4"):
        return
    unit = 1 if platform.system() == "Darwin" else 1024
    for cell in ("command_ok L", "path_ok L", "branch_view M", "worktree_status tiny", "worktree_merge M"):
        sizes = []
        for lane in ("hand", "pruv"):
            process = subprocess.Popen([str(exe), "rss", cell, lane])
            _, status, usage = os.wait4(process.pid, 0)
            process.returncode = os.waitstatus_to_exitcode(status)
            if process.returncode:
                raise RuntimeError(f"rss {cell} {lane}: exit {process.returncode}")
            sizes.append(usage.ru_maxrss * unit)
        print(f"{cell} max RSS: hand {sizes[0]} Pruv {sizes[1]} {sizes[1] / sizes[0]:.3f}x", flush=True)


def mutate(common, compiler, compiler_run, work, fixture):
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
                               harness(), "worktreein", ["--manifest", str(manifest)])
        except RuntimeError as error:
            if "'stage': 'verify'" in str(error) and "timeout" not in str(error).lower():
                print(f"mutant {name}: killed by verifier")
                killed += 1
                continue
            raise
        hand, pruv = compare(exe, fixture, directory, f"mutant {name}")
        killed += int(hand == 0 and pruv > 0)
    print(f"mutants: {killed}/{len(MUTANTS)} killed")
    return killed == len(MUTANTS)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--lair-copy", type=Path, help=f"tree containing the four pinned sources at {LAIR_COMMIT}")
    parser.add_argument("--only", choices=("cases", "mutants", "perf", "structure"))
    parser.add_argument("--hand-only", action="store_true", help="use rustc and Node only")
    parser.add_argument("--seed", type=int, default=2026)
    parser.add_argument("--random", type=int, default=250)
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
            return int(any(compare(exe, fixture, work, "hand-only", hand_only=True)))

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
                                   directory, harness(), "worktreein", flags)
                if fixture:
                    clean = not any(compare(exe, fixture, directory, label))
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
                failed |= not mutate(common, compiler, compiler_run, work, fixture)
            else:
                print("mutants: blocked by rs/rust baseline", file=sys.stderr)
                failed = True
        return int(failed)


if __name__ == "__main__":
    try:
        sys.exit(main())
    except (RuntimeError, OSError, subprocess.SubprocessError) as error:
        sys.exit(str(error))
