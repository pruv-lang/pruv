"""LMAP-ACJ runner: cases judged by Node on Lair src/backend/project-default-folder.ts at dc75b4738 (defaultFolderName,
DefaultFolderPick, defaultFolderFor), hand Rust and Pruv compared on rs/rust and rs/llvm; mutants of root.pruv; a
structure check over fns and types; a perf smoke (tiny / M): time, allocations, peak heap and max RSS against hand."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys
import tempfile
import os as _os, sys as _sys
_sys.path.insert(0, _os.path.join(_os.path.dirname(_os.path.abspath(__file__)), '..', '..', '..', 'tests'))
import llvm_lto  # noqa: E402

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
ROOT = HERE / "root.pruv"
HAND = HERE / "hand/deffolder.rs"
MANIFEST = HERE / "pruv.json"
LAIR = Path(os.environ.get("LAIR_REPO", str(Path.home() / "Projects/lair")))
LAIR_COMMIT = "dc75b4738"
SOURCE = "src/backend/project-default-folder.ts"
# The judged lines of SOURCE at LAIR_COMMIT: (first line, last line, sha256 of the lines joined by '\n').
RANGES = (
    (17, 17, "0a453f1a59e21aa0c7a74b0ec3ed5204d22ffc5d58dff281972a9827e5d2faf8"),
    (20, 24, "bfbbb00812f913236c0df58cca7726b9f3c5cb0ab603c804a21178a03c1ca7e7"),
    (27, 31, "95e040625876819807ff4d8d97611a1ce6f3aedd04b8322686fb0b7fb7a7fd22"),
    (38, 74, "aa912da8a202eb94741265818f1ca2c907406e3513dfab3122aec5c119d08744"),
)
Q_MUTANTS = (
    ("cap-astral-one-unit", "if c >= 240 {\n        w = 2;", "if c >= 248 {\n        w = 2;"),
    ("cap-continuation-counted", "if c < 128 || c >= 192 {", "if c < 128 {"),
    ("cap-off-by-one", "if u + w > NAME_UNITS {", "if u + w >= NAME_UNITS {"),
    ("no-second-trim", "let end: usize = trim_hi(name, lo, cut);", "let end: usize = cut;"),
    ("no-lead-trim", "let lo: usize = trim_lo(name, 0, n);", "let lo: usize = 0;"),
    ("ctl-c1-short", "s[i + 1] >= 128 && s[i + 1] <= 159 {", "s[i + 1] >= 128 && s[i + 1] <= 158 {"),
    ("ctl-no-line-separator-2029", "(s[i + 2] == 168 || s[i + 2] == 169)", "(s[i + 2] == 168)"),
    ("ctl-ascii-short", "if c <= 31 || c == 127 {", "if c <= 30 || c == 127 {"),
    ("blank-no-nbsp", "if c == 194 && i + 1 < len(s) && s[i + 1] == 160 {", "if c == 194 && i + 1 < len(s) && s[i + 1] == 161 {"),
    ("blank-back-no-wide", "if i - lo >= 3 && blank_len(s, i - 3) == 3 {", "if false && i - lo >= 3 && blank_len(s, i - 3) == 3 {"),
    ("replacement-char", "out = string_push_char(move out, 32);", "out = string_push_char(move out, 95);"),
    ("pick-default-index-zero", "if string_eq(vec_get::<Candidate>(folders, i).id, d) {", "if i > 0 && string_eq(vec_get::<Candidate>(folders, i).id, d) {"),
    ("pick-exact-index-zero", "Some(at) => { return Pick::Exact(at); }", "Some(at) => { if at > 0 { return Pick::Exact(at); } }"),
    ("scan-later-created-tie", "return str_cmp(fa.id, fb.id) < 0;", "return true;"),
    ("scan-id-reversed", "return str_cmp(fa.id, fb.id) < 0;", "return str_cmp(fa.id, fb.id) > 0;"),
    ("scan-created-reversed", "str_cmp(fa.created_at, fb.created_at)", "str_cmp(fb.created_at, fa.created_at)"),
    ("scan-taken-not-inserted", "let _added: bool = set_insert::<ref str>(inout taken, t);", ""),
    ("pick-real-kind", "return Pick::Real(at);", "return Pick::Exact(at);"),
    ("taken_ignored", "!set_contains::<ref str>(taken, f.id) && hit", "hit"),
    ("default_none_first", "return Pick::Existing(i);", "let none: HashSet<ref str> = set_new::<ref str>();\n          match best(folders, none, false) {\n            Some(at) => { return Pick::Exact(at); }\n            None => {}\n          }\n          return Pick::Existing(i);"),
)

def command(args, check=True):
    result = subprocess.run(list(map(str, args)), capture_output=True, timeout=600)
    if check and result.returncode:
        raise RuntimeError(f"{args[0]} exited {result.returncode}\n"
                           + (result.stdout + result.stderr).decode(errors="replace"))
    return result


def build(compiler, backend, source, directory):
    directory.mkdir(parents=True, exist_ok=True)
    generated = directory / "generated.rs"
    llvm = directory / "generated.ll"
    if backend == "rust":
        flags = ["--emit", "rs", "-o", generated]
    else:
        flags = ["--backend", "llvm", "--emit", "ll", "--rust-bindings", generated, "-o", llvm]
    result = command([compiler, source, "--manifest", source.with_name("pruv.json"), *flags], check=False)
    if result.returncode:
        errors = []
        for line in (result.stdout + result.stderr).decode(errors="replace").splitlines():
            if line.startswith("{"):
                errors.append(json.loads(line))
        if errors and all(error.get("stage") == "verify" for error in errors):
            return None, errors
        raise RuntimeError((result.stdout + result.stderr).decode(errors="replace"))

    link = []
    if backend == "llvm":
        clang = os.getenv("CLANG", "clang")
        link.extend(llvm_lto.bench_link_args(clang, llvm, REPO / "pruvc/runtime.c"))
    harness = directory / "main.rs"
    harness.write_text((HERE / "harness.rs").read_text()
                       .replace("@SOL@", str(generated)).replace("@HAND@", str(HAND)))
    exe = directory / "runner"
    rustc = os.getenv("RUSTC") or shutil.which("rustc") or Path.home() / ".cargo/bin/rustc"
    command([rustc, "-O", "--edition", "2021", *(["--cfg", "llvm"] if backend == "llvm" else []), harness, "-o", exe, *link])
    return exe, None


def compare(judge, exe, lane, mutation=False):
    result = command([*judge, exe, lane], check=False)
    output = result.stdout.decode().strip()
    verdict = re.fullmatch(rf"{lane}: \d+ fixtures, (\d+) unexplained differences", output)
    if not verdict or result.returncode != int(int(verdict[1]) != 0):
        raise RuntimeError(f"judge failed\n{output}\n{result.stderr.decode()}")
    print(output, flush=True)
    if result.returncode and not mutation:
        print(result.stderr.decode(), end="", file=sys.stderr)
    return result.returncode == 0


def check_structure():
    """root.pruv against the hand: the same fns and the same types (structs / enums with their member names) in file
    order, and per fn the same count of loops, vector reservations and pushes."""
    hand = re.sub(r'//[^\n]*', '', HAND.read_text())
    root = re.sub(r'(?m)^\s*//[^\n]*', '', ROOT.read_text())

    def fns(src):
        return re.findall(r'^\s*(?:pub )?fn (\w+)', src, re.M)

    def types(src):
        out = []
        for kind, name, body in re.findall(r'^(?:pub )?(struct|enum) (\w+) \{(.*?)\}', src, re.M | re.S):
            body = re.sub(r'\([^)]*\)', '', body)
            out.append((kind, name, tuple(re.sub(r'^pub ', '', m.strip()).split(':')[0] for m in body.split(',') if m.strip())))
        return out

    def body(src, name):
        m = re.search(rf'^([ \t]*)(?:pub )?fn {name}\b', src, re.M)
        return src[m.start():src.index(f'\n{m.group(1)}}}\n', m.start())]

    diffs = 0
    hf, rf = fns(hand), fns(root)
    if hf != rf:
        diffs += 1
        print(f'fns differ: hand {hf}\n  root {rf}')
    ht, rt = types(hand), types(root)
    if ht != rt:
        diffs += 1
        print(f'types differ: hand {ht}\n  root {rt}')
    for name in hf:
        if name not in rf:
            continue
        h = tuple(len(re.findall(p, body(hand, name))) for p in (r'\bwhile |\bloop \{', r'Vec::with_capacity\(', r'\.push\('))
        r = tuple(len(re.findall(p, body(root, name))) for p in (r'\bwhile ', r'vec_reserve::', r'vec_push::|string_push_char\('))
        if h != r:
            diffs += 1
            print(f'  {name}: hand loops/reservations/pushes {h}, root {r}')
    print(f'structure diff vs hand: {diffs} ({len(hf)} fns, {len(ht)} types)')
    return bool(diffs)


def judged_ranges(lair_copy):
    """the RANGES of SOURCE, each asserted by sha256, joined in order"""
    if lair_copy:
        text = (lair_copy / SOURCE).read_text()
    else:
        text = command(["git", "-C", LAIR, "show", f"{LAIR_COMMIT}:{SOURCE}"]).stdout.decode()
    lines = text.split("\n")
    pieces = []
    for first, last, digest in RANGES:
        piece = "\n".join(lines[first - 1:last])
        if hashlib.sha256(piece.encode()).hexdigest() != digest:
            raise RuntimeError(f"{SOURCE} {first}-{last}: sha256 differs from the pinned range")
        pieces.append(piece)
    return "\n".join(pieces)


def max_rss(cmd):
    """max resident set of one child process, in bytes"""
    process = subprocess.Popen(list(map(str, cmd)), stdout=subprocess.DEVNULL)
    _, status, usage = os.wait4(process.pid, 0)
    process.returncode = status
    if status:
        raise RuntimeError(f"rss run failed: {cmd}")
    return usage.ru_maxrss * (1 if sys.platform == "darwin" else 1024)


def perf(exe, backend, rounds):
    rows = {}
    for line in command([exe, "perf", rounds]).stdout.decode().splitlines():
        row = json.loads(line)
        rows[(row["cell"], row["lane"])] = row
    print(f"rs/{backend} perf (median ns per call over {rounds} alternating rounds; every pair is Pruv / hand)")
    for cell in ("tiny", "M"):
        s, h = rows[(cell, "pruv")], rows[(cell, "hand")]
        rss = {lane: max_rss([exe, "rss", cell, lane, rounds]) for lane in ("pruv", "hand")}
        print(f"  {cell:<4} ns {s['ns']:>10} / {h['ns']:>10} = {s['ns'] / h['ns']:.3f}  allocs {s['allocs']}/{h['allocs']}"
              f"  peak {s['peak']}/{h['peak']} = {s['peak'] / max(h['peak'], 1):.3f}"
              f"  rss {rss['pruv']}/{rss['hand']} = {rss['pruv'] / rss['hand']:.3f}"
              f"{'' if s['check'] == h['check'] else '  CHECK MISMATCH'}", flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--only", choices=["cases", "mutants", "structure", "perf"])
    parser.add_argument("--lair-copy", type=Path, help=f"a folder holding {SOURCE} at LAIR_COMMIT")
    parser.add_argument("--seed", type=int, default=2026)
    parser.add_argument("--random", type=int, default=200)
    parser.add_argument("--rounds", type=int, default=9)
    args = parser.parse_args()
    if args.rounds < 1 or args.random < 0:
        parser.error("rounds must be positive and random must be nonnegative")

    failed = check_structure()
    if args.only == "structure":
        return int(failed)
    compiler = Path(os.getenv("PRUVC_RS") or REPO / "pruvc-rs/target/release/pruvc")
    if not compiler.is_file():
        raise RuntimeError("set PRUVC_RS to an existing pruvc-rs executable")

    original = ROOT.read_text()
    with tempfile.TemporaryDirectory(prefix=".gate-", dir=HERE) as tmp:
        work = Path(tmp)
        os.environ["TMPDIR"] = str(work)
        judge = None
        if args.only != "perf":
            pieces = work / "pieces.ts"
            pieces.write_text(judged_ranges(args.lair_copy and args.lair_copy.resolve()))
            judge = [os.getenv("NODE", "node"), HERE / "judge.mjs", pieces, args.seed, args.random]
            print(command(judge).stdout.decode().strip(), flush=True)

        mutants = {}
        if args.only in (None, "mutants"):
            for name, before, after in Q_MUTANTS:
                if original.count(before) != 1:
                    raise RuntimeError(f"ambiguous mutation anchor: {name}")
                source = work / name / ROOT.name
                source.parent.mkdir()
                source.write_text(original.replace(before, after))
                shutil.copyfile(MANIFEST, source.with_name("pruv.json"))
                mutants[name] = source

        for backend in ("rust", "llvm"):
            try:
                exe, errors = build(compiler, backend, ROOT, work / backend)
                if errors:
                    raise RuntimeError(f"baseline verification failed: {errors}")
                print(f"rs/{backend}", flush=True)
                if judge:
                    hand_ok = compare(judge, exe, "hand")
                    pruv_ok = compare(judge, exe, "pruv")
                    failed |= not (hand_ok and pruv_ok)
                if args.only in (None, "perf"):
                    perf(exe, backend, args.rounds)
                killed = 0
                for name, source in mutants.items():
                    print(f"rs/{backend}/{name}", flush=True)
                    mutant, errors = build(compiler, backend, source, work / backend / name)
                    if errors:
                        print(f"killed by verification ({errors[0].get('code')})", flush=True)
                        killed += 1
                    else:
                        killed += not compare(judge, mutant, "pruv", mutation=True)
                if mutants:
                    print(f"rs/{backend}: {killed}/{len(mutants)} mutants killed", flush=True)
                    failed |= killed != len(mutants)
            except (OSError, RuntimeError, subprocess.SubprocessError) as exc:
                print(f"rs/{backend}: {exc}", file=sys.stderr, flush=True)
                failed = True
        return int(failed)


if __name__ == "__main__":
    try:
        sys.exit(main())
    except (OSError, RuntimeError, subprocess.SubprocessError) as exc:
        sys.exit(str(exc))
