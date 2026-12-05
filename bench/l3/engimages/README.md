# LMAP-EI: engine image limits, image picks and the attachment notice (Lair engine-images.ts)

Hand Rust and a Pruv port with the same fns in the same order, judged by Node on the exact Lair lines at
**654d6c67**, on both back ends (rs/rust, rs/llvm).

## Pieces

| Lair 654d6c67 `src/backend/engine-images.ts` | port | entry |
|---|---|---|
| l23 `PNG_JPEG_WEBP_GIF`, l24 `PNG_JPEG` | byte compares to mime codes 1..4, `wide_types(engine)` | `image_mime(engine: i64, name: str) -> i64` |
| l35-41 `ENGINE_IMAGE_INPUT` | one fn per field, keyed by an engine code | `max_bytes`, `max_total`, `max_count` (`-> i64`, -1 absent), `by_path`, `sure_vision` (`-> bool`) |
| l45-56 `attachmentNotice` | two index loops over an `ai` flag column, one owned builder with a JSON escaper | `attachment_notice(names: Vec<String>, paths: Vec<String>, modes: [i64], ai: [i64], notice: str, notice_ai: str, clips: str) -> String` |
| l58-62 `takesImage` | `image_mime != 0` | `takes_image(engine: i64, name: str) -> bool` |
| l64-67 `skipsOcr` | `sure_vision && takes_image` | `skips_ocr(engine: i64, name: str) -> bool` |
| l69-104 `acpImageBlocks`, the checks before the read (l74-81) | per attachment verdict: -2 stop, -1 skip, else the mime code | `acp_step(engine, count, total, name: str, length) -> i64` |
| l69-104 the whole pick when every byte count is the pre-read size | the kept indices in order | `acp_pick(engine: i64, names: Vec<String>, sizes: [i64]) -> Vec<i64>` |
| l88-101 the checks after open (stat size, read bytes, total cap) | 1 take, 0 skip | `acp_after_read(engine, total, size, read) -> i64` |

Codes: engines 1 claude, 2 codex, 3 kiro, 4 opencode, 5 qwen, 6 grok, any other code has no entry (0 agy, 7 cursor,
8 gemini, -1, 9 ..); mimes 0 none, 1 image/png, 2 image/jpeg, 3 image/webp, 4 image/gif; modes 0 reference, 1 copy.
Not ported (host): file open / stat / read, `Buffer.alloc`, base64, the abort signal, the mime strings, the engineText
texts (`notice`, `notice_ai` params) and `clipNotice` (the `clips` param, LMAP-DK's port). harness.rs's `blocks!` is
the host half of `acpImageBlocks`: per attachment `acp_step`; a copy is taken as is; a file skips when open fails, else
reads `min(avail, min(stat, max_bytes) + 1)` bytes and asks `acp_after_read`. The judge runs the whole TS
`acpImageBlocks` / `attachmentNotice` with a fake `open` / `Buffer` that carry byte counts, so the cases compare the
picked blocks (index, mime, bytes) and the full notice text.

Files: `hand/engimages.rs` (hand Rust), `root.pruv` + `pruv.json` (Pruv), `judge.mjs` (Node on the Lair lines),
`harness.rs` (cases + perf), `run.py` (runner).

## How to run

```
PRUVC_RS=<release pruvc> python3 bench/l3/engimages/run.py               # structure, cases, mutants, perf
python3 bench/l3/engimages/run.py --only cases|mutants|perf [--lair-copy DIR] [--seed N] [--random N] [--rounds N]
bash work/gate/linuxrun.sh -C <checkout> -- 'python3 bench/l3/engimages/run.py --only cases --lair-copy <dir in tree>'
```

`cases` needs Node 26 (type stripping) and the Lair checkout (`git show 654d6c67:<file>`), or `--lair-copy DIR`
holding `src/backend/engine-images.ts`. The range l8-104 (97 lines) is asserted by line number, first line and sha256
before `lair.ts` is written. Perf runs on the Mac.

## Design

- Unit choice (ASCII lower is exact): the TS lower-cases the whole extension (`toLowerCase`, full Unicode) and looks it
  up in the tables. Every table key is ASCII, and no non-ASCII char lower-cases to an ASCII letter of the keys
  (`p n g j e w b i f`; U+0130 `İ` lower-cases to `i` + U+0307, two code points, so it never matches either), so a
  per-byte ASCII lower inside the compare gives the same hit set. No lowered copy is made.
- `extname` is Node's posix algorithm (`ext_span`, one backward byte loop with startDot / startPart / end /
  matchedSlash / preDotState); `/` and `.` are ASCII, so the byte span is the UTF-16 span mapped 1:1.
