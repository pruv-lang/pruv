# File-version listing decisions

Ported from Lair commit `8bd72631`, `src/backend/file-versions.ts`. The entries cover content equality, source truncation, request classification, count fill, per-key candidate selection and neighbour folding, the cross-key merge and first selection, and the current disk line.

`fold_plan` returns `[line_count, capped, base, counted_out]`, one word per scanned record, then five words per kept line `[head, kind, flags, source_count, wants_count]`. A plan word is the kept line index, `-1` for a skipped record or `-2` from the capping record onward. A base of `-2` selects the scan head, `-1` selects nothing, and a nonnegative base selects that record's predecessor.

| Decision | Encoding |
|---|---|
| KD1 | Flags use incomplete 1, unconfirmed 2, mixed 4, unrecorded 8 and app 16. The Node judge compares sets because TS insertion order is lost. |
| KD2 | The host interns digests as i64 IDs. State IDs are present 0, absent 1, unknown 2, gone 3 and no record -1. Link identity is separate and a missing digest is -1. |
| KD3 | The host supplies equal-format ISO timestamps, for which Lair's `localeCompare` agrees with byte order. Both implementations use bounded stable insertion and Pruv uses `str_cmp` (LMAPKG-G1). |
| KD4 | Line kinds in order are ai, app, outside, op, overlap, first and now. Owners in order are other, op and request. `request_kind` returns 0 for ai, 1 for overlap and 2 for overlap with an incomplete flag. |

The host resolves paths and keys, fetches checkpoints, reads Git and disk, interns digests, looks up before/predecessor records and app writes, and carries the count budget between keys. It owns the scan limit, newest selection, count I/O and retries, source IDs, timestamps, titles, and line construction. The count fill entry assumes the host already checked that a count was found. `now_rules` uses bit 1 for a present disk line and flag bits 8 and 16 for unrecorded and app. The merge's `more` is ORed with the host scan-limit and per-key cap signals. First selection uses the merge's own limit.

Pruv rejects `[Record]` with `type/type_argument` because arrays cannot hold records. The closest existing gap is LMAPJX-E1 (borrowed record entries). Owned `Vec<Record>` uses a different entry ABI (SPEC R-6p-8/R-6p-14). Both implementations therefore use parallel scalar slices. Rust uses `usize` positions, and Pruv uses `i64` because its vector indexes require it (SPEC R-6p-5, LMAPKG-S1).

The contracts pin fold layout and ranges, plus a single candidate with no predecessor. The merge proves output length, index ranges, first eligibility and existence when allowed, descending timestamp order, and input order for ties. The solver timed out on a global distinctness invariant and the earliest-first invariant. Top-100 membership, global distinctness, and earliest-first choice are checked through the Node oracle (LMAPJR-V1 / LMAPKF-C1). The scalar entries pin their exact decisions.

## Run

From the Pruv checkout, using an installed `pruvc`, Rust, clang and Node with `stripTypeScriptTypes`:

```sh
python3 bench/l3/versionfold/run.py
python3 bench/l3/versionfold/run.py --only cases --lair-copy /path/to/lair-8bd72631
python3 bench/l3/versionfold/run.py --only mutants
python3 bench/l3/versionfold/run.py --only perf --rounds 5 --reps 1000
```

Set `PRUVC_RS` to the compiler if needed and `PRUV_CLANG` to the LLVM toolchain's clang. The default runs structure, both backend judgments and mutants. The source-copy option reads `src/backend/file-versions.ts` at that path and checks each included line against the commit (LMAP-O). The perf smoke needs no Lair tree. It alternates hand and Pruv per round for fold M (200) and L (2,000) with equal neighbours, and merge L (1,000), reporting elapsed time and counted allocation/reallocation calls.

## Perf (PC Linux, REMEAS-10, K=5) — superseded by REMEAS-11 below

Measured 2026-12-06 on main 2e90513a, perf mode of run.py with 15 rounds; WSL 1-min load 1.0-1.0 at run start. Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These numbers replace the earlier smoke figures above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | fold-M (200 inputs) | 0.855 (0.850-0.869) | at or under hand |
| rs/rust | fold-L (2000 inputs) | 0.862 (0.833-0.867) | at or under hand |
| rs/rust | merge-L (1000 inputs) | 0.836 (0.824-0.851) | at or under hand |
| rs/llvm | fold-M (200 inputs) | 1.023 (0.978-1.038) | noise band (over median) |
| rs/llvm | fold-L (2000 inputs) | 1.057 (1.048-1.063) | over hand in every run |
| rs/llvm | merge-L (1000 inputs) | 2.902 (2.865-2.917) | over hand in every run |

## Perf (PC Linux, REMEAS-11, K=5)

Measured 2026-12-06 on main 2437b2e7, perf mode of run.py (15 rounds); WSL 1-min load 1.0-1.2 at run start. Ratio = Pruv / hand,
median (min-max) of the per-run ratios.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | fold-M (200 inputs) | 0.849 (0.801-0.902) | at or under hand |
| rs/rust | fold-L (2000 inputs) | 0.855 (0.836-0.858) | at or under hand |
| rs/rust | merge-L (1000 inputs) | 0.833 (0.832-0.873) | at or under hand |
| rs/llvm | fold-M (200 inputs) | 1.064 (1.034-1.071) | over hand in every run |
| rs/llvm | fold-L (2000 inputs) | 1.094 (1.062-1.123) | over hand in every run |
| rs/llvm | merge-L (1000 inputs) | 1.768 (1.741-1.801) | over hand in every run |
