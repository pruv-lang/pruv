"""LMAP-ABT runner: generated cases (exhaustive tables, boundaries, random) judged by Node on the Lair source lines at
LAIR_COMMIT, hand Rust and Pruv compared on rs/rust and rs/llvm; mutants of root.pruv; the structure check against the
hand; smoke perf cells (item_verdict tiny / M, write_gate tiny, turn_step tiny) in time and memory against hand.
usage: run.py [--only cases|mutants|structure|perf] [--seed N] [--random N] [--rounds N] [--lair-copy DIR] [--no-verify]
Env: LAIR_REPO (the Lair checkout, default ~/Projects/lair), PRUVC_RS (the compiler)."""
# Judged: Lair src/backend/kept-restore.ts at LAIR_COMMIT, lines 8-116. Names in that file: Place, same, KeptRestore.
import sys
sys.dont_write_bytecode = True
import argparse
import hashlib
import json
import os
import platform
from pathlib import Path
import re
import shutil
import subprocess
import tempfile

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
sys.path.insert(0, str(REPO / "tests"))
import llvm_lto  # noqa: E402
ROOT = HERE / "root.pruv"
HAND = HERE / "hand/keptplan.rs"
MANIFEST = HERE / "pruv.json"
LAIR_COMMIT = 'dc75b4738'
LAIR = Path(os.environ.get('LAIR_REPO', str(Path.home() / 'Projects/lair')))
FILE = 'src/backend/kept-restore.ts'
# The judged source: (file, first line, last line, sha256 of the lines joined by '\n')
RANGES = [(FILE, 8, 116, 'bbac6b3c920e264e0d26130597a59ace39338e14cfcccdaad6b651b623630aee')]
# (cell, size): tiny cells run `size` calls per round, the M cell runs 20 passes over `size` path states
CELLS = [('item_verdict_tiny', 2_000_000), ('write_gate_tiny', 2_000_000), ('item_verdict_M', 100_000),
         ('turn_step_tiny', 2_000_000)]
MUTANTS = (
    ('same-absent-needs-present', 'return b == Some(Kind::Absent);',
     'return true;'),
    ('same-skipped-equal', 'return a != Kind::Skipped && b == Some(a) && blob_equal;',
     'return b == Some(a) && blob_equal;'),
    ('same-blob-ignored', 'return a != Kind::Skipped && b == Some(a) && blob_equal;',
     'return a != Kind::Skipped && b == Some(a);'),
    ('gate-snapshot-first', 'if s.moved {',
     'if s.moved && !s.has_snapshot {'),
    ('gate-overflow-ignored', '|| s.overflow, ',
     ', '),
    ('gate-mixed-dropped', 'mixed_in || s.mixed)',
     'mixed_in)'),
    ('pre-unsafe-ignored', '|| before == Some(Kind::Skipped) || !before_safe {',
     '|| before == Some(Kind::Skipped) {'),
    ('pre-skipped-ignored', 'if before == None || before == Some(Kind::Skipped) || !before_safe {',
     'if before == None || !before_safe {'),
    ('need-read-absent', 'return before != Kind::Absent;',
     'return true;'),
    ('verdict-skipped-state-ok', 'return Verdict::ReadFailed;',
     'return Verdict::Missing;'),
    ('verdict-unreadable-ignored', 'if before != Kind::Absent && !blob_readable {',
     'if before != Kind::Absent && !blob_readable && false {'),
    ('verdict-mixed-before-shared', '    if shared {\n        return Verdict::Protect(action, Reason::Shared);\n    }\n    if mixed {\n        return Verdict::Protect(action, Reason::Mixed);\n    }\n',
     '    if mixed {\n        return Verdict::Protect(action, Reason::Mixed);\n    }\n    if shared {\n        return Verdict::Protect(action, Reason::Shared);\n    }\n'),
    ('verdict-skipped-after-ok', 'if after == None || after == Some(Kind::Skipped) {',
     'if after == None {'),
    ('verdict-changed-ignored', 'if !same(state, after, blob_eq_after) {',
     'if false {'),
    ('verdict-action-swapped', 'let mut action: Action = Action::Write;\n    if before == Kind::Absent {\n        action = Action::Trash;',
     'let mut action: Action = Action::Trash;\n    if before == Kind::Absent {\n        action = Action::Write;'),
    ('write-trash-written', 'return Gate::Pending;',
     'return Gate::ReadBlob;'),
    ('write-changed-ignored', 'if !same(probe, Some(current), blob_eq_current) {',
     'if false {'),
    ('write-missing-ignored', 'if i.before == Kind::Absent || i.before == Kind::Skipped {',
     'if i.before == Kind::Absent {'),
    ('end-place-ignored', 'if place_failed {',
     'if place_failed && false {'),
    ('trash-expect-absent', 'if state == Kind::Absent || state == Kind::Skipped {\n        return false;',
     'if state == Kind::Skipped {\n        return false;'),
    ('trash-expect-no-item', 'return item && same(',
     'return same('),
    ('same-undefined-is-absent', 'return b == Some(Kind::Absent);',
     'return b == None || b == Some(Kind::Absent);'),
    ('verdict-reason-unknown-first', '    if mixed {\n        return Verdict::Protect(action, Reason::Mixed);\n    }\n    if after == None || after == Some(Kind::Skipped) {\n        return Verdict::Protect(action, Reason::Unknown);\n    }\n',
     '    if after == None || after == Some(Kind::Skipped) {\n        return Verdict::Protect(action, Reason::Unknown);\n    }\n    if mixed {\n        return Verdict::Protect(action, Reason::Mixed);\n    }\n'),
    ('turn-slot-absent-mixed', 'None => { return TurnStep::Go(shared_in, mixed_in); }',
     'None => { return TurnStep::Go(shared_in, true); }'),
)


