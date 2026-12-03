# LMAP-N: remote reach and request kinds

Lair source (read only): `/Users/spica4345/Projects/lair` at commit `657ef63e1320da98ee1498670afb17dae220bfff`.

## Pieces

| Lair file | function | port |
|---|---|---|
| src/desktop/remote-guest.ts | `transientHttpStatus` | `transient_http_status(i64) -> bool` |
| src/remote/reachable.ts | `usable` | `usable(PerTunnel, PerTunnel, Tunnel) -> bool` (`Record<Tunnel, boolean>` as a scalar record of two bools) |
| src/web/bridge-prepared.ts | `preparedKind` | `prepared_kind(&str) -> PreparedKind` |
| src/host/request-gate.ts | `classifyAppRequestKind` (+ `VIEW_KINDS`, `READ_MARK_KINDS` from src/shared/request-policy.ts) | `classify_app_request_kind(&str) -> Group`, local `[str; 59]` / `[str; 2]` arrays with a byte-loop compare (LMAP-G `secure_key` form) |

Files: `hand/reach.rs` (hand Rust, written first), `root.pruv` + `pruv.json` (Pruv port), `judge.mjs` (Node judge on the TS cut verbatim), `harness.rs`, `run.py`.

## How to run

```
python3 bench/l3/reach/run.py --only cases      # table check + judge over generated cases, rs/rust and rs/llvm
python3 bench/l3/reach/run.py --only mutants
python3 bench/l3/reach/run.py --only perf --rounds 21
```

`run.py` reads the five Lair files with `git show 657ef63e:<path>`. On a lane without the Lair repo pass `--lair-copy DIR` (a folder holding the same five files at that commit). The judge imports `work/lair/slices.ts`: request-policy.ts as written plus the four functions and the two Set lines cut verbatim (the rest of those files pulls Electron, i18n and DOM storage). Node 26 strips the types.

## Contracts

- `same`: exact (`result == (len(a) == len(b) && all bytes equal)`).
- `transient_http_status`, `usable`, `usable_test`: exact.
- `prepared_kind`: exact byte pins for `Waiting` ("prepared") and `Sent` (the seven names); everything else is `Unclear`.
- `view_kind` / `read_mark_kind`: only `!result || len(kind) > 0` (LG-2, no exact per-name contract over a table). The tables are held by run.py's table check (port count, names and order against the TS `VIEW_KINDS` / `READ_MARK_KINDS`, both hand and Pruv), the judge and the mutants.
- `classify_app_request_kind`: `result != PcLook`, `len(kind) > 0 || result == Change`.

## Intent / bug / accident

- Intent: all four functions as written. No bugs found, so no known differences.
- Accident (chosen, not ported): TS `transientHttpStatus` takes any number (520.5 is true for 520..524 range checks); the port takes `i64` because an HTTP status is an integer. Cases use integers only.
- Accident (kept): TS `preparedKind` / `classifyAppRequestKind` take any string; the port does too (empty string, `__proto__`, `constructor` are in the cases and match).
- Shape note: `Group` keeps `PcLook` though `classifyAppRequestKind` never returns it (same as the TS union).

## Results (2026-12-04, Mac)

- Table check: view 59/59, read-mark 2/2, same names and order as TS (288 policy kinds), hand and Pruv.
- Cases: 11177 (T 4107, U 32 all inputs, P 3128, K 3910 incl. all 288 kinds), rs/rust 0 and rs/llvm 0 unexplained differences.
- Mutants 13/13 killed: 7 rejected by the checker (transient_530, transient_525, usable_ignore_failed, usable_swap, prepared_held_unclear, prepared_default_sent by ensures; same_len_skip by invariant_entry), 6 detected by the judge (view_name_typo, view_skip_first, view_drop_last, read_mark_as_view, read_mark_one_name, read_mark_before_view).

## Structure vs hand

| piece | hand | Pruv | diff |
|---|---|---|---|
| same | byte while loop | byte while loop | 0 |
| transient_http_status | one bool expression | one bool expression | 0 |
| Tunnel / PerTunnel | enum + Copy struct of two bools | enum + Copy struct of two bools | 0 |
| usable | match on tunnel, by value | match on tunnel, by value | 0 |
| prepared_kind | `same` chain, 3 returns | `same` chain, 3 returns | 0 |
| view_kind / read_mark_kind | local array + while loop | local array + while loop | 0 |
| classify_app_request_kind | view, read-mark, else change | same | 0 |

Codegen-only differences (not structure): loop index is `i64` in Pruv (`usize` in hand), pub str functions get the `__pruv_body` wrapper and `pruv_len_slow` guard. Hand uses a `same` chain instead of `match` on strings to keep the same shape (LG-6 note). LG-5: tables are local arrays, not module consts.

## Perf (median ns over 21 rounds, ratio = Pruv / hand, 0 allocs both; Mac load average 13-20, so noisy)

| cell | rs/rust | rs/llvm |
|---|---|---|
| kind M (n=1e4) | 0.987 | 1.080 |
| prepared M | 0.739 | 1.050 |
| reach M | 0.996 | 0.684 |
| kind L (n=1e6) | 1.001 | 0.995 |
| prepared L | 1.007 | 1.016 |
| reach L | 0.999 | 1.459 |

The rs/llvm reach L cell (1.46) is LG-4: `transient_http_status` and `usable_test` are tiny functions in the Pruv object called from the harness object, and the llvm back end has no cross-object inlining, so each call stays a call while hand inlines. Measured and noted, not worked around. The other cells are within noise of hand.
