"""pkgs/ws against the same checks and loops in hand Rust (hand.rs): time and peak memory, alternating.

usage: python3 bench/ws/run.py PRUVC WORKDIR [--rounds N]
The deflate of the hand side is bench/flate/hand.rs.
"""
import os
from pathlib import Path
import random
import shutil
import statistics
import struct
import subprocess
import sys
import zlib

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
KEY = bytes.fromhex("37fa213d")

# (name, payload bytes, message bytes, fragment bytes, text, deflate, masked)
DRAIN = [
    ("unmask 64k", 4 << 20, 65536, 65536, False, False, True),
    ("unmask 1k", 4 << 20, 1024, 1024, False, False, True),
    ("parse 16", 1 << 20, 16, 16, False, False, True),
    ("parse text 125", 2 << 20, 125, 125, True, False, True),
    ("parse text 1k", 4 << 20, 1024, 1024, True, False, True),
    ("parse 64k in 4k parts", 4 << 20, 65536, 4096, False, False, True),
    ("parse unmasked 1k", 4 << 20, 1024, 1024, False, False, False),
    ("inflate 64", 1 << 19, 64, 64, True, True, True),
    ("inflate 1k", 2 << 20, 1024, 1024, True, True, True),
    ("inflate 64k", 4 << 20, 65536, 65536, True, True, True),
]
# (name, op, payload bytes, message bytes, text, deflate)
SEND = [
    ("write masked 64", "write", 1 << 20, 64, False, False),
    ("write masked 1k", "write", 4 << 20, 1024, False, False),
    ("write masked 64k", "write", 4 << 20, 65536, False, False),
    ("queue 64", "queue", 1 << 20, 64, False, False),
    ("queue 1k", "queue", 4 << 20, 1024, False, False),
    ("queue 64k", "queue", 4 << 20, 65536, False, False),
    ("queue deflate 1k", "queue", 2 << 20, 1024, True, True),
    ("queue deflate 64k", "queue", 4 << 20, 65536, True, True),
]


def masked_xor(payload):
    key = (KEY * (len(payload) // 4 + 1))[:len(payload)]
    return (int.from_bytes(payload, "little") ^ int.from_bytes(key, "little")).to_bytes(len(payload), "little")


def frame(op, fin, rsv1, payload, masked):
    n, bit = len(payload), 128 if masked else 0
    out = bytes([op | (128 if fin else 0) | (64 if rsv1 else 0)])
    if n < 126:
        out += bytes([bit | n])
    elif n <= 65535:
        out += bytes([bit | 126]) + struct.pack(">H", n)
    else:
        out += bytes([bit | 127]) + struct.pack(">Q", n)
    return out + (KEY + masked_xor(payload) if masked else payload)


def stream(plain, message, part, text, deflate, masked):
    packer = zlib.compressobj(1, zlib.DEFLATED, -15)
    out = bytearray()
    for at in range(0, len(plain), message):
        body = plain[at:at + message]
        if deflate:
            body = (packer.compress(body) + packer.flush(zlib.Z_SYNC_FLUSH))[:-4]
        step = part if not deflate else max(len(body), 1)
        for p in range(0, len(body), step):
            first = p == 0
            out += frame((1 if text else 2) if first else 0, p + step >= len(body), deflate and first,
                         body[p:p + step], masked)
    return bytes(out)


def plain_bytes():
    source = b"".join(p.read_bytes() for p in sorted((ROOT / "pruvc").glob("*.py")))
    text = bytes(b for b in ROOT.joinpath("SPEC.md").read_bytes() + source if b < 128)
    return {True: (text * (1 + (4 << 20) // len(text)))[:4 << 20], False: random.Random(7).randbytes(4 << 20)}


def build(work, compiler):
    subprocess.run([compiler, HERE / "bench.pruv", "--manifest", HERE / "pruv.json", "--emit", "rs",
                    "-o", work / "generated.rs"], check=True)
    for name in ("main.rs", "hand.rs"):
        shutil.copy(HERE / name, work / name)
    # what pkgs/flate exports to pkgs/ws and the hand flate keeps private
    (work / "flate.rs").write_text((ROOT / "bench/flate/hand.rs").read_text() + """
impl Inflate {
    pub fn set_budget(&mut self, budget: usize) { self.budget = budget; }
    pub fn total(&self) -> usize { self.total }
    pub fn between_blocks(&self) -> bool { self.mode == Mode::Block && self.b.n == 0 }
}
""")
    exes = {}
    for label, cfg in (("pruv", []), ("hand", ["--cfg", "hand"])):
        exes[label] = work / f"bench_{label}"
        subprocess.run(["rustc", "--edition", "2021", "-C", "opt-level=3", "-C", "codegen-units=1", "-A", "warnings",
                        *cfg, "-o", exes[label], work / "main.rs"], check=True)
    return exes


def run(exe, path, op, piece, deflate, masked):
    """(nanoseconds per pass, peak resident bytes, result)"""
    child = subprocess.Popen([exe, path, op, str(piece), str(int(deflate)), str(int(masked))],
                             stdout=subprocess.PIPE, text=True)
    text = child.stdout.read()
    _, status, usage = os.wait4(child.pid, 0)
    assert status == 0, (exe, path, op)
    ns, result = text.split()
    return float(ns), usage.ru_maxrss * (1 if sys.platform == "darwin" else 1024), int(result)


def main():
    compiler, work = Path(sys.argv[1]).resolve(), Path(sys.argv[2]).resolve()
    rounds = int(sys.argv[sys.argv.index("--rounds") + 1]) if "--rounds" in sys.argv else 7
    work.mkdir(parents=True, exist_ok=True)
    exes = build(work, compiler)
    plain = plain_bytes()
    cases = []
    for name, size, message, part, text, deflate, masked in DRAIN:
        path = work / (name.replace(" ", "_") + ".in")
        path.write_bytes(stream(plain[text][:size], message, part, text, deflate, masked))
        cases.append((name, path, "drain", message, deflate, masked, size))
    for name, op, size, message, text, deflate in SEND:
        path = work / (name.replace(" ", "_") + ".in")
        path.write_bytes(plain[text][:size])
        cases.append((name, path, op, message, deflate, False, size))
    print(f"{'case':24} {'pruv MB/s':>10} {'hand MB/s':>10} {'time pruv/hand':>15} {'(min..max)':>15} {'peak RSS':>9}")
    for name, path, op, piece, deflate, masked, size in cases:
        got = {label: [] for label in exes}
        for turn in range(rounds):
            order = list(exes) if turn % 2 == 0 else list(exes)[::-1]
            for label in order:
                got[label].append(run(exes[label], path, op, piece, deflate, masked))
        assert got["pruv"][0][2] == got["hand"][0][2], (name, got["pruv"][0][2], got["hand"][0][2])
        if op == "drain":
            assert got["pruv"][0][2] == size, (name, got["pruv"][0][2], size)
        times = {label: [r[0] for r in rows] for label, rows in got.items()}
        ratios = [p / h for p, h in zip(times["pruv"], times["hand"])]
        rss = statistics.median(r[1] for r in got["pruv"]) / statistics.median(r[1] for r in got["hand"])
        speed = {label: size / statistics.median(t) * 1000 for label, t in times.items()}
        print(f"{name:24} {speed['pruv']:10.0f} {speed['hand']:10.0f} "
              f"{statistics.median(times['pruv']) / statistics.median(times['hand']):15.3f} "
              f"{min(ratios):6.3f}..{max(ratios):6.3f} {rss:9.3f}", flush=True)


if __name__ == "__main__":
    main()
