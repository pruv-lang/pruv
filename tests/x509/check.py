"""Compile pkgs/x509 on both back ends and compare its verdicts with x509-limbo and webpki (host.rs).

The x509-limbo test vectors (C2SP/x509-limbo, Apache-2.0) are downloaded at a pinned
commit, or read from X509_LIMBO when it names a local copy. Every difference from
limbo's expected result has to be explained in expected.txt, and every input accepted
here and refused by webpki stops the run.
"""
import base64
import datetime
import fnmatch
import hashlib
import http.client
import ipaddress
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import time
import urllib.request

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
COMPILER = Path(sys.argv[1]).resolve()
CLANG = shutil.which("clang") or "/usr/bin/clang"
COMMIT = "815c1fbd1e84768bfb7d4b830f358a3e234a0901"
URL = f"https://raw.githubusercontent.com/C2SP/x509-limbo/{COMMIT}/limbo.json"
SHA256 = "5251fb2c621b3d3e46fb2ed618ee4a93097751479eb2d234306d487d99fac540"
# the time used for a case that gives none, so that a run does not depend on the day
NO_TIME = "2025-01-01T00:00:00+00:00"
MUTATIONS = os.environ.get("X509_MUTATIONS", "40000")

MANIFEST = """[package]
name = "x509_probe"
version = "0.1.0"
edition = "2021"
[[bin]]
name = "x509_probe"
path = "main.rs"
[dependencies]
pruv_x509 = {{ path = "{adapter}" }}
rcgen = {{ version = "=0.14.8", default-features = false, features = ["crypto", "pem", "ring"] }}
ring = "=0.17.14"
rustls-pki-types = {{ version = "=1.16.0", features = ["alloc"] }}
rustls-webpki = {{ version = "=0.103.17", default-features = false, features = ["alloc", "ring", "std"] }}
[workspace]
"""


def limbo():
    local = os.environ.get("X509_LIMBO")
    if local:
        data = Path(local).read_bytes()
    else:
        for attempt in range(1, 5):
            try:
                with urllib.request.urlopen(URL, timeout=120) as reply:
                    data = reply.read()
                break
            except (OSError, http.client.HTTPException):
                if attempt == 4:
                    raise
                print(f"limbo.json: download failed, attempt {attempt} of 4", flush=True)
                time.sleep(5 * attempt)
    assert hashlib.sha256(data).hexdigest() == SHA256, "not the pinned limbo.json"
    return json.loads(data)["testcases"]


def der(pem):
    lines = [line.strip() for line in pem.splitlines()]
    body = "".join(line for line in lines if line and not line.startswith("-----"))
    return base64.b64decode(body).hex()


def write_cases(testcases, path):
    """The server cases with a name, one line per field. Returns the expectations and the skipped."""
    expected, skipped = {}, {}
    with open(path, "w", encoding="ascii", newline="\n") as out:
        for case in testcases:
            name = case.get("expected_peer_name")
            if case["validation_kind"] != "SERVER" or not name:
                skipped[case["id"]] = "client case" if case["validation_kind"] != "SERVER" else "no name"
                continue
            when = datetime.datetime.fromisoformat((case.get("validation_time") or NO_TIME).replace("Z", "+00:00"))
            if name["kind"] == "IP":
                kind, value = "ip", ipaddress.ip_address(name["value"]).packed
            else:
                kind, value = "dns", name["value"].encode("utf-8")
            out.write(f"case {case['id']} {int(when.timestamp())} {kind} {value.hex()}\n")
            out.write(f"e {der(case['peer_certificate'])}\n")
            for pem in case["untrusted_intermediates"]:
                out.write(f"i {der(pem)}\n")
            for pem in case["trusted_certs"]:
                out.write(f"a {der(pem)}\n")
            out.write("end\n")
            expected[case["id"]] = case["expected_result"]
    return expected, skipped


def explanations():
    """expected.txt: lines `pattern verdict webpki reason`, the first match wins."""
    rows = []
    for line in (HERE / "expected.txt").read_text(encoding="utf-8").splitlines():
        if line and not line.startswith("#"):
            pattern, ours, theirs, reason = line.split(None, 3)
            rows.append((pattern, ours, theirs, reason))
    return rows


