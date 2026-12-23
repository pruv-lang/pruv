"""Measure incremental .node bytes with the production bridge's release profile."""
import json
import os
from pathlib import Path
import shutil
import subprocess
import tempfile

BRIDGE = Path(__file__).resolve().parents[2]


def measure():
    with tempfile.TemporaryDirectory(prefix="pruv-collate-size-") as tmp:
        base = Path(tmp)
        module = base / "bridge/node"
        shutil.copytree(BRIDGE / "node", module,
                        ignore=shutil.ignore_patterns("target", "*.node", "node_modules"))
        shutil.copytree(BRIDGE.parent / "bench/l0/decode_adapter",
                        base / "bench/l0/decode_adapter", ignore=shutil.ignore_patterns("target"))
        shutil.copytree(BRIDGE / "collate", base / "bridge/collate",
                        ignore=shutil.ignore_patterns("target", "node_modules"))
        env = dict(os.environ, CARGO_TARGET_DIR=str(base / "target"))

        def build():
            subprocess.run(["node", "build.mjs"], cwd=module, env=env, check=True)
            return (module / "pruv_bridge.node").stat().st_size

        before = build()
        with (module / "Cargo.toml").open("a", encoding="utf-8") as manifest:
            manifest.write('\n[dependencies.pruv_collate]\npath = "../collate"\n')
        with (module / "src/lib.rs").open("a", encoding="utf-8") as source:
            for name in ("root", "root_numeric", "root_base", "root_numeric_base"):
                source.write(f"""
#[napi]
pub fn {name}(a: String, b: String) -> i64 {{
    pruv_collate::{name}(&a, &b)
}}
""")
        after = build()
        return {"before": before, "after": after, "delta": after - before}


if __name__ == "__main__":
    sizes = measure()
    print(json.dumps(sizes))
    Path("size.json").write_text(json.dumps(sizes) + "\n", encoding="utf-8")
    if not 0 < sizes["delta"] <= 3_000_000:
        raise SystemExit("Check the linked collator and root data size")
