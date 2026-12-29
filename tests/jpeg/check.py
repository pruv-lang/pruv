"""Compile pkgs/jpeg, then check it both ways against jpeg-js (host.rs, judge.mjs).

jpeg-js 0.4.4 is the codec the package replaces. The encoder writes its bytes and
the decoder gives its pixels. Needs rustc, node and npm.

Known differences. The decoder refuses these, which jpeg-js accepts:
- a segment length that is below 2 or runs past the file, and a scan header whose
  length is not 6 + 2n;
- progression parameters T.81 does not allow;
- table ids above 3, an over-subscribed Huffman table, a precision other than 8,
  a sampling factor above 4, more than 10 blocks in an interleaved MCU;
- a component that is in no scan (jpeg-js paints it grey), or a sequential
  component that is in two;
- entropy data that ends before its blocks do, a code that is invalid or runs
  past coefficient 63;
- two components, or more than 100 scans.
The pixels differ here:
- three components with Adobe transform 0 are RGB (jpeg-js reads them as YCbCr);
- CMYK and YCCK are converted exactly; jpeg-js's floating point gives one less
  for 20 of the 65536 (ink, black) pairs;
- a damaged progressive file whose zero run passes the end of a block: jpeg-js
  carries the run into the next block, libjpeg and this decoder do not;
- coefficients or quantizers so large that jpeg-js's 32-bit transform wraps;
- a quantization table replaced between two scans of a sequential file: each
  scan keeps the table it started with (jpeg-js uses the last one);
- sampling factors that do not divide the largest one (3 beside 4): block counts
  follow T.81.
"""
import os
from pathlib import Path
import random
import shutil
import subprocess
import sys
import tempfile

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
COMPILER = Path(sys.argv[1]).resolve()
LIMIT = 4_000_000


def build(work):
    for mode, name in (("off", "generated.rs"), ("all", "checked.rs")):
        result = subprocess.run(
            [COMPILER, ROOT / "pkgs/jpeg/root.pruv", "--emit", "rs", "--foreign-checks", mode, "-o", work / name,
             "--module-cache", work / "modules"],
            capture_output=True, text=True)
        assert result.returncode == 0, result
    shutil.copy(HERE / "host.rs", work / "main.rs")
    exe = work / ("jpeg_probe.exe" if os.name == "nt" else "jpeg_probe")
    subprocess.run(["rustc", "--edition", "2021", "-C", "opt-level=3", "-C", "overflow-checks=on",
                    "-A", "warnings", "-o", exe, work / "main.rs"], check=True)
    for name in ("package.json", "package-lock.json", "judge.mjs"):
        shutil.copy(HERE / name, work / name)
    subprocess.run([shutil.which("npm"), "ci", "--ignore-scripts", "--no-audit", "--no-fund"], cwd=work, check=True)
    return exe


class Probe:
    def __init__(self, work, exe):
        self.work, self.exe, self.count = work, exe, 0

    def file(self, data):
        self.count += 1
        path = self.work / f"in{self.count}"
        path.write_bytes(data)
        return path

    def run(self, lines, command):
        """Answers of `command` to manifest `lines` (without the output path)."""
        self.count += 1
        outs = [self.work / f"out{self.count}-{i}" for i in range(len(lines))]
        manifest = self.work / f"manifest{self.count}"
        # Bytes, not text: Windows would end the lines with CR LF and the judge would keep the CR.
        manifest.write_bytes("".join(f"{line}\t{out}\n" for line, out in zip(lines, outs)).encode("utf-8"))
        subprocess.run([*command, manifest], check=True, timeout=900)
        return [out.read_bytes() for out in outs]

    def ours(self, lines):
        return self.run(lines, [self.exe])

    def theirs(self, lines):
        return self.run(lines, [shutil.which("node"), self.work / "judge.mjs"])

    def decode(self, files, max_pixels=LIMIT):
        return [f"D\t{path}\t{max_pixels}" for path in files]


def same(what, names, ours, theirs):
    bad = [(name, a[:40], b[:40]) for name, a, b in zip(names, ours, theirs) if a != b]
    assert not bad, f"{what}: {len(bad)} of {len(names)} differ from jpeg-js, first {bad[:5]}"


