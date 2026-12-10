# LMAP-ACQ (re-port of LMAP-CD): file kind and name filter: `src/shared/file-types.ts` (Lair @ dc75b4738)

Lair's `src/shared/file-types.ts`, lines 1-14 and 18-33 (30 lines; lines 15-17 are an unrelated constant): the extension → kind table and the name filter. The file box
backend filter and its screen use them (once per file per keystroke).

Hand Rust came first (`hand/filetypes.rs`). Pruv follows with the same `FileKind` enum and the same 10 fns in the same order
(`root.pruv`). The judge is Node running the Lair lines themselves, with a spec judge for the two known differences.

## Pieces (Lair commit dc75b4738, `src/shared/file-types.ts`)

| Lair lines | what | Port (hand and root.pruv, same order) |
|---|---|---|
| 2-13 | `KIND_BY_EXT` (71 entries, 6 kinds) | five fixed tables in `file_kind` (`image` 13, `video` 7, `audio` 9, `doc` 12, `code` 30), entries compared directly with the name bytes by `ext_is` / `listed` (STRCOPY-F1: no text-constant fn per element). `other` is the fallback |
| 18-20 | `fileExt(name)` | `file_ext(name: str) -> String`: `ext_start` (after the last `.`, 0 when there is none), then `push_lower`. `name \|\| ''` is a no-op for `str` |
| 22-24 | `fileKind(name)` | `file_kind(name: str) -> FileKind` (`Image` / `Video` / `Audio` / `Doc` / `Code` / `Other`, no allocation): lower-case compare in place (`ext_is`), no ext text is built |
| 26-28 | `normalizeQuery(value)` | `normalize_query(value: str) -> String`: ASCII lower case only (KD-2). The NFC step stays on the host (LG-19): the judge and the perf driver pass NFC text, the judge asserts it |
| 30-33 | `matchesFileName(name, query)` | `matches_file_name(name: str, query: str) -> bool`: an empty query is true; `includes` is the byte loop `contains` (LMAPCA-G1: `string_eq(subview(..), ..)` is refused; hand does the same) |

Port notes:
- The lowered texts are built by `push_lower`: an in-place `string_push_str` of each unchanged span and an in-place
  `string_push_char` for each upper-case ASCII byte (VEC-PUSH-1 / PERF-RS-1 shape), into a `string_with_capacity` of
  the final length.
- Shapes: the kind is the `FileKind` enum, bytes are `u8`, positions are `usize`. `i64(..)` stands only at `subview` /
  `is_char_boundary` / `string_with_capacity` / `string_push_char` (LMAPAAG-G1). One spelling difference: the table
  length is `const N: i64` in Pruv and `const N: usize` in hand (LMAPPLAN165-G1).
- Text is UTF-8 `str` scanned as bytes. Every table entry and `.` is ASCII and a UTF-8 continuation byte is never ASCII,
  so the byte scan finds what the UTF-16 code does. No UTF-16 buffer is used.
- Contracts: `string_eq` and a user fn with a `str` param cannot be called in a contract (LMAPBZ-C1 / LMAPBX-A1, LG-9),
  so the contracts pin lengths: `file_ext` ≤ the name, `normalize_query` = the value,
  `matches_file_name` is true for an empty query and needs `len(query) <= len(name)` to be true otherwise;
  `ext_start` ends at 0 or just after a `.`. The `push_lower` / `contains` invariants carry the spans.
- `file_ext`, `normalize_query` and `matches_file_name` require text lengths ≤ 1,099,511,627,000 (overflow bound for the
  verifier). Hand has no such bound.

## Run

```
python3 bench/l3/filetypes/run.py --only cases     # judge (Node) vs hand and Pruv, rs/rust and rs/llvm
python3 bench/l3/filetypes/run.py --only mutants   # root.pruv mutants on rs/rust
python3 bench/l3/filetypes/run.py --only perf      # M and L cells vs hand (11 rounds, alternating)
```

