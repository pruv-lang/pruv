# LMAP-YE · officethumb

Pure port of the embedded Office thumbnail reader, `src/backend/office-thumbnail.ts` of Lair commit `dc75b47387aa08588e86098859d61bbf3e1d59a4` (short `dc75b4738`, read-only source): find the end record in the file tail, check the central directory bounds, pick the thumbnail entry (jpeg first, then png), check it, find where its data starts and check the result. Base: Pruv `3f4bc749` (main) plus the LMAP-YD commit.

## Pieces

| Lair lines | Function | Result |
| --- | --- | --- |
| 46-48 | `tail_span(size)` | `Option<Span { offset, size }>` |
| 51-58 | `find_eocd(tail)` | `Option<usize>` |
| 59-63 | `directory_span(tail, eocd, size)` | `Option<Span>` |
| 18, 67-79, 82 | `find_entry(directory, want)` (+ `name_is`, `method_of`) | `Option<Entry { method, compressed, plain, offset }>` |
| 84-86 | `entry_ok(e, size)` | `bool` |
| 88-90 | `data_start(local, e, size)` | `Option<u64>` |
| 38-41, 95 | `thumb_ok(want, e, plain)` (+ `matches_name`) | `bool` |

`zipHead` (21-23) belongs to [mediahead](../mediahead/). Host work, not ported: `readAt` (26-35), the handle, `inflateRaw`, the `try` / `catch`, and the loop over `[Thumb::Jpeg, Thumb::Png]` (81).

Walking the directory once per name gives the same answer as Lair's one walk plus `found.find`: both return the first unencrypted entry of that name before the walk stops. Names are compared as bytes: invalid UTF-8 decodes to U+FFFD, which equals neither ASCII name.

## Structure (hand Rust = Pruv, 0 differences)

Same types (`Thumb`, `Method`, `Span`, `Entry`), same functions, same branches in the same order. Spelling-only spots:

| Spot | hand | Pruv | Why |
| --- | --- | --- | --- |
| encrypted flag | `le16(..) & 1 == 0` | `le16(..) % 2 == 0` | LMAPXT-G1 (bit ops) |
| u16 / u32 fields | `u16` / `u32` from `from_le_bytes` | `i64` words from `load_le` | no u32 in SPEC (LMAPVL-G6 class) |
| name compare | slice `==` | `eq_range(.., str_bytes(..), ..)` | |
| `data_start` | | `requires e.offset < 2^32 && e.compressed < 2^32` | the values come from u32 reads |

## Oracle

Node runs the whole pinned module (lines 1-99, SHA-256 checked by `run.py`), type-stripped, over a fake handle. Line 8 is replaced by a stub that calls the real `inflateRaw` and records the call. A case compares the returned bytes **and the trace** (every read position / length and every inflate call, in order), so a bound that only changes what gets read is still seen. The harness host takes inflate results from the Node record; a call Node did not make shows as `missing-inflate`.

Cases: built archives (stored / deflate, both names, broken jpeg with and without a png behind it, flags, methods, 2 MiB limits, offsets at the file end, comments up to 65535 bytes, repeated and fake end records, file sizes around 22 and 65557, claimed sizes other than the real length, zip64 marks, directory sizes around 46 and 1 MiB, walk stops, odd names), control characters around both names, and seeded random archives with byte changes in the directory, end record and local headers.

## Run

Needs Node 22.13+, Rust, a built `pruvc` and clang. Lair defaults to `~/Projects/lair` (`LAIR_REPO`, read with `git show dc75b4738:<path>`) or `--lair-copy DIR` holding `src/backend/office-thumbnail.ts` at the pinned commit.

```sh
python3 bench/l3/officethumb/run.py --only cases --seed 1 --random 4000
python3 bench/l3/officethumb/run.py --only mutants --random 4000
python3 bench/l3/officethumb/run.py --smoke
```

`--smoke` equals `--only perf`: time, allocation count, peak live heap and process max RSS per cell, with the ratio to hand Rust. Cells: find_eocd L 1000 x 65557-byte tails without an end record; find_entry M 200 x a 1 MiB directory of 10000 entries with the thumbnail last; span_start tiny 1000000 x `directory_span` + `data_start`.

## Results (PC Linux, compiler of main `3f4bc749`)

- Cases (seed 1): 265 fixed + 296 control-character + 4000 random = 4561; hand, rs/rust and rs/llvm, 0 differences. No known differences.
- Mutants: 21 of 21 killed by cases.
- Smoke (K=5, time ratio to hand, rs/rust / rs/llvm): find_eocd L 0.73x / 0.72x, find_entry M 0.75x / 0.76x, span_start tiny 1.25x / 1.57x (per-call entry checks and record conversion on a call of a few ns; GAPS LMAPYE-P1 / P2). No allocations in any cell; max RSS 1.00x.
