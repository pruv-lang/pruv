"""pkgs/fetch against the hand Rust client of tests/fetch over one loopback server: time per request and peak
memory, alternating.

usage: python3 bench/fetch/run.py PRUVC WORKDIR [--rounds N]
"""
import os
from pathlib import Path
import shutil
import statistics
import subprocess
import sys

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
sys.path.insert(0, str(ROOT / "tests/fetch"))
COMPILER, WORK = Path(sys.argv[1]).resolve(), Path(sys.argv[2]).resolve()
sys.argv[1:2] = [str(COMPILER)]
import check  # noqa: E402  (it reads the compiler path from argv)

CASES = [("http", "/big", 1), ("https", "/big", 1), ("http", "/chunked", 1), ("https", "/chunked", 1),
         ("http", "/small", 500), ("https", "/small", 200)]


def build():
    WORK.mkdir(parents=True, exist_ok=True)
    shutil.copy(HERE / "main.rs", WORK / "main.rs")
    shutil.copy(ROOT / "tests/fetch/hand.rs", WORK / "hand.rs")
    shutil.copy(ROOT / "bridge/tls/tests/common/mod.rs", WORK / "pki.rs")
    shutil.copy(ROOT / "bridge/tls/Cargo.lock", WORK / "Cargo.lock")
    (WORK / "Cargo.toml").write_text(check.cargo_toml("fetch_bench", "main.rs") +
                                     "[profile.release]\ncodegen-units = 1\n", encoding="utf-8")
    check.compile_fetch(WORK / "generated.rs", "off")
    subprocess.run(["cargo", "build", "--release", "--target-dir", WORK / "target"], cwd=WORK, check=True)
    return WORK / "target/release/fetch_bench"


# A round of the small cases stays well under the ephemeral port range while closed ports wait out TIME_WAIT.
def run(exe, label, scheme, port, target, count):
    """(nanoseconds per request, peak resident bytes)"""
    child = subprocess.Popen([exe, label, scheme, str(port), "ca.pem", target, str(count)], cwd=WORK,
                             stdout=subprocess.PIPE, text=True)
    text = child.stdout.read()
    _, status, usage = os.wait4(child.pid, 0)
    assert status == 0, (label, scheme, target)
    return float(text), usage.ru_maxrss * (1 if sys.platform == "darwin" else 1024)


def main():
    rounds = int(sys.argv[sys.argv.index("--rounds") + 1]) if "--rounds" in sys.argv else 7
    exe = build()
    server = subprocess.Popen([exe, "serve"], cwd=WORK, stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True)
    try:
        ports = dict(zip(("http", "https"), map(int, server.stdout.readline().split())))
        print(f"{'case':22} {'pruv ms':>10} {'hand ms':>10} {'time pruv/hand':>15} {'(min..max)':>15}"
              f" {'pruv RSS MB':>12} {'hand RSS MB':>12}")
        for scheme, target, count in CASES:
            got = {"pruv": [], "hand": []}
            for turn in range(rounds):
                for label in list(got)[::1 if turn % 2 == 0 else -1]:
                    got[label].append(run(exe, label, scheme, ports[scheme], target, count))
            ms = {label: statistics.median(r[0] for r in rows) / 1e6 for label, rows in got.items()}
            rss = {label: statistics.median(r[1] for r in rows) / 1e6 for label, rows in got.items()}
            ratios = [p[0] / h[0] for p, h in zip(got["pruv"], got["hand"])]
            print(f"{scheme + ' ' + target + ' x' + str(count):22} {ms['pruv']:10.3f} {ms['hand']:10.3f}"
                  f" {ms['pruv'] / ms['hand']:15.3f} {min(ratios):6.3f}..{max(ratios):6.3f}"
                  f" {rss['pruv']:12.2f} {rss['hand']:12.2f}", flush=True)
    finally:
        server.stdin.close()
        server.wait(timeout=30)


if __name__ == "__main__":
    main()
