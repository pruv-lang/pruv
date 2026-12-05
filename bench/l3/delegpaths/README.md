# LMAP-CS: write-delegation path checks (Lair @ 17101ad5)

Is a snapshot path a safe relative path (`safeParts`), is it inside a scope (`inScope`), and the clip of a text to
`max` UTF-16 units with a trailing `…` (`clipText`). Hand Rust first (`hand/delegpaths.rs`), Pruv in the same
structure (`root.pruv`), contracts pin the boundaries. Node runs the Lair lines as the judge. Strings stay UTF-8
`str` / `String` (no UTF-16 buffers); UTF-16 lengths are counted from the bytes.

## Pieces (Lair commit 17101ad5)

| Lair source | lines | Port (hand and root.pruv, same order) |
|---|---|---|
| `src/backend/delegation-paths.ts` `safeParts` (4,096 cap, `\0`, `\`, `/`-start, `isAbsolute`, split + part checks) | 5-10 | `path_cap`, `utf16_len` (units counted only when the byte length is over the cap), `drive_abs` (`X:/`), `part_ok` (empty, `.`, `..`, `.git` ASCII case-insensitive), `head_ok`, entries `safe_parts_ok(path, win) -> bool` and `safe_parts(path, win) -> Vec<String>` (LG-11: flag entry and list entry; one byte pass each, no split) |
| same file, `inScope` | 12 | `in_scope(path, scope_rel, win)`: the flag entry, then a byte prefix compare plus the `/` boundary |
| same file, `clipText` | 15 | `unit_cut` (byte offset of the first `k` units), `clip_text(text, max)` |

`isAbsolute` is the host's `node:path` one; the port takes `win` (posix: a `/` start; win32 also `X:/`, where `X` is an
ASCII letter — `X:\` and `\` starts never get there because `\` is rejected first). The judge runs lines 4-15 as
written, asserted once against the file at 17101ad5 (15 lines, sha256 prefix `46f476aba3b5ead6`); line 2 (`import
{ isAbsolute }`) is asserted and replaced by a `posix` or `win32` header, giving `posix.ts` and `win.ts`.

## Run

```
python3 bench/l3/delegpaths/run.py --only cases               # judge (Node 26) vs hand and Pruv, rs/rust and rs/llvm
python3 bench/l3/delegpaths/run.py --only mutants             # root.pruv mutants on rs/rust
python3 bench/l3/delegpaths/run.py --only perf --rounds 9     # smoke cells M and L vs hand, alternating
```

`cases` and `mutants` need Node 26 and the Lair checkout (`git show 17101ad5:...`), or `--lair-copy DIR` holding
`src/backend/delegation-paths.ts` at that commit. Outputs go to `work/` (ignored). Every run also checks the structure
(fn names of root.pruv and hand in file order).

## Known differences (KD)

| row | kind | what | judged by |
|---|---|---|---|
| KD-1 | intent | `text.slice(0, max - 1)` may end between the two halves of a surrogate pair and keep a lone high half; a UTF-8 `String` cannot hold it, so the port cuts before the pair (one unit shorter). | `spec.*.ts`: line 15 with that cut |
| KD-2 | precondition | `max <= 0` (`slice(0, -1)` / `slice(0, max - 1)` from the end) is excluded by `requires max >= 1`; no case has it. | not run |
| KD-3 | precondition | `clip_text` also requires `len(text) <= 2^39` bytes (TEXT_CAP) so the capacity sums cannot overflow. | not run |

`.git` is compared as exactly 4 ASCII bytes, case-insensitive, instead of `toLowerCase() === '.git'`. On `.GIT`,
`.Git`, `.gIT`, `.GİT` (`İ` lowercases to `i` + U+0307) and `.gıt` both give the same verdict (the first three
rejected, the last two accepted), so this is no row. No bug rows.

## Results (2026-12-05)

- Source: lines 4-15 match 17101ad5 once; line 2 asserted.
- Cases (PC Linux lane): 103,480 (O 14,240, I 82,961, C 6,279; boundary pins incl. the 4,095/4,096/4,097-unit paths
  in ASCII, Korean and emoji, the drive forms, every `.git` spelling, plus 4,000 random, seed 1).
  rs/rust: **0 unexplained differences**. rs/llvm: **0 unexplained differences**. KD-1 rows judged by spec: 311.
- Mutants (rs/rust, 1,500 random): 15 of 15 killed, none survived: 7 detected by cases, 6 rejected by `ensures`,
  2 by `invariant_preserved`.
- Structure: 10 fns in root.pruv, 10 in hand, same names in the same order. Diff 0.

### Perf (smoke, loaded; PC Linux lane, 9 rounds, median, hand and Pruv timed alternately; ratio = Pruv / hand; allocs per round equal)

M: a 20-part path (16+ bytes each) and a 1 KB text; L: a path of exactly 4,096 UTF-16 units and a 1 MB text.
Paths: 10,000 calls per round; `scope` uses the first 3 parts; clip cuts at half the units (M 10,000, L 10 calls).

| lane | rs/rust M | rs/rust L | rs/llvm M | rs/llvm L |
|---|---|---|---|---|
| parts (`safe_parts`, posix) | 0.903 | 0.948 | 0.992 | 1.020 |
| ok (`safe_parts_ok`, win) | 0.979 | 0.981 | 1.024 | 0.967 |
| scope (`in_scope`) | 0.938 | 1.001 | 1.023 | 0.904 |
| clip (`clip_text`) | 0.999 | 1.000 | 1.026 | 1.007 |

Every cell under 1.5: smoke only, counted in REMEAS-n. No perf gate.

## Contracts

- `path_cap`: `== 4096`. `utf16_len`: 0..2*len, `== len` for ASCII. `drive_abs`: the whole `X:/` test.
- `part_ok`: false for an empty part, `.`, `..` and every ASCII case of `.git`; true when the part does not start with `.`.
- `head_ok` / `safe_parts_ok` / `safe_parts`: an empty path and a `/` start are rejected, a one-letter path is
  accepted, any `\0` or `\` byte rejects; `safe_parts` has at most `len(path)` parts.
- `in_scope`: an empty path is false; a scope longer than the path is false; when true, the scope is a byte prefix and
  the next byte (if any) is `/`.
- `unit_cut`: `0 <= result <= len` on a char boundary. `clip_text`: `requires max >= 1 && len(text) <= 2^39`.

## Gaps

| row | what |
|---|---|
| CS-G1 | `safe_parts` cannot `requires safe_parts_ok(path, win)`: a fn with a `str` parameter cannot be called in a contract (`call_in_contract`), so the list entry returns an empty `Vec` on a bad path and the flag entry decides. The head check's `ensures` spells the drive test inline for the same reason. |
| CS-G2 | A `str` counterexample may be invalid UTF-8, so the part cuts in `safe_parts` are guarded by a run-time `is_char_boundary` and `unit_cut` proves its result is a char boundary (the hand gets the same checks from `&path[a..i]` / `&text[..c]`). |

## Perf (PC Linux, REMEAS-5, K=5)

Measured 2026-12-05/06, tree a7aae6ab, `bench/l3` perf mode of run.py, 15 rounds where the harness takes a round count; WSL 1-min load 2.9-6.6 at run start. Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These numbers replace the earlier ones above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | parts M | 0.913 (0.908-0.939) | at or under hand |
| rs/rust | ok M | 1.013 (0.980-1.047) | noise band (over median) |
| rs/rust | scope M | 0.930 (0.928-0.956) | at or under hand |
| rs/rust | clip M | 0.997 (0.992-1.006) | noise band (under median) |
| rs/rust | parts L | 0.976 (0.963-0.987) | at or under hand |
| rs/rust | ok L | 0.978 (0.963-0.980) | at or under hand |
| rs/rust | scope L | 0.999 (0.992-1.002) | noise band (under median) |
| rs/rust | clip L | 1.006 (0.996-1.013) | noise band (over median) |
| rs/llvm | parts M | 1.064 (1.045-1.090) | over hand in every run |
| rs/llvm | ok M | 0.926 (0.924-0.933) | at or under hand |
| rs/llvm | scope M | 0.986 (0.970-0.992) | at or under hand |
| rs/llvm | clip M | 0.878 (0.868-0.887) | at or under hand |
| rs/llvm | parts L | 1.031 (1.014-1.037) | over hand in every run |
| rs/llvm | ok L | 1.046 (1.039-1.059) | over hand in every run |
| rs/llvm | scope L | 1.092 (1.088-1.097) | over hand in every run |
| rs/llvm | clip L | 0.969 (0.959-0.978) | at or under hand |
