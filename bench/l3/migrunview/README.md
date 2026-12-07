# migrunview (LMAP-SE)

Pure port of `src/renderer/migrate-run-view.ts` from Lair commit `ba0065e5` (read-only source): `baseName`,
`isRuleItem` / `isMemoryItem`, `targetOf`, `cardOf`, the code choice of `undoText` / `refusedText` / `needText` /
`failText`, `doneFolders` and the pure part of `buildResult` (card per item, omitted / moved / undone / skipped
counts, undo list = skipped items then copy-left items, heading, undo-button flag). Base: Pruv `94a62b10`.

The host handles DOM, `t()` / i18n text, `ENGINE_LABELS`, polling, the `items` Map,
`originText` (LMAP-SG: the host passes the origin line as
`Option<String>`, empty -> `None`) and the known-rule / known-memory code tables (LMAP-SF / SG: the host passes bools).

## Shape

- `base_name` walks UTF-8 bytes as `u8` / `usize` (never widened to `i64`); only ASCII `/` and `\` split, so a
  UTF-8 sequence is never cut. A separators-only input returns the input itself, as in the TS `?? folder`.
  A `is_char_boundary` guard before the `subview` only discharges the verifier's boundary obligation.
- Reasons are enums (`UndoReason`, `NeedReason`, `FailReason`, `Refused`); unknown code text -> `Unknown`.
- `result_plan` receives items in Map insertion order and stably sorts them by `RunItem.seq: u32` in both Pruv and hand Rust.
  Placement indices refer to the sorted rows. The pinned Lair renderer keys its Map by `seq`, and the ledger uses
  `(run_id, seq)` as its primary key.
- `RunItem` carries the sequence number, enums and bools. `Outcome` / `UndoMark` carry an `Unset` variant instead of `Option<enum>`
  (LMAPSC-G1: the record ABI refuses `Option<enum>` fields); `card_of` itself keeps `Option<Outcome> -> Option<Card>`.
- `ResultPlan` carries two `Vec<Placed>` (cards, undo list) plus the heading as `heading_kind` + two `u32`
  (LMAPSE-G2: a record nested in an entry record is `codegen/unsupported_type` on rs/llvm). Hand Rust keeps
  `Heading` as an enum with `u32` payload.
- The packet encoding in `harness.rs` is harness only.

## Run

From the Pruv worktree root (needs built `pruvc-rs`, Node with `stripTypeScriptTypes`). `--lair-copy` (default
`.sub/se`) holds the pinned Lair sources (`migrate-run-view.ts`, `migrate-types.ts`) so the PC can run the judge.

```sh
python3 bench/l3/migrunview/run.py cases   --lair-copy .sub/se
python3 bench/l3/migrunview/run.py mutants --lair-copy .sub/se
python3 bench/l3/migrunview/run.py perf    --lair-copy .sub/se --rounds 9 --rss
```

- `cases`: boundary cases plus 2000 seeded random ones; shuffled sequences exercise card and undo placement.
  The judge runs the pinned TS function bodies in a VM against a fake DOM and compares hand Rust and Pruv on rs/rust and rs/llvm.
- `mutants`: 72 mutants of `root.pruv`, each must be killed by the judge on both back ends.
- `perf`: smoke cells result_plan M (0..400 items, including per-call owned input preparation and sorting),
  target_of S (0..260 bytes) and tiny card_of / need_reason / fail_reason tables.

Open gaps cited: LMAPSC-G1, LMAPSE-G2, GAPFIX-3C / LMAPRV-P1 (record Vec per-call cells on rs/llvm are off-gate).