def fixtures(probe):
    files = sorted((HERE / "fixtures").glob("*.jpg"))
    lines = probe.decode(files)
    ours = probe.ours(lines)
    same("fixtures", [f.name for f in files], ours, probe.theirs(lines))
    assert all(answer.startswith(b"ok ") for answer in ours)
    print(f"{len(files)} fixtures decode as jpeg-js does")
    return files


def picture(rnd, w, h, channels, kind):
    n = w * h * channels
    if kind == "noise":
        return rnd.randbytes(n)
    if kind == "flat":
        return rnd.randbytes(channels) * (w * h)
    if kind == "checker":  # the largest coefficients
        return b"".join(bytes([255 * ((x ^ y) & 1)]) * channels for y in range(h) for x in range(w))
    return b"".join(bytes([x * 255 // max(w - 1, 1), y * 5 % 256, (x + y) % 256, 255][:channels])
                    for y in range(h) for x in range(w))


def encoder(probe):
    rnd = random.Random(2)
    cases = [(w, h, channels, kind, quality)
             for w, h in ((1, 1), (7, 5), (8, 8), (9, 9), (17, 13), (65, 47), (200, 3), (3, 200), (320, 200))
             for channels in (3, 4) for kind in ("noise", "flat", "checker", "ramp")
             for quality in (80, 85, rnd.randint(1, 100))]
    cases += [(41, 33, 3, "noise", quality) for quality in range(1, 101)]
    cases += [(65535, 1, 3, "ramp", 85), (1, 65535, 3, "ramp", 85), (1024, 768, 4, "noise", 85)]
    lines = [f"E\t{probe.file(picture(rnd, w, h, c, kind))}\t{w}\t{h}\t{c}\t{q}" for w, h, c, kind, q in cases]
    ours = probe.ours(lines)
    same("encode", cases, ours, probe.theirs(lines))
    print(f"{len(cases)} encodes are the bytes jpeg-js writes")
    back = probe.decode([probe.file(data) for data in ours])
    pixels = probe.ours(back)
    same("round trip", cases, pixels, probe.theirs(back))
    for (w, h, *_), answer in zip(cases, pixels):
        assert answer.startswith(f"ok {w} {h}\n".encode()), (w, h, answer[:40])
    print(f"{len(cases)} of them decode as jpeg-js does")
    return ours


def segment(code, body):
    return bytes([255, code]) + (len(body) + 2).to_bytes(2, "big") + body


def refusals(probe):
    good = (HERE / "fixtures" / "base-420-17x13.jpg").read_bytes()
    sof = good.index(b"\xff\xc0")
    sos = good.index(b"\xff\xda")

    def patched(at, value):
        data = bytearray(good)
        data[at] = value
        return bytes(data)

    def framed(h, w):
        return good[:sof + 5] + h.to_bytes(2, "big") + w.to_bytes(2, "big") + good[sof + 9:]

    frame = good[sof:sof + 2 + int.from_bytes(good[sof + 2:sof + 4], "big")]
    cases = [
        ("empty", b"", "Bad"),
        ("not a JPEG", b"\x89PNG\r\n\x1a\n" + bytes(20), "Bad"),
        ("no frame", b"\xff\xd8\xff\xd9", "Bad"),
        ("cut short", good[:-20] + b"\xff\xd9", "Bad"),
        ("no EOI", good[:-2], "Bad"),
        ("unknown marker", good[:2] + segment(0x02, b"") + good[2:], "Bad"),
        ("segment past the end", b"\xff\xd8\xff\xe0\xff\xff" + bytes(10), "Bad"),
        ("scan header length", patched(sos + 3, good[sos + 3] + 1), "Bad"),
        ("arithmetic coding", patched(sof + 1, 0xC9), "Unsupported"),
        ("12-bit", patched(sof + 4, 12), "Unsupported"),
        ("height 0", framed(0, 17), "Unsupported"),
        ("width 0", framed(13, 0), "Bad"),
        ("two frames", good[:sof] + frame + good[sof:], "Unsupported"),
        ("huge frame", framed(65535, 65535), "TooLarge"),
    ]
    scan = segment(0xDA, bytes([1, 1, 0, 0, 63, 0]))
    progressive = (HERE / "fixtures" / "prog-444-1x1.jpg").read_bytes()
    first = progressive.index(b"\xff\xda")
    one = progressive[first:progressive.index(b"\xff", first + 14)]
    cases.append(("101 scans", progressive[:first] + one * 101 + b"\xff\xd9", "Unsupported"))
    cases.append(("sequential scan twice", good[:-2] + scan + b"\x00\xff\xd9", "Bad"))
    answers = probe.ours(probe.decode([probe.file(data) for _, data, _ in cases]))
    for (name, _, error), answer in zip(cases, answers):
        assert answer == f"err {error}\n".encode(), (name, answer[:40])
    exact = probe.file(good)
    fits, over = probe.ours(probe.decode([exact], 17 * 13) + probe.decode([exact], 17 * 13 - 1))
    assert fits.startswith(b"ok 17 13\n") and over == b"err TooLarge\n", (fits[:20], over[:20])
    print(f"{len(cases) + 2} refusals and limits as expected")


def wide_tables(data):
    """The same file with 16-bit quantization tables, 256 added to each DC entry."""
    out, at = bytearray(data[:2]), 2
    while data[at + 1] != 0xDA:
        end = at + 2 + int.from_bytes(data[at + 2:at + 4], "big")
        if data[at + 1] == 0xDB:
            body = bytearray()
            for table in range(at + 4, end, 65):
                assert data[table] >> 4 == 0
                body.append(0x10 | data[table])
                for i, value in enumerate(data[table + 1:table + 65]):
                    body += bytes([i == 0, value])
            out += segment(0xDB, bytes(body))
        else:
            out += data[at:end]
        at = end
    return bytes(out + data[at:])


def flat(h, v):
    """A grey MCU of three components, luma sampled `h` by `v`: every table has the
    single code 0 for the symbol 0, so a block is the two bits 00."""
    frame = bytes([8]) + (8 * v).to_bytes(2, "big") + (8 * h).to_bytes(2, "big")
    frame += bytes([3, 1, h << 4 | v, 0, 2, 0x11, 0, 3, 0x11, 0])
    one = bytes([1]) + bytes(15) + bytes([0])
    bits = 2 * (h * v + 2)
    data = ((1 << (-bits % 8)) - 1).to_bytes((bits + 7) // 8, "big")
    return (b"\xff\xd8" + segment(0xDB, bytes([0]) + bytes([1]) * 64) + segment(0xC0, frame)
            + segment(0xC4, b"\x00" + one + b"\x10" + one)
            + segment(0xDA, bytes([3, 1, 0, 2, 0, 3, 0, 0, 63, 0])) + data + b"\xff\xd9")


def markers(probe):
    """Rare marker layouts that decode as jpeg-js reads them, and their limits."""
    good = (HERE / "fixtures" / "base-420-17x13.jpg").read_bytes()
    assert good[2] == 255
    tables = good.index(b"\xff\xdb")

    def after_start(extra, rest=good[2:]):
        return good[:2] + extra + rest

    def adobe(tail):
        return after_start(segment(0xEE, b"Adobe\x00" + tail))

    zero_app1 = b"\x00\xe1\x00\x04ab"
    cases = [
        ("APP1 with a zero marker byte", after_start(zero_app1)),
        ("APP0 with a zero marker byte", after_start(b"\x00\xe0\x00\x04ab")),
        ("FF taken by the segment before", after_start(segment(0xFE, b"x\xff"), good[3:])),
        ("fill bytes", good[:tables] + b"\xff\xff\xff" + good[tables:]),
        ("16-bit quantization tables", wide_tables(good)),
        ("DNL", good[:-2] + segment(0xDC, (13).to_bytes(2, "big")) + good[-2:]),
        ("Adobe marker without a transform", adobe(b"d\x00\x00")),
        ("Adobe transform 1", adobe(b"d\x00\x00\x00\x00\x01")),
        ("ten blocks in an MCU", flat(4, 2)),
    ]
    lines = probe.decode([probe.file(data) for _, data in cases])
    ours = probe.ours(lines)
    same("markers", [name for name, _ in cases], ours, probe.theirs(lines))
    for (name, _), answer in zip(cases, ours):
        assert answer.startswith(b"ok "), (name, answer[:40])

    refused = [
        ("eleven blocks in an MCU", flat(3, 3)),
        ("two zero marker bytes", after_start(zero_app1 + segment(0xFE, b"x") + zero_app1)),
        ("zero marker byte before no marker", after_start(b"\x00\xe1\x00\x05ab")),
    ]
    answers = probe.ours(probe.decode([probe.file(data) for _, data in refused]))
    for (name, _), answer in zip(refused, answers):
        assert answer == b"err Bad\n", (name, answer[:40])

    # Transform 0 means the three components are RGB.
    lines = probe.decode([probe.file(adobe(b"d\x00\x00\x00\x00\x00"))])
    ours = probe.ours(lines)
    stored = probe.theirs(["R" + line[1:] for line in lines])
    same("Adobe transform 0", ["RGB"], ours, stored)
    assert ours != probe.theirs(lines)
    print(f"{len(cases) + len(refused) + 1} marker layouts as expected")


def mutate(rnd, data):
    b = bytearray(data)
    kind = rnd.randrange(7)
    if kind == 0:
        for _ in range(rnd.randint(1, 4)):
            b[rnd.randrange(len(b))] = rnd.randrange(256)
    elif kind == 1:
        del b[rnd.randrange(len(b)):]
    elif kind == 2:
        b = b[:rnd.randrange(2, len(b))] + b"\xff\xd9"
    elif kind == 3:  # a field just after a marker
        marks = [i for i in range(len(b) - 1) if b[i] == 255 and b[i + 1] not in (0, 255)]
        at = rnd.choice(marks) + 2 + rnd.randrange(14)
        if at < len(b):
            b[at] = rnd.choice((0, 1, 2, 3, 4, 15, 16, 17, 63, 64, 128, 254, 255, rnd.randrange(256)))
    elif kind == 4:
        i, j = rnd.randrange(len(b)), rnd.randrange(len(b))
        b[i:i] = b[j:j + rnd.randint(1, 40)]
    elif kind == 5:
        i = rnd.randrange(len(b))
        del b[i:i + rnd.randint(1, 40)]
    else:
        i = rnd.randrange(len(b))
        b[i:i] = bytes([255, rnd.randrange(0xC0, 0x100)])
    return bytes(b)


def fuzz(probe, files):
    """No panic in either build, and both give the same answer (host.rs asserts)."""
    rnd = random.Random(7)
    inputs = [mutate(rnd, rnd.choice(files).read_bytes()) for _ in range(6000)]
    inputs += [rnd.randbytes(rnd.randrange(300)) for _ in range(200)]
    inputs += [b"\xff\xd8" + b"".join(segment(rnd.choice((0xC0, 0xC2, 0xC4, 0xDA, 0xDB, 0xDD, 0xEE)),
                                              rnd.randbytes(rnd.randrange(80))) for _ in range(rnd.randrange(1, 6)))
               for _ in range(1000)]
    answers = probe.ours(probe.decode([probe.file(data) for data in inputs]))
    accepted = sum(a.startswith(b"ok ") for a in answers)
    print(f"{len(inputs)} hostile inputs, {accepted} accepted, no panic")


def damaged_entropy(probe, files):
    """Damage inside the data of a sequential scan: the same verdict and pixels."""
    rnd = random.Random(8)
    sequential = [f for f in files if not any(tag in f.name for tag in ("prog", "cmyk", "ycck", "scans"))]
    inputs = []
    for _ in range(3000):
        data = bytearray(rnd.choice(sequential).read_bytes())
        start = data.index(b"\xff\xda")
        start += 2 + int.from_bytes(data[start + 2:start + 4], "big")
        for _ in range(rnd.randint(1, 3)):
            data[rnd.randrange(start, len(data) - 2)] = rnd.randrange(256)
        inputs.append(probe.file(bytes(data)))
    lines = probe.decode(inputs)
    ours = probe.ours(lines)
    theirs = probe.theirs(lines)
    theirs = [b"err Bad\n" if a.startswith(b"err ") else a for a in theirs]
    differ = [i for i, (a, b) in enumerate(zip(ours, theirs)) if a != b]
    # In input 2160 the damage drives a DC value far enough that jpeg-js's 32-bit
    # transform wraps; a jpeg-js that does not wrap gives our pixels.
    assert differ == [2160], f"damaged entropy differs from jpeg-js in inputs {differ[:10]}"
    accepted = sum(a.startswith(b"ok ") for a in ours)
    print(f"{len(inputs)} damaged scans, {accepted} accepted, all but {len(differ)} as jpeg-js")


def main(work):
    probe = Probe(work, build(work))
    files = fixtures(probe)
    encoder(probe)
    refusals(probe)
    markers(probe)
    fuzz(probe, files)
    damaged_entropy(probe, files)


with tempfile.TemporaryDirectory() as directory:
    main(Path(directory))
