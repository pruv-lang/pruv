"""Compile harness.pruv over pkgs/json, run host.rs on a corpus and fuzz inputs, and compare with Node's JSON."""
import json
import os
from pathlib import Path
import random
import shutil
import struct
import subprocess
import sys
import tempfile

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
COMPILER = Path(sys.argv[1]).resolve()
NODE = shutil.which("node")

MANIFEST = f"""[package]
name = "json_probe"
version = "0.1.0"
edition = "2021"
[[bin]]
name = "json_probe"
path = "main.rs"
[dependencies]
pruv-str-adapter = {{ path = "{(ROOT / 'pkgs/json/adapter').as_posix()}" }}
pruv_text = {{ path = "{(ROOT / 'bridge/text').as_posix()}" }}
[profile.release]
overflow-checks = false
[workspace]
"""

FIXED = [
    "null", "true", "false", "0", "-0", "-0.0", "1.0", "1E5", "1e+2", "1e400", "-1e400", "1e-400", "5e-324",
    "1.7976931348623157e308", "1e21", "1e-7", "123456789012345678901234567890", '""', '"a"', '"\\u0041"',
    '"\\ud800"', '"\\udfff x"', '"\\ud83d\\ude00"', '"\u2028\u2029\x7f"', "[]", "{}", "[1,2,3]",
    ' \t\r\n[ 1 , { "a" : [ ] } ] \n', '{"a":1,"a":2}', '{"b":1,"2":2,"1":3,"b":4}', '{"__proto__":1,"constructor":2}',
    "", " ", "[", "]", "{", "}", "[1,]", '{"a":1,}', "[,1]", "[1 2]", "{a:1}", "{'a':1}", '{"a" 1}', '{"a":}', "01",
    "1.", ".1", "+1", "-", "1e", "1e+", "NaN", "Infinity", "nul", "nulll", "truex", '"', '"\\', '"\\x"', '"\\u12"',
    '"\\u12g4"', '"a\nb"', '"a\tb"', "1 2", "{} x", "\ufeff1", "\u00a01", "[\x0c1]", "// c\n1", "[1]]",
]


def scalar(rng):
    kind = rng.randrange(8)
    if kind == 0:
        return rng.choice([None, True, False])
    if kind == 1:
        return rng.randrange(-10**rng.randrange(1, 18), 10**rng.randrange(1, 18))
    if kind == 2:
        x = struct.unpack("<d", rng.randbytes(8))[0]
        return x if x - x == 0 else 0.5
    if kind == 3:
        return rng.randrange(-10**9, 10**9) / 10 ** rng.randrange(0, 9)
    return string(rng)


def string(rng):
    alphabet = ['a', 'b', ' ', '"', '\\', '/', '\x00', '\x08', '\x0b', '\x1f', '\n', '\r', '\t', '\x0c', '\x7f', 'é',
                '€', '\u2028', '\ud7ff', '\ue000', '\uffff', '\U0001f600', '\U0010ffff', '\ud800', '\udbff', '\udc00',
                '\udfff', '1', 'key']
    size = rng.choice([0, 1, 2, 3, 5, 8, 40, 200])
    return "".join(rng.choice(alphabet) for _ in range(size))


def value(rng, depth):
    if depth > 4 or rng.random() < 0.5:
        return scalar(rng)
    if rng.random() < 0.5:
        return [value(rng, depth + 1) for _ in range(rng.randrange(5))]
    keys = ['a', 'b', 'key', '1', '20', ''] if rng.random() < 0.5 else [string(rng) for _ in range(4)]
    return {rng.choice(keys): value(rng, depth + 1) for _ in range(rng.randrange(5))}


def encode(rng, item):
    """One of the texts a writer could give `item`, as bytes; lone surrogates become escapes."""
    style = rng.randrange(4)
    ascii_only = style == 1
    spaced = style == 2
    text = json.dumps(item, ensure_ascii=ascii_only, separators=(" , ", " : ") if spaced else (",", ":"),
                      indent="\t" if style == 3 and rng.random() < 0.5 else None)
    return "".join(f"\\u{ord(c):04x}" if 0xD800 <= ord(c) <= 0xDFFF else c for c in text).encode("utf-8")


def mutate(rng, data):
    pieces = [b'"', b'\\', b'[', b']', b'{', b'}', b',', b':', b'0', b'1', b'-', b'.', b'e', b'+', b' ', b'u', b'd800',
              b'\x00', b'\x1f', b'\x80', b'\xc3', b'\xed\xa0\x80', b'\xf4\x90\x80\x80', b'\xff', b'null', b'\\u']
    for _ in range(rng.randrange(1, 4)):
        at = rng.randrange(len(data) + 1)
        action = rng.randrange(4)
        if action == 0:
            data = data[:at] + rng.choice(pieces) + data[at:]
        elif action == 1:
            data = data[:at] + data[at + rng.randrange(1, 4):]
        elif action == 2:
            data = data[:at] + rng.choice(pieces) + data[at + 1:]
        else:
            data = data[:at]
    return data


def corpus():
    rng = random.Random(1)
    cases = [text.encode("utf-8") for text in FIXED]
    valid = [encode(rng, value(rng, 0)) for _ in range(6000)]
    cases += valid
    cases += [mutate(rng, rng.choice(valid + cases[:len(FIXED)])) for _ in range(12000)]
    # Record counts around the reserve rule, and nesting around the counted parser's 128.
    for depth in (127, 128, 129, 1000):
        cases.append(b"[" * depth + b"]" * depth)
    for size in (65535, 65536, 200000):
        cases.append(b"[" + b"1," * (size // 2) + b"1]")
    return cases


def numbers():
    rng = random.Random(2)
    values = [0.0, -0.0, 1.0, -1.5, 1e21, 1e-7, 123456789e12, 5e-324, 1.7976931348623157e308, float("inf"),
              float("-inf"), float("nan")]
    values += [float(f"{sign}1e{e}") for sign in ("", "-") for e in range(-324, 309)]
    values += [struct.unpack("<d", rng.randbytes(8))[0] for _ in range(20000)]
    values += [float(rng.randrange(-10**18, 10**18)) for _ in range(2000)]
    return [struct.pack("<d", x) for x in values]


def write_cases(path, cases):
    path.write_bytes(b"".join(struct.pack("<I", len(case)) + case for case in cases))


with tempfile.TemporaryDirectory() as directory:
    work = Path(directory).resolve()
    project = work / "probe"
    project.mkdir()
    shutil.copy(HERE / "host.rs", project / "main.rs")
    shutil.copy(HERE / "Cargo.lock", project / "Cargo.lock")
    shutil.copy(ROOT / "bench/l3/json/hand/hand_json.rs", project / "hand.rs")
    (project / "Cargo.toml").write_text(MANIFEST, encoding="utf-8")
    subprocess.run([COMPILER, HERE / "harness.pruv", "--manifest", HERE / "pruv.json", "--rust-extern",
                    "pruv_str=adapter", "--rust-extern", "pruv_text=adapter", "--emit", "rs", "-o",
                    project / "sol.rs"], check=True)
    target = work / "target"
    subprocess.run(["cargo", "build", "--locked", "--release", "--target-dir", target], cwd=project, check=True)
    exe = target / "release" / ("json_probe.exe" if os.name == "nt" else "json_probe")
    files = [work / name for name in ("cases", "results", "numbers", "number-results")]
    write_cases(files[0], corpus())
    write_cases(files[2], numbers())
    subprocess.run([exe, *files], check=True, timeout=900)
    subprocess.run([NODE, HERE / "compare.mjs", *files], check=True, timeout=600)
