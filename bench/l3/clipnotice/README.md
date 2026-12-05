# LMAP-DK: clip scene notice order and stamps (Lair clip-notice.ts)

Hand Rust and a Pruv port with the same fns in the same order, judged by Node on the exact Lair lines at
**125f84be**, on both back ends (rs/rust, rs/llvm).

## Pieces

| Lair 125f84be `src/backend/clip-notice.ts` | port | entry |
|---|---|---|
| l5-9 `stamp` | integer tenths, digit pushes | `stamp(ms: i64) -> String` |
| l40, l52 `(durationMs / 1000).toFixed(1)` | exact integer emulation of toFixed on the double | `seconds_tenths(ms: i64) -> String` |
| l20-34, l47 grouping by clipId (first-seen order), sheet group / frame group choice, stable sorts | first-seen heads list, one stable merge sort | `clip_order(clip_id: Vec<String>, is_scene: [i64], sort_key: [i64]) -> Vec<i64>` |
| l53 frame line `${stamp(ms)} ${name} ${kinds[kind]}` | one owned builder | `frame_line(ms: i64, name: str, kind_text: str) -> String` |

`clip_order` returns per group the kind flag (1 sheets, 0 frames), then the sorted member indices, and -1 between
groups. Not ported (host): the engineText texts (`clipHeader`, `sheetHeader`, `sheetCell`, `sheetVideo`, `sheetMore`,
`sheetSmallText`, `kinds`), the `video` / `cardId` finds, the cell flatten and the `'\n'` joins. harness.rs's `notice!`
is that host half; the judge runs the whole TS `clipNotice` with a marker-text engineText stub, so the cases compare
the full notice text.

Files: `hand/clipnotice.rs` (hand Rust), `root.pruv` + `pruv.json` (Pruv), `judge.mjs` (Node on the Lair lines),
`harness.rs` (cases + perf), `run.py` (runner).

## How to run

```
PRUVC_RS=<release pruvc> python3 bench/l3/clipnotice/run.py               # structure, cases, mutants, perf
python3 bench/l3/clipnotice/run.py --only cases|mutants|perf [--lair-copy DIR] [--seed N] [--random N] [--rounds N]
bash work/gate/linuxrun.sh -C <checkout> -- 'python3 bench/l3/clipnotice/run.py --only cases --lair-copy <dir in tree>'
```

`cases` needs Node 26 (type stripping) and the Lair checkout (`git show 125f84be:<file>`), or `--lair-copy DIR` holding
`src/backend/clip-notice.ts`. The two ranges (l4-9, l11-58) are asserted by line number, first line and sha256 before
`lair.ts` is written. Perf runs on the Mac (the Linux lane is not for perf).

## Design

- Unit choice: `stamp` works on integer tenths `(ms + 50) / 100` clamped at 0, which is `Math.max(0, Math.round(ms /
  100))` for every integer `ms <= 2^53` (ms / 100 lands at least 1/100 - 1/64 from a half unless it is one, and a half
  is exact). `seconds_tenths`: |ms| = 100q + r; r < 50 gives q tenths, r > 50 q + 1; at r == 50 toFixed sees the
  double nearest to ms / 1000, below the half iff (ms * 2^s) mod 1000 is in 1..499 with 2^52 <= ms / 1000 * 2^s < 2^53
  (`below`), exactly on it iff that is 0 (toFixed then takes the larger n). So 50 -> "0.1", 150 -> "0.1",
  250 -> "0.3", 1150 -> "1.1", 1250 -> "1.3". Negative: `-` and the digits of |ms| ("-0.0" for -1..-49).
- Grouping: `Map<string, ClipEntry>` becomes a first-seen `heads` list with a linear `string_eq` find (no map).
- Order: the kept members (a group with any sheet keeps its sheets, else its frames) are sorted once by (group, key)
  with a bottom-up merge sort that takes the left run on ties = `Array.prototype.sort` (stable), as LMAP-AS suspendparts.
- Inputs per field (LMAPAM-P1): `clip_id` ("" = no clip id), `is_scene` (1 = `file.scene` set), `sort_key`
  (`scene.ms` / `sheet.cells[0].number`).

