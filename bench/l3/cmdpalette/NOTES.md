# cmdpalette notes

Base: main d7728289 (LMAP-AAT re-pin and Rust shape, 2026-12-10). Lair source: dc75b4738, `src/renderer/palette.ts`, 9 ranges checked by number and sha256.

## Results (2026-12-10)

- structure: 31 functions and 21 types, diff vs hand = 0 (language-forced: sort comparators return i64, SPEC R-6z2-5)
- cases: 4903 (428 boundary + 475 fixed + 4000 random, seed 1), KD=0, unexplained=0; rs/rust and rs/llvm 0 differences
- mutants (PC Linux): 25, survivors [] (20 detected by output, 5 rejected by the verifier)
- perf smoke (PC Linux WSL, 9 rounds, hand = 1.0x; rs/llvm record-Vec cells are off-gate):

| cell | back end | time | allocs | peak heap | max RSS | gap row |
| --- | --- | ---: | ---: | ---: | ---: | --- |
| read_counts-S | rs/rust | 0.936 | 1.000 | 1.000 | 1.000 | |
| read_counts-S | rs/llvm | 1.123 | 1.016 | 2.095 | 1.000 | LMAPAAT-P3 |
| session_picks-S | rs/rust | 1.032 | 1.000 | 1.000 | 1.000 | LMAPAAT-P1 |
| session_picks-S | rs/llvm | 1.657 | 1.002 | 1.616 | 1.000 | LMAPAAT-P4 |
| matching-S | rs/rust | 0.996 | 1.000 | 1.000 | 1.000 | |
| matching-S | rs/llvm | 1.244 | 1.003 | 1.765 | 1.000 | LMAPAAT-P5 |
| top_entries-grid | rs/rust | 1.146 | 1.000 | 1.000 | 1.000 | LMAPAAT-P2 |
| top_entries-grid | rs/llvm | 1.344 | 1.167 | 3.259 | 1.000 | LMAPAAT-P6 |

Causes are in the gap rows. Only rs/llvm is over 1.5x (session_picks-S time; peak heap on three cells and session_picks-S).

## Shape

`Sel::At(usize)`, `CountVal`, `Option<String>` for the current session and the stored recent text are accepted by both back ends. LMAPSB-G2, LMAPPLAN93-G1 and G2 no longer force a fallback here.

## Unproven contracts

Order and tie stability of comparator sorts and exact result ids are not provable in contracts (LMAPKF-C1 / LMAPJR-V1 family); covered by oracle cases.

## Unported

Storage, JSON and date parsing, match scoring (searchmatch), DOM, labels, closures, IPC, focus.

## Delegations

- 2026-12-10 (LMAP-AAT): none, because the audit trigger did not fire (no new verification meaning).
- 2026-12-07 (LMAP-SV): implementation by Codex gpt-6.2-sol medium (write).

## 2026-12-07 results (LMAP-SV, pin 6fc47362c, main 599fd55c)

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