def compare(expected, results):
    """Every verdict that differs from limbo, or from webpki, needs a row of expected.txt."""
    rows = explanations()
    used = [0] * len(rows)
    unexplained, accepted_wrongly = [], []
    agree = 0
    for line in results.read_text(encoding="utf-8").splitlines():
        ident, ours, theirs = line.split("\t")
        accept = ours == "Ok"
        differs_limbo = accept != (expected[ident] == "SUCCESS")
        differs_webpki = accept != (theirs == "Ok")
        if accept and theirs != "Ok":
            accepted_wrongly.append(f"{ident}: webpki says {theirs}")
        if not differs_limbo and not differs_webpki:
            agree += 1
            continue
        for i, (pattern, row_ours, row_theirs, _) in enumerate(rows):
            if fnmatch.fnmatchcase(ident, pattern) and row_ours == ours and row_theirs in ("*", theirs):
                used[i] += 1
                break
        else:
            unexplained.append(f"{ident}: here {ours}, webpki {theirs}, limbo {expected[ident]}")
    total = agree + sum(used) + len(unexplained)
    print(f"  limbo: {total} cases, {agree} agree with limbo and webpki, {sum(used)} listed differences")
    for count, (pattern, ours, theirs, reason) in zip(used, rows):
        print(f"    {count:5d}  {pattern}  here {ours}, webpki {theirs}: {reason}")
    stale = [rows[i][0] for i, count in enumerate(used) if count == 0]
    for text in (accepted_wrongly + unexplained)[:int(os.environ.get('X509_SHOW', '40'))]:
        print("    " + text)
    assert not accepted_wrongly, f"{len(accepted_wrongly)} cases accepted here and refused by webpki"
    assert not unexplained, f"{len(unexplained)} unexplained differences"
    assert not stale, f"rows of expected.txt that match nothing: {stale}"


def pruvc(*args):
    subprocess.run([COMPILER, ROOT / "pkgs/x509/x509.pruv", "--rust-extern", "pruv_x509=adapter", *args], check=True)


def run(work, backend, cases, expected):
    project = work / backend
    project.mkdir()
    shutil.copy(HERE / "host.rs", project / "main.rs")
    shutil.copy(HERE / "Cargo.lock", project / "Cargo.lock")
    adapter = (ROOT / "pkgs/x509/adapter").as_posix()
    (project / "Cargo.toml").write_text(MANIFEST.format(adapter=adapter), encoding="utf-8")
    if backend == "rust":
        pruvc("--emit", "rs", "-o", project / "x509.rs")
    else:
        pruvc("--backend", "llvm", "--emit", "ll", "-o", project / "x509.ll", "--rust-bindings", project / "x509.rs")
        objects = [project / "x509.o", project / "runtime.o"]
        subprocess.run([CLANG, "-O2", "-Wno-override-module", "-c", project / "x509.ll", "-o", objects[0]],
                       check=True)
        # On Windows the C object has to use the C runtime that rustc links (tests/digest/check.py).
        crt = []
        if os.name == "nt":
            static = "+crt-static" in os.environ.get("RUSTFLAGS", "")
            crt = ["-fms-runtime-lib=" + ("static" if static else "dll"), "-D_CRT_SECURE_NO_WARNINGS"]
        subprocess.run([CLANG, "-std=c11", "-O2", *crt, "-DPRUV_RUST_ALLOCATOR", "-c", ROOT / "pruvc/runtime.c",
                        "-o", objects[1]], check=True)
        links = "".join(f'    println!("cargo:rustc-link-arg={o.as_posix()}");\n' for o in objects)
        (project / "build.rs").write_text(f"fn main() {{\n{links}}}\n", encoding="utf-8")
    target = work / "target"
    subprocess.run(["cargo", "build", "--locked", "--release", "--target-dir", target], cwd=project, check=True)
    exe = target / "release" / ("x509_probe.exe" if os.name == "nt" else "x509_probe")
    print(f"{backend}:", flush=True)
    results = project / "results.tsv"
    subprocess.run([exe, cases, results, MUTATIONS, HERE / "fixtures.txt"], cwd=project, check=True, timeout=1800)
    compare(expected, results)
    return results.read_text(encoding="utf-8")


with tempfile.TemporaryDirectory() as directory:
    work = Path(directory).resolve()
    cases = work / "cases.txt"
    expected, skipped = write_cases(limbo(), cases)
    print(f"x509-limbo {COMMIT[:12]}: {len(expected)} cases, {len(skipped)} skipped "
          f"({sum(r == 'client case' for r in skipped.values())} client, "
          f"{sum(r == 'no name' for r in skipped.values())} without a name)")
    rust, llvm = (run(work, name, cases, expected) for name in ("rust", "llvm"))
    assert rust == llvm, "the back ends give different verdicts"
