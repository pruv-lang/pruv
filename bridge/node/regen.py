#!/usr/bin/env python3
"""Regenerate (or with --check, verify) bridge/node/gen/*_gen.rs from bench/l0 and local adapters.

Uses the Rust compiler pruvc-rs; set PRUVC_RS to pick
the binary. pruvc proves each source before generating it. If verification fails, the compiler's exit code
is returned and nothing is overwritten: the bridge must not be built.
"""
import subprocess
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent.parent
GEN = Path(__file__).resolve().parent / "gen"
NAMES = ["clip_bytes", "host_within", "version_at_least", "col_letters", "term_plain", "decode_bytes", "zip_total", "encode_png", "split_text", "group_text", "image_shrink", "number_ranges", "clip_sheet", "kind_of", "row_pieces", "sheet_chunks", "text_around", "parse_html", "docx_parts", "tokenize", "doc_labels", "join_ranges", "cut_cell", "sheet_range", "page_ranges", "grouped_number", "under_root", "cap_keep", "evict_stop", "index_terms", "note_pairs", "cell_date", "cell_str", "cell_int", "extract_version", "chunk_page", "image_counts", "text_lines", "luhn", "chat_ref", "toml_string", "strip_user_info", "valid_thread", "clip_chars", "align_offset", "stamp", "one_line", "node_rules"]
# The adapters add typed public entries to legacy single-file programs.
ADAPTERS = {"host_within", "zip_total"}
NAPI = ADAPTERS | {"cell_str", "luhn", "chat_ref", "text_lines", "stamp"}
# Sources with trusted adapters need the adapter crate to verify against.
EXTERN = {"decode_bytes": "decode"}
sys.dont_write_bytecode = True
sys.path.insert(0, str(ROOT / 'bench' / 'l0'))
from run import build_decode_adapter, configure, WORK


def main() -> int:
    check = "--check" in sys.argv[1:]
    stale = []
    g2, _ = configure()
    flags = {"decode": build_decode_adapter()[0]}
    built = {}
    # Compile every source first; gen/ is written only after all of them verified and generated.
    with tempfile.TemporaryDirectory(dir=WORK) as tmp:
        for name in NAMES:
            out = Path(tmp) / f"{name}_gen.rs"
            src = ROOT / "bench" / "l0" / f"{name}.pruv"
            extra = flags[EXTERN[name]] if name in EXTERN else []
            if name == "node_rules":
                src = GEN.parent / src.name
            elif name in ADAPTERS or name == "sheet_chunks":
                combined = Path(tmp) / src.name
                combined.write_bytes(src.read_bytes() + b"\n" + (GEN.parent / src.name).read_bytes())
                src = combined
            if name in NAPI:
                extra = [*extra, "--emit", "napi"]
            r = subprocess.run(g2.COMPILERS['rs'] + [str(src), "-o", str(out)] + extra, cwd=str(ROOT))
            if r.returncode != 0:
                print(f"compile failed for {name}", file=sys.stderr)
                return r.returncode
            built[name] = out.read_bytes()
    for name, new in built.items():
        dest = GEN / f"{name}_gen.rs"
        if check:
            if not dest.exists() or dest.read_bytes() != new:
                stale.append(str(dest))
        else:
            dest.write_bytes(new)
            print(f"wrote {dest}")
    if stale:
        for s in stale:
            print(f"out of date: {s}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
