# htmlhead (LMAP-AF): html / svg heads

Port of two Lair files at commit `657ef63e` (read only, pinned by SHA-256 in `run.py`):

- `src/backend/canvas-scrollbar.ts`: `canvasStyleFor`, `canvasStyleOffset`, `CANVAS_STYLE_SCAN`.
  `CANVAS_SCROLLBAR_STYLE` is fixed input bytes. The port returns a bool ("insert the style") and the offset.
- `src/backend/svg-image.ts`: the whole file (`svgCandidateHead`, `svgImage`, `SVG_LIMIT`, `DEFAULT_BOX`, `MAX_RATIO`).

## Pieces

| file | what |
|---|---|
| `root.pruv` | the Pruv port (verified; 26 fns) |
| `hand/htmlhead.rs` | hand Rust with the same fns, order and loops (structure diff vs `root.pruv`: 0) |
| `jsnum/lib.rs` | trusted crate `jsnum::number`: JS `Number(text)` (StringToNumber) on bytes. Library row LMAPAF-G1 |
| `judge.mjs` | Node judge: runs the Lair copy and the KD-1 spec copy on every case |
| `harness.rs` | runner: `cases <file>` prints `hand|pruv` per case; `perf <rounds> <n>` |
| `run.py` | generates cases, copies Lair, builds both back ends, compares, mutants, perf |

Entries (same on hand and Pruv): `canvas_style_scan`, `canvas_style_for(str) -> bool`,
`canvas_style_offset([u8], bool) -> Option<i64>`, `svg_limit`, `svg_candidate_head([u8]) -> bool`,
`svg_image_flag / svg_image_width / svg_image_height([u8])`. `svgImage` returns `{width, height} | null` with f64.
An `Option` with f64 at an rs/llvm entry is LG-26, so `svg_image` is private and the entries are a flag plus one
f64 per field. They are the same on both back ends.

## Port choices

- latin1 + `toLowerCase` vs ASCII literals is exact on bytes: no KD. Bytes ≥ 0x80 never equal an ASCII literal byte.
  `canvasStyleFor` reads the type's UTF-8 bytes. No non-ASCII char lowercases into one of `text/html`'s letters
  (`İ` -> `i̇`, Kelvin sign -> `k`, neither in the literal), so the ASCII fold is exact there too.
- The closures `match` / `skip` / `tagEnd` become private fns `match_at` / `skip` / `tag_end`. `number | null` becomes
  `Option<i64>`.
- The fatal UTF-8 `TextDecoder` becomes `utf8_valid`. The decoder's dropped BOM is an explicit byte check.
  `/<!entity/i` becomes an ASCII case-free search (`has_entity`).
- `Number(text)` goes through the trusted extern `number` = `::jsnum::number` (`--rust-extern jsnum=` to pruvc).
  The judge found no JS vs jsnum difference, so there are no Number KD rows.
- KD-1: `trim()` and `split(/[\s,]+/)` read Unicode spaces (U+00A0, U+FEFF, U+2028, ...). The port reads ASCII
  spaces. The spec copy `spec_svg.ts` applies these two exact edits. A case where TS ≠ spec and the port = spec
  counts as KD-1.

## Run

```
python3 bench/l3/htmlhead/run.py --only cases      # judge + both back ends (rs/rust, rs/llvm)
python3 bench/l3/htmlhead/run.py --only mutants    # 12 string mutants of root.pruv on rs/rust
python3 bench/l3/htmlhead/run.py --only perf --rounds 31
python3 bench/l3/htmlhead/run.py --only hand       # hand Rust vs judge, no compiler
```

Needs `pruvc-rs/target/release/pruvc` (or `PRUVC_RS`), Node ≥ 23 (imports .ts) and the Lair repo at
`/Users/spica4345/Projects/lair`. Use `--lair-copy DIR` where the repo is absent.

## Results (2026-12-04, Mac)

- Cases: 13520 (seed 1) on rs/rust and rs/llvm. 0 unexplained differences. 23 KD-1 (hand and Pruv alike).
  Seed 7 with 10000 random: 43651 cases, 0 unexplained, 63 KD-1.
- Mutants: 12/12 killed. The verifier rejects 4 (`lower_z`, `cut_complete`, `space_ff`, `doctype_from`) and the
  cases catch 8.
- Perf (median of 31 rounds, Mac load avg ≈ 21, so noisy). Ratio is Pruv / hand. 0 allocations on both.

| cell | rs/rust | rs/llvm |
|---|---|---|
| svg M (16 KB) | 1.00 | 0.95 |
| svg L (1 MB) | 1.19 | 1.32 |
| offset (64 × 1024-byte head) | 0.71–0.77 | 0.76–0.77 |
