"""Compare pkgs/vt with the terminal it replaces, @xterm/headless with the serialize and unicode11 addons, on fixed and
random input, every code point's width included (Node is the judge in this harness only)."""
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
COMPILER = Path(sys.argv[1]).resolve()


def main():
    npm = shutil.which("npm")
    if npm is None:
        raise SystemExit("tests/vt: npm is required")
    with tempfile.TemporaryDirectory() as tmp:
        work = Path(tmp)
        (work / "src").mkdir()
        for name in ("Cargo.toml", "Cargo.lock", "src/main.rs", "package.json", "package-lock.json"):
            shutil.copy(HERE / name, work / name)
        entries = ROOT / "tests" / "runtime" / "b9_vt.pruv"
        subprocess.run([COMPILER, entries, "--manifest", entries.with_suffix(".manifest"),
                        "--emit", "rs", "-o", work / "src" / "sol.rs"], check=True)
        subprocess.run(["cargo", "build", "--locked", "--release", "--manifest-path", work / "Cargo.toml",
                        "--target-dir", work / "target"], check=True)
        subprocess.run([npm, "ci", "--ignore-scripts", "--no-audit", "--no-fund"], cwd=work, check=True)
        binary = work / "target" / "release" / ("vt-diff.exe" if sys.platform == "win32" else "vt-diff")
        subprocess.run(["node", HERE / "judge.js", binary, work / "node_modules"], check=True)


if __name__ == "__main__":
    main()
