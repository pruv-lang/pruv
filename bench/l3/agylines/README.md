# LMAP-AV: agy stream lines and denied note (Lair @ b90b6c53)

The line splitter of the agy stream-json parser (`createAgyParser` with `MAX_LINE`), the tool-name activity kind
(`AGY_TOOL_KIND` + `agyActivityKind`), and the short note on actions agy was not allowed to take (`deniedName`,
`deniedNote`, with the `wireExtra.agy` denied texts as a fixed table). Hand Rust first (`hand/agylines.rs`), Pruv in
the same structure (`root.pruv`), contracts pin the boundaries. Node runs the Lair lines as the judge.

## Pieces (Lair commit b90b6c53)

| Lair source | lines | Port (hand and root.pruv, same order) |
|---|---|---|
| `src/backend/agy-stream.ts` `MAX_LINE` | 15-16 | `max_line` (`pub const` is not exported, LMAPAL-G2; `TEXT_LIMIT` is a contract bound only) |
| same file, `AGY_TOOL_KIND`, `agyActivityKind` | 35-40 | `agy_tool_kind` (own keys only, KD-3), `agy_activity_kind` (index in WORKER_ACTIVITY_KINDS: read 0 .. other 6) |
| same file, `createAgyParser` line splitter (`handle`, `push`, `end`, `overflow`) | 126-147 | `is_space`, `trim_start`, `trim_end`, `push_line`, `utf16_len`, `struct AgyPush`, `push` (internal) + entries `push_lines` / `push_rest` / `push_overflow` (the closure state is two params `buffer`, `overflow`; one entry per field, LMAPAH-G1), `end_line` (`Option<String>`: the line `end()` hands on) |
| same file, `deniedName`, `deniedNote` | 149-164 | `lower`, `has_word`, `key_has`, `denied_kind`, `denied_label`, `cut_units`, `denied_name`, `listed`, `denied_note` (the item list is two columns `actions` / `names`, LMAPAM-P1; `new Set` is a linear scan, Lair keeps at most 50 denied items) |
| `src/shared/i18n/wire-extra.ts` `agy.denied` ko / en | 47-52, 182-187 | `denied_label` and the two prefixes in `denied_note`, as a fixed table (`UiLanguage`: ko 0, en 1) |

Not ported: `parseAgyLine` and its helpers, the count, `launchAgy`. The judge's `lair.ts` is a stub prelude
(`parseAgyLine` returns `{ kind: 'line', line }`; `wire` / `wireLocal` render the copied table lines as `wire.ts` does
for these keys), then the 58 source lines in 6 pieces, each asserted once against the files at b90b6c53, one probe edit
(`get buffer()` next to `get overflow()`, so the judge sees the buffer each push leaves) and one export line.

## Run

```
python3 bench/l3/agylines/run.py --only cases --random 3000   # judge (Node 26) vs hand and Pruv, rs/rust and rs/llvm
python3 bench/l3/agylines/run.py --only mutants               # root.pruv mutants on rs/rust
python3 bench/l3/agylines/run.py --only perf --rounds 9       # push M/L and deniedNote M/L vs hand
```

`cases` needs Node 26 and the Lair checkout (`git show b90b6c53:...`), or `--lair-copy DIR` holding the two `src/`
files at that commit. `--no-big` skips the MAX_LINE-sized stream cases (16 MiB+). Outputs go to `work/` (ignored).
Every run also checks the structure (fn names of root.pruv and hand in file order).

Case forms (harness.rs `case!`, judge.mjs `one`): `C` MAX_LINE; `S` a push sequence (per push: the lines handled, the
buffer left, the overflow flag; then the `end()` line); `K` a tool name; `D` one denied item; `N` a denied list. Texts
over 64 bytes compare as `#<bytes>:<FNV-1a 32>`.

## Known differences (KD)

| row | kind | what | judged by |
|---|---|---|---|
| KD-1 | intent | `raw.trim()` also strips Unicode white space (NBSP, U+2028, BOM, U+3000, ...); the port trims ASCII white space only. A stream-json line is JSON, which allows only ASCII white space around a value. | spec.ts (ASCII-only trim) |
| KD-2 | intent | `toLowerCase()` folds non-ASCII too; the port folds A-Z only. No cell differs for the 17 pattern words: `İ` (U+0130) folds to `i` + U+0307, which breaks the word, and `K` (U+212A) folds to `k`, which no word holds. Pinned by cases (`VİEW`, `LİST`, `KILL`, `ſearch`, ...), 0 differ. | spec.ts (A-Z only) |
| KD-3 | bug (Lair) | `AGY_TOOL_KIND[name]` reads the object prototype: `constructor`, `toString`, `__proto__`, ... give a function or object instead of `'other'`. The port looks up the table's own keys. | spec.ts (`Object.hasOwn`) |
| KD-4 | bug (Lair) | `slice(0, 60)` can cut a surrogate pair and keep its lone high half (written as U+FFFD on the wire). The port drops the whole pair (59 units). | spec.ts (drop the half) |