def command(args, check=True):
    result = subprocess.run(list(map(str, args)), capture_output=True, timeout=600)
    if check and result.returncode:
        raise RuntimeError(f"{args[0]} exited {result.returncode}\n"
                           + (result.stdout + result.stderr).decode(errors="replace"))
    return result


def build(compiler, backend, source, directory, extra=()):
    directory.mkdir(parents=True, exist_ok=True)
    generated = directory / "generated.rs"
    llvm = directory / "generated.ll"
    if backend == "rust":
        flags = ["--emit", "rs", "-o", generated]
    else:
        flags = ["--backend", "llvm", "--emit", "ll", "--rust-bindings", generated, "-o", llvm]
    result = command([compiler, source, "--manifest", source.with_name("pruv.json"), *flags, *extra], check=False)
    if result.returncode:
        errors = []
        for line in (result.stdout + result.stderr).decode(errors="replace").splitlines():
            if line.startswith("{"):
                errors.append(json.loads(line))
        if errors and all(error.get("stage") == "verify" for error in errors):
            return None, errors
        raise RuntimeError((result.stdout + result.stderr).decode(errors="replace"))

    rustc = os.getenv("RUSTC") or shutil.which("rustc") or Path.home() / ".cargo/bin/rustc"
    link = []
    if backend == "llvm":
        clang = os.getenv("CLANG", "clang")
        link, error = llvm_lto.host_objects(rustc, clang, llvm, REPO / "pruvc/runtime.c", directory, "gen")
        if error:
            raise RuntimeError(error)
    harness = directory / "main.rs"
    harness.write_text((HERE / "harness.rs").read_text()
                       .replace("@SOL@", str(generated)).replace("@HAND@", str(HAND)))
    exe = directory / "runner"
    command([rustc, "-O", "--edition", "2021", *(["--cfg", "llvm"] if backend == "llvm" else []), harness, "-o", exe, *link])
    return exe, None


def compare(judge, exe, lane, mutation=False):
    result = command([*judge, exe, lane], check=False)
    output = result.stdout.decode().strip()
    verdict = re.fullmatch(rf"{lane}: \d+ fixtures, (\d+) unexplained differences", output)
    if not verdict or result.returncode != int(int(verdict[1]) != 0):
        # a mutant may stop the runner (a runtime-checked contract): that is a detection by the cases
        if mutation and "panicked at" in result.stderr.decode():
            print("the runner stopped on a case", flush=True)
            return False
        raise RuntimeError(f"judge failed\n{output}\n{result.stderr.decode()}")
    print(output, flush=True)
    if result.returncode and not mutation:
        print(result.stderr.decode(), end="", file=sys.stderr)
    return result.returncode == 0


