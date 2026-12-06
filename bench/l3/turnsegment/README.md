# LMAP-LY Turn Segments

Lair source is pinned to `8bd72631`. Pruv base is `2e90513a`. The worktree used for verification is `74e8a2e5`, whose compiler source matches the base.

| Piece | Lair source |
| --- | --- |
| Segment duration and delegation limit | `src/backend/turn-segment.ts:15,85` and `src/shared/request-budget.ts:26` (120 minutes and 24 delegations) |
| Segment fields and insertion order | `src/backend/turn-segment.ts:47–63` |
| `begin` and `timer_fire` | `src/backend/turn-segment.ts:65–79` |
| `over`, `refused`, `counted` | `src/backend/turn-segment.ts:81–99` |
| `release`, `take`, `forget`, `dispose` and timer clearing | `src/backend/turn-segment.ts:101–131` |
| Segment notice gate | `src/backend/turn-segment.ts:147–158`; Claude limit 32 in `src/backend/delegation/delivery-batch.ts:15`. The notice's `+ 2 >` at line 154 is equivalent to delivery batching's `+ 1 >=` at line 56. |
| First failing continuation gate | `src/backend/turn-segment.ts:166–183` |
| Continuation request field choices | `src/backend/turn-segment.ts:186–197` |

## Host interface

Thread the sealed `Segs` returned by each operation. Session and turn IDs are strings. Parallel vectors preserve Map insertion order. A positive `begin` code arms a 7,200,000 ms timer and identifies its generation. Pass the turn ID and that generation back to `timer_fire`. The `timer_fire`, `over` and `take` codes are 0 or 1. The host reads queued timer generations with `dropped_count` and `dropped_handle`, then threads the state returned by `take_dropped` to clear the queue.

Pass session existence, closing state and target eligibility as the combined `has_target` fact. A missing execution uses the Codex default. Continuation returns 0 to start or the first failure in this order.

1. The segment is still running or the session is busy.
2. The turn is incomplete, execution is missing or execution uses plan mode.
3. The turn was copied or imported, the session is temporary or uses runAs, or the service is unavailable.
4. The turn is no longer last.
5. The current engine or mode changed for a non-request-scoped execution.
6. A referenced budget is missing, closed or stopped.
7. The turn has a waiting reason.

The host resolves default execution modes before comparing them and computes `waitingReason`. The eight `spec_codes` bits, from least to most significant, encode English, budget, sentFrom, execution, effort, account, outer mode and noParentReport. When execution is included, its mode is always `execute`.

Timers, clocks, UUIDs, localized text, answer-language cloning, dependencies, session mutation and sends belong to the host. The judge checks each copied line against the pinned source before removing TypeScript annotations. It records clears and can explicitly run a callback after its timer was cleared, so an old generation cannot end a newer entry. Each state trace compares operation codes, final ordered rows and ordered clears.

## Run

Build `pruvc-rs` from the base or set `PRUVC_RS` to the compiler executable. The LLVM build uses `clang-22` when available. Set `CLANG` to the LLVM 22 clang path if needed.

```sh
mkdir -p bench/l3/turnsegment/lair-copy/src/backend
git -C /path/to/lair show 8bd72631:src/backend/turn-segment.ts \
  > bench/l3/turnsegment/lair-copy/src/backend/turn-segment.ts
python3 bench/l3/turnsegment/run.py --lair-copy bench/l3/turnsegment/lair-copy
python3 bench/l3/turnsegment/run.py --lair-copy bench/l3/turnsegment/lair-copy --only perf --rounds 3
```

The default run checks cases and mutants. Use `--only cases` or `--only mutants` to run one check, and `--seed` and `--random` to vary the 3,000 random cases. On a Linux lane, pass the same commands to `linuxrun.sh -C <repo> -- '<command>'` with the pinned source copy inside the tree.

## Known differences and contract gaps

| Row | Detail |
| --- | --- |
| KD-1 | The host supplies integer milliseconds and the port compares the elapsed threshold without signed integer overflow. This matches the judged JavaScript values, including backward clocks. JavaScript fractional and non-finite times are outside the host interface. Counters saturate at i64 max and a new generation requires a free i64 generation number. |
| LMAPKF-C1 | `begin` pins generation and a nonempty result. `over` uses the proved `limit_reached` predicate, which pins both inclusive boundaries. `dispose` proves all rows were removed. Turn lookup, timer identity, matching rows, and per-entry updates in `begin`, `timer_fire`, `over`, `refused`, `counted`, `release`, `take` and `forget` remain judge-checked. |
| LMAPKF-C1 | The sealed state proves column lengths agree. Order, membership, string identity and ordered timer reporting remain judge-checked. `take_dropped` proves the queue is empty and the generation is preserved. The judge also checks snapshot preservation during the drain. |
| LMAPBF-G1 / M12-06 | Stable removal rebuilds the parallel vectors when a removal is needed, using the same shape in both ports. Pruv lacks ordered vector removal and writable `Vec<String>` elements. |
| Host entry types | A combined state and drained-vector result containing the sealed state is rejected at the host entry. Read the queue before clearing it. |

The constructor pins the initial generation, code and empty lists. The code and queue readers pin their returned fields. `notice_ok` proves the full predicate, including Claude's 30/31 boundary. `continue_code` proves every first-failure implication and success. `spec_codes` proves each bit and the result range.

## Verification

Both `rs/rust` and `rs/llvm` matched Lair on all 3,558 cases in both lanes, with zero unexplained differences. The cases comprise 21 state boundaries, 41 continuation gate cases, 240 notice gate cases, 256 spec cases, and 3,000 random traces or gate cases.

Both back ends killed all 11 mutants. Proof rejected the elapsed and delegation boundary changes, the notice threshold change, and the continuation gate swap. Output killed the three begin mutations, plus release, take, forget and timer-fire mutations.

## Smoke, PC Linux

Medians of three alternating hand/Pruv runs on the PC Linux lane (smoke, PC Linux; not a remeasurement). Sequence cells measure the full begin/count/over trace. Forget and tiny over measure the final operation on a prepared state. Allocations include reallocations.

| Cell | rs/rust ns, hand / Pruv | rs/rust allocations | Ratio | rs/llvm ns, hand / Pruv | rs/llvm allocations | Ratio |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Sequence M (64 turns) | 35,783 / 29,790 | 168 / 168 | 0.83x | 29,371 / 320,053 | 168 / 13,020 | 10.90x |
| Sequence L (1,024 turns) | 5,466,315 / 5,071,343 | 2,120 / 2,120 | 0.93x | 5,240,510 / 76,140,152 | 2,120 / 3,157,044 | 14.53x |
| Forget L (256 of 1,024 turns) | 53,188 / 52,697 | 1,615 / 1,615 | 0.99x | 55,361 / 129,553 | 1,615 / 3,665 | 2.34x |
| Over tiny | 130 / 129 | 0 / 0 | 0.99x | 237 / 321 | 0 / 4 | 1.35x |

The rs/llvm state binding repacks both owned string vectors on entry and reconstructs Rust vectors on return. Sequence M and L and forget L match the binding-cost family in LMAPAU-P1 and PERFRM4-E3. Allocations grow with trace length (3.1M for 1,024 turns), so the per-call repack is the cause. LLVM tiny over also has the out-pointer and cross-object call shape in LMAPJE-P1. Rust tiny over is equal within smoke variability (LMAPEE-P1).