## Contracts

- `stamp`: 6..20 bytes, `:` at len-5, `.` at len-2; `ms < 6000` gives exactly 6 bytes.
- `seconds_tenths`: at least 3 bytes, `.` at len-2, a leading `-` iff `ms < 0`, exactly 3 bytes for 0 <= ms < 9950.
- `clip_order`: at most 3n words, each in -1..=n; a non-empty result starts with a flag (0 / 1) and ends with an index;
  for n == 1 the result is empty or exactly `[flag, 0]` with flag 0 iff the attachment is a scene frame.
- `frame_line`: at least 8 + len(name) + len(kind_text) bytes.
- The always-empty mutants `stamp_empty`, `sec_empty`, `line_empty` are rejected by `ensures`. `order_empty` passes
  the verifier and is caught by the cases: `Vec<String>` elements cannot be read in a contract (`foreign_owned_type`),
  so "a non-empty clip id gives a non-empty order" cannot be stated (GAP in NOTES).

## Intent / bug / accident

| behaviour | class | port |
|---|---|---|
| groups in first-seen clip order, members by time / cell number, stable on ties | intent | same |
| a clip with any sheet lists only its sheets (its frames are dropped) | intent (sheet replaces frames) | same |
| `Math.round` half up, clamp at 0 (a negative ms prints `0:00.0`) | intent | same |
| duration rounding follows the binary double (`(0.05).toFixed(1)` is "0.1", `(0.15).toFixed(1)` is "0.1") | accident, kept | same, exact |
| a negative duration prints `-0.0` for -1..-49 ms | accident, kept (unreachable: durations are >= 0) | same |
| a fractional `ms` (the TS takes any number) | host domain | KD-1: the entry takes i64 ms |
| an empty-string clipId is a key in the TS map | host domain | KD-2: "" means no clip id (Lair clip ids are never empty) |

The judge's spec column equals the TS column; KD-1 and KD-2 inputs are not fed (no case can express them).

## Results (2026-12-05)

Linux lane (default `--random 3000`): 19,779 cases (T 8,650 / A 11,129), 0 where the spec column differs from the TS,
rs/rust 0 and rs/llvm 0 unexplained differences. Mutants 30 / 30 killed (`--random 1000`): 19 detected by the cases,
11 rejected by the verifier (ensures 6, invariant_preserved 4, div 1). Structure: 9 fns, same names in the same order.

Perf (smoke, loaded; Mac, load average 12-15, 9 rounds, median, Pruv / hand):

| cell | rs/rust | rs/llvm | allocs per round (Pruv / hand) |
|---|---|---|---|
| order M (1,000 attachments x 200 calls) | 0.861 | 1.029 | 3,400 / 3,400 (rs/llvm 3,200) |
| order L (100,000 attachments x 2 calls) | 0.915 | 0.947 | 45 / 45 |
| stamp M (10,000 calls) | 1.014 | 0.805 | 10,000 / 10,000 |
| stamp L (1,000,000 calls) | 1.013 | 0.766 | 1,000,000 / 1,000,000 |

All cells are under 1.5x: smoke only, counted in REMEAS-n.

## Perf (PC Linux, REMEAS-5, K=5)

Measured 2026-12-05/06, tree a7aae6ab, `bench/l3` perf mode of run.py, 15 rounds where the harness takes a round count; WSL 1-min load 1.8-2.3 at run start. Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These numbers replace the earlier ones above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | order cell=L | 0.937 (0.914-0.955) | at or under hand |
| rs/rust | stamp cell=L | 0.558 (0.553-0.565) | at or under hand |
| rs/rust | order cell=M | 0.914 (0.896-0.923) | at or under hand |
| rs/rust | stamp cell=M | 0.551 (0.548-0.557) | at or under hand |
| rs/llvm | order cell=L | 0.857 (0.849-0.858) | at or under hand |
| rs/llvm | stamp cell=L | 0.586 (0.577-0.594) | at or under hand |
| rs/llvm | order cell=M | 0.910 (0.893-0.917) | at or under hand |
| rs/llvm | stamp cell=M | 0.580 (0.569-0.710) | at or under hand |
