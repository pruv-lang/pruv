"""pkgs/archive against the same reader in hand Rust (hand.rs): time and peak memory, alternating.

usage: python3 bench/archive/run.py PRUVC WORKDIR [--rounds N]
"""
import io
import json
import os
from pathlib import Path
import random
import shutil
import statistics
import subprocess
import sys
import tarfile
import zipfile

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]

# name: (entries, bytes each, kind)
SIZES = {"small": (10, 4096, "text"), "medium": (200, 16384, "text"), "large": (500, 65536, "text"),
         "stored": (256, 131072, "noise"), "many": (20000, 100, "text")}


def files(count, each, kind):
    rnd = random.Random(7)
    if kind == "noise":
        for i in range(count):
            yield f"data/{i}.bin", rnd.randbytes(each)
        return
    text = (ROOT / "SPEC.md").read_bytes()
    for i in range(count):
        at = rnd.randrange(len(text) - each)
        yield f"data/dir{i % 16}/file{i}.txt", text[at:at + each]


def write(work, name):
    count, each, kind = SIZES[name]
    zipped, tarred = io.BytesIO(), io.BytesIO()
    method = zipfile.ZIP_STORED if kind == "noise" else zipfile.ZIP_DEFLATED
    total = 0
    with zipfile.ZipFile(zipped, "w", method) as z, tarfile.open(fileobj=tarred, mode="w", format=tarfile.GNU_FORMAT) as t:
        for path, data in files(count, each, kind):
            z.writestr(path, data)
            info = tarfile.TarInfo(path)
            info.size = len(data)
            t.addfile(info, io.BytesIO(data))
            total += 4 + len(path) + 13 + len(data)
    (work / f"{name}.zip").write_bytes(zipped.getvalue())
    (work / f"{name}.tar").write_bytes(tarred.getvalue())
    return total


# Many links with long names that share their start, then many empty files beside them.
LINKS = (655, 100000)


def write_links(work):
    links, plain = LINKS
    folder = "data/" + "p" * 85
    total = 0
    with tarfile.open(work / "many-links.tar", "w", format=tarfile.GNU_FORMAT) as t:
        for i in range(links):
            info = tarfile.TarInfo(f"{folder}/l{i:04}")
            info.type, info.linkname = tarfile.SYMTYPE, "f0"
            t.addfile(info)
            total += 4 + len(info.name) + 13 + 2
        for i in range(plain):
            info = tarfile.TarInfo(f"{folder}/f{i}")
            t.addfile(info)
            total += 4 + len(info.name) + 13
    return total


def run(exe, path, kind, size):
    """(nanoseconds per pass, peak resident bytes, checksum of the output)"""
    child = subprocess.Popen([exe, path, kind, str(size)], stdout=subprocess.PIPE, text=True)
    text = child.stdout.read()
    _, status, usage = os.wait4(child.pid, 0)
    assert status == 0, (exe, path)
    ns, _, check = text.split()
    return float(ns), usage.ru_maxrss * (1 if sys.platform == "darwin" else 1024), int(check)


def build(work, compiler):
    subprocess.run([compiler, ROOT / "tests/archive/probe.pruv", "--manifest", ROOT / "tests/archive/pruv.json",
                    "--emit", "rs", "-o", work / "generated.rs"], check=True)
    for name in ("main.rs", "hand.rs"):
        shutil.copy(HERE / name, work / name)
    shutil.copy(ROOT / "bench/flate/hand.rs", work / "flate_hand.rs")
    exes = {}
    for label, cfg in (("pruv", []), ("hand", ["--cfg", "hand"])):
        exes[label] = work / f"bench_{label}"
        subprocess.run(["rustc", "--edition", "2021", "-C", "opt-level=3", "-C", "codegen-units=1", "-A", "warnings",
                        *cfg, "-o", exes[label], work / "main.rs"], check=True)
    return exes


def main():
    compiler, work = Path(sys.argv[1]).resolve(), Path(sys.argv[2]).resolve()
    rounds = int(sys.argv[sys.argv.index("--rounds") + 1]) if "--rounds" in sys.argv else 7
    work.mkdir(parents=True, exist_ok=True)
    exes = build(work, compiler)
    print(f"{'case':14} {'pruv MB/s':>10} {'hand MB/s':>10} {'time pruv/hand':>15} {'(min..max)':>15} "
          f"{'RSS pruv KiB':>13} {'RSS hand KiB':>13} {'ratio':>7}")
    for name in [*SIZES, "links"]:
        size = write_links(work) if name == "links" else write(work, name)
        for kind in ("links",) if name == "links" else ("zip", "tar"):
            path = work / ("many-links.tar" if kind == "links" else f"{name}.{kind}")
            got = {label: [] for label in exes}
            for turn in range(rounds):
                order = list(exes) if turn % 2 == 0 else list(exes)[::-1]
                for label in order:
                    got[label].append(run(exes[label], path, kind, size))
            assert got["pruv"][0][2] == got["hand"][0][2], "pruv and hand wrote different output"
            times = {label: [r[0] for r in rows] for label, rows in got.items()}
            ratios = [p / h for p, h in zip(times["pruv"], times["hand"])]
            rss = {label: statistics.median(r[1] for r in rows) for label, rows in got.items()}
            speed = {label: size / statistics.median(t) * 1000 for label, t in times.items()}
            print(f"{kind + ('' if kind == 'links' else ' ' + name):14} {speed['pruv']:10.0f} {speed['hand']:10.0f} "
                  f"{statistics.median(times['pruv']) / statistics.median(times['hand']):15.3f} "
                  f"{min(ratios):6.3f}..{max(ratios):6.3f} {rss['pruv'] / 1024:13.0f} {rss['hand'] / 1024:13.0f} "
                  f"{rss['pruv'] / rss['hand']:7.3f}", flush=True)


if __name__ == "__main__":
    main()
