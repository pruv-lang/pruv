"""Compare serial and parallel compiler products, traces and proof logs."""
import argparse
import concurrent.futures
import json
import os
from pathlib import Path
import shutil
import subprocess
import tempfile

from check_module_cache import APP, Comp, mc, util, write
from store_format import records

ROOT = Path(__file__).resolve().parents[2]


def compare(path, binaries):
    def invoke(n, backend, cache=None):
        trace = backend in ("trace", "infer")
        output = work / ("out." + backend)
        report = work / "trust.json"
        for item in (output, report):
            item.unlink(missing_ok=True)
        if trace:
            args = [binaries / "pruv-trace-dump", path]
            if backend == "infer":
                args.append("--infer")
        else:
            args = [binaries / "pruvc", path, "--trust-report", report, "-o", output,
                    "--backend", "rust" if backend == "rs" else "llvm", "--emit", backend]
        args.extend(["--jobs", str(n)])
        if cache:
            args.extend(["--proof-cache", cache])
        proc = subprocess.run(args, capture_output=True)
        assert proc.returncode in (0, 1), (path, backend, proc.returncode, proc.stderr[:300])
        if trace:
            assert "obligations" in json.loads(proc.stdout)
        elif proc.returncode == 0:
            assert output.exists() and report.exists(), (path, backend)
        keys = [set(records(cache, kind)) for kind in ("q", "fn")] if cache else []
        return (proc.returncode, proc.stdout, proc.stderr,
                output.read_bytes() if output.exists() else None,
                json.loads(report.read_bytes()) if report.exists() else None, keys)

    with tempfile.TemporaryDirectory() as tmp:
        work = Path(tmp)
        for backend in ("rs", "ll", "trace", "infer"):
            assert invoke(1, backend) == invoke(8, backend), (path, backend, "uncached")
            seed = work / (backend + "-seed")
            seed.mkdir()
            invoke(1, backend, seed)
            left, right = [shutil.copytree(seed, work / (backend + suffix)) for suffix in ("1", "8")]
            assert invoke(1, backend, left) == invoke(8, backend, right), (path, backend, "warm")


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--rs-dir", type=Path, default=ROOT / "pruvc-rs/target/release")
    parser.add_argument("--jobs", type=int, default=2)
    parser.add_argument("paths", type=Path, nargs="*")
    args = parser.parse_args()
    paths = args.paths or sorted(ROOT.glob("examples/*.pruv")) + sorted(ROOT.glob("bench/l3/*/*.pruv"))
    with tempfile.TemporaryDirectory() as tmp:
        check_flags(args, paths[0], Path(tmp))
        check_modules(args.rs_dir, Path(tmp))
    with concurrent.futures.ThreadPoolExecutor(args.jobs) as pool:
        for i, _ in enumerate(pool.map(lambda p: compare(p, args.rs_dir), paths), 1):
            if i % 50 == 0:
                print(i, flush=True)
    print("jobs comparison passed for", len(paths), "files")


def check_modules(binaries, tmp):
    source = tmp / "project"
    write(source, {"app.pruv": APP, "util.pruv": util()})
    expected = None
    for n in (1, 2, 4, 8):
        cache = tmp / str(n)
        compiler = Comp("rs", [str(binaries / "pruvc"), "--jobs", str(n)], tmp)
        def compile_once(modules):
            rc, text, output, report = compiler.run(
                source, "app.pruv", cache=False,
                extra=["--proof-cache", str(cache), "--module-cache", str(cache / modules)])
            assert rc == 0, text
            return output, report
        cold, warm, functions = compile_once("modules"), compile_once("modules"), compile_once("fresh")
        assert mc(cold[1]) == (0, 2, 2) and mc(warm[1]) == (2, 0, 0)
        assert functions[1]["function_cache"]["hits"] == 2
        result = cold, warm, functions, set(records(cache)), set(records(cache, "fn"))
        if expected is None:
            expected = result
        assert result == expected, n


def check_flags(args, path, tmp):
    for exe in ("pruvc", "pruv-trace-dump"):
        cmd = [args.rs_dir / exe, path]
        if exe == "pruvc":
            cmd.extend(["--emit", "rs", "-o", tmp / "flag.rs"])
        env = dict(os.environ, PRUV_JOBS="bad")
        for flags in ([], ["--jobs", "0"], ["--jobs=-1"], ["--jobs", "bad"]):
            assert subprocess.run(cmd + flags, env=env, capture_output=True).returncode == 2
        assert subprocess.run(cmd + ["--jobs=1"], env=env, capture_output=True).returncode in (0, 1)


if __name__ == "__main__":
    main()