`cases` needs Node and the Lair checkout (`LAIR_REPO`, default `~/Projects/lair`; read with
`git show dc75b4738:src/shared/file-types.ts`), or `--lair-copy DIR` holding that file. The judge's copy `lair.ts` is
lines 1-14 and 18-33, each range asserted by number and sha256; it imports nothing. The list of table extensions in
run.py is parsed from those lines. The compiler is `PRUVC_RS` or `pruvc-rs/target/release/pruvc` (via `bench/l3/supervisor/common.py`).
Outputs go to `work/`, which is ignored. Every run also checks the structure: fns and types of `root.pruv` and hand in order, and
loops / reservations / pushes per fn.

Case kinds: E (name → `file_ext`), K (name → `file_kind`), Q (value → `normalize_query`), M (name, query → 0 / 1).
Boundaries: every table ext in lower, upper and mixed case; no dot, a dot first / last, many dots, `.` alone, empty;
prototype keys (`constructor`, `__proto__`, `toString`, `hasOwnProperty`); non-ASCII exts and stems (Korean, accented,
Kelvin sign U+212A, dotted İ, ß); an M grid of names × query words (empty, hit, case-only hit, Korean, miss, longer than
the name). 36 pinned boundary cases (`PINNED_NAMES`, `PINNED_MATCHES`: empty, `.`, `x.`, `a.tar.gz`, `x.SvG`,
`.bashrc`, prototype keys, a query of spaces, a query longer than the name, Korean). Then 6000 random cases (seed 1).
The last run: 8086 cases (E 2071, K 2071, Q 2071, M 1873), 0 unexplained differences on rs/rust and on rs/llvm; the
spec judge tagged KD-1 49 (K), KD-2 343 (E 60, Q 265, M 18).

## TS behaviour rows

| row | kind | what | kept as |
|---|---|---|---|
| B-1 | intent | the ext is the text after the last `.`, lower-cased (`a.TAR.GZ` → `gz`) | `ext_start` + `push_lower` |
| B-2 | accident | no `.`: the whole name is the ext (`README` → `readme`, a file named `png` is an image) | kept |
| B-3 | accident | a name ending in `.` has ext `''` (other); a dot file `.json` has ext `json` (code) | kept |
| B-4 | intent | the kind is looked up case-insensitively (`IMG.JPG` is an image) | `ext_is` lowers each byte |
| B-5 | bug | KD-1: `KIND_BY_EXT[ext]` also reads keys inherited from `Object.prototype`: `x.constructor`, `x.__proto__` give a function / object, not a kind | spec: `other` |
| B-6 | accident | KD-2: `toLowerCase()` is Unicode (`Ä` → `ä`, Kelvin sign `K` U+212A → `k`, so `mKv` is a video and `İ` grows to 3 bytes) | spec: ASCII lower case only |
| B-7 | intent | an empty query matches every name | `len(query) == 0` → true |
| B-8 | intent | the filter is case-insensitive and NFC-normalized on both sides | ASCII lower here, NFC on the host (LG-19) |

## Known differences

- KD-1 (bug B-5): the TS returns a non-string for `constructor` / `__proto__` exts; the port and the spec give `other`.
  The judge prints the spec value with the tag `KD-1` when the TS gives a non-string.
- KD-2 (accident B-6): the port lowers ASCII only. When the TS and the ASCII spec differ and a text has a non-ASCII
  character, the judge prints the spec value with `KD-2`. Any other difference prints `TS!<value>` and can never match.

run.py compares the spec value and prints the tag counts.

## Mutants

23 string edits of `root.pruv` (`run.py --only mutants`, rs/rust): the upper-case bounds, the `+ 32`, the tail span,
the first-dot stop, the dot kept in the ext, no fold in `ext_is`, a prefix compare, the last table entry skipped, one
entry changed in each table, `Video` returned as `Audio`, `Other` as `Code`, the empty-query result, a raw (not
lowered) query, the first / last position of `contains`, `svg` dropped from the image table, a name without a dot
starting at 1, and the name not lowered in `matches_file_name`. All 23 are killed:
- rejected by the verifier (9): `upper_lo`, `upper_hi`, `lower_tail`, `ext_first_dot`, `match_empty`,
  `ext-no-dot-kept` (ensures), `ext_dot_kept` (overflow), `is_prefix`, `contains_first` (invariant_entry);
