# LMAP-HM Lair session import

The output oracle is Lair commit dc75b4738. The Rust and Pruv files start with
byte-for-byte copies of the corresponding LMAP-Z files in
[replyblocks](../replyblocks/README.md), from Lair 657ef63e. The three
reply-block sources are unchanged between those commits. The judge pins the
exact bytes of the five source files before evaluating their lines and
substitutes the host imports. The walk, usage selection, suggestions,
status, deduplication, title and attachment finishing exercise the original
conversion functions with observers and host stubs.

| Piece | Source lines in lair-import.ts | Rust lane | LLVM lane |
|---|---:|---|---|
| First line and body parts | 57–71 | Both | Both |
| Attachment names, storage prefix and result paths | 84–115 | Both | Both |
| Totals, usage deltas, sums, Claude and precedence | 120–140, 196–211 | All | All |
| Last timestamp and turn ownership | 163–190, 213–239 | Both | Last timestamp and scalar steer limit; walk off (LMAPHM-G1) |
| Suggestion selection and indexes | 247–249 | Both | Both |
| Reply body, join and status | 193, 244–259 | All | All |
| File and model indexes to append | 112–117, 144, 265–271 | Both | Both |
| Title selection | 274 | Both | Both |
| Attachment placement, note line and final text | 286–302 | All | All |

The host reads JSON and checks unknown values, maps fields to presence flags,
passes dates as comparable integers, handles ISO formatting and comparisons,
generates UUIDs and wire text, and raises import errors. The host also checks
absolute paths, calls decodeURIComponent and URLSearchParams, and chooses
the attachment text header. Usage arguments are nonnegative i64 fields with
the ranges in the contracts. Use the cached fields only when their presence
flag is true and the delta fields only when the cumulative delta is known.

| Rule | Difference from Lair |
|---|---|
| KD-1 | Import trim uses ASCII space and bytes 9–13. |
| KD-2 | A first-line cut at 80 or 300 UTF-16 units backs up before a split surrogate pair. |
| KD-3 | Usage accepts integers only. Oracle fixtures use JavaScript safe integers and include fractions to exercise exclusion. |
| KD-4 | Inherited LMAP-Z reply-block rules apply ASCII whitespace and cut before a split surrogate pair in report items. The ASCII rule covers the bullet test `chipBlock` runs between chips. |

The judge reports cases that differ from the original and match the spec.
A case can contribute to multiple KD counts when multiple edits affect it.

## Gap rows

| Gap | Handling |
|---|---|
| LMAPHM-G1: rs/llvm has no C ABI for a read Vec<String> parameter next to an inout array (the L-LG13 / LG-LLVM-4 rule admits read neighbours only). steer_or_turn gets unsupported_type. | The LLVM build makes steer_or_turn private in its temporary source. Its fixture cells and the LLVM walk perf cell are off. |
| LMAPDO-G1 / LMAPFJ-P1: set and map inserts take an owned String (LG-BORROWKEY not on this base). | Hand Rust copies the same keys. Lookups borrow the vector elements. |
| LMAPGH-P1 / LMAPGE-P1: element-length forall requires on Vec<String> add an entry loop. | Kept where a proof needs them. |
| LMAPHM-G2: the prover did not establish a growing prefix-sum bound for the body join. | Both ports check the String capacity before appending a fragment. The limit (1 TiB) is beyond any JavaScript string. |

The copied append helper bounds its buffer at 8 GiB, also beyond any
JavaScript string. reply_body returns early below 12 bytes: the shortest
delimiter line that splitReply accepts is that long, so no block can match.

## Run

From the repository root. The runner uses Python 3, Node 22.13+, rustc
and, for LLVM, clang. All generated files go in a temporary subdirectory of
this benchmark. Specify PRUVC_RS for a prebuilt compiler and PRUV_CLANG to
choose clang. With no --lair-copy, the judge sources come from git show in
the local Lair repository pinned to dc75b4738.

~~~sh
python3 bench/l3/lairimport/run.py --lair-copy bench/l3/lairimport/_lair
python3 bench/l3/lairimport/run.py --lair-copy bench/l3/lairimport/_lair --only cases --hand-only
~~~

Use --only cases, --only mutants or --only perf for a single phase. The
--seed, --random and --rounds defaults are 2026, 700 and 11. Perf alternates
hand and Pruv and reports median Pruv/hand ratios for the 10,000-message
walk and 10,000-path duplicate-heavy scan.

## Verified (PC Linux)

`run.py --lair-copy ...` with `--seed 2026 --random 700 --rounds 11`, compiler
built from this tree. The 108 function names appear in the same order in both
ports.

| Run | Cases per implementation | Unexplained | Known |
|---|---:|---:|---:|
| rs/rust | 1,625 | 0 | 102 |
| rs/llvm | 1,543 | 0 | 101 |

All 12 mutants were killed, six by verification and six by the judge.

Perf is a smoke run only (not accepted, owed to REMEAS-n), median Pruv/hand:

| Cell | rs/rust | rs/llvm |
|---|---:|---:|
| L walk, 10,000 messages | 0.984 | off (LMAPHM-G1) |
| M files, 10,000 paths | 1.013 | 0.653 |

## Perf (PC Linux, REMEAS-6, K=5)

Measured 2026-12-06, tree df12298f (main 901fe8c7 plus the lairimport harness line), `bench/l3` perf mode of run.py, 15 rounds where the harness takes a round count; WSL 1-min load 1.5-1.8 at run start. Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These numbers replace the earlier ones above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | L walk | 1.008 (0.969-1.026) | noise band (over median) |
| rs/rust | M files | 1.020 (1.017-1.031) | over hand in every run |
| rs/llvm | M files | 0.646 (0.630-0.677) | at or under hand |

## Re-pin to Lair dc75b4738 (LMAP-XJ, 2026-12-10, PC Linux)

Only `chipBlock` changed among the five sources; the 261 fixed texts of replyblocks run through `suggestions`,
`suggestion-source` and `reply`. Cases: 2408 on rs/rust (106 known) and 2326 on rs/llvm (105 known), 0 unexplained.
Mutants 14/14. Perf smoke, Pruv / hand: rs/rust L walk 1.031, M files 1.016; rs/llvm M files 0.615.
