# runrec (LMAP-UM): run-record pure decisions

Port of the pure half of Lair `src/backend/run-record.ts` at commit `e462eb0f9`: `holdAbove`, `markDelivered` /
`markChildDelivered` / `attemptExtra` / the delivery-attempt cap, `storedReceiptMatchesSend`, `receivedRequest`,
`judgeSendBeforeRun`, `pruneChildResults`, `mergeCrossEdits`, the per-item decisions of `noteCrossEdits`
(`cross_lines`) and the text parts of `mentionedFiles` (link / plain path scans, `pathShaped`, `hasExtension`,
network test, found / decoded verdicts, Hangul strip).
Not ported (host): `statSync`, `percentDecodedPath`, `samePath`, `structuredClone`, `JSON.parse`, the store callbacks
(`save`, `pendingResult`, `changed`), the writes and every message. The host passes `insideKey` strings for `within`.

- `hand/runrec.rs`: hand Rust written first (`u8` / `usize` byte walks). `form.pruv` / `hand/form.rs`: unchanged copies
  from pathcmp (via wsfolder) for `within_key`.
- `root.pruv`: the Pruv port, same fns in the same order (54 fns, 21 pub), verified on rs/rust and rs/llvm.
- Entries: `hold_above`, `mark_delivered`, `mark_child_delivered`, `attempt_extra`, `attempts_dropped`, `identifier_ok`,
  `same_ids`, `receipt_matches`, `received_request`, `judge_send`, `prune_child_results`, `merge_cross_edits`,
  `cross_lines`, `path_shaped`, `has_extension`, `is_network`, `keep_found`, `decoded_verdict`, `link_paths`,
  `plain_paths`, `hangul_stripped`.
- Redesigns forced by entry shapes: enum payloads are named; `Vec<enum>` entry params are parallel `Vec<bool>`;
  `Option<record>` local returns are `take out: Vec<T>` helpers; a `HashSet` cannot be in an entry signature, so sets are
  built inside. `mentionedFiles` keeps the stat table on the host (`Stat` enum in, verdict out).
- Known differences: none. The judge runs the exact Lair lines (23 pieces, 235 lines; run.py checks each is a run of
  lines of the copy) plus the real `withinPath` / `insideKey` of `path-compare.ts`.

## Run

```
PRUVC_RS=<release pruvc> python3 bench/l3/runrec/run.py                  # structure, cases, mutants, perf
python3 bench/l3/runrec/run.py --only cases|mutants|structure|perf
python3 bench/l3/runrec/run.py --only cases --lair-copy <dir>   # dir holds src/backend/run-record.ts and path-compare.ts at e462eb0f9
```

## Result (PC Linux WSL)

- cases: 16084 on rs/rust and rs/llvm, 0 unexplained differences (hand and Pruv both equal the Lair lines).
- mutants: 28/28 killed. Structure: 54 fns, 21 pub, diff vs hand = 0.

## Perf smoke (PC Linux WSL, 9 alternating rounds, medians; ratio = Pruv / hand)

| cell | calls | rs/rust | rs/llvm | allocs Pruv/hand |
|---|---|---|---|---|
| mention_M (200 paths) | 2000 | 0.540 | 0.471 | 590000/590000 |
| mention_L (2000 paths) | 200 | 0.530 | 0.497 | 541400/541400 |
| merge_M (50 lines) | 20000 | 1.994 | 2.151 | 6820000/3500000 |
| prune_M (2000) | 2000 | 1.006 | 1.080 | 22000/22000 |
| prune_L (20000) | 200 | 1.010 | 1.582 | 2800/2800 (llvm 2400/2800) |
| cross_lines_M (40 items) | 2000 | 1.012 | 1.074 | 226000/226000 |
| judge_send_tiny | 200000 | 0.903 | 1.023 | 0/0 |
| mark_delivered_tiny | 200000 | 0.800 | 0.819 | 0/0 |
| hold_above_tiny | 200000 | 1.096 | 0.528 | 0/0 |
| receipt_tiny | 200000 | 0.722 | 1.140 | 0/0 |

rs/llvm peak heap is larger in mention (45251/25402), prune_M (245760/52256) and prune_L (1966080/438544).
Smoke only; every cell above 1.0x has a GAPS row (LMAPUM-P1).
