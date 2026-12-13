"""Verify and emit Rust for every L3 root, using its project and host declarations.

This is a compile-only gate. The individual runners build and link the host
libraries and exercise their ABIs. No rejection counts as a passing piece.
"""
import argparse
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
import subprocess
import tempfile

HERE = Path(__file__).resolve().parent
COMPILER = HERE.parents[1] / "pruvc-rs/target/release/pruvc"

# These runners use the flat shared library instead of manifest resolution.
FLAT = set("""
actnames aitargets budgetvoice chstamps ckptkeep deltool entry isotime limitmerge
phonehead phonemore recordpick regcheck regview restorerec
""".split())

# Explicit allowlist, never inferred from untrusted source paths. Only the
# crate names are consumed by --emit rs. Paths follow the runners' work layout.
HOSTS = {
    "boardtextwrap": ("board_metrics",),
    "hostfact": ("hostfact_host",),
    "htmlhead": ("jsnum",),
    "menutriangle": ("menutriangle_host",),
    "micstreamgate": ("micstreamgate_host",),
    "pairqrpaint": ("qr_host",),
    "rulesblock": ("rulesha",),
    "runrec": ("discovery_host",),
    "workerlimit": ("account_host",),
    "mcp": ("mcp_host", "pruv_str"),
    **{p: ("pruv_str",) for p in
       ("claude", "codex", "grok", "opencode", "qwen", "themefile", "themeread")},
}


def flags(piece):
    if piece.name in FLAT:
        yield from ("--lib", HERE / "lib")
    else:
        for name in ("pruv.json", "root.pruv.json"):
            if (piece / name).is_file():
                yield from ("--manifest", piece / name)
                break
    for crate in HOSTS.get(piece.name, ()):
        yield from ("--rust-extern", f"{crate}={piece / 'work' / f'lib{crate}.rlib'}")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--compiler", type=Path, default=COMPILER)
    parser.add_argument("-j", type=int, default=1)
    args = parser.parse_args()
    roots = sorted(HERE.glob("*/root.pruv"))
    if not roots:
        parser.error("no L3 roots found")

    def check(root):
        with tempfile.TemporaryDirectory() as tmp:
            result = subprocess.run([args.compiler, root, "--emit", "rs", "-o",
                                     Path(tmp) / "out.rs", *flags(root.parent)],
                                    capture_output=True, text=True)
            if result.returncode:
                print(f"{root.parent.name} ({result.returncode})\n{result.stdout}{result.stderr}", flush=True)
            return result.returncode != 0

    with ThreadPoolExecutor(args.j) as pool:
        failures = sum(pool.map(check, roots))
    print(f"{len(roots) - failures}/{len(roots)} passed, {failures} failed")
    return int(bool(failures))


if __name__ == "__main__":
    raise SystemExit(main())
