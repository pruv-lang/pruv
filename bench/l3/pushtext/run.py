"""Run the push text port against the pinned Lair implementation."""
import argparse
import itertools
import json
import os
from pathlib import Path
import random
import re
import shutil
import subprocess
import sys

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
WORK = HERE / "work"
PIN = "8bd72631"
SOURCE = "src/remote/phone-push.ts"
HAND = HERE / "hand/pushtext.rs"
ROOT = HERE / "root.pruv"
MANIFEST = HERE / "pruv.json"
KINDS = ("approval question failed unknown result held delegation ended plan budget checks "
         "other constructor toString __proto__ hasOwnProperty valueOf").split() + ["", "한"]
MUTANTS = {
    "clip-limit": ("cut_end(trimmed, 80, false)", "cut_end(trimmed, 79, false)"),
    "wrong-fence": ("fenced = !fenced;", "fenced = true;"),
    "keep-link": ("if paren < n {", "if false {"),
    "ignore-non-ascii": ("|| x >= 128 { return true; }", "{ return true; }"),
    "key-too-short": ("<= 64 - (7 +", "< 64 - (7 +"),
    "ignore-minor": ("{ return minor; }", "{ return true; }"),
    "preview-at-title": ("if content == 2 && has_line", "if content == 1 && has_line"),
    "lose-step": ("bits = bits + 2;", "bits = bits + 1;"),
}


def command(args, *, input=None, check=True, timeout=600):
    return subprocess.run([str(a) for a in args], cwd=HERE, input=input, text=True,
                          capture_output=True, check=check, timeout=timeout)


def structure():
    pattern = re.compile(r"^(pub )?fn (\w+)", re.M)
    hand, pruv = (pattern.findall(path.read_text()) for path in (HAND, ROOT))
    if hand != pruv:
        raise RuntimeError(f"function names, order or visibility differ: {hand} != {pruv}")
    print(f"structure: {len(hand)} matching functions", flush=True)


def cases(seed, count):
    texts = ["", "\r", "\r\n \t", "\r\n\rA\rB\nC", "A", "!", "한", "a\x00b",
             "\u00a0\u3000\ufeff\u2028\u2029\u202f\u205f\u1680\u200a\x0b",
             "\u0085\n\u180e", " \u00a0\u3000\ufeff\u2028a\u3000b\u2029",
             "  ```js\r\nnot here\n~~~close\n# > 1. - **yes**",
             "~~~unclosed\nignored", "####### no", "###### yes", "１２. no",
             "> >x", "#\u3000>\t-\t12.\u00a0a", " \t-foo", "   \u2028a",
             "![한글](u) [second](abc(def))", "![x](broken\n[a](url)",
             "[[inner]](bad) [outer [inner](ok)", "[[a](x)](y)", "![a]() [b](u)",
             "a_*_b  __x___y `|`~  * z", "a" * 79 + "😀z", "😀" * 81, "한" * 81]
    yield from ({"text": text} for text in texts)
    yield from ({"text": text, "reply": expected} for text, expected in [
        ("😀\nalpha", "😀"), ("©\nnext", "©"), ("⁂\na", "⁂"),
        ("\u0301\na", "\u0301"), ("_\n12", "12"), ("\ufeff\nA", "A")])

    rng = random.Random(seed)
    atoms = texts[:30] + ["*", "_", "[", "]", "(x)", "> ", "\r", "\n", "🙂", "A"]
    for _ in range(count):
        yield {"text": "".join(rng.choices(atoms, k=rng.randrange(1, 12)))}

    def world(**changes):
        return dict(dict(kind="result", host="host", session="session", title=" title ", suffix=0,
                         hasPrefs=True, includeTitle=True, content=2, channels=1, approvalsOff=False,
                         questionsOff=False, issues=True, minor=True, resultMode=0, participated=True,
                         line="line", eventId="event", outcome="fail", hasSteps=True, step="step",
                         language="en"), **changes)

    for kind, has_prefs, content, channels, flags in itertools.product(
            KINDS, (False, True), range(3), (0, 1), (0, 15)):
        yield world(kind=kind, hasPrefs=has_prefs, content=content, channels=channels,
                    session="sid" if flags & 1 else "", line="visible" if flags & 2 else "",
                    eventId="event" if flags & 4 else "", outcome="pass" if flags & 8 else "")
    for kind, mode, flags in itertools.product(KINDS, range(3), range(32)):
        yield world(kind=kind, resultMode=mode, approvalsOff=bool(flags & 1),
                    questionsOff=bool(flags & 2), issues=bool(flags & 4), minor=bool(flags & 8),
                    participated=bool(flags & 16), hasSteps=bool(flags & 4),
                    step=" " if flags & 8 else "", language="ko" if flags & 16 else "")
    for host, suffix, delta in itertools.product(
            ["", "123456789", "1234567😀x", "한" * 9, "😀" * 5, "123456😀x"], (0, 1), (-1, 0, 1)):
        # Choose a session with the requested encoded length relative to the KD-1 host prefix.
        units = 0
        host_bytes = 0
        for char in host:
            units += len(char.encode("utf-16-le")) // 2
            if units > 8:
                break
            host_bytes += len(char.encode())
        width = 64 - 7 - host_bytes - (6 if suffix else 4) + delta
        yield world(host=host, session="한😀" + "s" * (width - 7), suffix=suffix)
    titles = ["", " ", "x" * 79, "x" * 80, "x" * 81, "x" * 79 + "😀",
              "x" * 78 + "😀x", "😀" * 41, "한" * 81, " " * 80 + "visible", "  \ufeff제목  "]
    for title, has_prefs, include, content in itertools.product(titles, (False, True), (False, True), range(3)):
        yield world(title=title, hasPrefs=has_prefs, includeTitle=include, content=content)
    for _ in range(count):
        yield world(kind=rng.choice(KINDS), host=rng.choice(titles), title=rng.choice(titles),
                    session=rng.choice(titles), suffix=rng.randrange(2), content=rng.randrange(3),
                    hasPrefs=rng.choice((True, False)), includeTitle=rng.choice((True, False)),
                    line=rng.choice(texts), channels=rng.randrange(2), outcome=rng.choice(("", "pass", "fail")),
                    eventId=rng.choice(("", "event")), language=rng.choice(("", "ko", "en")))


