"""Compile pkgs/flate, then check it both ways against Python's zlib (host.rs)."""
import os
from pathlib import Path
import random
import shutil
import struct
import subprocess
import sys
import tempfile
import zlib

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
COMPILER = Path(sys.argv[1]).resolve()
RAW, ZLIB, GZIP = 0, 1, 2
WBITS = {RAW: -15, ZLIB: 15, GZIP: 31}


def samples():
    rnd = random.Random(1)
    words = [bytes(rnd.choice(b"abcdefghij") for _ in range(rnd.randint(2, 9))) for _ in range(400)]
    text = b" ".join(rnd.choice(words) for _ in range(40000))
    noise = rnd.randbytes(70000)
    far = rnd.randbytes(32768)
    records = b"".join(struct.pack("<IHH", i, i % 7, 0) + b"name-%05d" % (i % 90) for i in range(4000))
    return [b"", b"x", b"hello hello hello, hello!", b"a" * 70000, noise, text, records,
            far + far[:300] + far,  # matches at the largest distance
            bytes(rnd.choice(b"ab") for _ in range(3000)),
            text[:250]]


def compress(data, fmt, level=6, strategy=zlib.Z_DEFAULT_STRATEGY, wbits=None, flush=None, step=0):
    c = zlib.compressobj(level, zlib.DEFLATED, wbits or WBITS[fmt], 8, strategy)
    if flush is None:
        return c.compress(data) + c.flush()
    out = b""
    for i in range(0, len(data), step):
        out += c.compress(data[i:i + step]) + c.flush(flush)
    return out + c.flush()


def gzip_with_header_fields(data, flags):
    """A gzip member with the optional header fields zlib itself never writes."""
    head = bytes([31, 139, 8, flags, 1, 2, 3, 4, 0, 255])
    if flags & 4:
        head += struct.pack("<H", 300) + bytes(range(256)) + bytes(44)
    if flags & 8:
        head += b"name.txt\0"
    if flags & 16:
        head += b"a comment\0"
    if flags & 2:
        head += struct.pack("<H", zlib.crc32(head) & 0xFFFF)
    return head + compress(data, RAW) + struct.pack("<II", zlib.crc32(data), len(data) & 0xFFFFFFFF)


def vectors():
    out = []
    for data in samples():
        for fmt in (RAW, ZLIB, GZIP):
            for level in range(10):  # level 0 is stored blocks
                out.append((fmt, data, compress(data, fmt, level)))
            for strategy in (zlib.Z_FILTERED, zlib.Z_HUFFMAN_ONLY, zlib.Z_RLE, zlib.Z_FIXED):
                out.append((fmt, data, compress(data, fmt, strategy=strategy)))
            if data:
                for flush in (zlib.Z_PARTIAL_FLUSH, zlib.Z_SYNC_FLUSH, zlib.Z_FULL_FLUSH, zlib.Z_BLOCK):
                    step = max(1, len(data) // 7)
                    out.append((fmt, data, compress(data, fmt, flush=flush, step=step)))
        out.append((ZLIB, data, compress(data, ZLIB, wbits=9)))
    for flags in (2, 4, 8, 16, 1, 31):
        out.append((GZIP, samples()[2], gzip_with_header_fields(samples()[2], flags)))
    return out


def pack(items):
    return b"".join(struct.pack("<BII", fmt, len(plain), len(comp)) + plain + comp for fmt, plain, comp in items)


def unpack(blob):
    at = 0
    while at < len(blob):
        fmt, n, m = struct.unpack_from("<BII", blob, at)
        at += 9
        yield fmt, blob[at:at + n], blob[at + n:at + n + m]
        at += n + m


def main(work):
    src = ROOT / "pkgs/flate/root.pruv"
    for mode, name in (("off", "generated.rs"), ("all", "checked.rs")):
        result = subprocess.run([COMPILER, src, "--emit", "rs", "--foreign-checks", mode, "-o", work / name,
                                 "--module-cache", work / "modules"], capture_output=True, text=True)
        assert result.returncode == 0, result
    shutil.copy(HERE / "host.rs", work / "main.rs")
    exe = work / ("flate_probe.exe" if os.name == "nt" else "flate_probe")
    subprocess.run(["rustc", "--edition", "2021", "-C", "opt-level=3", "-C", "overflow-checks=on",
                    "-A", "warnings", "-o", exe, work / "main.rs"], check=True)
    items = vectors()
    (work / "vectors.bin").write_bytes(pack(items))
    subprocess.run([exe, work / "vectors.bin", work / "deflated.bin"], check=True, timeout=600)
    read_back((work / "deflated.bin").read_bytes())


def read_back(blob):
    """Everything pkgs/flate compressed, through zlib."""
    running, count = None, 0
    blocks = set()
    for kind, plain, comp in unpack(blob):
        if kind <= GZIP:
            assert running is None
            if kind == RAW:
                blocks.add((comp[0] >> 1) & 3)
            d = zlib.decompressobj(WBITS[kind])
            assert d.decompress(comp) == plain and d.eof and not d.unused_data, (kind, len(plain), len(comp))
        else:
            fmt = (kind - 3) // 2
            if running is None:
                running = zlib.decompressobj(WBITS[fmt])
                active = fmt
            assert active == fmt
            assert running.decompress(comp) == plain, (kind, len(plain), len(comp))
            if kind == 3 + 2 * fmt:
                assert comp.endswith(b"\0\0\xff\xff") and not running.eof
            else:
                assert running.eof and not running.unused_data
                running = None
        count += 1
    assert running is None
    assert blocks == {0, 1, 2}, blocks
    print(f"zlib read back {count} streams")


with tempfile.TemporaryDirectory() as directory:
    main(Path(directory))
