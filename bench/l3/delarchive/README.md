# Delegation archive decisions

The Node judge checks source excerpts line by line at Lair `8bd72631` and runs them with a fake table. It compares reads, put items, the return value, and the delegation rows after the call, including a simulated put failure.

| Piece | Lair source at `8bd72631` | Port |
| --- | --- | --- |
| Preview limit and cut | `src/backend/delegation-texts.ts` 21, 77, 97 | `task_preview_chars`, `task_preview_end` |
| Active turns | same file, 34–38 | `running_turn_rows` |
| Delegations to retain | same file, 41–43 | `keep_delegation_rows` |
| Text and eligibility | same file, 46–64 | `movable_mask`, `movable` |
| Pick, read, and merge | same file, 70–92 | `pick`, `read_before`, `merge_mask` |
| Marks after put | same file, 94–103 | `archived_flags` |
| Pending delivery | `src/backend/run-record.ts` 38–42 | `delivery_pending`, copied unchanged from [dqpreds](../dqpreds) |
| Input and saved record types | `src/shared/contracts.ts` 47–49, 638 and `src/backend/store.ts` 6013 | Session membership and text columns |

The ports use parallel columns and borrowed UTF-8 views. Empty turn strings represent absence. The correction-defined bit is independent of the string's truthiness. Status codes are running, completed, failed, timeout, stopped, interrupted, unknown (0–6). Row flag bits 0–4 are canceled, corrected, correction turn defined, scheduled apply, and archived task. Pick bits 0–4 select result, partial result, activity, attempts, and task. Temporary sessions and storage errors return an empty pick vector. Marks use bits 0–3 for result, partial result, activity, and task.

Turn rows and session groups preserve first-insertion order. Each session group uses the last session's membership. Merge sources are 0 absent, 1 before, and 2 texts or merged attempts. A merged cell stores the two source row indexes (`-1` for absence) followed by reply and partial-reply sources. The last qualifying duplicate supplies its whole text cell. The host handles table calls, mutation, deletion, errors, and time.

Contracts pin scalar masks and limits, the ASCII preview boundary, rejection conditions, output lengths and row bounds, and merge head sources. Entry shape checks use column lengths, with offset bounds checked where consumed. The judged offsets are consecutive ranges with a leading zero. The judge checks string-dependent selection, map order and last-wins behavior.

| Difference | Spec check |
| --- | --- |
| KD-1 | Lair's UTF-16 slice can leave a high surrogate at the cut. The judge independently checks the byte end of the longest whole-character prefix within 300 UTF-16 units, then checks the exact Lair prefix before accepting this difference. |

The ports have 17 functions in the same order. The public eligibility entry takes string columns and builds local sets under R-6g9-22 and R-6e-27. Columns and index results follow LGOWNOUT-L1 and LMAPGI-G1. Merge stores indexes in a map, with no tuple-element replacement (LMAPGN-G1). Loop decisions stay out of postcondition calls (LMAPGS-E1). LMAPDT-G2 prevented proving that insertion into a set known only to have length zero is fresh. The differential cases pin non-empty turn and session groups and successful eligibility. String elements use borrowed views or direct arguments (LMAPFA-G1). Entries have read-only columns and owned outputs (LMAPHM-G1). LMAPHS-G1 concerns substring search. The preview uses a UTF-8 byte walk.

Run from this directory with Python 3, Node with TypeScript type stripping, Rust, and Clang.

```sh
python3 run.py --only structure
python3 run.py --only cases --lair-copy /path/to/pinned/lair
python3 run.py --only mutants --lair-copy /path/to/pinned/lair
python3 run.py --only perf --rounds 7
```

The pinned copy holds the four `src/` files in the table. With a local Lair checkout, omit `--lair-copy` to read the pinned files with Git. Set `PRUVC_RS` to the compiler from the current Pruv base, or use the existing release binary. When neither exists, the runner builds it offline under `work/`. Keep generated work, including pinned Lair copies, out of commits. Perf cells use `--cells name:rows:running:calls`, comma-separated. The defaults cover large pick, tiny movable, and medium merge. Counts include allocations and reallocations.