- detected by the judge cases (14): `lower_off` 1677, `kind_other` 843, `is_no_fold` 291, `contains_last` 259,
  `match_raw_query` 258, `match-case-fold-off` 127, `kind_order` 121, `listed_skip_last` 66, `image_entry` 21,
  `video_entry` 19, `audio_entry` 12, `svg-as-other` 12, `code_entry` 11, `doc_entry` 10 cases.

## Perf (old shape, LMAP-CD: `file_kind -> String`)

Mac only, PC remeasure owed: the PC lanes answered 91 (busy) and the Mac load average was 34-57 while measuring, so
the numbers are noisy. Cells: `file_kind` M = 100 names ×2000, L = 100,000 names ×2; `matches_file_name` M = 100
names ×2000, L = 10,000 names ×20, the query taken in turn from `''`, `RePort`, `정리`, `zz-miss-query`. Names: 8 stems
(ASCII and Korean NFC) with every table ext, upper-case exts, no dot, a dot last, many dots and `zip`. Hand and Pruv
are timed in alternating rounds. Ratio = Pruv / hand (median), 31 rounds (11-round run in brackets):

| cell | rs/rust | rs/llvm | allocs per round (Pruv / hand) |
|---|---|---|---|
| file_kind M | 1.004 (0.888) | 1.511 (1.207) — off the gate | 200,000 / 200,000 |
| file_kind L | 1.033 (0.922) | 1.099 (1.002) — off the gate | 200,000 / 200,000 |
| matches_file_name M | 0.966 (0.651) | 0.962 (1.178) | 300,000 / 300,000 |
| matches_file_name L | 0.996 (1.014) | 0.992 (0.719) | 300,000 / 300,000 |

Every rs/rust cell is on the gate. The rs/llvm `file_kind` cells read over 1.05: the per-byte compare loop of `ext_is`
over the table entries is the rs/llvm per-byte-loop cost (LGLLVM7-O1 / LMAPAN-P2, about 1.1-1.4x, fixed in LG-LLVM-9,
e51, not on main). They are recorded and kept off the gate; remeasure after LG-LLVM-9 merges. The rs/llvm
`matches_file_name` cells are on the gate (both runs ≤ 1.05 at 31 rounds; the 11-round M 1.178 is load noise, PC
remeasure owed).

## Perf (PC Linux, REMEAS-2, K=5)

Measured 2026-12-05 on tree 9b1fc918, `run.py --only perf` 5 times with 15 rounds per run. Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These counted numbers replace the earlier Mac and smoke numbers above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | kind cell=L | 0.822 (0.807-0.838) | at or under hand |
| rs/rust | match cell=L | 0.970 (0.949-0.987) | at or under hand |
| rs/rust | kind cell=M | 0.743 (0.732-0.773) | at or under hand |
| rs/rust | match cell=M | 1.064 (1.057-1.069) | over hand in every run |
| rs/llvm | kind cell=L | 1.114 (1.101-1.121) | over hand in every run |
| rs/llvm | match cell=L | 0.891 (0.890-0.902) | at or under hand |
| rs/llvm | kind cell=M | 1.156 (1.136-1.167) | over hand in every run |
| rs/llvm | match cell=M | 0.899 (0.891-0.907) | at or under hand |

## Perf smoke of the `FileKind` shape (LMAP-ACQ, PC Linux, on main 0f9bd08f, 15 rounds)

Smoke only; counted numbers are owed to a later remeasure. Ratio = Pruv / hand (median). Allocations, peak heap and
max RSS are equal in every cell (`file_kind` allocates nothing in either lane now).

| cell | rs/rust | rs/llvm | allocs per run (both lanes) | peak heap |
|---|---|---|---|---|
| file_kind M | 0.750 | 1.192 (GAPS LMAPACQ-P4) | 0 | 0 B |
| file_kind L | 0.863 | 1.162 (GAPS LMAPACQ-P3) | 0 | 0 B |
| matches_file_name M | 1.144 (GAPS LMAPACQ-P2) | 0.929 | 300,000 | 36 B |
| matches_file_name L | 1.102 (GAPS LMAPACQ-P1) | 0.885 | 300,000 | 41 B |
