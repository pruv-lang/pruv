# LMAP-AV / LMAP-AAJ: agy stream lines and denied note (Lair @ dc75b4738)

The line splitter of the agy stream-json parser (`createAgyParser` with `MAX_LINE`), the tool-name activity kind
(`AGY_TOOL_KIND` + `agyActivityKind`), and the short note on actions agy was not allowed to take (`deniedName`,
`deniedNote`, with the `wireExtra.agy` denied texts as a fixed table). Hand Rust first (`hand/agylines.rs`), Pruv in
the same structure (`root.pruv`), contracts pin the boundaries. Node runs the Lair lines as the judge.

## Pieces (Lair commit dc75b4738)

| Lair source | lines | Port (hand and root.pruv, same order) |
|---|---|---|
| `src/backend/agy-stream.ts` `MAX_LINE` | 15-16 | `max_line -> usize` (`pub const` is not exported, LMAPAL-G2) |
| same file, `AGY_TOOL_KIND`, `agyActivityKind` | 36-41 | `enum ActivityKind` (WORKER_ACTIVITY_KINDS order), `agy_tool_kind -> Option<ActivityKind>` (own keys only, KD-3), `agy_activity_kind` |
| same file, `createAgyParser` line splitter (`handle`, `push`, `end`, `overflow`) | 127-148 | `is_space`, `trim_start`, `trim_end`, `push_line`, `utf16_len`, `struct AgyPush`, `push` (one entry; the closure state is two params `buffer`, `overflow`), `end_line` (`Option<String>`: the line `end()` hands on) |
| same file, `deniedName`, `deniedNote` | 150-165 | `lower`, `has_word`, `key_has`, `enum DeniedKind`, `enum UiLanguage`, `denied_kind -> Option<DeniedKind>`, `denied_label -> str` (static table), `cut_units`, `struct Denied`, `denied_name`, `listed`, `denied_note(Vec<Denied>)` (`new Set` is a linear scan, Lair keeps at most 50 denied items) |
| `src/shared/i18n/wire-extra.ts` `agy.denied` ko / en | 47-52, 186-191 | `denied_label` and the two prefixes in `denied_note`, as a fixed table |
| `src/shared/i18n/wire.ts` `wire`, `render`, `wireLocal` | 31-34, 161-173, 182-184 | judge only: how the Lair side renders those keys |

Not ported: `parseAgyLine` and its helpers, the count, `launchAgy`. No Lair line is kept in this folder: `run.py`
cuts the 78 lines in 9 ranges by number and sha256 and assembles the judge's `lair.ts` from them, after stub fixtures of
its own (`parseAgyLine` returns `{ kind: 'line', line }`; `isWireText`, `argsOf`, `uiLanguage`, a `t.has` over the two cut
tables; `ko` / `en` wrap the cut table lines), plus one probe line (a `buffer` getter, so the judge sees the buffer each
push leaves) and one export line.

## Run

```
python3 bench/l3/agylines/run.py --only cases --random 3000   # judge (Node 26) vs hand and Pruv, rs/rust and rs/llvm
python3 bench/l3/agylines/run.py --only mutants               # root.pruv mutants on rs/rust
python3 bench/l3/agylines/run.py --only structure             # fns, types, loops and pushes against the hand
python3 bench/l3/agylines/run.py --only perf --rounds 9       # push M/L and deniedNote M/L vs hand, with memory
```

`cases` needs Node 26 and the Lair checkout (`LAIR_REPO`, default `~/Projects/lair`), or `--lair-copy DIR` holding
`src/backend/agy-stream.ts`, `src/shared/i18n/wire-extra.ts` and `src/shared/i18n/wire.ts` at that commit. `--no-big`
skips the MAX_LINE-sized stream cases (16 MiB+). Outputs go to `work/` (ignored). Every run also checks the structure.

Case forms (harness.rs `case!`, judge.mjs `one`): `C` MAX_LINE; `S` a push sequence (per push: the lines handled, the
buffer left, the overflow flag; then the `end()` line); `K` a tool name; `D` one denied item; `N` a list of denied items.
Texts over 64 bytes compare as `#<bytes>:<FNV-1a 32>`.

## Known differences (KD)

