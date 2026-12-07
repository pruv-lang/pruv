# Theme package benchmark (LMAP-SJ)

The oracle is Lair **6e0d8b40**, read from the Lair checkout (`git -C $LAIR_REPO show 6e0d8b40:<path>`, default `~/Projects/lair`) or from `--lair-copy DIR` (DIR/src/... as at that commit). The benchmark compares the metadata reader and header generator for Lair theme ZIPs, path roles, chained CRC-32, manifest row and version checks, and license notice path construction.

## Run

From this directory, with Python 3, Node 22.13+ (for type stripping), rustc, pruvc, and clang on PATH:

```sh
python3 run.py --only cases
python3 run.py --only mutants
python3 run.py --only perf --rounds 51
```

A run with no `--only` executes all three modes. Cases default to seed 90 and 3,000 randomized rows in addition to the boundary and refusal table. `--seed`, `--random`, `--lair-copy`, and `--backend` select inputs or implementations. `PRUVC_RS`, `RUSTC`, and `CLANG` select tool paths. Set `PRUV_LTO_CLANG` for a specific clang that matches rustc's LLVM major. Build products are temporary and stay in this directory. The repo's `llvm_lto.bench_link_args` helper selects the LLVM link path.

`judge.mjs` verifies pinned SHA-256 digests and extracts exact TS source lines for a standalone oracle module. `harness.rs` owns the Rust-side packet codec and reconstructs the same logical result from each backend. Perf yields JSON lines with a median, allocation calls per round (including reallocations), and process peak RSS where available. Input and binding conversion run before the timed loop. RSS includes process setup. Read/build use 1, 11, and 175 entries, CRC uses 0, 64 KiB, and 1 MiB buffers, and the role table and manifest rows cover the small cells.

## Structure

| Piece | Hand Rust | Pruv |
|---|---|---|
| Path role | `package_role`, borrowed text, printable-ASCII and component walks, `Option<Role>` | Same role enum, borrowed byte spans, explicit ASCII and extension tests |
| CRC-32 | `crc32`, constant 256-slot table, `u32` chaining | `crc32`, 256-slot table, masked word operations with a `u32` boundary |
| ZIP read | `read_zip`, checked little-endian reads, UTF-8 and extras, local name set, `zip_ranges` sorted by start, owned entries | `zip_failure`, `zip_entries`, and `zip_ranges` share a checked central-directory walk. `zip_ranges` returns ranges sorted by start, including skipped directories |
| ZIP build | `build_zip`, validate first, allocate each local header and one tail | `build_failure`, `build_tail`, and one `local_header` call per source row |
| Manifest | `check_files` on typed rows and `version_verdict` on two version numbers | Same row fields, hash set, byte validation, and ordered version checks |
| License notice | `notice_path`, kind enum and borrowed ID | Same kind enum, concatenation into an owned string |

Hand Rust walks bytes as `u8` / `usize`, never widened to `i64` (LMAPHE-S1). ZIP fields use `u16` or `u32`. The entry limit is computed from four background areas, four font slots and their notices, the icon manifest slot, 153 icon names, eight signature slots, and the package manifest.

ZIP bodies are opaque. These lanes read or emit the headers and validate ranges, without decompressing bodies or checking cryptographic signatures. The manifest cases pass typed rows, so the preset TS manifest supplies the host JSON and theme structure. The host also decides whether a notice exists before passing its ID.

## Known difference

**LMAPRB-P2.** The lanes fold ASCII only. For the `K/` then `K/` directory pair with a corrupt second local header, Lair's Unicode fold finds a duplicate and returns `BadPath`. The ASCII spec judge expects `BadZip` because the distinct second name reaches local-header validation. The runner still checks both lanes against the expected spec output for this row.

The ZIP read lane sorts ranges in `zip_ranges` before the adjacent-range overlap sweep (GAPFIX-5L). Fixtures include a central directory whose records point to local headers out of order, including a skipped directory. Hand Rust walks bytes with `u8` values and `usize` positions. LLVM build and manifest lanes are off-gate because their `Vec<record>` boundary validation is part of each call (GAPFIX-5c and GAPFIX-3C).

