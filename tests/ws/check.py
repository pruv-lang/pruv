"""Compare pkgs/ws with the tungstenite crate and flate2, and talk to Node's WebSocket client when Node is
available (test harness only)."""
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
COMPILER = Path(sys.argv[1]).resolve()


def main():
    with tempfile.TemporaryDirectory() as tmp:
        work = Path(tmp)
        (work / "src").mkdir()
        for name in ("Cargo.toml", "Cargo.lock", "src/main.rs"):
            shutil.copy(HERE / name, work / name)
        entries = ROOT / "tests" / "runtime" / "b4_ws.pruv"
        subprocess.run([COMPILER, entries, "--manifest", entries.with_suffix(".manifest"),
                        "--emit", "rs", "-o", work / "src" / "sol.rs"], check=True)
        subprocess.run(["cargo", "run", "--locked", "--release", "--manifest-path", work / "Cargo.toml",
                        "--", HERE / "client.js"], check=True)


if __name__ == "__main__":
    main()
