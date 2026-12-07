# LMAP-SV notes

Base: main 599fd55c (branch started at 59e1162c, fast-forwarded to main before any commit because the llvm harness needs the `PruvElement` binding of newer main). Lair source: 6fc47362c, `src/renderer/palette.ts`.

## Results (smoke and checks on PC Linux)

- structure: 31 functions, 13 pub, diff = 0
- cases: 4428 (428 boundary + 4000 random, seed 1), KD=0, unexplained=0; rs/rust and rs/llvm 0 differences
- mutants: 24, survivors [] (20 detected by output, 4 rejected by the verifier)
- perf smoke (9 rounds, hand = 1.0x; allocs and max RSS 1.0x everywhere except rs/llvm allocs 0.997-1.000x):

| cell | rs/rust | rs/llvm |
| --- | ---: | ---: |
| read_counts-S | 0.990 | 1.191 |
| session_picks-S | 1.064 | 1.627 |
| matching-S | 0.996 | 1.196 |
| top_entries-grid | 0.987 | 1.197 |

Cells over 1.0x are in GAPS.md as LMAPSV-P1/P2. rs/llvm cells are off-gate (GAPFIX-3C / LMAPRV-P1 / GAPFIX3C-N1).

## Shape fallbacks (rejected entry shapes)

LMAPPLAN93-G1 (`has_current` + `current`), LMAPPLAN93-G2 (`is_int` + `n`), LMAPSB-G2 (`Sel::At(i64)`). Details in README.

## Unproven contracts

Order and tie stability of comparator sorts and exact result ids are not provable in contracts (LMAPKF-C1 / LMAPJR-V1 family); covered by oracle cases.

## Unported

Storage, JSON and date parsing, match scoring (searchmatch), DOM, labels, closures, IPC, focus.

## Delegations

- Implementation: Codex gpt-6.2-sol medium, write (account Codex 2), result applied. The worker ran against the main compiler; PC reruns were done by the owner.
- Audit: none, because the trigger did not fire (no new verification encoding, codegen or rule).
- Research: none, because the trigger did not fire.

No /tmp copies of bench files were made; `work/` build dirs are untracked.
