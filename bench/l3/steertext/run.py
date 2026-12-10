"""Check steertext against Lair and optionally run the performance smoke cells."""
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
sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', '..', '..', 'tests'))
import llvm_lto  # noqa: E402

# Judged Lair names, all from src/remote/phone-delegation.ts: DELEGATION_STEER_PAGE_CHARS, isHighSurrogate,
# isLowSurrogate, delegationSteerText, delegationDirect, retryTails, delegationRetry; the types the judged signatures
# name: DelegationApplyHost, DelegationDirectArgs, DelegationDirectHost.
LAIR_COMMIT = 'dc75b4738'
SRC = 'src/remote/phone-delegation.ts'
LAIR = Path(os.getenv('LAIR_REPO') or Path.home() / 'Projects/lair')
# (first line, last line, sha256 of those lines joined by '\n'); no Lair text is stored here
RANGES = (
    (54, 54, '66f687356efc04466611fdcf4dfb37eeb3d69472eee67cf9e64b254b8f10ca2c'),
    (56, 57, '30c3a96122439983a96194fc4f4aa73f22ce2a0bb042dfd661b8e61b3e8ce17f'),
    (64, 76, 'a358764f232bae525299be6a419698b7ce2367f60efe9767d74ed222ab4f5cce'),
    (105, 114, '5f915a15c5a60185dc35eea9cff4036699136404fc9b01ea1d0951d7aa5da446'),
    (117, 117, 'ea5245e01c2b4f5f580c1a4855d75ce8a7111a7fca44d966cc27d2184b578830'),
    (125, 146, 'd6cc836c479ed80c0c34088d6ea241b909c716d8df32e0db263334677bae596d'),
)

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
ROOT = HERE / "root.pruv"
HAND = HERE / "hand/steertext.rs"
MANIFEST = HERE / "pruv.json"
Q_MUTANTS = (
    ("page-33k", "return 32768;", "return 32767;"),
    ("page-start-pulls-forward", "if u + w > offset_units {", "if u >= offset_units {"),
    ("astral-one-unit", "if c >= 240 {\n        w = 2;", "if c >= 248 {\n        w = 2;"),
    ("end-no-pullback", "} else if u + w > limit {", "} else if u >= limit {"),
    ("end-off-by-one", "} else if u + w > limit {", "} else if u + w >= limit {"),
    ("continuation-counted", "if c < 128 || c >= 192 {", "if c < 128 {"),
    ("next-never", "next_units = Some(u);", "next_units = None;"),
    ("past-end-start-zero", "start_byte = n;\n    start_units = u;", "start_byte = n;\n    start_units = 0;"),
    ("direct-takes-unmatched", "if m {", "if !m {"),
    ("retry-missing-is-waiting", "Source::Missing => { return Retry::Lost; }", "Source::Missing => { return Retry::Waiting; }"),
    ("retry-pending-ignored", "Source::Pending => { return Retry::Waiting; }", "Source::Pending => {}"),
    ("retry-two-fresh-ok", "if count == 1 {", "if count >= 1 {"),
    ("retry-before-ignored", "if !r.was_before && r.same_lineage {", "if r.same_lineage {"),
    ("retry-lineage-ignored", "if !r.was_before && r.same_lineage {", "if !r.was_before {"),
    ("retry-found-first-only", "Source::Missing => { return Retry::Lost; }", "Source::Missing => {}"),
)
LANES = ("page_bounds_L", "page_bounds_M", "direct_pick_tiny", "retry_pick_tiny")