def types_of(source):
    out = []
    for kind, name, body in re.findall(r'^(?:pub )?(struct|enum) (\w+) \{(.*?)\}', source, re.M | re.S):
        members = [m.strip().removeprefix('pub ') for m in body.split(',') if m.strip()]
        if kind == 'enum':
            members = [re.sub(r'\b\w+: ', '', m) for m in members]
        out.append((kind, name, tuple(members)))
    return out


def fns_of(source, pruv):
    """(name, params, result, body form) per fn; contracts are Pruv-only lines; `&x` and `&[T]` read as the Pruv form."""
    if pruv:
        source = re.sub(r'^ +(?:ensures|requires|invariant|decreases) .*\n', '', source, flags=re.M)
    out = []
    for name, params, result, body in re.findall(
            r'^(?:pub )?fn (\w+)\((.*?)\) -> ([^\n{]+?)\s*\{(.*?)^\}$', source, re.M | re.S):
        params = re.sub(r'&\[(\w+)\]', r'Vec<\1>', params).replace('&', '')
        form = [len(re.findall(p, body)) for p in (r'\bwhile\b', r'\bif\b', r'\bmatch\b', r'=>', r'&&', r'\|\|',
                                                  r'==|!=|string_eq\(|\.is_empty\(\)')]
        out.append((name, params, result.strip(), tuple(form)))
    return out


def check_structure():
    """The same types (fields, variants and payload types) and fns (signatures) in file order, and per fn the same count
    of loops, ifs, matches, arms, &&, || and comparisons."""
    hand = re.sub(r'(?m)^[ \t]*//.*\n', '', HAND.read_text())
    root = re.sub(r'(?m)^[ \t]*//.*\n', '', ROOT.read_text())
    differences, counts = 0, []
    for label, h, p in (('types', types_of(hand), types_of(root)), ('fns', fns_of(hand, False), fns_of(root, True))):
        counts.append(len(h))
        for k in range(max(len(h), len(p))):
            a = h[k] if k < len(h) else None
            x = p[k] if k < len(p) else None
            if a != x:
                differences += 1
                print(f'{label} differ: hand {a}\n  root {x}')
    for label, text, got in (('types', hand, counts[0]), ('fns', hand, counts[1])):
        pat = r'^(?:pub )?(?:struct|enum) ' if label == 'types' else r'^(?:pub )?fn '
        declared = len(re.findall(pat, text, re.M))
        if got != declared:
            differences += 1
            print(f'{label}: parser read {got} of {declared}')
    print(f'structure diff vs hand: {differences} ({counts[0]} types, {counts[1]} fns)', flush=True)
    return bool(differences)


def lair_copy(work, given):
    if given:
        text = (given / FILE).read_text()
    else:
        text = command(["git", "-C", LAIR, "show", f"{LAIR_COMMIT}:{FILE}"]).stdout.decode()
    (_, first, end, sha), = RANGES
    block = "\n".join(text.split("\n")[first - 1:end])
    if hashlib.sha256(block.encode()).hexdigest() != sha:
        raise RuntimeError("judged lines changed")
    print(f"source: {end - first + 1} lines in {len(RANGES)} range of {FILE} match {LAIR_COMMIT} (number, hash)", flush=True)
    dest = work / "lair" / FILE
    dest.parent.mkdir(parents=True, exist_ok=True)
    dest.write_text(text)
    return work / "lair"


def max_rss(exe, cell, n, lane):
    pid = os.posix_spawn(str(exe), [str(exe), "rss", cell, str(n), lane], os.environ)
    _, status, usage = os.wait4(pid, 0)
    if status:
        raise RuntimeError(f"rss {cell} {lane} failed")
    return usage.ru_maxrss * (1 if platform.system() == "Darwin" else 1024)


