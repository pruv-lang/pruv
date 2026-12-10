"""Check netrecords against Lair dc75b4738 and optionally run the performance smoke cells."""
import argparse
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
HAND = HERE / "hand/netrecords.rs"
MANIFEST = HERE / "pruv.json"
LAIR = Path(os.environ.get("LAIR_REPO", str(Path.home() / "Projects/lair")))
COMMIT = "dc75b4738"
SOURCES = ("src/desktop/browser/network-records.ts", "src/desktop/browser/agent-type.ts", "src/desktop/browser/net-redact.ts")
Q_MUTANTS = (
    ("slice-unit-pair-one", "if c >= 240 { w = 2; }", "if c >= 241 { w = 2; }"),
    ("slice-no-pair-width", "if c >= 240 { w = 2; }", "if c >= 255 { w = 2; }"),
    ("slice-continuation-counted", "if c < 128 || c >= 192 {\n      let mut w", "if c < 128 || c >= 191 {\n      let mut w"),
    ("slice-over-allowed", "if units + w > max {", "if units + w > max + 1 {"),
    ("slice-cut-after-char", "return at;\n      }\n      units", "return at + 1;\n      }\n      units"),
    ("postcut-limit", "slice_end(post, 2048) < len(post)", "slice_end(post, 2047) < len(post)"),
    ("over-limit-no-byte-test", "(units > 349525 && len(text) > 1048576)", "false"),
    ("fold-skips-a", "if c >= 65 && c <= 90", "if c >= 66 && c <= 90"),
    ("secret-no-bearer", ' || fold_at(name, at, "bearer")', ""),
    ("address-referrer2", '(n == 7 && fold_at(name, 0, "referer"))', '(n == 7 && fold_at(name, 0, "referer")) || (n == 9 && fold_at(name, 0, "referrer2"))'),
    ("clip-recut-at-limit", "if utf16_units(masked) > limit {", "if utf16_units(masked) >= limit {"),
    ("header-address-before-secret", "  if secret_header_name(name) {\n    return HeaderStep::Secret;\n  }\n  if address_header_name(name) && !over_net_limit(value) {\n    return HeaderStep::Address;\n  }\n",
     "  if address_header_name(name) && !over_net_limit(value) {\n    return HeaderStep::Address;\n  }\n  if secret_header_name(name) {\n    return HeaderStep::Secret;\n  }\n"),
    ("header-address-value-limit", "address_header_name(name) && !over_net_limit(value)", "address_header_name(name)"),
    ("header-bytes-name-only", "total = total + a + b;", "total = total + a;"),
    ("weight-base", "{\n  return 200 + s.url", "{\n  return 199 + s.url"),
    ("weight-drops-mime", "return 200 + s.url + s.post + s.failure + s.mime +", "return 200 + s.url + s.post + s.failure +"),
    ("bytes-after-sign", "return bytes + weight - old;", "return bytes + old - weight;"),
    ("ring-count-limit", "while n - dropped > 200 ||", "while n - dropped > 201 ||"),
    ("ring-bytes-limit", "total > 1048576 && n - dropped", "total > 1048577 && n - dropped"),
    ("ring-keeps-one", "&& n - dropped > 1)", "&& n - dropped > 0)"),
    ("ring-bytes-ignored", "(total > 1048576 && n - dropped > 1)", "(false && n - dropped > 1)"),
    ("ring-no-subtract", "total = total - w;", "total = total - 0;"),
    ("confirm-loader-unset", "if loader_set && r.main && r.is_doc", "if r.main && r.is_doc"),
    ("confirm-main-ignored", "if loader_set && r.main && r.is_doc", "if loader_set && r.is_doc"),
    ("confirm-doc-ignored", "r.main && r.is_doc && r.loader_eq {", "r.main && r.loader_eq {"),
    ("confirm-loader-ignored", "r.main && r.is_doc && r.loader_eq {", "r.main && r.is_doc {"),
    ("main-unknown-false", "  return true;\n}\n\npub fn net_event_verdict", "  return false;\n}\n\npub fn net_event_verdict"),
    ("verdict-frame-loader-ignored", "if f.loader_is_text { return NetStep::MainFrameLoader; }", ""),
    ("verdict-frame-parent-ok", "if !f.frame_main { return NetStep::Nothing; }", ""),
    ("verdict-redirect-without-existing", "if f.has_existing && f.redirect { return NetStep::Redirect; }", "if f.redirect { return NetStep::Redirect; }"),
    ("verdict-url-ignored", "if !f.url_is_text { return NetStep::Nothing; }", ""),
    ("verdict-response-without-existing", "if !f.has_existing { return NetStep::Nothing; }", "if kind == NetEvent::ResponseReceived { return NetStep::Response; }\n  if !f.has_existing { return NetStep::Nothing; }"),
    ("verdict-data-zero", "if f.data_ok { return NetStep::Data; }", "if true { return NetStep::Data; }"),
    ("verdict-finished-step", "if kind == NetEvent::LoadingFinished { return NetStep::Finished; }", "if kind == NetEvent::LoadingFinished { return NetStep::Data; }"),
    ("verdict-canceled-last", "if f.canceled { return NetStep::FailedCanceled; }\n    if f.error_text { return NetStep::FailedText; }", "if f.error_text { return NetStep::FailedText; }\n    if f.canceled { return NetStep::FailedCanceled; }"),
    ("verdict-failed-text-ignored", "if f.error_text { return NetStep::FailedText; }", ""),
    ("edit-richtext-swapped", "richtext: editor && editable == Editable::Richtext", "richtext: editor && editable == Editable::Plaintext"),
    ("edit-focus-ignored", "editable == Editable::Plaintext) && focusable;", "editable == Editable::Plaintext);"),
    ("edit-plain-dropped", "(editable == Editable::Richtext || editable == Editable::Plaintext) && focusable", "editable == Editable::Richtext && focusable"),
    ("edit-focusable-from-editor", "focusable: focusable };", "focusable: editor };"),
    ("scan-first-wins", "if p.kind == PropKind::Editable {", "if p.kind == PropKind::Editable && editable == Editable::Other {"),
    ("scan-focus-sticky", "focusable = p.is_true;", "focusable = focusable || p.is_true;"),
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


CELLS = ("ring_evict_L", "ring_evict_deep_L", "net_weight_M", "confirm_pick_M", "slice_end_L", "edit_candidate_tiny",
         "over_net_limit_L", "header_bytes_M")


def perf_run(exe, cell, lane, work):
    """one lane in its own process: its JSON line plus the process max RSS in MiB"""
    with open(work / "perf.out", "w+") as out:
        p = subprocess.Popen([str(exe), "perf", "3", cell, lane], stdout=out, stderr=subprocess.STDOUT)
        _, status, usage = os.wait4(p.pid, 0)
        p.returncode = status
        out.seek(0)
        text = out.read()
    if status:
        raise RuntimeError(text[-500:])
    got = json.loads(text)
    got["rss_mib"] = usage.ru_maxrss / (1 << 20 if sys.platform == "darwin" else 1 << 10)
    return got


def perf(exe, backend, rounds, work):
    head = command(["git", "-C", REPO, "rev-parse", "--short", "HEAD"], check=False).stdout.decode().strip()
    print(f"rs/{backend} perf smoke on {sys.platform}, tree {head or '?'}, load {os.getloadavg()[0]:.1f}, "
          f"{rounds} alternating processes of 3 passes, ratio = Pruv / hand", flush=True)
    for cell in CELLS:
        got = {"hand": [], "pruv": []}
        for k in range(rounds):
            for lane in (("hand", "pruv") if k % 2 == 0 else ("pruv", "hand")):
                got[lane].append(perf_run(exe, cell, lane, work))
        median = lambda lane, key: sorted(j[key] for j in got[lane])[rounds // 2]
        parts = []
        for key in ("median_ns", "allocs", "peak_heap", "rss_mib"):
            h, s = median("hand", key), median("pruv", key)
            parts.append(f"{key} {s:.1f}/{h:.1f}" + (f" = {s / h:.3f}x" if h else ""))
        check = "" if got["hand"][0]["check"] == got["pruv"][0]["check"] else "  CHECK MISMATCH"
        print(f"  {cell:<20} " + "; ".join(parts) + check, flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--lair-copy", type=Path, help="directory containing the pinned src tree")
    parser.add_argument("--seed", type=int, default=2026)
    parser.add_argument("--random", type=int, default=200)
    parser.add_argument("--perf", action="store_true")
    parser.add_argument("--rounds", type=int, default=5)
    parser.add_argument("--perf-only", action="store_true")
    args = parser.parse_args()
    if args.rounds < 1 or args.random < 0:
        parser.error("rounds must be positive and random must be nonnegative")

    original = ROOT.read_text()
    functions = r"^((?:pub )?)fn (\w+)"
    if re.findall(functions, original, re.M) != re.findall(functions, HAND.read_text(), re.M):
        raise RuntimeError("hand and Pruv function order or visibility differs")
    local = REPO / "pruvc-rs/target/release/pruvc"
    compiler = Path(os.getenv("PRUVC_RS") or local)
    if not compiler.is_file():
        raise RuntimeError("set PRUVC_RS to an existing pruvc-rs executable")

    with tempfile.TemporaryDirectory(prefix=".gate-", dir=HERE) as tmp:
        work = Path(tmp)
        os.environ["TMPDIR"] = str(work)
        lair = args.lair_copy.resolve() if args.lair_copy else work / "lair"
        if not args.lair_copy:
            for source in SOURCES:
                dest = lair / source
                dest.parent.mkdir(parents=True, exist_ok=True)
                dest.write_bytes(command(["git", "-C", LAIR, "show", f"{COMMIT}:{source}"]).stdout)
        judge = [os.getenv("NODE", "node"), HERE / "judge.mjs", lair, args.seed, args.random]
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
                if args.perf_only:
                    perf(exe, backend, args.rounds, work)
                    continue
                hand_ok = compare(judge, exe, "hand")
                pruv_ok = compare(judge, exe, "pruv")
                failed |= not (hand_ok and pruv_ok)
                if args.perf and hand_ok and pruv_ok:
                    perf(exe, backend, args.rounds, work)
                killed = 0
                for name, source in mutants.items():
                    print(f"rs/{backend}/{name}", flush=True)
                    mutant, errors = build(compiler, backend, source, work / backend / name)
                    if errors:
                        print("killed by verification", flush=True)
                        killed += 1
                    else:
                        killed += not compare(judge, mutant, "pruv", mutation=True)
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
