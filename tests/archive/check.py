"""Compile pkgs/archive through probe.pruv, then read archives with it and compare against
Python's zipfile and tarfile, plus hand-built hostile archives and mutated ones (host.rs)."""
import io
import os
from pathlib import Path
import random
import shutil
import struct
import subprocess
import sys
import tarfile
import tempfile
import zipfile
import zlib

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
COMPILER = Path(sys.argv[1]).resolve()
ZIP, TAR, TAR_LIMIT, LINKS = 0, 1, 2, 3
DAMAGED, UNSUPPORTED, ENCRYPTED, MULTIDISK, OUTSIDE, UNSAFE, LIMIT, BADDATA, BADSIZE, BADSUM = range(-1, -11, -1)
CUT = -12
# Names of dots and spaces other than "." and "..": path::safe takes them as ordinary names.
DOTTED = (". ", ".. ", "...", "... ", ".. /.. /x", "a/.. /.. ", ".. /.../. /y")
BUDGET = 1 << 30
PIECES = (1, 7, 512, 4096, 65536)


def record(name, folder, mode, content):
    """What probe.pruv writes for one entry."""
    return struct.pack("<I", len(name)) + name + struct.pack("<BQI", folder, len(content), mode) + content


def contents():
    rnd = random.Random(3)
    text = b" ".join(rnd.choice([b"alpha", b"beta", b"gamma", b"delta"]) for _ in range(20000))
    return [b"", b"x", b"hello, archive\n" * 3, text, rnd.randbytes(511), rnd.randbytes(512), rnd.randbytes(513),
            bytes(70000), rnd.randbytes(40000)]


# ---- ZIP: archives from zipfile

class Stream(io.RawIOBase):
    """A sink that cannot seek, so zipfile writes data descriptors."""

    def __init__(self):
        self.data = bytearray()

    def writable(self):
        return True

    def write(self, b):
        self.data += b
        return len(b)


