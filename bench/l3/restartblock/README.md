# Restart blockers, notice lines, queue settle, send-cancel draft limits

LMAP-TL. Lair `0e7fe6e4b`: `src/backend/restart-blockers.ts` (sha256 `a1e0c609…`) and `src/backend/run-stop.ts` (sha256 `044289ca…`).
`hand/restartblock.rs` and `root.pruv` judge:

- `restart_blockers` (`restartBlockersOf`): running / waiting / notices / parked as `Vec<usize>` positions into the delegation rows.
  The `waiting` Map keeps the first slot of a re-set id and takes the later delegation; the port records the raw order
  and de-duplicates by id at the end.
- `write_settled`, `notice_lines` (kind + `at` + `partial`; the host formats the text, the 8-char id slice and `firstLine`),
  `fresh_notices` (notices not in `known`, parked whose full id is not a substring of `next`), `settle_ids`, `settle_queue`
  (Keep / Rest / Strip / Drop per queue item).
- `orphan_plan` / `orphan_after` (`recoverOrphanRunning` gate and after-step), `stop_verdict` (`stopDelegationRun`),
  `cancel_preparing`, `pending_indices` (`expirePendingApprovals`), `merge_into_draft` and `withdraw_fits`
  (`mergeIntoDraft` / `planWithdraw` limits and joined text), `relocations_to_clear`.
- `delivery_pending` and `delegation_undelivered` are copied unchanged from `bench/l3/dqpreds` (LMAP-CY, with their private fns);
  `steerLive` arrives as the `live` flag of a steer row. `ATTACHMENTS_PER_REQUEST` and `DRAFT_TEXT_MAX` are fns.

The host keeps: `engineText` / ENGINE_TEXT / UNKNOWN_NOTICE_TEXT / PARKED_NOTICE_TEXT texts, `saveRestartAsk`,
`cancelDelegationApprovals` (Map + settle callbacks), the restore bodies, `sendCancelledError`, `new Date()`, `structuredClone`.

Hand Rust is the Rust shape: enums for status / mode / process / queue state / verdicts, `Vec<Struct>`, `Option` for
write record / process / delivered turn, `usize` positions. Hand walks bytes as `u8` / `usize` (never widened to `i64`,
LMAPHE-S1) and walks chars with `c.len_utf16()` for the draft limits. The draft limit counts UTF-16 units of the
UTF-8 text once per piece; in Pruv the count stops once it is past the limit (the callers only compare against it,
which keeps every sum below overflow). `has_text` is a byte loop in both (LMAPHS-G1).

## Run

From this folder in the full Pruv worktree. Default compiler is `pruvc-rs/target/release/pruvc`; `PRUVC_RS`, `RUSTC`,
`CLANG`, `LAIR_REPO` override. The judge needs a Node with `stripTypeScriptTypes`. rs/llvm links through
`tests/llvm_lto.bench_link_args`.

```sh
python3 run.py --only cases
python3 run.py --only mutants
python3 run.py --only structure
python3 run.py --only perf --rounds 5
```

Without the Lair Git repo (the PC) pass `--lair-copy DIR` where `DIR/src/backend/` holds the four pinned files
(`restart-blockers.ts`, `run-stop.ts`, `delivery-queue.ts`, `run-record.ts`). The judge asserts the file hashes and runs
the cut line ranges as written; no Lair source is committed. `work/` holds generated Rust / LLVM, binaries and `smoke.json`
(median of alternating rounds with allocation count and peak heap).
