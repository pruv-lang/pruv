"""Writes fixtures/*.jpg: what jpeg-js cannot produce (progressive, subsampled,
restart markers, CMYK). Run by hand after changing it; needs Pillow and the
libjpeg `cjpeg` tool. The files are committed, so tests need neither."""
import io
from pathlib import Path
import random
import subprocess

from PIL import Image

OUT = Path(__file__).resolve().parent / "fixtures"


def picture(w, h, seed=1):
    """Gradients, flat patches, hard edges and noise."""
    rnd = random.Random(seed)
    px = bytearray()
    for y in range(h):
        for x in range(w):
            r, g, b = x * 255 // max(w - 1, 1), y * 255 // max(h - 1, 1), (x + y) * 7 % 256
            if (x // 8 + y // 8) % 3 == 0:
                r, g, b = 250, 10, 40
            if (x // 8 + y // 8) % 5 == 2:
                r, g, b = rnd.randrange(256), rnd.randrange(256), rnd.randrange(256)
            px += bytes((r, g, b))
    return Image.frombytes("RGB", (w, h), bytes(px))


def save(name, image, **options):
    buf = io.BytesIO()
    image.save(buf, "JPEG", **options)
    (OUT / name).write_bytes(buf.getvalue())


def cjpeg(name, image, *args):
    ppm = io.BytesIO()
    image.save(ppm, "PPM")
    done = subprocess.run(["cjpeg", *args], input=ppm.getvalue(), capture_output=True, check=True)
    (OUT / name).write_bytes(done.stdout)


def main():
    OUT.mkdir(exist_ok=True)
    for old in OUT.glob("*.jpg"):
        old.unlink()
    for w, h in ((1, 1), (7, 5), (16, 16), (17, 13), (65, 47)):
        im = picture(w, h)
        for sub, tag in ((0, "444"), (1, "422"), (2, "420")):
            save(f"base-{tag}-{w}x{h}.jpg", im, quality=85, subsampling=sub)
            save(f"prog-{tag}-{w}x{h}.jpg", im, quality=85, subsampling=sub, progressive=True)
        save(f"gray-{w}x{h}.jpg", im.convert("L"), quality=85)
        save(f"gray-prog-{w}x{h}.jpg", im.convert("L"), quality=85, progressive=True)
    im = picture(97, 75, seed=2)
    for q in (1, 30, 95, 100):
        save(f"base-q{q}.jpg", im, quality=q)
        save(f"prog-q{q}.jpg", im, quality=q, progressive=True)
    save("base-optimized.jpg", im, quality=95, optimize=True)
    save("restart-blocks.jpg", im, quality=85, restart_marker_blocks=3)
    save("restart-rows.jpg", im, quality=85, restart_marker_rows=1)
    save("prog-restart.jpg", im, quality=85, progressive=True, restart_marker_blocks=2)
    for sample in ("1x2", "4x1", "1x4", "4x2", "2x4", "3x1"):
        cjpeg(f"sample-{sample}.jpg", im, "-quality", "85", "-sample", sample)
        cjpeg(f"sample-prog-{sample}.jpg", im, "-quality", "85", "-sample", sample, "-progressive")
    cjpeg("sample-chroma2.jpg", im, "-quality", "85", "-sample", "2x2,2x1,1x2")
    cjpeg("scans-per-component.jpg", im, "-quality", "85", "-scans", str(OUT / "per-component.txt"))
    cmyk = Image.merge("CMYK", [*picture(33, 21).split(), picture(33, 21, seed=3).split()[0]])
    for prog in (False, True):
        tag = "prog-" if prog else ""
        save(f"cmyk-{tag}444.jpg", cmyk, quality=90, progressive=prog)
        # Pillow writes CMYK only; the same file marked YCCK takes the other path.
        data = bytearray((OUT / f"cmyk-{tag}444.jpg").read_bytes())
        at = data.index(b"Adobe")
        data[at + 11] = 2
        (OUT / f"ycck-{tag}444.jpg").write_bytes(data)


if __name__ == "__main__":
    main()