| row | kind | what | judged by |
|---|---|---|---|
| KD-1 | intent | `raw.trim()` also strips Unicode white space (NBSP, U+2028, BOM, U+3000, ...); the port trims ASCII white space only. A stream-json line is JSON, which allows only ASCII white space around a value. | spec.ts (ASCII-only trim) |
| KD-2 | intent | `toLowerCase()` folds non-ASCII too; the port folds A-Z only. No cell differs for the 17 pattern words: `İ` (U+0130) folds to `i` + U+0307, which breaks the word, and `K` (U+212A) folds to `k`, which no word holds. Pinned by cases (`VİEW`, `LİST`, `KILL`, `ſearch`, ...), 0 differ. | spec.ts (A-Z only) |
| KD-3 | bug (Lair) | `AGY_TOOL_KIND[name]` reads the object prototype: `constructor`, `toString`, `__proto__`, ... give a function or object instead of `'other'`. The port looks up the table's own keys. | spec.ts (`Object.hasOwn`) |
| KD-4 | bug (Lair) | `slice(0, 60)` can cut a surrogate pair and keep its lone high half (written as U+FFFD on the wire). The port drops the whole pair (59 units). | spec.ts (drop the half) |

## Results (2026-12-10, Lair dc75b4738, main e0185868)

- Source: 78 lines in 9 ranges match dc75b4738 (line number and sha256).
- Cases: 4750 (4376 generated with `--random 3000`, seed 1, plus 374 fixed; C 1, S 1341, K 401, D 2279, N 728).
  rs/rust: **0 unexplained differences**; rs/llvm: **0 unexplained differences**. KD judged by spec: 1163
  (KD-1 962, KD-3 12, KD-4 189; KD-2 0).
- Mutants (rs/rust, PC Linux): 35 of 35 killed: 23 detected by cases, 12 rejected by the verifier.
- Structure: 19 fns and 5 types, diff 0 (names, order, type members, loops and pushes per fn).

### Perf (2026-12-10, PC Linux WSL, main e0185868, smoke, 9 rounds, median; ratio = Pruv / hand)

The push cells now make one call per push instead of three.

| lane | cell | rs/rust time | rs/rust allocs (pruv / hand) | rs/llvm time | rs/llvm allocs (pruv / hand) | peak heap bytes (pruv / hand) |
|---|---|---|---|---|---|---|
| push | M 1 MB / 4 KB | 0.786 | 6807 / 6807 | 0.776 | 6807 / 6807 | 5842 / 5842 |
| push | L 64 MB / 64 KB | 0.835 | 332827 / 332827 | 0.861 | 332827 / 332827 | 78293 / 78293 |
| note | M 50 entries | 0.934 | 152 / 116 | 0.895 | 100 / 116 | 1912 / 1904 |
| note | L 10,000 entries | 0.891 | 19780 / 19604 | 0.881 | 11533 / 19604 | 7505 / 7497 |

Max RSS is at most 1.000x in every cell. Cells over 1.0x in memory: GAPS LMAPAAJ-P1 .. P4.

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
- `push`: inputs bounded by `len(buffer) + len(chunk) < 2^30`. Overflow is sticky (lines empty, buffer kept); a new
  overflow empties the rest and needs `len(buffer) + len(chunk) > MAX_LINE`; no newline in the chunk means no lines and
  the rest is buffer + chunk (or empty on overflow); a newline means the rest is shorter than the chunk; at most one line
  per chunk byte.
- `utf16_len`: at most 2*len, == len for ASCII. `end_line`: none when overflowed or all spaces.
- `agy_tool_kind` / `agy_activity_kind`: none / `Other` unless the name has the length of a table key.
- `denied_kind`: none when both texts are shorter than every word. `denied_label`: 8..14 bytes.
- `cut_units`: `max < 2^30`; result no longer than the text and at most 4*max bytes; for ASCII exactly `min(len, max)`.
  Steps by char (lead byte width), so a cut never splits a char.
- `denied_name`: at most 240 bytes; empty for an empty item. `denied_note`: at most 10^6 items (Lair keeps 50); empty for
  no items; at most 40 + 244 bytes per item.

## Gaps and notes

- LMAPAH-G1: closed. `AgyPush` (a record with `Vec<String>` and `String` fields) is an entry result on both back ends,
  so the three per-field entries are gone.
- LMAPAM-P1: its reason is gone, the denied list is one `Vec<Denied>` param.
- LMAPAL-G2: `pub const` is not exported; `MAX_LINE` is `max_line()`.
- LMAPAU-P1: was about the per-call rewrap of `Vec<String>` params on rs/llvm; on 2026-12-10 the rs/llvm note cells are
  under 1.0x in time (0.895, 0.881).
- SPEC R-6e-31f-1 (candidate note, no GAPS row): a `vec_get::<String>` slot view may only be a direct `str` argument of
  a user fn, not the text argument of `string_push_str` (`foreign_owned_type`). The final `denied_note` pushes a `str`
  local, so the port needs no helper.
- Contract notes: `string_eq` cannot appear in a contract (`foreign_contract`), so `agy_activity_kind` pins lengths;
  a pub fn contract cannot name a private fn (`public_interface`), so `is_space` is pub in both files.
