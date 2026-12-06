# LMAP-QS: handoff text building (Lair 5f14b25b)

This folder ports the pure text and ordering parts of Lair `src/backend/handoff.ts` (Lair commit `5f14b25b`, repo
`~/Projects/lair`). Ported:

- `sent`, `strip` (LEADING_CONTEXT), `firstLine`, `statusLine`, `toolSummary`, `changedFiles`, `reportLine`, `oneLine`
- `askedLines`, `turnBlock`, `clip`, `retainedLines` (with RETAIN), `turnUserText`
- `restartDocLines`, `restartDocumentsFit`, `pickRecent`, `layout`, `buildHandoff`

`buildHandoff` covers the full and delta modes and the summary-source path. It does not cover the `restart` and
`imported` blocks, which are passed as absent.

These parts stay with the host and are not ported:

- `summaryScope`, `summaryInput`, `dropImported`, `cleanSummary`, `restartLines`
- `existsSync`, `asyncReplyDisplay`, `clipNotice`, `engineLabel` / `originLabel`, `withJosa`
- The language table, and the choice of which field holds an approval target

The host passes in the results of these as `gone: bool`, display text, a clip notice string, engine labels and
`Approval.target`.

Labels are borrowed: the host picks the language and passes one `Labels` value. Its fields are the English
`handoff.en` table of `src/shared/engine-text.ts` and `REPORT_HEADINGS.en` of `src/shared/reply-blocks.ts`, split into
pieces around each template's arguments. `judge.mjs` puts the pieces of `labels.json` back into the templates and
checks that the result equals the table text.

## Files

| File | What |
|---|---|
| `hand/handoffbuild.rs` | Hand Rust. Uses enums (`Mode`, `Status`, `SteerStatus`, `ToolStatus`, `ApprovalKind`, `ApprovalStatus`, `ChangeKind`, `FileMode`, `DocSource`) and a `Turn` struct of `&str` with `Vec` / `Option` fields. Returns `Result<String, TooLarge>`. Walks bytes as `u8` / `usize`. |
| `root.pruv` | The Pruv port: the same pieces, with the entry rows below. |
| `pruv.json` | Manifest. |
| `labels.json` | The English label pieces, in the order of the `Labels` fields. |
| `harness.rs` | Parses case lines into the hand structs and flattens them into Pruv rows. Prints both lanes the same way. Also has a `perf` mode with a counting allocator, peak heap and RSS. |
| `judge.mjs` | Node judge. Runs the Lair lines (`lair.ts`) and the port's byte rule (`spec.ts`). |
| `run.py` | Build, cases, mutants and perf. The build uses `--proof-cache` and `--module-cache`, and links rs/llvm through `llvm_lto.bench_link_args`. |

## Lair lines judged

These were re-verified against `git show 5f14b25b:...`. run.py asserts the first line of each range and the source
lines it takes from the other two files.

| Piece | Lines |
|---|---|
| constants, `LEADING_CONTEXT`, `RETAIN`, `TOOL_KINDS`, `sent`, `strip`, `HandoffTooLargeError` | handoff.ts 21-67 |
| `firstLine` .. `retainedLines`, `turnUserText` (incl. `askedLines`, `clip`, `turnBlock`) | handoff.ts 69-253 |
| `restartDocLines`, `restartDocumentsFit` | handoff.ts 271-290 |
| `pickRecent`, `layout`, `buildHandoff` | handoff.ts 334-409 |
| `handoff.en` table | engine-text.ts 1078 up to the `  } },` that closes it (80 lines) |
| `handoffOpen` / `handoffClose` | engine-text.ts 38 |
| `REPORT_HEADINGS.en` | reply-blocks.ts 14 |

The judge puts a small prelude in front of these lines. It holds host stand-ins (`existsSync` = path does not start with
`/gone`, the identity for display, origin and josa, and `clipNotice` read from the attachments array) and the byte
helpers used by `spec.ts`.

## How to run

```
python3 bench/l3/handoffbuild/run.py                      # cases, mutants, perf (both back ends)
python3 bench/l3/handoffbuild/run.py --only cases [--seed N] [--random N]
python3 bench/l3/handoffbuild/run.py --only mutants [--mutant NAME]
python3 bench/l3/handoffbuild/run.py --only perf [--rounds 9] [--sizes 200,2000]
python3 bench/l3/handoffbuild/run.py --lair-copy DIR      # DIR/src/{backend/handoff.ts,shared/engine-text.ts,shared/reply-blocks.ts} at 5f14b25b
```

The run generates about 2290 cases (seed 1, `--random 2000`): boundary pins plus random inputs.

The pins cover:

- `clip` limits around the head share, the note length and 1/2/3/4-byte cuts
- `restartDocumentsFit` exactly at the edge (+-1 byte), with 1, 119, 120 and 121 documents, for new work and restarts
- Retained lines of 499-504 bytes in four char widths, and a cut line against its own `…` copy
- Every steer, approval kind and status, 10 and 11 questions, and repeated questions
- 150-170 long decision lines (TOO_LARGE), a single turn over the limit, and summary sources (afterIndex -1 / 0 / mid / past end, short / over 16000 bytes, skipped)
- A failed turn whose error's first line is 198-203 bytes (the `firstLine` 200-byte cut), and a summary source whose length puts the room left for recent turns at exactly 10000 +-6 bytes (`SUMMARY_MIN_RECENT`)

