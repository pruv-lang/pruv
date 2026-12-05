"""Judge the WebM byte-format port against pinned Lair and explicit spec rows."""
import argparse
import importlib.util
import os
from pathlib import Path
import random
import shutil
import subprocess
import sys
import tempfile

sys.dont_write_bytecode = True
HERE = Path(__file__).resolve().parent
SOURCE = Path("src/renderer/webm-index.ts")
COMMIT = "8bd72631"
LAIR = Path("/Users/spica4345/Projects/lair")
SAFE = 2**53 - 1
COMMON = HERE.parent / "supervisor/common.py"
MODULE = importlib.util.spec_from_file_location("l3_common", COMMON)
common = importlib.util.module_from_spec(MODULE)
MODULE.loader.exec_module(common)

EBML = bytes.fromhex("1a45dfa39f4286810142f7810142f2810442f381084282847765626d4287810442858102")
SEGMENT = 0x18538067
INFO = 0x1549A966
TRACKS = 0x1654AE6B
CLUSTER = 0x1F43B675
CUES = 0x1C53BB6B
TAGS = 0x1254C367


def number(n, width=None):
    return n.to_bytes(width or max(1, (n.bit_length() + 7) // 8), "big")


def vint(n, width=None):
    width = width or next(w for w in range(1, 9) if n < (1 << (7 * w)) - 1)
    return number(n | (1 << (7 * width)), width)


def el(tag, data, unknown=False, width=None):
    return number(tag) + (b"\xff" if unknown else vint(len(data), width)) + data


def block(time=0, track=1, key=True, tag=0xA3, frame=b""):
    return el(tag, bytes([128 + track]) + time.to_bytes(2, "big", signed=True) +
              bytes([128 if key else 0]) + frame)


def track(n=1, kind=1, details=b""):
    return el(0xAE, el(0xD7, number(n)) + el(0x83, number(kind)) + details)


def info(*scale, extra=b""):
    return el(INFO, b"".join(el(0x2AD7B1, number(s)) for s in scale) + extra)


def cluster(tc=0, blocks=None, unknown=False):
    return el(CLUSTER, el(0xE7, number(tc)) + (block() if blocks is None else blocks), unknown)


def webm(head, tail, unknown=False, after=b""):
    return EBML + el(SEGMENT, head + tail, unknown) + after


def row(op, b, *values):
    return " ".join([op, b.hex() or "-", *map(str, values)])


def valid_file():
    # A VP8 frame encoded by libvpx from a black 16x16 image.
    vp8 = bytes.fromhex("1002009d012a100010000047088585888584880202000c0d6000feffab5080")
    dimensions = el(0xE0, el(0xB0, b"\x10") + el(0xBA, b"\x10"))
    details = el(0x73C5, b"\x01") + el(0x86, b"V_VP8") + dimensions
    head = info(1000000, extra=el(0x4D80, b"bench") + el(0x5741, b"bench")) + el(TRACKS, track(details=details))
    tail = cluster(blocks=block(frame=vp8)) + cluster(1000, block(frame=vp8))
    return head, tail


def cases(seed, count):
    rng = random.Random(seed)
    rows = []
    for edge in [0, 1, 255, 256, SAFE, *((1 << (7 * w)) - 1 for w in range(1, 8))]:
        for n in range(max(0, edge - 1), min(SAFE, edge + 1) + 1):
            for w in range(9):
                rows.extend((f"Z {n} {w}", f"W {n} {w}"))
    for n in [1, 2, 999999, 1000000, 399999999, 400000000, 400000001, 666666666,
              666666667, 2000000000, 2000000001, SAFE]:
        rows.append(f"G {n}")
    for width in range(1, 9):
        for length in range(1, 5):
            tag = bytes([1 << (8 - length)]) + bytes(range(1, length))
            h = tag + vint(126, width)
            rows.extend(row("H", h[:cut], 0) for cut in range(len(h) + 1))
            rows.append(row("H", b"\x00" + h, 1))
            rows.append(row("H", tag + number((1 << (7 * width + 1)) - 1, width), 0))
    rows += [row("H", b"\x00\x80", 0), row("H", b"\x81\x00", 0),
             row("H", b"\x81\x81", SAFE), row("H", b"\x81" + vint(SAFE, 8), 0),
             row("X", bytes.fromhex("8101fffffffffffffe"), 0),
             row("X", bytes.fromhex("810120000000000001"), 0)]
    video = track()
    nts = track(kind=2)
    cross_entry = bytes.fromhex("ae84838101d7812a")
    sliced_ones = el(0xAE, b"\xec\xff" + bytes(127) + bytes.fromhex("838101"))
    for b in [b"", b"\xae", video, nts, nts + video, track(0), track(128),
              track(SAFE), cross_entry, sliced_ones, video[:-1], video + b"\xae"]:
        rows.append(row("T", b, 0, len(b), 0))
        rows.append(row("T", b"\x01\x02" + b + b"\xff", 2, 2 + len(b), 0))
    oversized_track = track(2**56 + 1)
    rows.append(row("K", oversized_track, 0, len(oversized_track), 0))
    group = lambda data: el(0xA0, data)
    two_byte_track = el(0xA3, bytes.fromhex("407f000080"))
    scans = [
        b"", b"\x00", b"\x00\x80", el(CUES, b""), el(TAGS, b"", True),
        number(CLUSTER) + vint(1), cluster(blocks=b"\xa3\xff"),
        cluster(blocks=b"\xa3\x86\x81"), cluster(blocks=group(b"\xa1\xff")),
        cluster(blocks=two_byte_track), cluster(blocks=block(-32768)),
        cluster(32768, block(32767) + block(-1, key=False) + block(0, track=2)),
        cluster(blocks=group(block(tag=0xA1)) + group(block(100, tag=0xA1) + el(0xFB, b"\x00"))),
        cluster(blocks=group(el(0xFB, b"\x00"))),
        cluster(12, unknown=True) + el(TAGS, b"") + cluster(1012),
        cluster(12, unknown=True) + el(CUES, b""),
        cluster(blocks=b"\xa3\x80" + el(0xEC, b"\x80\x00")),
        cluster(blocks=b"\xa3\x80"),
        cluster(0, block() + block(999) + block(1000) + block(1999) + block(2000)),
    ]
    for b in scans:
        for vt in [-1, 1, 2]:
            rows.append(row("S", b, 0, len(b), 0, vt, 1000000))
        if b:
            rows.append(row("S", b, 0, len(b) - 1, 0, -1, 1000000))

    offset_cluster = cluster(123, block(-10, track=0))
    prefixed = bytes(7) + offset_cluster
    rows.append(row("S", prefixed, 7, len(prefixed), 3, 0, 1000000))
    saturated = cluster(2**56 + 1, block())
    rows.append(row("Q", saturated, 0, len(saturated), 0, -1, 1000000))

    head, tail = valid_file()
    valid = webm(head, tail)
    rows.extend(row("I", b) for b in [
        b"", valid, webm(head, tail, True), webm(head, tail, False, b"trailing"),
        webm(head + el(0xEC, bytes(512)), tail),  # negative Cluster shift
        webm(head, cluster(blocks=block(key=False))),
        webm(head, cluster(0, unknown=True) + el(TAGS, b"") + cluster(1200)),
        webm(info(1000000, 0, extra=el(0x4489, bytes(8))) + el(TRACKS, video), tail),
        webm(info(400000000) + el(TRACKS, video), cluster(blocks=block() + block(2) + block(3))),
        webm(el(TRACKS, video) + el(TAGS, b"") + info() + el(TRACKS, nts), tail),
        webm(head + el(CUES, b""), tail),
        webm(head + el(0xEC, b"", True), tail),
        webm(head, tail + el(CUES, b"")),
        webm(head + el(0xEC, bytes(1048577)), tail),
        webm(head, b""), webm(info(), tail), webm(el(TRACKS, video), tail),
        webm(info() + el(TRACKS, b"\x00"), tail), valid[:-1],
        bytes.fromhex("818018538067ff1549a966801654ae6b801f43b67586a38481000180"),
    ])
    rows.append(row("D", webm(head + info(1000000), tail)))
    rows.extend(row("I", valid[:cut]) for cut in range(len(valid)))
    for n in [0, 1, 4, 5, 564, 565]:
        vals = [v for j in range(n) for v in (j * 17, 1, j * 576, j * 3)]
        rows.append(" ".join(map(str, ["C", -200, *vals])))
    rows.append(f"C -1 {-SAFE} 127 0 {SAFE} {SAFE} 255 {SAFE} {-SAFE}")
    for i in range(count):
        b = bytes(rng.randrange(256) for _ in range(rng.randrange(49)))
        at = rng.randrange(len(b) + 2)
        id_width = 9 - b[at].bit_length() if at < len(b) else 9
        size_at = at + id_width
        if id_width > 4 or len(b) < size_at + 8 or b[size_at] != 1 or b[size_at + 1] < 32:
            rows.append(row("H", b, at))
        rows.append(row("T", b, 0, len(b), rng.randrange(4)))
        n = rng.randrange(SAFE + 1)
        width = rng.randrange(9)
        rows.extend((f"Z {n} {width}", f"W {n} {width}"))
        stretch = rng.randint(1, 4000)
        clusters = b"".join(
            cluster(j * stretch, b"".join(block(rng.randint(-32768, 32767),
                rng.randint(1, 2), bool(rng.getrandbits(1))) for _ in range(rng.randint(1, 6))),
                bool(rng.getrandbits(1))) for j in range(rng.randint(1, 5)))
        scale = rng.choice([1, 1000000, 400000000, 2000000001])
        rows.append(row("S", clusters, 0, len(clusters), 0, rng.choice([-1, 1, 2]), scale))
        data = webm(info(scale) + el(TRACKS, video), clusters, bool(rng.getrandbits(1)))
        if i % 3 == 0:
            at = rng.randrange(len(data))
            data = data[:at] + bytes([data[at] ^ (1 << rng.randrange(8))]) + data[at + 1:]
        rows.append(row("I", data))
        rows.append(f"C {rng.randint(-SAFE // 2, SAFE // 2)} " +
                    " ".join(str(rng.randint(-SAFE // 2 + 1, SAFE // 2)) for _ in range(4 * rng.randint(1, 12))))
    return rows


MUTANTS = (
    ("skip-first-cue", "let mut last_cue: i64 = -gap;", "let mut last_cue: i64 = 0;"),
    ("reference-is-key", "let mut key: bool = !referenced;", "let mut key: bool = referenced;"),
    ("track-type-two", "if kind == 1 { return number; }", "if kind == 2 { return number; }"),
    ("cue-relative-position", "id_cue_rel_pos(), rows[i + 3], 4", "id_cue_rel_pos(), rows[i + 2], 4"),
    ("duplicate-info", "if info_slot >= 0 { return fail(13); }", "if info_slot >= 0 { return fail(12); }"),
)


def build(g, run, work, backend, root):
    work.mkdir()
    res = g.compile_pruv("rs", str(root), str(work), backend, ["--manifest", str(root.with_name("pruv.json"))])
    if res["rc"]:
        return None, res["errors"] or res["stderr"]
    extra = []
    impl = ""
    if res["ll"]:
        extra, err = g.build_llvm_objects(res["ll"], "webmindex", str(work))
        if err:
            raise RuntimeError(err)
        impl = "impl Codes for sol::pruv_owned::PruvOwned<i64> { fn codes(&self) -> &[i64] { self.as_slice() } }"
    harness = work / "main.rs"
    harness.write_text((HERE / "harness.rs").read_text()
                       .replace("@SOL@", res["rs"]).replace("@HAND@", str(HERE / "hand/webmindex.rs"))
                       .replace("@OUTIMPL@", impl))
    exe = work / "runner"
    run([g.RUSTC, "-O", "--edition", "2021", harness, "-o", exe, *extra])
    return exe, None


def compare(run, exe, path, fixtures, expected, mutant=False):
    output = run([exe, "cases", path]).splitlines()
    if len(output) != len(expected):
        raise RuntimeError(f"runner returned {len(output)} rows for {len(expected)} fixtures")
    diffs = []
    for i, (case, want, line) in enumerate(zip(fixtures, expected, output), 1):
        hand, pruv = line.split("\t")
        for lane, value, target in [("hand", hand, want), ("Pruv", pruv, want)]:
            if value != target and (not mutant or lane == "Pruv"):
                diffs.append((i, lane, case, target, value))
    return diffs


def main():
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--lair-copy", type=Path, help="directory containing the pinned Lair source file")
    ap.add_argument("--seed", type=int, default=731)
    ap.add_argument("--random", type=int, default=160)
    ap.add_argument("--rounds", type=int, default=3)
    ap.add_argument("--smoke", action="store_true")
    ap.add_argument("--mac-fallback", action="store_true", help="label smoke timings when PC Linux is unavailable")
    args = ap.parse_args()
    if args.random < 0 or args.rounds < 1:
        ap.error("--random must be nonnegative and --rounds positive")
    with tempfile.TemporaryDirectory(prefix="work-", dir=HERE) as directory:
        work = Path(directory)
        g, run = common.configure(work)
        g.RUSTC = os.environ.get("RUSTC") or shutil.which("rustc") or str(Path.home() / ".cargo/bin/rustc")
        g.CLANG = os.environ.get("CLANG") or g.CLANG
        source = args.lair_copy / SOURCE if args.lair_copy else work / SOURCE.name
        if not args.lair_copy:
            source.write_bytes(subprocess.check_output(["git", "-C", LAIR, "show", f"{COMMIT}:{SOURCE}"]))
        copy = work / "judge-lair"
        copy.mkdir()
        fixtures = cases(args.seed, args.random)
        path = work / "cases.txt"
        path.write_text("\n".join(fixtures) + "\n")
        judge = subprocess.run(["node", HERE / "judge.mjs", source, copy, path],
                               capture_output=True, text=True, timeout=120)
        if judge.returncode:
            raise RuntimeError(judge.stderr)
        print(f"Node judge: {len(fixtures)} cases; {judge.stderr.strip()}", flush=True)
        expected = judge.stdout.splitlines()
        assert len(expected) == len(fixtures)
        index_rows = sum(line.startswith(("I ", "D ")) for line in fixtures)
        print(f"{index_rows} index fixtures check plans and each lane's layout", flush=True)
        failed = False
        runners = {}
        for _, backend in common.PAIRS:
            exe, err = build(g, run, work / backend, backend, HERE / "root.pruv")
            if err:
                print(f"rs/{backend}: {err}", file=sys.stderr)
                failed = True
                continue
            runners[backend] = exe
            diffs = compare(run, exe, path, fixtures, expected)
            print(f"rs/{backend}: {len(fixtures)} Pruv, {len(fixtures)} hand; "
                  f"{len(diffs)} unexplained differences", flush=True)
            for i, lane, case, want, got in diffs[:10]:
                print(f"  {i} {lane} {case[:100]} wanted {want[:160]}, got {got[:160]}")
            failed |= bool(diffs)
        if failed:
            return 1
        root = (HERE / "root.pruv").read_text()
        killed = 0
        for name, old, new in MUTANTS:
            assert root.count(old) == 1, name
            mutant_dir = work / "mutants" / name
            mutant_dir.mkdir(parents=True)
            mutant = mutant_dir / "root.pruv"
            mutant.write_text(root.replace(old, new))
            shutil.copyfile(HERE / "pruv.json", mutant_dir / "pruv.json")
            exe, err = build(g, run, work / name, "rust", mutant)
            if err:
                if not isinstance(err, list) or not all(e.get("stage") == "verify" for e in err):
                    raise RuntimeError(f"{name}: unexpected compile failure {err}")
                print(f"{name}: killed by verification ({err[0]['code']})", flush=True)
                killed += 1
            else:
                hits = compare(run, exe, path, fixtures, expected, mutant=True)
                print(f"{name}: {'killed by ' + str(len(hits)) + ' cases' if hits else 'SURVIVED'}", flush=True)
                killed += bool(hits)
        print(f"mutants: {killed}/{len(MUTANTS)} killed", flush=True)
        if args.smoke and killed == len(MUTANTS):
            if sys.platform.startswith("linux"):
                platform = "PC Linux"
            elif sys.platform == "darwin" and args.mac_fallback:
                platform = "Mac fallback"
            else:
                raise RuntimeError("smoke requires PC Linux or explicit --mac-fallback")
            perf = work / "perf.txt"
            perf.write_text("\n".join([
                row("scan", cluster(blocks=block() * 20000), 48),
                row("tracks", track(kind=2) * 512 + track(), 600),
                row("header", bytes.fromhex("1f43b6758100"), 250000),
                *(
                    row(f"cues-{size}", b"", iterations,
                        *(v for j in range(count) for v in (j * 17, 1, j * 576, j * 3)))
                    for size, count, iterations in [("M", 512, 600), ("L", 20000, 48)]
                ),
            ]) + "\n")
            for backend, runner in runners.items():
                print(f"rs/{backend}, smoke, {platform}, median of {args.rounds}", flush=True)
                print(run([runner, "perf", perf, args.rounds]), end="")
        return int(killed != len(MUTANTS))


if __name__ == "__main__":
    sys.exit(main())