- `attachmentNotice`: `filter` + `map` + `JSON.stringify` become one builder: literal keys, a `push_json` escaper (`"`,
  `\`, `\b \t \n \f \r`, other controls `\u00XX` with lower-case hex, the rest copied as UTF-8 bytes).
- `acpImageBlocks`: `copies?.get(file.id)` becomes the host passing the copy length as the length; exceptions (open
  fails) are the host's skip. `acp_pick` is the pick for inputs whose byte counts equal the pre-read size (copies, or
  files read as stated); mixed reads go through `acp_step` / `acp_after_read` in the host loop.
- Inputs per field (LMAPAM-P1): names / paths `Vec<String>`, modes / ai `[i64]`.
- `push_group` has a room guard (returns the builder as is when one more item could pass 2^39 bytes); it is never
  taken below that size and the hand has no such check (the catalog pushes need a proven length bound).

## Contracts

- `max_bytes`, `max_total`, `max_count`: the exact value per engine, -1 for every code without that field.
  `has_limit`, `by_path`, `sure_vision`, `wide_types`: `result ==` the code set.
- `lower`: A..Z gives +32, every other byte is unchanged. `ext_span`: 0 <= a <= b <= len, a non-empty span starts at `.`.
- `image_mime`: 0..4, 0 without an entry, <= 2 (png / jpeg) for qwen and grok. `takes_image` / `skips_ocr`: false for
  engines without an entry / without sureVision.
- `acp_step`: -2..4 and never 0; -2 exactly when kiro has 10 blocks; a take implies the engine's size cap and total
  cap (exact values); -1 without an entry. The inclusive boundary (`== maxBytes`, `== maxTotal` is a take) is pinned
  in `acp_after_read`'s reverse direction and by the cases (`size_eq`, `total_eq`).
- `acp_after_read`: 0 / 1, and for each engine 1 exactly when `size <= maxBytes && read <= size && total + read <=
  maxTotal` (both directions, so always-0 and always-1 are rejected).
- `acp_pick`: at most n strictly increasing indices in 0..n, at most 10 for kiro, none without an entry.
- `push_json`: between len + 2 and len + 6 * len(value) + 2 bytes. `attachment_notice`: '' without attachments; with
  attachments and a non-empty clip text, at least len(clips) + 2 bytes (always-empty is rejected).
- Gap: `image_mime` / `takes_image` returning 0 / false for every name passes the contracts (`mime_none` is caught by
  the cases). Pinning a hit needs a concrete name through `ext_span`'s loop, and a fn with a `str` param cannot be
  called in a contract (see NOTES).

## Intent / bug / accident

| behaviour | class | port |
|---|---|---|
| kiro's count cap stops the loop (`break`), later images are not looked at | intent | same (-2) |
| the total cap skips that image and goes on (`continue`), a later smaller one can still fit | intent | same |
| caps are inclusive (`size > maxBytes` skips, `== maxBytes` is taken) | intent | same |
| the pre-read check uses the stale `file.size`, the post-read check the stat size and the bytes read | accident, kept | same (`acp_step` then `acp_after_read`) |
| `read > maxBytes` after `size <= maxBytes` and `read <= size` is implied | accident (dead re-check), kept | same |
| a dot-file name (`.png`) or `..png`-style names follow Node `extname` (`.png` has no extension) | intent (Node) | same |
| PNG_JPEG engines (qwen, grok) refuse webp / gif | intent | same |
| a lone surrogate in a name / path (JSON.stringify writes `\udXXX`) | host domain | KD-1: UTF-8 `str` cannot carry one |
| Windows Lair runs `path.extname` as win32 (`\` and drive letters separate) | host domain | KD-2: posix; names are base names |
| a non-integer, negative or NaN size / total | host domain | KD-3: i64 bytes in 0..2^53 |

The judge's spec column equals the TS column; KD-1..KD-3 inputs are not fed (no case can express them).

## Results (2026-12-05)

Mac (default `--random 3000`): 13,181 cases (F 11 / I 3,605 / P 3,454 / Q 3,089 / N 3,022), 0 where the spec column
differs from the TS, rs/rust 0 and rs/llvm 0 unexplained differences. Mutants 32 / 32 killed: 20 detected by the
cases, 12 rejected by the verifier (ensures). Structure: 22 fns, same names in the same order.

Perf (smoke, loaded; Mac, load average 15-41, 5 rounds, median, Pruv / hand):

| cell | rs/rust | rs/llvm | allocs per round (Pruv / hand) |
|---|---|---|---|
| takes L (100,000 names) | 0.770 | 0.765 | 0 / 0 |
| pick M (1,000 calls x 12 attachments) | 0.966 | 0.958 | 1,976 / 1,976 |
| pick L (100,000 calls x 12 attachments) | 1.170 | 0.933 | 197,398 / 197,398 |
| notice L (10,000 calls x 8 attachments) | 1.007 | 0.921 | 80,000 / 80,000 |

All cells are under 1.5x: smoke only, counted in REMEAS-n.

## Perf (PC Linux, REMEAS-5, K=5)

Measured 2026-12-05/06, tree a7aae6ab, `bench/l3` perf mode of run.py, 15 rounds where the harness takes a round count; WSL 1-min load 2.0-2.0 at run start. Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These numbers replace the earlier ones above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | notice cell=L | 0.974 (0.933-0.987) | at or under hand |
| rs/rust | pick cell=L | 1.162 (1.148-1.168) | over hand in every run |
| rs/rust | takes cell=L | 1.096 (1.067-1.139) | over hand in every run |
| rs/rust | pick cell=M | 1.056 (1.037-1.069) | over hand in every run |
| rs/llvm | notice cell=L | 0.845 (0.829-0.860) | at or under hand |
| rs/llvm | pick cell=L | 1.227 (1.205-1.245) | over hand in every run |
| rs/llvm | takes cell=L | 1.011 (0.976-1.025) | noise band (over median) |
| rs/llvm | pick cell=M | 1.034 (1.017-1.037) | over hand in every run |