def cut_lair(lair_copy):
    if lair_copy:
        text = (lair_copy / SRC).read_text(encoding='utf-8')
    else:
        text = command(["git", "-C", LAIR, "show", f"{LAIR_COMMIT}:{SRC}"]).stdout.decode()
    lines = text.split('\n')
    parts, total = [], 0
    for first, last, digest in RANGES:
        piece = lines[first - 1:last]
        joined = '\n'.join(piece)
        if len(piece) != last - first + 1 or hashlib.sha256(joined.encode()).hexdigest() != digest:
            raise RuntimeError(f"{SRC} {first}-{last} does not match {LAIR_COMMIT}")
        parts.append(joined)
        total += len(piece)
    print(f"source: {total} lines in {len(RANGES)} ranges of {SRC} match {LAIR_COMMIT} (number, sha256)", flush=True)
    return '\n'.join(parts) + '\n'


def check_structure():
    """the same fns and the same types (with member names) in file order, and per fn the same count of loops, ifs,
    matches and `==` tests."""
    hand = re.sub(r'//[^\n]*', '', HAND.read_text())
    root = re.sub(r'//[^\n]*', '', ROOT.read_text())
    root = re.sub(r'(?m)^\s*(?:requires|ensures|invariant|decreases)\b.*\n', '', root)

    def fns(src):
        return re.findall(r'^(?:pub )?fn (\w+)', src, re.M)

    def types(src):
        out = []
        for kind, name, body in re.findall(r'^(?:pub )?(struct|enum) (\w+) \{(.*?)\}', src, re.M | re.S):
            body = re.sub(r'\([^)]*\)', '', body)
            out.append((kind, name, tuple(re.sub(r'^pub ', '', m.strip()).split(':')[0] for m in body.split(',') if m.strip())))
        return out

    def form(src, name):
        start = re.search(rf'^(?:pub )?fn {name}\b', src, re.M).start()
        body = src[start:src.index('\n}\n', start)]
        return tuple(len(re.findall(p, body)) for p in (r'\bwhile ', r'\bif ', r'\bmatch ', r'=='))

    diffs = 0
    hf, rf, ht, rt = fns(hand), fns(root), types(hand), types(root)
    if hf != rf:
        diffs += 1
        print(f'fns differ: hand {hf}\n  root {rf}')
    if ht != rt:
        diffs += 1
        print(f'types differ: hand {ht}\n  root {rt}')
    for name in hf:
        if name in rf and form(hand, name) != form(root, name):
            diffs += 1
            print(f'  {name}: loops/ifs/matches/eq hand {form(hand, name)}, root {form(root, name)}')
    print(f'structure diff vs hand: {diffs} ({len(hf)} fns, {len(ht)} types)')
    return bool(diffs)


def command(args, check=True):
    result = subprocess.run(list(map(str, args)), capture_output=True, timeout=600)
    if check and result.returncode:
        raise RuntimeError(f"{args[0]} exited {result.returncode}\n"
                           + (result.stdout + result.stderr).decode(errors="replace"))
    return result


def build(compiler, backend, source, directory, verify=True):
    directory.mkdir(parents=True, exist_ok=True)
    generated = directory / "generated.rs"
    llvm = directory / "generated.ll"
    if backend == "rust":
        flags = ["--emit", "rs", "-o", generated]
    else:
        flags = ["--backend", "llvm", "--emit", "ll", "--rust-bindings", generated, "-o", llvm]
    extra = [] if verify else ["--no-verify"]
    result = command([compiler, source, "--manifest", source.with_name("pruv.json"), *flags, *extra], check=False)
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
    command([rustc, "-O", "--edition", "2021", harness, "-o", exe, *link])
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


def memory(exe, lane):
    """allocations and peak heap of one lane, and the max RSS (KB) of that process"""
    p = subprocess.Popen([str(exe), "mem", lane], stdout=subprocess.PIPE, text=True)
    out = p.stdout.read()
    _, status, usage = os.wait4(p.pid, 0)
    p.returncode = os.waitstatus_to_exitcode(status)
    if p.returncode:
        raise RuntimeError(f"mem {lane} exited {p.returncode}")
    rss = usage.ru_maxrss // 1024 if sys.platform == "darwin" else usage.ru_maxrss
    return {**json.loads(out), "rss_kb": rss}