## Results (2026-12-04, Mac)

- Source: 58 lines in 6 pieces match b90b6c53 once each.
- Cases: 4376 (C 1, S 1272, K 330, D 2131, N 642; boundary pins, MAX_LINE-sized streams, 3000 random, seed 1).
  rs/rust: **0 unexplained differences**; rs/llvm: **0 unexplained differences**. KD judged by spec: 1149
  (KD-1 962, KD-3 10, KD-4 177; KD-2 0, see the row).
- Mutants (rs/rust): 32 of 32 killed: 20 detected by cases, 11 rejected by `ensures`, 1 by `invariant_preserved`.
- Structure: 22 fns in root.pruv, 22 in hand, same names in the same order. Diff 0.
- `Vec<String>` params next to `str` run on rs/llvm (LG-LLVM-4); nothing here waits.

### Perf (Mac, 9 rounds, median; ratio = Pruv / hand)

PC Linux lane: carried. `linuxrun.sh` gave exit 91 (PC cpu 100%, a gate was running). The Mac numbers below are for
reference only, not the gate figure.

| lane | cell | rs/rust | rs/llvm | allocs per round (pruv / hand) |
|---|---|---|---|---|
| push (`push_lines` + `push_rest` per chunk) | M 1 MB / 4 KB | 0.785 | 0.709 | 13358 / 13358 |
| push | L 64 MB / 64 KB | 0.924 | 0.955 | 664641 / 664641 |
| note (`denied_note` en + ko) | M 50 entries | 0.782 | 0.716 | rust 154, llvm 106 / 118 |
| note | L 10,000 entries | 0.987 | 0.878 | rust 19782, llvm 11539 / 19606 |

Notes: the TS splitter re-slices the whole buffer per line (O(n^2) on a long chunk); hand and Pruv make one pass over
the chunk, the first line being the old buffer plus the chunk head. The harness copies the rs/llvm `push_rest` result
into a std String (the same copy for both lanes' read). `denied_note` has two `Vec<String>` params; on rs/llvm each call
rewraps them (LMAPAU-P1, lane L). It does not show at these sizes; no workaround in the port.

## Contracts

- `max_line`: `== 16777216`. `is_space`: the ASCII set. `trim_start` / `trim_end`: bounds, the trimmed bytes are spaces,
  the edge byte is not.
- `push` (and the three entries): inputs bounded by `len(buffer) + len(chunk) < 2^30`. Overflow is sticky (lines empty,
  buffer kept); a new overflow empties the rest and needs `len(buffer) + len(chunk) > MAX_LINE`; no newline in the chunk
  means no lines and the rest is buffer + chunk (or empty on overflow); a newline means the rest is shorter than the chunk;
  at most one line per chunk byte. `push_overflow`: unchanged while the text fits MAX_LINE bytes.
- `utf16_len`: 0..2*len, == len for ASCII. `end_line`: none when overflowed or all spaces.
- `agy_activity_kind`: in {0, 2, 6}; 0 / 2 only for names of the table's lengths, else 6.
- `denied_kind`: -1..4, -1 when both texts are shorter than every word. `denied_label`: 8..14 bytes.
- `cut_units`: `max < 2^30`; result no longer than the text and at most 4*max bytes; for ASCII exactly `min(len, max)`.
  Steps by char (lead byte width), so a cut never splits a char.
- `denied_name`: at most 240 bytes; empty for an empty item. `denied_note`: at most 10^6 items (Lair keeps 50); empty for
  no items; at most 40 + 244 bytes per item.

## Gaps and notes

- LMAPAH-G1: a struct result is not an entry result; `push` is internal with one entry per field.
- LMAPAM-P1: no Vec-of-records param; the denied list is two `Vec<String>` columns.
- LMAPAL-G2: `pub const` is not exported; `MAX_LINE` is `max_line()`.
- LMAPAU-P1: rs/llvm rewraps `Vec<String>` params per call (perf above).
- SPEC R-6e-31f-1 (candidate note, no GAPS row): a `vec_get::<String>` slot view may only be a direct `str` argument of
  a user fn, not the text argument of `string_push_str` (`foreign_owned_type`). The final `denied_note` pushes a `str`
  local, so the port needs no helper.
- Contract notes: `string_eq` cannot appear in a contract (`foreign_contract`), so `agy_activity_kind` pins lengths;
  a pub fn contract cannot name a private fn (`public_interface`), so `is_space` is pub in both files.
