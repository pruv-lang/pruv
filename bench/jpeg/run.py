"""pkgs/jpeg against the same algorithm in hand Rust (hand.rs): time and peak memory, alternating.

usage: python3 bench/jpeg/run.py PRUVC WORKDIR [--rounds N] [--millis N]
Needs Pillow to make the input pictures.

Peak memory is one pass per process. `rss` is pruv/hand of the whole peak; `prop` is
the same after taking off what each program uses before it reads anything, and `MB`
that part for pruv.
"""
import os
from pathlib import Path
import shutil
import statistics
import subprocess
import sys

from PIL import Image, ImageDraw

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
SIZES = {"small": (160, 120), "medium": (1024, 768), "large": (4032, 3024)}


def picture(w, h):
    """Gradients, edges and grain: between a flat drawing and pure noise."""
    image = Image.merge("RGB", [
        Image.linear_gradient("L").resize((w, h)),
        Image.radial_gradient("L").resize((w, h)),
        Image.linear_gradient("L").rotate(90).resize((w, h)),
    ])
    draw = ImageDraw.Draw(image)
    step = max(w, h) // 12
    for i in range(24):
        x, y = (i * 7919) % w, (i * 6007) % h
        draw.ellipse([x, y, x + step, y + step // 2], fill=((i * 53) % 256, (i * 97) % 256, (i * 151) % 256))
    grain = Image.effect_noise((w, h), 24)
    return Image.blend(image, Image.merge("RGB", [grain, grain, grain]), 0.2)


def cases(work):
    out = []
    for size, (w, h) in SIZES.items():
        image = picture(w, h)
        for name, options in (("420", {}), ("progressive", {"progressive": True})):
            path = work / f"{size}.{name}.jpg"
            image.save(path, quality=85, subsampling=2, **options)
            out.append((f"decode {size} {name}", ["decode", path]))
        for name, mode, quality in (("rgb q85", "RGB", 85), ("rgba q80", "RGBA", 80)):
            path = work / f"{size}.{mode}"
            path.write_bytes(image.convert(mode).tobytes())
            out.append((f"encode {size} {name}", ["encode", path, w, h, len(mode), quality]))
    return out


def run(exe, args):
    """(nanoseconds per pass, peak resident bytes, output length and hash)"""
    child = subprocess.Popen([exe, *map(str, args)], stdout=subprocess.PIPE, text=True)
    text = child.stdout.read()
    _, status, usage = os.wait4(child.pid, 0)
    assert status == 0, (exe, args)
    ns, length, digest, own = text.split()
    # macOS counts the child alone; on Linux wait4 would include this script's memory.
    peak = int(own) or usage.ru_maxrss * (1 if sys.platform == "darwin" else 1024)
    return float(ns), peak, (length, digest)


def build(work, compiler):
    subprocess.run([compiler, ROOT / "pkgs/jpeg/root.pruv", "--emit", "rs", "-o", work / "generated.rs"], check=True)
    for name in ("main.rs", "hand.rs"):
        shutil.copy(HERE / name, work / name)
    exes = {}
    for label, cfg in (("pruv", []), ("hand", ["--cfg", "hand"])):
        exes[label] = work / f"bench_{label}"
        subprocess.run(["rustc", "--edition", "2021", "-C", "opt-level=3", "-C", "codegen-units=1", "-A", "warnings",
                        *cfg, "-o", exes[label], work / "main.rs"], check=True)
    return exes


def main():
    compiler, work = Path(sys.argv[1]).resolve(), Path(sys.argv[2]).resolve()
    option = lambda name, default: int(sys.argv[sys.argv.index(name) + 1]) if name in sys.argv else default
    rounds, millis = option("--rounds", 7), option("--millis", 250)
    work.mkdir(parents=True, exist_ok=True)
    exes = build(work, compiler)

    # The two sides must be doing the same job: same answer for every fixture.
    fixtures = sorted((ROOT / "tests/jpeg/fixtures").glob("*.jpg"))
    for path in fixtures:
        answers = [run(exe, ["decode", path, 1])[2] for exe in exes.values()]
        assert answers[0] == answers[1], (path.name, answers)
    print(f"{len(fixtures)} fixtures: pruv and hand give the same answer")

    idle = {label: statistics.median(run(exe, ["idle"])[1] for _ in range(5)) for label, exe in exes.items()}
    print("idle RSS " + " ".join(f"{label} {v / 1e6:.2f} MB" for label, v in idle.items()))
    print(f"{'case':28} {'pruv ms':>9} {'hand ms':>9} {'time':>6} {'(min..max)':>15} {'rss':>6} {'prop':>6} {'MB':>7}")
    for title, args in cases(work):
        got = {label: [] for label in exes}
        memory = {label: [] for label in exes}
        for turn in range(rounds):
            order = list(exes) if turn % 2 == 0 else list(exes)[::-1]
            for label in order:
                got[label].append(run(exes[label], [*args, millis]))
                memory[label].append(run(exes[label], [*args, 0])[1])
        assert got["pruv"][0][2] == got["hand"][0][2], (title, got["pruv"][0][2], got["hand"][0][2])
        times = {label: [r[0] for r in rows] for label, rows in got.items()}
        ratios = [p / h for p, h in zip(times["pruv"], times["hand"])]
        peak = {label: statistics.median(v) for label, v in memory.items()}
        part = {label: peak[label] - idle[label] for label in exes}
        print(f"{title:28} {statistics.median(times['pruv']) / 1e6:9.3f} {statistics.median(times['hand']) / 1e6:9.3f} "
              f"{statistics.median(times['pruv']) / statistics.median(times['hand']):6.3f} "
              f"{min(ratios):6.3f}..{max(ratios):6.3f} {peak['pruv'] / peak['hand']:6.3f} "
              f"{part['pruv'] / max(part['hand'], 1):6.3f} {part['pruv'] / 1e6:7.2f}", flush=True)


if __name__ == "__main__":
    main()
