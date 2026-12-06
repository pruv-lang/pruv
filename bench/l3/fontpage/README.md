# Font pagination and membership

## Step 0 redesign

- Translate `Number.isInteger` to a host-computed `is_int` flag and an integer payload.
- Translate `slice` to index arithmetic and `Array.some` to an indexed traversal with a byte comparison loop.
- Keep the Promise, query cache, and timer in the host.
- Translate `toLocaleLowerCase` to ASCII lowering and record the difference in KD-1.
- Encode the conditional object spread for `nextOffset` with the sentinel `-1`.

This benchmark uses Lair commit `9045eacf`.

| File | Role |
| --- | --- |
| `root.pruv` and `hand/fontpage.rs` | Pruv port and hand-written Rust baseline |
| `harness.rs` | Case replay and alternating-order timing with checksum comparisons |
| `judge.mjs` and `lair-lines.ts` | Line-by-line source assertions and execution in a Node VM |
| `run.py` and `pruv.json` | Case generation, backend builds, mutation runs, and package settings |

## Running

From the repository root, use Rust and a Node version with `node:module.stripTypeScriptTypes`. LLVM also needs Clang.

```sh
python3 bench/l3/fontpage/run.py --lair-copy /path/to/pinned/lair --hand-only
python3 bench/l3/fontpage/run.py --lair-copy /path/to/pinned/lair --backend both
```

The Lair copy must contain the three files under `src/logic/` named in the fixture. The default copy location is `bench/l3/fontpage/_lair`. Backend choices are `rs/rust`, `rs/llvm`, and `both`, with `rust` and `llvm` aliases. Use `--only cases|mutants|perf` to select a phase. Use `--seed` and `--random` to control randomized cases and `--rounds` to set timing rounds. `--pruvc` defaults to `PRUVC_RS` or the repository's `pruvc-rs/target/release/pruvc`. Mutation checks use the first selected backend.

Case rows contain an entry followed by space-separated arguments. Flags are `0` or `1`. Strings use `x` followed by UTF-8 hex, including bare `x` for empty strings. Membership rows put the key before the list. The judge prints one result per row. With bindings enabled, the harness prints `hand|Pruv`.

## Entries

| Entry | Result |
| --- | --- |
| `page_start(offset, is_int)` | Positive integer offset, otherwise zero |
| `page_size(limit, is_int)` | Integer limit clamped to 1–500, or 100 for nonintegers |
| `page_next(start, shown, total)` | `start + shown` when below `total`, otherwise `-1` |
| `font_key(name)` | ASCII-trimmed and ASCII-lowercased UTF-8 string, up to 1 MiB of input |
| `font_has(installed, key)` | 1 if any normalized family matches, otherwise 0 |
| `absent(installed, key)` | 1 if the name survives the missing-font filter, otherwise 0 |

The host computes `shown = min(size, max(0, total - start))` and builds the page or reason object. The port checks the next-page predicate before adding so large starts stay within signed integer arithmetic. The judge observes the original size expression before the host lookup and checks `shown` against the actual slice length. It supplies a font list and a test token to the VM. The normalization stub delegates to the checked Lair `normalizeLocalFontName` expression, and the missing-font case invokes the original filter via `missingLocalFonts`.

The host owns the JSON-shaped grouping in `localNamesByKey`, including unknown property reads and `themeToken` lookup. It also owns font enumeration, sorting, asynchronous deadlines, and failure handling. The judge checks huge JavaScript offsets outside the signed 64-bit range in Node only.

The integer contracts specify all results over their declared domains. The key contract bounds the output length and pins it when both endpoints are above ASCII space. Membership and absence contracts cover result codes, empty lists, and exact input matches. Differential cases cover normalized byte matches. The integer entries stay independent of the `Vec<String>` boundary (IZ-P1). Hand Rust uses `u8` bytes and `usize` indexes (LMAPHE-S1).

## Known differences

| Row | Lair | Port |
| --- | --- | --- |
| KD-1 | Locale-aware `toLocaleLowerCase()`, e.g. `ÉCOLE` becomes `école` | Lowers ASCII A–Z |
| KD-2 | Unicode-aware `trim()` and NFC, e.g. strips NBSP and composes decomposed accents | Trims ASCII space and bytes 9–13 and preserves other UTF-8 bytes |

Node-only spec cases assert these differences. Shared cases include mixed UTF-8 where Lair and the port agree.

`page_next M` uses 200,000 tuples. `font_has L` is a smoke timing with 5,000 families and two probes covering a final normalized match and a miss. Both cells alternate implementation order and report median ns/call. Five mutations exercise the offset flag, limit cap, exact end of a page, ASCII folding, and normalized membership.
