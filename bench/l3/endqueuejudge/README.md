# endqueuejudge (LMAP-FT)

Port of 14 run-end and send-queue decisions from Lair `src/backend/run-end.ts` at `5d1a968f`.
`hand/endqueuejudge.rs` and `root.pruv` share per-field parameters, loop order and result buffers.

| Lair function | Entry points | Host keeps |
| --- | --- | --- |
| 1. `setProgress` | `progress_i18n_code` | Writing the progress text and setting or deleting the key. |
| 2. `withNoteBlocks` | `next_note` | Redaction and parsing; candidates are returned one at a time, newest first. |
| 3. `isLocalInputOverflow` | `overflow_code` | Failure classification and the message. |
| 4. `settleTurnFailure` | `status_code`, `error_i18n_code`, `cause_code` | Error type checks, then updating status, progress, error and reply. |
| 5. `autoOrigin` | `origin_chain`, `human_steer`, `origin_code` | Reading the chain end id; asking about a reservation only on code 3. |
| 6. `turnEndNotice`, `failedNoticeI18n` | `notice_kind`, `notice_flags`, `result_body_code`, `failed_i18n_code` | First line, translation arguments, notice assembly. |
| 7. `queueHoldAfter`, `stoppedHold` | `hold_after`, `hold_text`, `hold_key`, two `recovery_*_reason` | Building the hold object. |
| 8. `queuedOnlyAfterEnd` | `queued_only_after_end` | End time, states, delivery flags, accept times. |
| 9. `releaseHoldText`, `holdForRecovery` | `release_hold`, `hold_for_recovery` | Updating the returned indexes. |
| 10. `cancelRecoveryIn` | `cancel_recovery` | Recording the cancel at the returned index, changing hold text, deleting the reservation. |
| 11. `waitingSendRefusal` | `refusal_code` | Error and translation arguments for the code. |
| 12. `takeQueueBatch` | `batch` | Origin and budget equality codes, UTF-16 lengths, attachment counts. |
| 13. `queuedTurnSpec` | `head_item`, `ai_written_all`, `spec_flags`, `attach_dedup`, `text_join` | Assembling the head item and optional fields. |
| 14. `supersedePendingPlans` | `supersede` | Marking the returned plans as superseded. |

## Running

```sh
python3 bench/l3/endqueuejudge/run.py --only cases
python3 bench/l3/endqueuejudge/run.py --only mutants
python3 bench/l3/endqueuejudge/run.py --only perf --rounds 5
```

Needs the supervisor tool setup and a Node with `node:module.stripTypeScriptTypes`. `--lair-copy DIR` names a source
tree holding the pinned files; without it they are read with `git show` from the local Lair repository. `--seed` and
`--random` control the random cases.

`judge.mjs` checks the pinned source lines, strips types and runs the Lair code. Parsing, redaction, first-line,
display, error classes and translation objects are stand-ins in the judge. Batch equality codes come from the real
`sameSentFrom` and `sameBudgetRef`; automatic origin uses the real `deliveryOnly`.

## Premises and differences

- Field vectors have equal lengths. Turn and attachment ids are valid UTF-8. Turn ids in a chain are unique and the
  start index is valid. An odd `origin_chain` result means the host uses the unfound id the end turn points to.
- Accept and end times are ASCII ISO strings. Date order uses `later`, which calls `str_cmp` (LMAPDR-G1). The overflow message check reads UTF-8 bytes. Batch
  character limits are UTF-16 code unit counts computed by the host.
- The origin id of `release_hold` is not empty; an empty hold id means absent.
- The attachment result is ordered by first appearance of each id and holds the index of its last appearance.
- `text_join` takes at most 1,048,576 texts and stops before a text longer than 524,288 bytes (the same guard is in the
  hand Rust; see LMAPEZ-C1). Both bounds are far above Lair's batch limit and the judge does not reach them.
- `batch` takes at most 2^39 items and `attach_dedup` at most 2^40 ids.

## Proof limits

Cases and mutants cover what the contracts do not state.

- `release_hold`: results are sound and ordered, and a matching last item is always included. Completeness over all
  earlier items was not preserved across the loop (solver resource limit with two `string_eq` terms).
  `hold_for_recovery` and `supersede` have full completeness.
- `attach_dedup`: results are in range, non-empty exactly for non-empty input, and include the last index. Coverage of
  every id, "no later equal id" and first-appearance order are not stated (map membership is not carried across the
  loop).
- `batch`: results are pending and in range, empty exactly when nothing is pending, deliveries come last with
  `user_first`, and a merged result stays within 16 files and 50,000 units (separators not counted in the contract).
  That the result is the longest such prefix is not stated.
- `origin_chain`: an odd result names a turn whose next id is not in the list, and an end other than the start is named
  by some next id. That the end is reached by following the chain in order is not stated.

## Gap rows

- LMAPEZ-C1 / LGCF-L1: a runtime-checked pub `requires` cannot read a `Vec<String>` element length on rs/llvm, so
  `text_join` uses a run-time length guard mirrored in the hand Rust.
- LMAPDT-G2 family: dedup membership facts (`attach_dedup`).
- LMAPFA-G1: `push_text` and `own` helpers exist because a `Vec<String>` element is usable only as a direct argument;
  `push_text` is mirrored in the hand Rust.
- Smoke only (PC Linux, 5 rounds, run twice; not counted numbers). rs/llvm `attach_dedup` n=100,000 was 1.36x and
  1.74x hand while rs/rust was 1.01x and 0.99x on the same source, so the split is in the rs/llvm lane: LGLLVM6-V1 /
  LMAPFB-P1 (the typed entry scans every `Vec<String>` element length; would use LG-LLVM-DEBT-3) and LGMAPL2-M1 /
  LMAPDO-G1 (owned-key map). The share of each was not measured. This rs/llvm cell stays off the gate.

## Status

rs/rust and rs/llvm verify and build; 21,408 fixtures pass on both lanes with 0 unexplained differences; 4 of 4 mutants
are killed.

## Perf (PC Linux, REMEAS-2, K=5)

Measured 2026-12-05 on tree 9b1fc918, `run.py --only perf` 5 times with 15 rounds per run. Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These counted numbers replace the earlier Mac and smoke numbers above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | origin_chain n=10000 | 1.117 (1.107-1.341) | over hand in every run |
| rs/rust | batch n=100000 | 1.041 (0.961-1.113) | noise band (over median) |
| rs/rust | attach_dedup n=100000 | 1.040 (0.934-1.098) | noise band (over median) |
| rs/llvm | origin_chain n=10000 | 1.108 (1.104-1.177) | over hand in every run |
| rs/llvm | batch n=100000 | 1.058 (0.964-1.091) | noise band (over median) |
| rs/llvm | attach_dedup n=100000 | 1.388 (1.307-1.737) | over hand in every run |