def zip_expected(blob):
    out = b""
    with zipfile.ZipFile(io.BytesIO(blob)) as z:
        for info in z.infolist():
            name = info.orig_filename.encode("utf-8" if info.flag_bits & 0x800 else "cp437")
            year, month, day, hour, minute, second = info.date_time
            stamp = (hour << 11 | minute << 5 | second // 2) | ((year - 1980) << 9 | month << 5 | day) << 16
            out += record(name, info.is_dir(), stamp, b"" if info.is_dir() else z.read(info))
    return out


def fill_zip(z, rnd):
    z.writestr("folder/", b"")
    for i, data in enumerate(contents()):
        info = zipfile.ZipInfo(rnd.choice(["", "folder/", "a/b/c/"]) + f"file{i}.bin", (2024, 1, 2, 3, 4, 6))
        info.compress_type = rnd.choice([zipfile.ZIP_STORED, zipfile.ZIP_DEFLATED])
        info.comment = b"entry comment" if i % 3 == 0 else b""
        z.writestr(info, data, compresslevel=rnd.choice([1, 6, 9]))
    z.writestr("h\u00e9 \u65e5\u672c.txt", "unicode name", compress_type=zipfile.ZIP_DEFLATED)


def zip_archives():
    rnd = random.Random(4)
    for turn in range(6):
        sink = io.BytesIO() if turn % 2 == 0 else Stream()
        with zipfile.ZipFile(sink, "w") as z:
            fill_zip(z, rnd)
            if turn >= 2:
                z.comment = b"archive comment " * rnd.randrange(1, 4000 if turn == 5 else 20)
        yield bytes(sink.getvalue() if turn % 2 == 0 else sink.data)
    sink = io.BytesIO()
    with zipfile.ZipFile(sink, "w") as z:
        with z.open("wide.bin", "w", force_zip64=True) as f:
            f.write(b"wide" * 1000)
    yield sink.getvalue()
    sink = io.BytesIO()
    zipfile.ZipFile(sink, "w").close()
    yield sink.getvalue()


def many_entries(count):
    sink = io.BytesIO()
    with zipfile.ZipFile(sink, "w") as z:
        for i in range(count):
            z.writestr(f"e/{i}", b"")
    return sink.getvalue()


# ---- ZIP: hand-built

def entry(name=b"f", data=b"payload " * 20, method=8, **other):
    return {"name": name, "data": data, "method": method, **other}


def deflated(data):
    c = zlib.compressobj(6, zlib.DEFLATED, -15)
    return c.compress(data) + c.flush()


def build(entries, wide=(), wide_end=False, comment=b"", **end):
    """A ZIP written field by field. `wide` moves those central fields to the ZIP64 extra field;
    an entry's keys override what an honest writer would store."""
    body, central = b"", b""
    for e in entries:
        data, method, name = e["data"], e["method"], e["name"]
        packed = e.get("raw", deflated(data) if method == 8 else data)
        flags = e.get("flags", 0)
        crc = e.get("crc", zlib.crc32(data))
        size, clen = e.get("size", len(data)), e.get("packed", len(packed))
        at = e.get("offset", len(body))
        lname = e.get("local_name", name)
        local_extra = e.get("local_extra", b"")
        body += struct.pack("<IHHHHHIIIHH", 0x04034B50, 20, e.get("local_flags", flags), e.get("local_method", method),
                            0, 0, crc, min(clen, 0xFFFFFFFF), min(size, 0xFFFFFFFF), len(lname), len(local_extra)) + lname + local_extra + packed
        fields = {"size": size, "packed": clen, "offset": at}
        extra = b"".join(struct.pack("<Q", fields[k]) for k in ("size", "packed", "offset") if k in wide)
        if wide:
            extra = struct.pack("<HH", 0x5455, 3) + b"abc" + struct.pack("<HH", 1, len(extra)) + extra
        extra = e.get("extra", extra)
        for k in wide:
            fields[k] = 0xFFFFFFFF
        central += struct.pack("<IHHHHHHIIIHHHHHII", 0x02014B50, 20, 20, flags, method, 0, 0, crc, fields["packed"],
                               fields["size"], len(name), len(extra), 0, e.get("disk", 0), 0, 0, fields["offset"])
        central += name + extra
    start, size, count = end.get("start", len(body)), end.get("cd_size", len(central)), end.get("count", len(entries))
    disk = end.get("end_disk", 0)
    tail = b""
    if wide_end:
        at = len(body) + len(central)
        tail = struct.pack("<IQHHIIQQQQ", 0x06064B50, 44, 45, 45, disk, 0, count, count, size, start)
        tail += struct.pack("<IIQI", 0x07064B50, 0, end.get("record_at", at), 1)
        count, size, start = 0xFFFF, 0xFFFFFFFF, 0xFFFFFFFF
    tail += struct.pack("<IHHHHIIH", 0x06054B50, disk, 0, count, count, size, start, len(comment))
    return body + central + tail + comment


def built_good():
    two = [entry(b"a/", b"", 0), entry(b"a/one", b"one " * 500), entry(b"a/two", b"two", 0),
           entry(b"a/dots..and...more", b"d", 0), entry(b"\xff\xfe high bytes", b"h"), entry(b"ab:c", b"", 0),
           entry(b"padded", b"p" * 99, local_extra=b"\x01\x02\x03\x00xyz")]
    yield build(two)
    for wide in (("size",), ("packed",), ("offset",), ("size", "packed", "offset")):
        yield build(two, wide=wide)
        yield build(two, wide=wide, wide_end=True)
    yield build(two, wide_end=True, comment=b"after a ZIP64 end")
    yield build([], wide_end=True)


def signature_in_comment():
    """A comment holding an end record signature whose own comment length does not fit: the real
    record before it is the one. zipfile takes the last signature and gives up, so the
    expected output comes from the same archive without the comment."""
    entries = [entry(b"real", b"content " * 30)]
    return build(entries, comment=b"PK\x05\x06" + b"\xff" * 40), zip_expected(build(entries))


def hostile_zips():
    """(expected code, budget, archive)"""
    one = entry()
    for name in (b"../x", b"a/../b", b"..", b"/abs", b"c:x", b"C:/x", b"a\\b", b"a//b", b"./a", b"a/./b", b"a\x00b",
                 b"a\x1fb", b"a\x7f", b""):
        yield UNSAFE, BUDGET, build([entry(name)])
    for flags in (1, 64, 65):
        yield ENCRYPTED, BUDGET, build([entry(flags=flags)])
    yield DAMAGED, BUDGET, build([entry(local_flags=1)])
    yield UNSUPPORTED, BUDGET, build([entry(method=12)])
    yield DAMAGED, BUDGET, build([entry(method=0, size=3)])
    yield DAMAGED, BUDGET, build([entry(local_name=b"g")])
    yield DAMAGED, BUDGET, build([entry(local_name=b"ff")])
    yield DAMAGED, BUDGET, build([entry(local_method=0)])
    yield DAMAGED, BUDGET, build([entry(), entry(offset=1)])
    yield OUTSIDE, BUDGET, build([entry(offset=1 << 20)])
    yield OUTSIDE, BUDGET, build([entry(packed=1 << 20)])
    yield BADSIZE, BUDGET, build([entry(size=1)])
    yield BADSIZE, BUDGET, build([entry(size=0)])
    yield BADSIZE, BUDGET, build([entry(size=1000)])
    yield LIMIT, BUDGET, build([entry(size=0xFFFFFFFE)])
    yield LIMIT, 159, build([one])
    yield LIMIT, 319, build([one, entry(b"g")])
    yield LIMIT, BUDGET, build([entry(data=b"\0" * 4000, size=1 << 40)], wide=("size",))
    yield BADSUM, BUDGET, build([entry(crc=1)])
    yield BADSUM, BUDGET, build([entry(method=0, crc=1)])
    packed = deflated(one["data"])
    yield BADDATA, BUDGET, build([entry(raw=b"\x07\xff\xff")])
    yield BADDATA, BUDGET, build([entry(raw=packed[:-1])])
    yield BADDATA, BUDGET, build([entry(raw=packed + b"\0")])
    yield BADDATA, BUDGET, build([entry(raw=b"")])
    yield DAMAGED, BUDGET, build([one], count=2)
    yield DAMAGED, BUDGET, build([one, entry(b"g")], count=1)
    yield DAMAGED, BUDGET, build([one], count=60000)
    yield DAMAGED, BUDGET, build([one], count=1 << 40, wide_end=True)
    yield OUTSIDE, BUDGET, build([one], start=1 << 20)
    yield OUTSIDE, BUDGET, build([one], cd_size=1 << 20)
    yield OUTSIDE, BUDGET, build([one], start=1 << 62, wide_end=True)
    yield DAMAGED, BUDGET, build([one], record_at=3, wide_end=True)
    yield DAMAGED, BUDGET, build([one], record_at=1 << 40, wide_end=True)
    yield MULTIDISK, BUDGET, build([one], end_disk=1)
    yield MULTIDISK, BUDGET, build([entry(disk=1)])
    yield DAMAGED, BUDGET, build([entry(disk=0xFFFF)])
    for wide in (b"", struct.pack("<HH", 1, 4) + b"abcd", struct.pack("<HH", 1, 400) + bytes(8),
                 struct.pack("<HHQ", 1, 8, 1 << 63)):
        yield DAMAGED, BUDGET, build([entry(size=0xFFFFFFFF, extra=wide)])
    good = build([one])
    for cut in (1, 21, 22, 30, len(good) - 1):
        yield DAMAGED, BUDGET, good[:-cut]
    yield DAMAGED, BUDGET, b""
    yield DAMAGED, BUDGET, bytes(100000)


# ---- tar

def tar_expected(blob):
    out = b""
    with tarfile.open(fileobj=io.BytesIO(blob), mode="r:") as t:
        for info in t:
            name = info.name.encode("utf-8", "surrogateescape")
            if info.isdir():  # some Python versions keep the slash of a GNU long directory name
                name = name.rstrip(b"/") + b"/"
            if info.issym():
                out += record(name, 2, 0, info.linkname.encode("utf-8", "surrogateescape"))
                continue
            out += record(name, info.isdir(), 0 if info.isdir() else info.mode & 0o777,
                          t.extractfile(info).read() if info.isreg() else b"")
    return out


def member(name, data=b"", kind=tarfile.REGTYPE, mode=0o644, link=""):
    info = tarfile.TarInfo(name)
    info.type, info.size, info.mode, info.linkname = kind, len(data), mode, link
    return info, data


def tar_of(members, fmt=tarfile.GNU_FORMAT):
    sink = io.BytesIO()
    with tarfile.open(fileobj=sink, mode="w", format=fmt) as t:
        for info, data in members:
            t.addfile(info, io.BytesIO(data))
    return sink.getvalue()


def header(name=b"f", size=0, kind=b"0", mode=b"0000644\0", magic=b"ustar\x0000", sizes=None, total=None, prefix=b"",
           link=b""):
    """One hand-built header block."""
    h = bytearray(512)
    h[0:len(name)] = name
    h[100:108] = mode
    h[124:136] = sizes if sizes is not None else b"%011o\0" % size
    h[148:156] = b" " * 8
    h[156:157] = kind
    h[157:157 + len(link)] = link
    h[257:265] = magic
    h[345:345 + len(prefix)] = prefix
    h[148:156] = total if total is not None else b"%06o\0 " % sum(h)
    return bytes(h)


def padded(data):
    return data + bytes(-len(data) % 512)


END = bytes(1024)


def tar_archives():
    data = contents()
    for fmt in (tarfile.USTAR_FORMAT, tarfile.GNU_FORMAT):
        members = [member("d", kind=tarfile.DIRTYPE, mode=0o755)]
        members += [member(f"d/file{i}", x, mode=random.Random(i).choice([0o644, 0o755, 0o400]))
                    for i, x in enumerate(data)]
        members.append(member("d/" + "p" * 90 + "/" + "n" * 80, b"long"))  # prefix field, or a GNU long name
        members.append(member("m" * 100, b"exactly the name field"))
        members.append(member("\u65e5\u672c \u00e9.txt", b"utf-8"))
        yield tar_of(members, fmt)
    yield tar_of([member("g" * 300 + "/" + "h" * 200, b"very long"), member("l" * 101, kind=tarfile.DIRTYPE)])
    yield tar_of([])
    yield header(b"old", 3, b"\0") + padded(b"abc") + END
    yield header(b"spaced", sizes=b"         3 \0", mode=b"   644 \0") + padded(b"abc") + END
    # Set-uid and file-type bits are not permission bits.
    yield header(b"raw-mode", mode=b"0104755\0") + END
    yield header(b"gnu", 3, magic=b"ustar  \0") + padded(b"abc") + END


def hostile_tars():
    """(expected code, budget, archive)"""
    for name in ("../x", "a/../b", "/abs", "c:x", "a\\b", "a//b", "./a", "a\x01b"):
        yield UNSAFE, BUDGET, tar_of([member(name, b"x")])
        if name != "c:x":  # a drive letter only counts at the start
            yield UNSAFE, BUDGET, tar_of([member("q" * 101 + "/" + name, b"x")])
    yield UNSAFE, BUDGET, header(b"", 0) + END
    for kind, link in ((tarfile.SYMTYPE, "t"), (tarfile.LNKTYPE, "t"), (tarfile.FIFOTYPE, ""),
                       (tarfile.CHRTYPE, ""), (tarfile.GNUTYPE_SPARSE, "")):
        yield UNSUPPORTED, BUDGET, tar_of([member("s", kind=kind, link=link)])
    yield UNSUPPORTED, BUDGET, tar_of([member("p" * 200, b"x")], tarfile.PAX_FORMAT)
    yield UNSUPPORTED, BUDGET, header(magic=bytes(8)) + END
    yield UNSUPPORTED, BUDGET, header(sizes=b"\x80" + bytes(10) + b"\x01") + bytes(512) + END
    yield UNSUPPORTED, BUDGET, header(mode=b"\x80" + bytes(7)) + END
    yield UNSUPPORTED, BUDGET, header(total=b"\x80" + bytes(7)) + END
    yield UNSUPPORTED, BUDGET, header(b"file/") + END
    yield DAMAGED, BUDGET, header(total=b"000001\0 ") + END
    yield DAMAGED, BUDGET, header(sizes=b"000000000x0\0") + END
    yield DAMAGED, BUDGET, header(sizes=bytes(12)) + END
    yield DAMAGED, BUDGET, header(mode=b"9999999\0") + END
    yield DAMAGED, BUDGET, header(b"d/", 3, b"5") + padded(b"abc") + END
    yield DAMAGED, BUDGET, bytes(512) + header() + END
    yield DAMAGED, BUDGET, header() + END + b"junk"
    long = header(b"././@LongLink", 5, b"L") + padded(b"name\0")
    yield DAMAGED, BUDGET, long + long + header() + END
    yield DAMAGED, BUDGET, long + END
    yield LIMIT, BUDGET, header(b"l", 0, b"L") + END
    yield LIMIT, BUDGET, header(b"l", 4097, b"L") + padded(bytes(4097)) + END
    yield LIMIT, BUDGET, header(size=8 ** 11 - 1) + END
    yield LIMIT, 9, tar_of([member("a", b"12345"), member("b", b"67890")])
    good = tar_of([member("a", b"abc" * 1000)])
    for keep in (0, 1, 511, 512, 1000, 3584, 4096, 4607):
        yield CUT, BUDGET, good[:keep]
    yield CUT, BUDGET, long


def symlink(name, to):
    return member(name, kind=tarfile.SYMTYPE, mode=0o777, link=to)


def linked_tars():
    """Archives whose symbolic links stay inside."""
    for fmt in (tarfile.USTAR_FORMAT, tarfile.GNU_FORMAT):
        yield tar_of([member("d", kind=tarfile.DIRTYPE, mode=0o755), member("d/lib.1.2.so", b"code", mode=0o755),
                      symlink("d/lib.1.so", "lib.1.2.so"), symlink("d/lib.so", "lib.1.so"),
                      symlink("d/later", "sub/not-there-yet"), symlink("top", "d/sub"),
                      # Names that only start like a link are not under it.
                      member("topmost", b"t"), member("top.d/x", b"x"), member("d/lib.so.txt", b"y"),
                      symlink("n" * 100, "t" * 100), symlink("d/dots", "...")], fmt)
        # Deep names beside links: the lookups read so much that the links are walked.
        deep = "a/" * 100
        yield tar_of([symlink(deep + "l", "t"), member(deep + "lx", b"x"), member(deep + "m/l", b"y"),
                      member("a/" * 99 + "l", b"z"), symlink(deep + "k", "t")], fmt)
    yield tar_of([symlink("p" * 80 + "/" + "q" * 90, "f"), member("p" * 80 + "/f", b"long")])
    # A ustar name split into prefix and name; names that are parents or longer spellings of a link's.
    yield tar_of([symlink("p" * 90 + "/q/" + "r" * 40, "f"), member("p" * 90 + "/q/r", b"x"),
                  member("p" * 90 + "/q", kind=tarfile.DIRTYPE, mode=0o755)], tarfile.USTAR_FORMAT)
    yield tar_of([symlink(f"l{i}", to) for i, to in enumerate(DOTTED)]
                 + [member(f"{name}/f", b"x") for name in DOTTED])
    # What follows the NUL in the target field is not part of the target.
    for tail in (b"/..", b"/../../x", b":", b"\xff" * 90):
        yield header(b"l", 0, b"2", link=(b"t\0" + tail)[:100]) + END


def hostile_links():
    """(expected code, archive) for a reader that takes links."""
    for to in ("/abs", "/", "..", "../x", "a/..", "a/../../x", "a/../b", ".", "./a", "a//b", "c:x", "a\\b", "a\x01",
               "1:/x", "a:b", "d/e:", ":"):
        yield UNSAFE, tar_of([symlink("d/l", to)])
    yield UNSAFE, tar_of([symlink("l", "")])
    for name in ("../l", "/l", "a/../l"):
        yield UNSAFE, tar_of([symlink(name, "t")])
    # Nothing is read under a link, or in its place.
    for later in (member("l/f", b"x"), member("l", b"x"), member("l", kind=tarfile.DIRTYPE),
                  member("l/d", kind=tarfile.DIRTYPE), symlink("l/m", "t"), symlink("l", "u"),
                  member("l/" + "p" * 120, b"x")):
        yield UNSAFE, tar_of([symlink("l", "t"), later])
        yield UNSAFE, tar_of([symlink("first", "t"), symlink("l", "t"), member("other", b"o"), later])
    yield UNSAFE, tar_of([symlink("a/b/c", "t"), member("a/b/c/d", b"x")])
    yield DAMAGED, header(b"l", 3, b"2", link=b"t") + padded(b"abc") + END
    yield UNSUPPORTED, header(b"l/", 0, b"2", link=b"t") + END
    yield UNSUPPORTED, header(b"l", 0, b"1", link=b"t") + END
    yield UNSUPPORTED, tar_of([symlink("l", "t" * 101)])  # a GNU long link name
    yield LIMIT, tar_of([symlink(f"l{i}", "t") for i in range(1001)])
    yield LIMIT, tar_of([symlink(f"{i:03}" + "n" * 3997, "t") for i in range(263)])  # 1052000 bytes of names
    # A link's name is looked up as text, and so is every name once there is a link.
    yield UNSUPPORTED, header(b"\xff", 0, b"2", link=b"t") + END
    yield UNSAFE, header(b"l", 0, b"2", link=b"t") + header(b"\xff", 0, b"0") + END
    yield UNSAFE, header(b"l", 0, b"2", link=b"t") + header(b"d/\xff/x", 0, b"0") + END
    # In a name this deep the links are walked instead of looked up.
    deep = "a/" * 100
    for later in (member(deep + "l/f", b"x"), member(deep + "l", b"x"), symlink(deep + "l/m", "t")):
        yield UNSAFE, tar_of([symlink("first", "t"), symlink(deep + "l", "t"), later])
    yield UNSAFE, tar_of([symlink("a/a", "t"), member(deep + "f", b"x")])  # found before the walk
    yield UNSAFE, (header(b"l", 0, b"2", link=b"t")
                   + header(b"././@LongLink", 202, b"L") + padded(b"a/" * 100 + b"\xff\0") + header(b"x", 0, b"0") + END)


def system_tar(work, link=False):
    """The same files through the machine's own tar; with a symbolic link among them if asked."""
    tool = shutil.which("tar")
    # Making a link on Windows needs a privilege.
    if tool is None or link and os.name == "nt":
        return
    tree = work / ("linked-tree" if link else "tree")
    (tree / "t" / ("deep" * 20) / "er").mkdir(parents=True)
    for i, data in enumerate(contents()):
        (tree / "t" / f"f{i}").write_bytes(data)
    (tree / "t" / ("deep" * 20) / "er" / ("x" * 60)).write_bytes(b"deep")
    if link:
        (tree / "t" / "link").symlink_to("f2")
    version = subprocess.run([tool, "--version"], capture_output=True, text=True).stdout
    for fmt in ("ustar", "gnutar" if "bsdtar" in version else "gnu"):
        out = work / f"{tree.name}-{fmt}.tar"
        done = subprocess.run([tool, "--format", fmt, "-cf", out.name, "-C", tree.name, "t"], cwd=work,
                              env={**os.environ, "COPYFILE_DISABLE": "1"}, capture_output=True, text=True)
        assert done.returncode == 0, done
        yield out.read_bytes()


def dotted_names_stay(work):
    """Tries on this machine what accepting DOTTED relies on: neither following such a link nor
    opening such a name leads up. Windows trims some of them in ordinary paths, so what is looked
    at is made and removed under its verbatim prefix."""
    ordinary = str((work / "dotted").resolve())
    top = ("\\\\?\\" if os.name == "nt" else "") + ordinary
    try:
        for i, spelled in enumerate(("..",) + DOTTED):
            case = os.path.join(top, str(i))
            root = os.path.join(case, "p", "root")
            os.makedirs(root)
            target = spelled.replace("/", os.sep)
            literal = root + os.sep + target
            if spelled != "..":
                os.makedirs(literal)
            try:
                os.symlink(target, root + os.sep + "l", target_is_directory=True)
            except OSError as e:
                if getattr(e, "winerror", None) != 1314:  # no right to make links
                    raise
                print("archive: links of dots and spaces not tried, no right to make links")
                return
            open(os.path.join(root, "l", "w"), "w").close()
            if spelled == "..":  # the control: a real way up is seen
                assert sorted(os.listdir(os.path.join(case, "p"))) == ["root", "w"]
                continue
            assert os.path.isfile(literal + os.sep + "w"), spelled
            name = os.path.join(ordinary, str(i), "p", "root", target, "f")
            try:
                os.makedirs(os.path.dirname(name), exist_ok=True)
                open(name, "w").close()
            except OSError:
                pass  # Windows has no such file in an ordinary path
            assert os.listdir(case) == ["p"] and os.listdir(os.path.join(case, "p")) == ["root"], spelled
    finally:
        shutil.rmtree(top, ignore_errors=True)


# ---- mutated archives

def mutate(blob, rnd):
    data = bytearray(blob)
    for _ in range(rnd.choice([1, 1, 2, 4, 16])):
        kind = rnd.randrange(5)
        at = rnd.randrange(len(data)) if data else 0
        if kind == 0 and data:
            data[at] ^= 1 << rnd.randrange(8)
        elif kind == 1 and data:
            data[at:at + 4] = rnd.choice([b"\xff" * 4, bytes(4), rnd.randbytes(4), struct.pack("<I", len(data))])
        elif kind == 2:
            del data[at:at + rnd.randrange(1, 40)]
        elif kind == 3:
            data[at:at] = rnd.randbytes(rnd.randrange(1, 40))
        else:
            del data[at:]
    return bytes(data)


def resum(blob, rnd):
    """A tar with some header fields changed and the checksum made right again."""
    data = bytearray(blob)
    for _ in range(rnd.choice([1, 2, 3])):
        at = rnd.randrange(0, max(len(data) - 511, 1), 512)
        if len(data) < at + 512 or data[at + 257:at + 262] != b"ustar":
            continue
        field = rnd.choice([(0, 100), (100, 8), (124, 12), (156, 1), (157, 100), (345, 155)])
        where = at + field[0] + rnd.randrange(field[1])
        data[where] = rnd.choice(b"0123456789 /.\0L5\x80\xff")
        data[at + 148:at + 156] = b" " * 8
        data[at + 148:at + 156] = b"%06o\0 " % sum(data[at:at + 512])
    return bytes(data)


def safe(name):
    trimmed = name[:-1] if name.endswith(b"/") else name
    return (bool(trimmed) and not name.startswith(b"/") and name[1:2] != b":"
            and all(c >= 32 and c != 127 and c != 92 for c in name)
            and all(part not in (b"", b".", b"..") for part in trimmed.split(b"/")))


def parse(out, budget):
    """A successful dump is well formed, its names are safe, nothing is under an earlier link and it
    stays inside the budget."""
    at, total, links = 0, 0, []
    while at < len(out):
        n = struct.unpack_from("<I", out, at)[0]
        name = out[at + 4:at + 4 + n]
        folder, size, _mode = struct.unpack_from("<BQI", out, at + 4 + n)
        at += 4 + n + 13
        assert safe(name), name
        assert not any(name == link or name.startswith(link + b"/") for link in links), name
        if folder == 2:
            assert safe(out[at:at + size]), out[at:at + size]
            links.append(name)
            at += size
        elif not folder:
            total += size
            at += size
    assert at == len(out) and total <= budget, (at, len(out), total, budget)


def cases(work):
    """(kind, budget, piece, archive, expected): expected is bytes, a code, or None for "anything sound"."""
    rnd = random.Random(5)
    zips = list(zip_archives()) + list(built_good())
    for i, blob in enumerate(zips):
        want = zip_expected(blob)
        for piece in PIECES if i < 3 else (65536, rnd.choice(PIECES[1:])):
            yield ZIP, BUDGET, piece, blob, want
    blob, want = signature_in_comment()
    yield ZIP, BUDGET, 65536, blob, want
    # 65535 entries are a classic count; 65600 need the ZIP64 records.
    for count in (65535, 65600):
        blob = many_entries(count)
        yield ZIP, 0, 65536, blob, zip_expected(blob)
    blob = tar_of([member("a", b"1"), member("b", b"22"), member("c")])
    yield TAR_LIMIT, 3, 1, blob, b""
    yield TAR_LIMIT, 2, 1, blob, LIMIT
    for code, budget, blob in hostile_zips():
        yield ZIP, budget, rnd.choice((7, 65536)), blob, code
    tars = list(tar_archives()) + list(system_tar(work))
    for i, blob in enumerate(tars):
        want = tar_expected(blob)
        for piece in PIECES if i < 3 else (65536, rnd.choice(PIECES[1:])):
            yield TAR, BUDGET, piece, blob, want
    for code, budget, blob in hostile_tars():
        yield TAR, budget, rnd.choice((1, 512, 65536)), blob, code
    linked = list(linked_tars()) + list(system_tar(work, link=True))
    for blob in linked:
        want = tar_expected(blob)
        for piece in PIECES:
            yield LINKS, BUDGET, piece, blob, want
        yield TAR, BUDGET, 65536, blob, UNSUPPORTED
    for code, blob in hostile_links():
        yield LINKS, BUDGET, rnd.choice((1, 512, 65536)), blob, code
    for _ in range(2000):
        blob = rnd.choice(linked)
        yield LINKS, BUDGET, rnd.choice(PIECES), (mutate if rnd.random() < 0.3 else resum)(blob, rnd), None
    small_zips = [b for b in zips if len(b) < 20000] or zips[-12:]
    small_tars = [b for b in tars if len(b) < 20000] + [tar_of([member("a/" + "b" * 120, b"abc" * 100)])]
    for _ in range(4000):
        budget = rnd.choice((BUDGET, 3000))
        yield ZIP, budget, rnd.choice(PIECES[1:]), mutate(rnd.choice(small_zips), rnd), None
        blob = rnd.choice(small_tars)
        yield TAR, budget, rnd.choice(PIECES), (mutate if rnd.random() < 0.3 else resum)(blob, rnd), None


def main(work):
    for mode, name in (("off", "generated.rs"), ("all", "checked.rs")):
        result = subprocess.run([COMPILER, HERE / "probe.pruv", "--manifest", HERE / "pruv.json", "--emit", "rs",
                                 "--foreign-checks", mode, "-o", work / name, "--module-cache", work / "modules"],
                                capture_output=True, text=True)
        assert result.returncode == 0, result
    shutil.copy(HERE / "host.rs", work / "main.rs")
    exe = work / ("archive_probe.exe" if os.name == "nt" else "archive_probe")
    subprocess.run(["rustc", "--edition", "2021", "-C", "opt-level=3", "-C", "overflow-checks=on",
                    "-A", "warnings", "-o", exe, work / "main.rs"], check=True)
    dotted_names_stay(work)
    items = list(cases(work))
    with open(work / "cases.bin", "wb") as f:
        for kind, budget, piece, blob, _ in items:
            f.write(struct.pack("<BQIQ", kind, budget, piece, len(blob)) + blob)
    subprocess.run([exe, work / "cases.bin", work / "results.bin"], check=True, timeout=900)
    results = (work / "results.bin").read_bytes()
    at, tally, wrong = 0, {"same": 0, "refused": 0, "mutated": 0, "accepted": 0}, []
    for index, (kind, budget, piece, blob, want) in enumerate(items):
        code = struct.unpack_from("<q", results, at)[0]
        out = results[at + 8:at + 8 + max(code, 0)]
        at += 8 + max(code, 0)
        if want is None:
            assert -12 <= code, code
            tally["mutated"] += 1
            if code >= 0:
                parse(out, budget)
                tally["accepted"] += 1
        elif isinstance(want, bytes):
            if code != len(want) or out != want:
                wrong.append((index, kind, piece, code, len(want)))
            tally["same"] += 1
        else:
            if code != want:
                wrong.append((index, kind, piece, code, want))
            tally["refused"] += 1
    assert not wrong, wrong[:30]
    assert at == len(results)
    print(f"archive: {tally['same']} reads equal to Python, {tally['refused']} hostile archives refused with the "
          f"expected code, {tally['mutated']} mutated archives ({tally['accepted']} still readable)")


with tempfile.TemporaryDirectory() as directory:
    main(Path(directory))
