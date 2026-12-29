"""pkgs/vt against a terminal in hand Rust (hand.rs): time and peak memory, alternating.

usage: python3 bench/vt/run.py PRUVC WORKDIR [--rounds N] [--only TEXT]
Both sides must produce the same snapshot bytes in every case.
"""
import os
from pathlib import Path
import random
import re
import shutil
import statistics
import subprocess
import sys
import unicodedata

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
WORDS = ("error warning info build test src main lib value line column result status done ok failed retry "
         "request response thread token buffer parse check proof bound loop index").split()
CJK = "터미널 화면 출력 줄바꿈 한글 폭 시험 漢字 表示 ─│┌┐└┘├┤ ✓ 🚀 🎉".split()


def words(rng, pool, length):
    out, used = [], 0
    while used < length:
        word = rng.choice(pool)
        out.append(word)
        used += len(word) + 1
    return " ".join(out)


def colour(rng):
    kind = rng.randrange(6)
    if kind == 0:
        return f"\x1b[{rng.randrange(31, 38)}m"
    if kind == 1:
        return f"\x1b[1;{rng.randrange(90, 98)}m"
    if kind == 2:
        return f"\x1b[38;5;{rng.randrange(256)}m"
    if kind == 3:
        return f"\x1b[38;2;{rng.randrange(256)};{rng.randrange(256)};{rng.randrange(256)}m"
    if kind == 4:
        return f"\x1b[4;{rng.randrange(41, 48)}m"
    return "\x1b[7m"


