"""Pack this package into one offline source bundle and check that a clean copy builds.

    python3 bundle.py --out DIR                  # DIR/engineimport-VERSION.tar.gz and .sha256
    python3 bundle.py --out DIR --check PRUVC    # also unpack to a temp dir and build core (host + wasm32)
    python3 bundle.py --out DIR --check PRUVC --node   # and both Node-API addons

The bundle holds the git-tracked files of this directory, and those of the shared JSON package under
json/ (the manifests that depend on it are repointed there). FILES.sha256 inside it lists the
SHA-256 of each file; the bundle checksum is the SHA-256 of that list, so it does not depend on the
archive encoding. The .sha256 file records it with the version and the archive's own SHA-256.
"""
import argparse
import gzip
import hashlib
import io
import json
import os
import subprocess
import sys
import tarfile
import tempfile
from pathlib import Path

HERE = Path(__file__).resolve().parent
JSON = HERE.parent / "json"
NAME = json.loads((HERE / "pruv.json").read_text())["name"]
VERSION = json.loads((HERE / "pruv.json").read_text())["version"]
# Text that must not appear in the bundle: repository-internal and developer paths.
# Joined at run time so that this file passes its own check.
FORBIDDEN = [b"/".join(p) for p in ((b"bench", b""), (b"tests", b""), (b"", b"Users", b""),
                                     (b"", b"home", b""))] + [b"C:\\" + b"Users\\"]


def tracked(folder):
    # Only tracked files: build output, caches and local scratch files never enter the bundle.
    out = subprocess.run(["git", "ls-files", "-z", "--", "."], cwd=folder, check=True, capture_output=True).stdout
    return [n for n in out.decode().split("\0") if n and n != "FILES.sha256"]


def repoint(name, data):
    # Here the shared package is beside this one; in the bundle it is inside, one level less up.
    if Path(name).name != "pruv.json":
        return data
    depth = name.count("/")
    return data.replace(b'"' + b"../" * (depth + 1) + b"json/", b'"' + b"../" * depth + b"json/")


def files():
    """Bundle name to bytes, sorted by name."""
    out = {n: repoint(n, (HERE / n).read_bytes()) for n in tracked(HERE)}
    out.update({"json/" + n: (JSON / n).read_bytes() for n in tracked(JSON)})
    return dict(sorted(out.items()))


def listing(contents):
    return "".join(f"{hashlib.sha256(data).hexdigest()}  {n}\n" for n, data in contents.items()).encode()


def forbidden(name, data):
    # Both the path inside the bundle and the file text are checked: a tracked test file is refused too.
    return [f.decode() for f in FORBIDDEN if f in name.encode() or f in data]


def self_test():
    # The words are joined here so that this file itself holds none of them.
    t, n, u = "tests" + "/", "bench" + "/", "/" + "Users/"
    assert forbidden(t + "sample.txt", b"ok") == [t], "a forbidden path"
    assert forbidden("adapter/" + n + "a.md", b"ok") == [n], "a nested forbidden path"
    assert forbidden("a.txt", ("see " + u + "x").encode()) == [u], "forbidden text"
    assert forbidden("src/lib.rs", b"ok") == [], "a clean file"


def pack(out):
    self_test()
    contents = files()
    for n, data in contents.items():
        hit = forbidden(n, data)
        if hit:
            raise SystemExit(f"{n} contains {hit}")
    index = listing(contents)
    prefix = f"{NAME}-{VERSION}"
    raw = io.BytesIO()
    with tarfile.open(fileobj=raw, mode="w", format=tarfile.PAX_FORMAT) as tar:
        def add(name, data, mode):
            info = tarfile.TarInfo(f"{prefix}/{name}")
            info.size, info.mode, info.mtime = len(data), mode, 0
            tar.addfile(info, io.BytesIO(data))
        for n, data in contents.items():
            add(n, data, 0o755 if n.endswith(".py") else 0o644)
        add("FILES.sha256", index, 0o644)
    archive = out / f"{prefix}.tar.gz"
    with open(archive, "wb") as f, gzip.GzipFile(fileobj=f, mode="wb", mtime=0, filename="") as z:
        z.write(raw.getvalue())
    tree = hashlib.sha256(index).hexdigest()
    whole = hashlib.sha256(archive.read_bytes()).hexdigest()
    (out / f"{prefix}.sha256").write_text(
        f"name {NAME}\nversion {VERSION}\nfiles {len(contents) + 1}\ntree-sha256 {tree}\n"
        f"archive-sha256 {whole}  {archive.name}\n")
    print(f"{archive} ({len(contents) + 1} files)\ntree-sha256 {tree}\narchive-sha256 {whole}")
    return archive, tree


def check(archive, tree, pruvc, node):
    with tempfile.TemporaryDirectory(prefix="engineimport_clean_") as tmp:
        with tarfile.open(archive) as tar:
            # The archive was just written by pack(); the filter is used where Python has it (3.12+).
            tar.extractall(tmp, **({"filter": "data"} if hasattr(tarfile, "data_filter") else {}))
        base = Path(tmp) / f"{NAME}-{VERSION}"
        index = (base / "FILES.sha256").read_bytes()
        names = [line.split("  ", 1)[1] for line in index.decode().splitlines()]
        with tarfile.open(archive) as tar:
            members = sorted(m.name for m in tar.getmembers())
        assert members == sorted(f"{NAME}-{VERSION}/{n}" for n in [*names, "FILES.sha256"]), "archive members"
        assert hashlib.sha256(index).hexdigest() == tree, "tree checksum"
        assert listing({n: (base / n).read_bytes() for n in names}) == index, "file checksums"
        # The copy sees no repository: it builds in the temporary directory with only the compiler path.
        # The environment stays whole because the Windows linker is found through it.
        env = {k: v for k, v in os.environ.items() if k not in ("PRUVC", "CARGO_TARGET_DIR")}
        run = [sys.executable, base / "build.py", "--pruvc", Path(pruvc).resolve(), "--out", base / "out"]
        subprocess.run([*run, "core", "--wasm", "--offline"], cwd=base, env=env, check=True)
        if node:
            subprocess.run([*run, "node"], cwd=base, env=env, check=True)
            subprocess.run([*run, "node", "--async"], cwd=base, env=env, check=True)
            probe = ("const m=require(process.argv[1]);const L={window:8388608,line:1048576,turns:200,"
                     "reply:32768,total:2097152,head:65536,items:30,text:200};"
                     "const e=m.effectiveLimits(L);if(e.rejected!=='')throw e;"
                     "if(m.effectiveLimits({...L,window:16777217}).rejected!=='window')throw 1;"
                     "console.log('addon ok',Object.keys(m).sort().join(','))")
            for addon in ("engineimport.node", "engineimport_async.node"):
                subprocess.run(["node", "-e", probe, base / "out" / addon], env=env, check=True)
    print("clean copy builds")


def main():
    cli = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    cli.add_argument("--out", type=Path, required=True)
    cli.add_argument("--check", metavar="PRUVC", help="build a clean unpacked copy with this pruvc")
    cli.add_argument("--node", action="store_true", help="with --check: also build the Node-API addons")
    args = cli.parse_args()
    args.out.mkdir(parents=True, exist_ok=True)
    archive, tree = pack(args.out.resolve())
    if args.check:
        check(archive, tree, args.check, args.node)


if __name__ == "__main__":
    main()