The random inputs build turns with text in Korean, é, emoji and `…`, RETAIN lines, both matching and not matching
`명시.{0,10}제약`, and LEADING_CONTEXT variants: case, unclosed, and not leading.

Both back ends run the hand lane and the Pruv lane against `spec.ts`. The run fails on any difference.

## Known differences (KD)

- **KD-1:** text is UTF-8 and every length, limit and cut is in bytes. Lair counts UTF-16 units. A head cut floors to a
  char boundary and a tail cut ceils to one. `spec.ts` is `lair.ts` with `.length` / `.slice` replaced by `B` /
  `HEAD` / `TAIL` at the 18 places listed in `SPEC_EDITS`. Hand and Pruv are judged against `spec.ts`. run.py counts
  the cases where `lair.ts` and `spec.ts` differ (628 of 2288 at seed 1).
- **KD-2:** `\s` and `trim()` in JS also strip Unicode spaces. The port strips ASCII whitespace only (`\t \n \v \f \r`
  and space). The generator emits ASCII whitespace only. U+2028 appears only inside multi-line prompt, reply and steer
  text, where it reaches the RETAIN `.` walk; there the port matches Lair exactly.

RETAIN and LEADING_CONTEXT are byte scans with no KD:

- `명시.{0,10}제약` walks at most 10 UTF-16 units: a 4-byte char counts as 2 units, and the walk stops at `\n`, `\r`,
  U+2028 and U+2029.
- The `/i` flag without `u` folds only ASCII letters in `<lair-context>`.

## Entries and proof

Hand Rust walks bytes as `u8` and `usize` and never widens them to `i64` (LMAPHE-S1).

The Pruv entries require only the range they read:

- `len(labels) > 0` and `len(texts) > 0` everywhere
- `len(turns) > 0` for `turn_block` and `turn_user_text`
- `0 <= limit` for `clip`

There are no per-element `forall` requires. Each row's `[lo, hi)` index range is clamped at run time; a bad range reads
as empty.

## Shape differences (Pruv vs hand)

Hand Rust is not reshaped for any of these. Each one has a row in `work/lgapplan/GAPS.md`.

- **LMAPQS-G1:** Entry records hold no enum, `Option`, `Vec` or nested struct fields (LMAPQL-G1, LMAPKW-G1,
  LGOWNOUT-L1).
  - The turn tree is flattened into per-kind row Vecs (`TurnRow`, `AttRow`, `RefRow`, `SteerRow`, `ApprovalRow`,
    `QuestionRow`, `ToolRow`, `ChangeRow`, `DocRow`) with `[lo, hi)` ranges.
  - Enum fields are `i64` codes, converted to the Pruv enums at the top of root.pruv.
  - `Option` fields are `(has, value)` pairs.
  - `Mode` is a `delta: bool`, and the summary source is flattened into parameters.
  - Only the harness converts.
- **LMAPQS-G2:** `Labels` passed by value or by ref does not build on rs/llvm, so it is a one-element `Vec<Labels>`.
- **LMAPQS-G3:** turn texts that the retained set borrows across turns live in one `texts: Vec<String>` pool indexed by
  row fields (index 0 = ""). A row String field cannot be borrowed into a set that outlives the row loop (LMAPIS-P1,
  LMAPJW-P1/P2).
- **LMAPQS-G4:** `HandoffTooLargeError` is `Option<String>` (`None` = too large). There is no `Result` with a unit
  error type on the entry (LMAPQL-G2).
- The `retainedLines` entry returns the retained-zone text instead of `{decisions, files}`. A struct of two `Vec<String>`
  cannot be returned (LMAPQL-G3).
- `pickRecent` is lazy in both lanes, as in Lair: it builds turn blocks newest first and stops at the first one that does not fit. Pruv reuses one scratch String for the block and copies the kept block into an exact-size String.
- RETAIN and the line split in Pruv use the `find_byte` builtin (memchr) for the lead byte, like the hand's `contains` / `split`.
- `pickRecent` sorting: there is no `sort_by` in the hand version either. Lair keeps turns in order and walks newest
  first, so neither side sorts. The dedupe sets are `HashSet<ref str>` views in both lanes. `bench/l3/lib/ordset.pruv`
  is not used (LMAPHS-G1, LMAPKI-C1).

Other cited gaps: LMAPJF-P1 (String push growth), LMAPQL-G4 / G7 (per-entry recompute), LMAPAH-G1 (`str` slices as
views).

## Perf (smoke)

`run.py --only perf` runs each lane in its own process and prints the median time, allocs per round, peak heap and
RSS. M is n=200 turns and L is n=2000 turns; `clip` L is 1 MiB.

The cells are:

- `build_handoff`: no summary source
- `build_handoff_summary`: a source after n/2
- `retained_lines`
- `clip`: limit 70 000
- `turn_block_tiny`: 1000 small turns per round, measuring per-call overhead (LMAPJE-P1, LMAPJP-P1)

Results and the GAPS rows for cells over 1.0x are in `work/lmapqs/REPORT.md` (main tree).