def log(size, cols, seed=1):
    rng, out, used = random.Random(seed), [], 0
    while used < size:
        line = f"{len(out):06d} " + words(rng, WORDS, rng.randrange(cols * 3 // 2)) + "\r\n"
        out.append(line)
        used += len(line)
    return "".join(out).encode()


def colored(size, cols, seed=2):
    rng, out, used = random.Random(seed), [], 0
    while used < size:
        parts = [colour(rng) + words(rng, WORDS, rng.randrange(4, 24)) + "\x1b[0m" for _ in range(rng.randrange(1, max(2, cols // 12)))]
        line = " ".join(parts) + "\r\n"
        out.append(line)
        used += len(line)
    return "".join(out).encode()


def wide(size, cols, seed=3):
    rng, out, used = random.Random(seed), [], 0
    while used < size:
        line = words(rng, CJK, rng.randrange(cols)) + "\r\n"
        out.append(line)
        used += len(line.encode())
    return "".join(out).encode()


def decomposed(size, cols, seed=5):
    """Korean file names as macOS lists them: each syllable a wide character followed by marks."""
    rng, out, used = random.Random(seed), [], 0
    names = [unicodedata.normalize("NFD", w) for w in CJK if "가" <= w[0] <= "힣"]
    while used < size:
        line = words(rng, names, rng.randrange(cols)) + "\r\n"
        out.append(line)
        used += len(line.encode())
    return "".join(out).encode()


def tui(size, cols, rows, seed=4):
    """A full-screen program: header, a scrolling middle region, rows rewritten in place, a status bar."""
    rng, out, used, frame = random.Random(seed), ["\x1b[?1049h\x1b[2J"], 0, 0
    while used < size:
        frame += 1
        text = ["\x1b[?25l", "\x1b[H\x1b[7m", f" frame {frame} ".ljust(cols), "\x1b[0m"]
        for row in range(2, rows):
            if rng.randrange(3):
                text.append(f"\x1b[{row};1H" + colour(rng) + words(rng, WORDS, rng.randrange(cols // 3))[:cols - 1]
                            + "\x1b[0m " + words(rng, WORDS, rng.randrange(cols // 2))[:cols // 2] + "\x1b[K")
        text.append(f"\x1b[2;{rows - 1}r\x1b[{rows - 1};1H")
        for _ in range(rng.randrange(4)):
            text.append("\r\n" + words(rng, WORDS, rng.randrange(cols - 10))[:cols - 1])
        text.append(f"\x1b[r\x1b[{rows};1H\x1b[30;47m status \x1b[K\x1b[0m\x1b[?25h")
        if frame % 50 == 0:
            text.append("\x1b[2J")
        line = "".join(text)
        out.append(line)
        used += len(line)
    return "".join(out).encode()


def region(size, cols, rows, seed=6):
    """A pager or an editor: one scroll region with a new line at its bottom again and again."""
    rng, out, used = random.Random(seed), [f"\x1b[?1049h\x1b[2;{rows - 1}r\x1b[{rows - 1};1H"], 0
    while used < size:
        line = "\r\n" + words(rng, WORDS, rng.randrange(cols // 4))
        out.append(line)
        used += len(line)
    return "".join(out).encode()


MB = 1 << 20
M, L = (80, 24), (200, 50)
# name: (data, size, other cols, resizes, snapshots)
TIME = [
    ("log M", lambda: log(4 * MB, 80), M, 80, 0, 1),
    ("log L", lambda: log(4 * MB, 200), L, 200, 0, 1),
    ("colour M", lambda: colored(4 * MB, 80), M, 80, 0, 1),
    ("colour L", lambda: colored(4 * MB, 200), L, 200, 0, 1),
    ("wide M", lambda: wide(4 * MB, 80), M, 80, 0, 1),
    ("wide L", lambda: wide(4 * MB, 200), L, 200, 0, 1),
    ("marks M", lambda: decomposed(4 * MB, 80), M, 80, 0, 1),
    ("redraw M", lambda: tui(4 * MB, 80, 24), M, 80, 0, 1),
    ("redraw L", lambda: tui(4 * MB, 200, 50), L, 200, 0, 1),
    ("region M", lambda: region(MB, 80, 24), M, 80, 0, 1),
    ("region L", lambda: region(MB, 200, 50), L, 200, 0, 1),
    ("snapshot M", lambda: colored(MB // 4, 80), M, 80, 0, 200),
    ("snapshot L", lambda: colored(MB // 2, 200), L, 200, 0, 80),
    ("resize M", lambda: colored(MB // 4, 130), M, 50, 200, 1),
    ("resize L", lambda: colored(MB // 2, 320), L, 120, 100, 1),
]
# name: (data, size): 1 and 32 terminals, each filled
MEMORY = [("memory M", lambda: colored(MB // 4, 80), M), ("memory L", lambda: colored(MB // 2, 200), L)]
SESSIONS = 32


def width_source(work, compiler):
    """The width table of pkgs/vt, which is also Rust once the contract lines are gone."""
    text = (ROOT / "pkgs/vt/width.pruv").read_text()
    return re.sub(r"^\s*(ensures|requires)\b.*\n", "", text, flags=re.M).replace("pub fn width", "fn width")


def build(work, compiler):
    subprocess.run([compiler, HERE / "bench.pruv", "--manifest", HERE / "pruv.json", "--emit", "rs",
                    "-o", work / "generated.rs"], check=True)
    shutil.copy(HERE / "main.rs", work / "main.rs")
    (work / "hand.rs").write_text((HERE / "hand.rs").read_text() + "\n" + width_source(work, compiler))
    exes = {}
    for label, cfg in (("pruv", []), ("hand", ["--cfg", "hand"])):
        exes[label] = work / f"bench_{label}"
        subprocess.run(["rustc", "--edition", "2021", "-C", "opt-level=3", "-C", "codegen-units=1", "-A", "warnings",
                        *cfg, "-o", exes[label], work / "main.rs"], check=True)
    return exes


def run(exe, path, args, mode):
    """(nanoseconds per pass, peak resident bytes, digest and length of the result)"""
    child = subprocess.Popen([exe, path, *map(str, args), mode], stdout=subprocess.PIPE, text=True)
    text = child.stdout.read()
    _, status, usage = os.wait4(child.pid, 0)
    assert status == 0, (exe, path, args)
    ns, digest, length, peak = text.split()
    return float(ns), int(peak) or usage.ru_maxrss, (digest, int(length))


def measure(exes, path, args, mode, rounds, name):
    got = {label: [] for label in exes}
    for turn in range(rounds):
        order = list(exes) if turn % 2 == 0 else list(exes)[::-1]
        for label in order:
            got[label].append(run(exes[label], path, args, mode))
    outputs = {row[2] for rows in got.values() for row in rows}
    assert len(outputs) == 1, (name, got["pruv"][0][2], got["hand"][0][2])
    return got


def main():
    compiler, work = Path(sys.argv[1]).resolve(), Path(sys.argv[2]).resolve()
    rounds = int(sys.argv[sys.argv.index("--rounds") + 1]) if "--rounds" in sys.argv else 7
    only = sys.argv[sys.argv.index("--only") + 1] if "--only" in sys.argv else ""
    work.mkdir(parents=True, exist_ok=True)
    exes = build(work, compiler)

    def median(got, label, column):
        return statistics.median(row[column] for row in got[label])

    print(f"{'case':12} {'pruv ms':>9} {'hand ms':>9} {'time pruv/hand':>15} {'(min..max)':>15} {'peak RSS':>9}")
    for name, data, (cols, rows), other, resizes, snapshots in TIME:
        if only not in name:
            continue
        path = work / (name.replace(" ", "_") + ".in")
        path.write_bytes(data())
        args = (cols, rows, other, resizes, snapshots, 1)
        got = measure(exes, path, args, "time", rounds, name)
        # memory from a single pass: the timed runs repeat a different number of times on the two sides
        peak = measure(exes, path, args, "once", rounds, name)
        ratios = [p[0] / h[0] for p, h in zip(got["pruv"], got["hand"])]
        print(f"{name:12} {median(got, 'pruv', 0) / 1e6:9.2f} {median(got, 'hand', 0) / 1e6:9.2f} "
              f"{median(got, 'pruv', 0) / median(got, 'hand', 0):15.3f} {min(ratios):6.3f}..{max(ratios):6.3f} "
              f"{median(peak, 'pruv', 1) / median(peak, 'hand', 1):9.3f}", flush=True)

    empty = work / "empty.in"
    empty.write_bytes(b"")
    print(f"\n{'case':12} {'side':5} {'fixed KiB':>10} {'per terminal KiB':>17} {'1 terminal KiB':>15} {'32 terminals KiB':>17}")
    for name, data, (cols, rows) in MEMORY:
        if only not in name:
            continue
        path = work / (name.replace(" ", "_") + ".in")
        path.write_bytes(data())
        base = measure(exes, empty, (cols, rows, cols, 0, 0, 1), "once", rounds, name)
        one = measure(exes, path, (cols, rows, cols, 0, 1, 1), "once", rounds, name)
        many = measure(exes, path, (cols, rows, cols, 0, 1, SESSIONS), "once", rounds, name)
        per = {}
        for label in exes:
            a, b = median(one, label, 1), median(many, label, 1)
            per[label] = (b - a) / (SESSIONS - 1)
            print(f"{name:12} {label:5} {median(base, label, 1) / 1024:10.0f} {per[label] / 1024:17.0f} "
                  f"{a / 1024:15.0f} {b / 1024:17.0f}")
        print(f"{name:12} ratio {median(base, 'pruv', 1) / median(base, 'hand', 1):10.3f} "
              f"{per['pruv'] / per['hand']:17.3f} {median(one, 'pruv', 1) / median(one, 'hand', 1):15.3f} "
              f"{median(many, 'pruv', 1) / median(many, 'hand', 1):17.3f}", flush=True)


if __name__ == "__main__":
    main()