def judge(*args, check=True):
    return command(["node", "--experimental-strip-types", HERE / "judge.mjs", *args], check=check)


def prepare(args):
    if args.lair_copy:
        source = Path(args.lair_copy).resolve()
    else:
        source = WORK / "pinned"
        target = source / SOURCE
        target.parent.mkdir(parents=True, exist_ok=True)
        target.write_text(command(["git", "-C", "/Users/spica4345/Projects/lair",
                                   "show", f"{PIN}:{SOURCE}"]).stdout)
    (WORK / "cases.json").write_text(json.dumps(list(cases(args.seed, args.random))))
    print(f"{PIN}: {judge(source, WORK, 'prepare').stdout.strip()}", flush=True)


def harness(folder, solution=None, link=()):
    folder.mkdir(parents=True, exist_ok=True)
    main = folder / "main.rs"
    main.write_text((HERE / "harness.rs").read_text()
                    .replace("@HAND@", str(HAND)).replace("@SOL@", str(solution)))
    exe = folder / "runner"
    rustc = os.environ.get("RUSTC") or shutil.which("rustc") or Path.home() / ".cargo/bin/rustc"
    args = ["--cfg", "hand_only"] if solution is None else []
    command([rustc, "-O", "--edition", "2021", main, "-o", exe, *args, *link])
    return exe


def build(compiler, backend, folder, root=ROOT, manifest=MANIFEST):
    folder.mkdir(parents=True, exist_ok=True)
    rs = folder / "generated.rs"
    ll = folder / "generated.ll"
    options = ["-o", rs] if backend == "rust" else ["-o", ll, "--backend", "llvm", "--rust-bindings", rs]
    result = command([compiler, root, *options, "--manifest", manifest], check=False)
    if result.returncode:
        errors = [json.loads(line) for line in result.stdout.splitlines() if line.startswith("{")]
        return None, errors or result.stderr or result.stdout or f"exit {result.returncode}"
    link = []
    if backend == "llvm":
        clang = os.environ.get("CLANG") or shutil.which("clang")
        if not clang:
            raise RuntimeError("clang is required for rs/llvm")
        link.extend(["--cfg", "pruv_llvm"])
        for source, name, flags in [(ll, "generated", ["-Wno-override-module"]),
                                    (REPO / "pruvc/runtime.c", "runtime", ["-std=c11", "-DPRUV_RUST_ALLOCATOR"])]:
            obj = folder / (name + ".o")
            command([clang, "-O2", *flags, "-c", source, "-o", obj])
            link.extend(["-C", f"link-arg={obj}"])
    return harness(folder, rs, link), None