def perf(exe, backend, rounds):
    rows = {}
    for line in command([exe, "perf", rounds]).stdout.decode().splitlines():
        row = json.loads(line)
        rows[row["lane"]] = row
    print(f"rs/{backend} perf, smoke (median of {rounds} rounds; ratio = Pruv / hand; pruv/hand allocs, peak heap B, max RSS KB)")
    for lane in LANES:
        p, h = rows[lane + "_sol"], rows[lane + "_hand"]
        mp, mh = memory(exe, lane + "_sol"), memory(exe, lane + "_hand")
        print(f"  {lane:<18} pruv {p['median_ns']:>11} hand {h['median_ns']:>11} ratio {p['median_ns'] / max(h['median_ns'], 1):.3f}"
              f" allocs {p['allocs']}/{h['allocs']} peak {p['peak']}/{h['peak']} rss {mp['rss_kb']}/{mh['rss_kb']}"
              f" check {'ok' if p['check'] == h['check'] else 'DIFF'}", flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--lair-copy", type=Path, help="directory containing the pinned src tree")
    parser.add_argument("--seed", type=int, default=2026)
    parser.add_argument("--random", type=int, default=200)
    parser.add_argument("--perf", action="store_true")
    parser.add_argument("--rounds", type=int, default=3)
    parser.add_argument("--only", choices=("structure", "cases", "mutants", "perf"))
    parser.add_argument("--no-verify", action="store_true", help="build mutants without the verifier (the cases must kill them)")
    args = parser.parse_args()
    if args.rounds < 1 or args.random < 0:
        parser.error("rounds must be positive and random must be nonnegative")

    if check_structure():
        return 1
    if args.only == "structure":
        return 0
    original = ROOT.read_text()
    compiler = Path(os.getenv("PRUVC_RS") or REPO / "pruvc-rs/target/release/pruvc")
    if not compiler.is_file():
        raise RuntimeError("set PRUVC_RS to an existing pruvc-rs executable")

    with tempfile.TemporaryDirectory(prefix=".gate-", dir=HERE) as tmp:
        work = Path(tmp)
        os.environ["TMPDIR"] = str(work)
        cut = work / "lair.ts"
        cut.write_text(cut_lair(args.lair_copy.resolve() if args.lair_copy else None), encoding="utf-8")
        judge = [os.getenv("NODE", "node"), HERE / "judge.mjs", cut, args.seed, args.random]
        print(command(judge).stdout.decode().strip(), flush=True)

        mutants = {}
        for name, before, after in Q_MUTANTS:
            if original.count(before) != 1:
                raise RuntimeError(f"ambiguous mutation anchor: {name}")
            source = work / name / ROOT.name
            source.parent.mkdir()
            source.write_text(original.replace(before, after))
            shutil.copyfile(MANIFEST, source.with_name("pruv.json"))
            mutants[name] = source

        failed = False
        for backend in ("rust", "llvm"):
            try:
                exe, errors = build(compiler, backend, ROOT, work / backend)
                if errors:
                    raise RuntimeError(f"baseline verification failed: {errors}")
                print(f"rs/{backend}", flush=True)
                hand_ok = compare(judge, exe, "hand")
                pruv_ok = compare(judge, exe, "pruv")
                failed |= not (hand_ok and pruv_ok)
                if (args.perf or args.only == "perf") and hand_ok and pruv_ok:
                    perf(exe, backend, args.rounds)
                if args.only in ("cases", "perf"):
                    continue
                killed = rejected = 0
                for name, source in mutants.items():
                    print(f"rs/{backend}/{name}", flush=True)
                    mutant, errors = build(compiler, backend, source, work / backend / name, not args.no_verify)
                    if errors:
                        print("killed by verification", flush=True)
                        killed += 1
                        rejected += 1
                    else:
                        killed += not compare(judge, mutant, "pruv", mutation=True)
                print(f"rs/{backend}: {killed}/{len(mutants)} mutants killed ({rejected} by verification)", flush=True)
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
