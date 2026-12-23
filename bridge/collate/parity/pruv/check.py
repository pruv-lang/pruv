"""Prove both Pruv targets and check their public entries against the bridge."""
import argparse
import json
import os
from pathlib import Path
import random
import shutil
import subprocess
import sys
import tempfile

sys.dont_write_bytecode = True
HERE = Path(__file__).resolve().parent
BRIDGE = HERE.parents[1]
ROOT = BRIDGE.parents[1]
sys.path.insert(0, str(ROOT / "tests"))
import llvm_lto


def names(count, mixed):
    rng = random.Random(404)
    rows = []
    for i in range(count):
        stem = rng.choice(["src/File", "lib/test_", "docs/page-", ".config/v", "test/Case"])
        if mixed and i % 10 < 3:
            stem += rng.choice(["파일", "문서", "漢字", "東京", "résumé", "café"])
        rows.append(f"{stem}{rng.randrange(5000):0{rng.randrange(1, 6)}d}.{rng.choice(['ts', 'rs', 'md'])}")
    rng.shuffle(rows)
    return rows


def fixed():
    values = ["\ud7ff", "\ue000", "\uffff", "\U00010000", "\U0010ffff", "a\ue000", "a\U00010000", "", "\0", " ", "\u00a0", "\u3000", "\u200b", "\ufeff", "\u00ad", "\ufe0f",
              "a", "A", "ß", "ss", "SS", "ﬁ", "fi", "Ａ", "ǅ", "resume", "résumé",
              "cote", "coté", "côte", "côté", "Å", "A\u030a", "Å", ".git", "_x", "-x", "~x",
              "file1", "file2", "file10", "file01", "file001", "1.5", "1.10", "9"*300, "1"+"0"*299,
              "٢", "२", "２", "2", "²", "2️⃣", "v1.2.10", "v1.10.2", "가", "가", "金", "金",
              "あ", "ア", "α", "א", "ع", "я", "👍", "👍🏽", "👩‍💻", "🇰🇷", "❤︎", "❤️",
              "x"*65536+"2", "x"*65536+"10"]
    return values + [prefix + s for prefix in "aA0_가漢é😀" for s in values[:-2]]


def build(compiler, work, bench=False):
    rustc = os.getenv("RUSTC", "rustc")
    target = BRIDGE / "target"
    # Newer Cargo may keep dependencies (rlibs and proc-macro libraries) outside target/release/deps,
    # so take their folders from Cargo itself.
    built = subprocess.run(["cargo", "build", "--locked", "--release", "--lib", "--message-format=json",
                            "--manifest-path", BRIDGE / "Cargo.toml", "--target-dir", target],
                           check=True, stdout=subprocess.PIPE, text=True).stdout
    folders = {str(Path(f).parent) for line in built.splitlines() if line.startswith("{")
               for f in json.loads(line).get("filenames") or []}
    search = [arg for folder in sorted(folders) for arg in ("-L", f"dependency={folder}")]
    release = target / "release"
    external = f"pruv_collate={release / 'libpruv_collate.rlib'}"
    runners = {}
    for backend in (["hand", "rust", "llvm"] if bench else ["rust", "llvm"]):
        out = work / backend
        out.mkdir()
        binding = out / "implementation.rs"
        link = []
        if backend == "hand":
            link = ["--cfg", "hand"]
        else:
            artifact = binding if backend == "rust" else out / "gen.ll"
            flags = ["--rust-bindings", binding] if backend == "llvm" else []
            subprocess.run([compiler, HERE / "root.pruv", "--manifest", HERE / "pruv.json",
                            "--backend", backend, "--rust-extern", external, "-o", artifact, *flags],
                           check=True)
            if backend == "llvm":
                link = llvm_lto.bench_link_args(os.getenv("CLANG", "clang"), artifact,
                                                ROOT / "pruvc/runtime.c", rustc=rustc)
        source = HERE.parent / "bench.rs" if bench else HERE / "harness.rs"
        shutil.copyfile(source, out / "main.rs")
        exe = out / ("runner.exe" if os.name == "nt" else "runner")
        subprocess.run([rustc, "--edition=2021", "-O", out / "main.rs", "--extern", external,
                        *search, "-o", exe, *link], check=True)
        runners[backend] = exe
    return runners


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("compiler")
    args = parser.parse_args()
    with tempfile.TemporaryDirectory(dir=HERE) as tmp:
        work = Path(tmp)
        cases = fixed()
        payload = "\n".join(cases + names(20000, True)).encode()
        # JS relational string order uses UTF-16 code units. Generate signs for
        # every fixed pair and both directions of adjacent generated pairs.
        oracle = """
            const words = require('node:fs').readFileSync(0, 'utf8').split('\\n');
            const n = Number(process.argv[1]);
            const signs = Buffer.alloc(n*n + 2*(words.length-n-1));
            let k = 0;
            function emit(a,b) { signs[k++] = a < b ? 0 : a > b ? 2 : 1; }
            for (let i=0; i<n; ++i) for (let j=0; j<n; ++j) emit(words[i], words[j]);
            const rest = words.slice(n);
            for (let i=1; i<rest.length; ++i) {
                emit(rest[i-1], rest[i]);
                emit(rest[i], rest[i-1]);
            }
            process.stdout.write(signs);
        """
        signs = work / "unit-signs"
        signs.write_bytes(subprocess.check_output(["node", "-e", oracle, str(len(cases))], input=payload))
        for backend, exe in build(args.compiler, work).items():
            subprocess.run([exe, str(len(cases)), signs], input=payload, check=True)
            print(f"{backend}: compare and stable sort passed for all four modes and UTF-16 comparison")


if __name__ == "__main__":
    main()
