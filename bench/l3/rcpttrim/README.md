# rcpttrim (LMAP-NY)

Pure judgement of Lair `src/remote/receipt-store.ts` (160 lines, Lair commit 54e1878a). SQLite, the `BEGIN IMMEDIATE` / `COMMIT`
transaction, `JSON.parse` of the stored result, the log calls, `begin` / `finish` SQL, `since()` and `close()` stay on the host.

## Pieces
- `state_code` / `receipt_code` — `get` l69-74: `done` 2, `processing` 1, anything else 0 (interrupted); `receipt_code` = state * 2 + 1 when a done row
  keeps its parsed result (host passes `result IS NULL` and the JSON.parse outcome as flags).
- `row_size` — `begin` l84: UTF-8 bytes of the request id plus UTF-16 units of the hash counted from UTF-8 bytes in one walk (a 4-byte code point is 2 units).
- `evict_plan` — `trim` l115-124: one early-exit scan over the non-processing rows (`at`, `size` parallel `[i64]`, sorted by `at` ascending by the host SQL)
  returning `drop_n`, `new_count`, `new_bytes`, `dropped_at`; the host deletes the first `drop_n` ids.
- `dropped_update` — `trim` l125-127: new `droppedBefore` or -1 for no write.
- `dropped_value` — `droppedBefore` l149: `Number(value)` for a plain decimal integer up to 2^53 - 1; -1 (host runs `Number()`) for every other text.

## Notes
- Hand Rust walks bytes as `u8` / `usize` (LMAPHE-S1); counters in the plan are `usize`.
- Timestamps and sizes are ms / byte counts below 2^53: `evict_plan` uses wrapping i64 subtraction (identical to the JS double result in that range) because
  an entry must not carry per-element `forall` requires; Pruv spells it `wrapping_add(x, wrapping_mul(y, -1))` (no `wrapping_sub`).
- `now - row.at <= DAY_MS` is always true for rows the host SQL leaves (older non-processing rows are already deleted); the guard is kept in the pure plan.
- Known differences (KD): `dropped_value` leaves non-plain-decimal texts (`''`, signs, whitespace, `1e3`, `0x10`, fractions, `Infinity`, texts above 2^53 - 1) to the host.
  The judge counts the texts the real `Number()` reads as a nonzero finite value (24 of the generated texts).

## Run
`python3 bench/l3/rcpttrim/run.py --lair-copy bench/l3/rcpttrim/lair-copy [--perf --rounds 3]`: the Node judge imports the real `ReceiptStore`
(SHA-256 asserted; the `private readonly log` parameter property is written out because strip mode cannot erase it) and drives it on a real `node:sqlite`
file per case; hand Rust, Pruv rs/rust and rs/llvm, 15 mutants. `lair-copy/` holds the pinned TS file.