def compare(exe, *lanes, mutation=False):
    answers = exe.parent / "answers.txt"
    answers.write_text(command([exe, "cases"], input=(WORK / "cases.txt").read_text()).stdout)
    success = True
    for lane in lanes:
        result = judge("-", WORK, "check", answers, lane, check=False)
        if not mutation:
            print(f"{'Pruv' if lane else 'hand'}: {result.stdout.strip()}", flush=True)
        if result.returncode:
            # A judge crash is an infrastructure failure, not a killed mutant.
            if "unexplained differences" not in result.stdout:
                raise RuntimeError(result.stderr or "judge did not complete")
            if not mutation:
                print(result.stderr, file=sys.stderr)
            success = False
    return success


def mutants(compiler, backend, folder):
    root = ROOT.read_text()
    killed = 0
    for name, (before, after) in MUTANTS.items():
        if root.count(before) != 1:
            raise RuntimeError(f"ambiguous mutation: {name}")
        target = folder / name
        target.mkdir(parents=True, exist_ok=True)
        (target / ROOT.name).write_text(root.replace(before, after))
        shutil.copyfile(MANIFEST, target / MANIFEST.name)
        exe, errors = build(compiler, backend, target, target / ROOT.name, target / MANIFEST.name)
        if errors:
            if not isinstance(errors, list) or not all(error["stage"] == "verify" for error in errors):
                raise RuntimeError(f"{name}: unexpected compiler failure {errors}")
            verdict = "verifier"
        else:
            verdict = "cases" if not compare(exe, 1, mutation=True) else "SURVIVED"
        print(f"rs/{backend} {name}: {verdict}", flush=True)
        killed += verdict != "SURVIVED"
    print(f"rs/{backend}: {killed}/{len(MUTANTS)} mutants killed")
    return killed == len(MUTANTS)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--only", choices=("structure", "cases", "mutants", "perf"))
    parser.add_argument("--lair-copy", help="directory containing the pinned src/remote/phone-push.ts")
    parser.add_argument("--seed", type=int, default=1)
    parser.add_argument("--random", type=int, default=500)
    parser.add_argument("--rounds", type=int, default=5)
    args = parser.parse_args()
    if args.rounds < 1 or args.random < 0:
        parser.error("--rounds must be positive and --random nonnegative")
    structure()
    if args.only == "structure":
        return 0
    WORK.mkdir(exist_ok=True)
    os.environ["TMPDIR"] = str(WORK)
    check_cases = args.only != "perf"
    if check_cases:
        prepare(args)
        if not compare(harness(WORK / "hand"), 0):
            return 1
    compiler = os.environ.get("PRUVC_RS") or REPO / "pruvc-rs/target/release/pruvc"
    if not Path(compiler).is_file() and not shutil.which(str(compiler)):
        raise RuntimeError("set PRUVC_RS to an existing pruvc-rs executable")
    success = True
    for backend in ("rust", "llvm"):
        folder = WORK / backend
        try:
            exe, errors = build(compiler, backend, folder)
            if errors:
                raise RuntimeError(str(errors))
            print(f"rs/{backend}: verified and built", flush=True)
            if check_cases and not compare(exe, 0, 1):
                success = False
                continue
            if args.only in (None, "mutants"):
                success &= mutants(compiler, backend, folder / "mutants")
            if args.only in (None, "perf"):
                print(command([exe, "perf", args.rounds]).stdout, end="")
        except (RuntimeError, subprocess.SubprocessError) as exc:
            print(f"rs/{backend}: {getattr(exc, 'stderr', None) or exc}", file=sys.stderr)
            success = False
    return int(not success)


if __name__ == "__main__":
    try:
        sys.exit(main())
    except (OSError, RuntimeError, subprocess.SubprocessError) as exc:
        sys.exit(getattr(exc, "stderr", None) or str(exc))