def run_perf(exe, backend, rounds):
    print(f"perf rs/{backend}: {platform.node()} {platform.system()}, 1-min load {os.getloadavg()[0]:.2f}, {rounds} rounds")
    bad = False
    for cell, n in CELLS:
        lines = command([exe, "perf", rounds, cell, n]).stdout.decode().split("\n")
        got = {r["lane"]: r for r in map(json.loads, filter(None, lines))}
        h, p = got["hand"], got["pruv"]
        if h["check"] != p["check"]:
            print(f"  {cell}: CHECK MISMATCH {h['check']} {p['check']}")
            bad = True
        rh, rp = max_rss(exe, cell, n, "hand"), max_rss(exe, cell, n, "pruv")
        print(f"  {cell} n={n}: ns pruv/hand = {p['median_ns']}/{h['median_ns']} = {p['median_ns'] / h['median_ns']:.3f}"
              f"  allocs {p['allocs_per_round']}/{h['allocs_per_round']}  peak heap {p['peak_bytes']}/{h['peak_bytes']}"
              f"  max RSS {rp}/{rh} = {rp / rh:.3f}", flush=True)
    return bad


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--only", choices=["cases", "mutants", "structure", "perf"])
    parser.add_argument("--lair-copy", type=Path, help=f"a folder holding {FILE} at LAIR_COMMIT")
    parser.add_argument("--seed", type=int, default=2026)
    parser.add_argument("--random", type=int, default=200)
    parser.add_argument("--rounds", type=int, default=9)
    parser.add_argument("--no-verify", action="store_true", help="pass --no-verify to pruvc")
    args = parser.parse_args()
    if args.rounds < 1 or args.random < 0:
        parser.error("rounds must be positive and random must be nonnegative")
    failed = False
    if args.only in (None, "structure"):
        failed |= check_structure()
        if args.only == "structure":
            return int(failed)
    compiler = Path(os.getenv("PRUVC_RS") or REPO / "pruvc-rs/target/release/pruvc")
    if not compiler.is_file():
        raise RuntimeError("set PRUVC_RS to an existing pruvc-rs executable")
    extra = ["--no-verify"] if args.no_verify else []

    original = ROOT.read_text()
    with tempfile.TemporaryDirectory(prefix=".gate-", dir=HERE) as tmp:
        work = Path(tmp)
        os.environ["TMPDIR"] = str(work)
        judge = None
        if args.only != "perf":
            lair = lair_copy(work, args.lair_copy and args.lair_copy.resolve())
            judge = [os.getenv("NODE", "node"), HERE / "judge.mjs", lair, args.seed, args.random]
            print(command(judge).stdout.decode().strip(), flush=True)

        mutants = {}
        if args.only in (None, "mutants"):
            for name, before, after in MUTANTS:
                if original.count(before) != 1:
                    raise RuntimeError(f"ambiguous mutation anchor: {name} ({original.count(before)})")
                source = work / name / ROOT.name
                source.parent.mkdir()
                source.write_text(original.replace(before, after))
                shutil.copyfile(MANIFEST, source.with_name("pruv.json"))
                mutants[name] = source

        for backend in ("rust", "llvm"):
            exe, errors = build(compiler, backend, ROOT, work / backend, extra)
            if errors:
                raise RuntimeError(f"baseline verification failed: {errors}")
            if args.only in (None, "cases"):
                print(f"rs/{backend}", flush=True)
                hand_ok = compare(judge, exe, "hand")
                pruv_ok = compare(judge, exe, "pruv")
                failed |= not (hand_ok and pruv_ok)
            if mutants:
                rejected = detected = survived = 0
                for name, source in mutants.items():
                    print(f"rs/{backend}/{name}", flush=True)
                    mutant, errors = build(compiler, backend, source, work / backend / name, extra)
                    if errors:
                        print("rejected by the compiler", flush=True)
                        rejected += 1
                    elif compare(judge, mutant, "pruv", mutation=True):
                        survived += 1
                    else:
                        detected += 1
                print(f"rs/{backend} mutants: {len(mutants)}, rejected by the compiler {rejected}, detected by cases "
                      f"{detected}, survived {survived}", flush=True)
                failed |= survived != 0
            if args.only in (None, "perf"):
                failed |= run_perf(exe, backend, args.rounds)
    return int(failed)


if __name__ == "__main__":
    try:
        sys.exit(main())
    except (OSError, RuntimeError, subprocess.SubprocessError) as exc:
        sys.exit(str(exc))
