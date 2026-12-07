# LMAP-SW notes

Base: the LMAP-SV commit on top of main 599fd55c. Lair source: 6fc47362c, `src/renderer/browser-tab-strip.ts`.

## Results (PC Linux)

- structure: 17 functions, 6 pub, diff = 0
- cases: 10379 (6379 boundary + 4000 random, seed 1), KD=0; rs/rust and rs/llvm 0 differences
- mutants: 18, survivors [] (9 detected by output, 9 rejected by the verifier)
- perf smoke (9 rounds, time vs hand; allocs and max RSS 1.0x):

| cell | rs/rust | rs/llvm |
| --- | ---: | ---: |
| strip_rows-S | 0.970 | 1.103 |
| strip_rows-M | 0.984 | 1.022 |
| last_user_tab-S | 1.908 | 1.351 |
| look_of-grid | 1.083 | 3.844 |

Cells over 1.0x are in GAPS.md (LMAPSW-P1..P3). `last_user_tab-S` rs/rust is over the 1.5x trigger; the cause was not isolated (see GAPS). rs/llvm cells are off-gate (GAPFIX-3C / LMAPRV-P1 / GAPFIX3C-N1).

## Shape fallbacks

LMAPSC-G1 (`has_take` + `take_state`), LMAPRS-G1 (`Who` flags), LMAPPLAN93-G3 (`ERow` with a kind enum), LMAPSB-G2 (`n: i64`).

## Unproven contracts

General group-head member count, full row order, and Tab rows <= input tabs are covered by cases; the verifier could not prove the aggregate invariant over optional owner strings or uniqueness of source indices across group walks.

## Unported

i18n text, favicon data, `new URL` parsing (host passes `url_host`), DOM, drag and drop, deps closures.

## Delegations

- Implementation: Codex gpt-6.2-sol medium, write (Codex 2), applied; PC runs by the owner.
- Audit: none, because the trigger did not fire. Research: none, because the trigger did not fire.
