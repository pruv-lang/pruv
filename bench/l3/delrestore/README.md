# LMAP-EE / LMAP-ZH — delegation end-state restore at app start (Lair `delegation-restore.ts`)

Lair commit `dc75b4738` (re-pinned from `38275d93` by LMAP-ZH and re-ported in Rust shape). The decision half only; the
host keeps file reads, process checks, wire texts and record writes. New at this pin: provider keys are redacted from
every saved error text and command output tail, so the port carries `redactProviderKeys`.

| Piece | Lair file:line | Here |
|---|---|---|
| `clearUnconfirmedCorrection` | `src/backend/delegation-restore.ts:12` | `clear_corrections(items) -> Vec<usize>` (indices of the cleared items) |
| `clearUnknown`, `markUnknown` | `src/backend/delegation-restore.ts:22,27` | the `CommandEnd { status, app_exit, reason, process }` of `command_end` / `worker_unknown` |
| `redactedWire` | `src/backend/delegation-restore.ts:56` | host walks the args through `redact_provider_keys`; `wire_keep(..) -> WireKeep` picks Keep / Redact / Drop |
| `recordOutputFileError` | `src/backend/delegation-restore.ts:64` | `output_file_error(raw, keys, escaped) -> String` (redact, then 1000 units) + `wire_keep` |
| `recordCommandEndError` | `src/backend/delegation-restore.ts:77` | `end_error(..) -> EndError { ending, not_reaped }` + `end_error_text(joined, ..)` (redact, then 4000 units) |
| `readCommandResult` | `src/backend/delegation-restore.ts:98` | `result_usable(..)` over host flags, `tail_cut(Option<bool>, units)`, `command_tail` |
| `restoreCommandEnd` | `src/backend/delegation-restore.ts:118` | `command_end(ref EndFacts) -> CommandEnd` + `close_last_run(..) -> Option<RunEnd>` |
| `markWorkerUnknown` | `src/backend/delegation-restore.ts:157` | `worker_unknown(..) -> CommandEnd` + `close_last_run` |
| `holdRestored` | `src/backend/delegation-restore.ts:166` | the `Notice::Restored` group of `notice_groups` |
| `recoverDelegationsAtBoot` | `src/backend/delegation-restore.ts:175` | `stale`, `notice_groups`, `correction_ids`, `clear_main_apply`, `interrupt_ops`, `live_attempts` |
| `lastAttemptRun` | `src/backend/delegation/runs.ts:150` | `last_attempt_run(attempt_ids, id) -> Option<usize>` |
| `attemptLive` | `src/backend/delegation-write.ts:906` | `attempt_live(Status) -> bool` |
| `runEndOf` | `src/backend/delegation/contract.ts:241` | `run_end_of(Status) -> RunEnd` (`bench/l3/reportframe`'s function, re-shaped to enums here; reportframe is not changed) |
| `redactedCommandTail` | `src/backend/command-run.ts:17` | `command_tail(tail, cut, keys, escaped) -> String` |
| `redactProviderKeys` and helpers | `src/backend/provider-accounts.ts:249-340` | `redact_provider_keys(text, keys, escaped)`; a copy of `bench/l3/keyredact/root.pruv` 99-109 and 248-507 with its flat run list re-shaped to `Vec<Run>` (keyredact is not changed) |

Not ported (host): `processExists`, `readOutputTail` (its text now goes through `command_tail`), `commandResultFile`,
the `holdDelivery` callback, wire texts, the per-form table memo (`tablesOf`), `JSON.parse` and the file read, and every
record write (`completedAt ??= now`, `exitCode`, `result`, `restartNotice`, `restartQueued`, `touched`, the `writes`
entries).

Files: `hand/delrestore.rs` (hand Rust, written first), `root.pruv` (the port, same structure), `harness.rs` (host glue
for the boot walk, cases + perf), `judge.mjs` (Node judge on the exact Lair lines), `run.py` (runner), `pruv.json`.

## Entries

Statuses, modes, reasons and verdicts are enums, records are structs, filters return index lists, "none" is `Option`.

- `redact_provider_keys(text, keys: Vec<String>, escaped: Vec<String>)`: `keys` / `escaped` are the host's `everKeys` /
  `everKeysEscaped`.
- `clear_corrections` / `stale` / `correction_ids(items, notices)` / `clear_main_apply(applies)` /
  `live_attempts(item, attempts)` return ascending indices (`Vec<usize>`).
- `result_usable(6 host flags)`; `command_end(ref EndFacts)`; `worker_unknown(pid_present, pid_gone)`.
- `end_error(failed, has_code, has_signal, reaped)` names the sentences (the texts stay on the host);
  `end_error_text(joined, ..)`, `output_file_error(raw, ..)`, `wire_keep(has_i18n, raw_units, clean_same)`.
- `tail_cut(tail_cut, units)`, `command_tail(tail, cut, ..)`.
- `run_end_of`, `close_last_run(status, has_run, run_ended)`.
- `notice_groups(items, stale) -> Vec<Notice>` (`stale` is the ascending result of `stale`; `Quiet` = in no group).
- `interrupt_ops(Vec<OpStage>) -> Vec<OpChange>`, `attempt_live`.
- `last_attempt_run` takes the run attemptIds with an absent one as `""`. Its contract cannot read the elements
  (LMAPDK-C1), so only the range is proved; the cases cover the rest.

Contracts: each index list is ascending, in range, and every listed item satisfies the filter. The other direction
(every item that satisfies it is listed) was exact on the old 0/1-flag shape and is not stated now (LMAPZH-C1).

## Intent / bug / accident

| Row | TS | Port | Kind |
|---|---|---|---|
| KD-1 | `.slice(0, 1000)` / `.slice(0, 4000)` on UTF-16 units keeps a lone high surrogate when the cut falls inside a pair | the whole char is dropped. Spec judge: `spec.ts` cuts at a code-point end | accident (a broken char in a saved error text) |
| KD-2 | `lastAttemptRun` never matches a run without `attemptId` | the host passes `""`, so an empty attempt id matches it. Spec judge reads an absent id as `""` | accident (attempt ids are never empty in Lair) |
| KD-3 | the front cuts of `redactedCommandTail` (256 units, last 20000 units) keep a lone low surrogate | the whole char is dropped. Spec judge does the same | accident (a broken char at the start of a tail) |

Every case where `lair.ts` and `spec.ts` differ is a KD case; the port is compared with the spec there.

## How to run

```
PRUVC_RS=<pruvc> python3 bench/l3/delrestore/run.py                 # cases, mutants, perf
PRUVC_RS=<pruvc> python3 bench/l3/delrestore/run.py --only cases    # or mutants / perf
python3 bench/l3/delrestore/run.py --random 4000                    # random boot sessions (default 20000)
python3 bench/l3/delrestore/run.py --lair-copy DIR                  # DIR/src/... at dc75b4738
```

The Lair repo is `$LAIR_REPO` (default `~/Projects/lair`) and must hold `dc75b4738`; a lane without it uses
`--lair-copy`. run.py asserts the 8 pieces (336 lines) by sha256, writes `work/lair/lair.ts` and `spec.ts` (a stub header
for the not-ported lines + the exact lines), builds rs/rust and rs/llvm, and compares hand and Pruv against the judge.

## Results (LMAP-ZH, 2026-12-10)

- Cases: 28050 (`A10 E2253 C1198 T1412 L2150 B21027`: 27050 generated, 206 redact family, 794 fixed), 0 unexplained
  differences on rs/rust and rs/llvm (Mac and PC Linux); KD judged by spec: 632 (E250 C124 T29 L150 B79). The 38275d93
  port ran 26050.
- Mutants: 19/19 killed (15 by the verifier; `last_run_first`, `cut_before_redact`, `tail_keep_first_line`,
  `merge_touching` by cases).
- Structure: the same 21 pub fns in the same order as hand.

## Perf (smoke, PC Linux, tree 22516611 + LMAP-ZH, 9 rounds, one process per cell)

Ratio = Pruv / hand. Cells over 1.0x have rows LMAPZH-P1..P5 in the gap list. Not a counted measurement.

| cell | rs/rust time | rs/llvm time | allocs (llvm) | peak heap (llvm) | max RSS (llvm) |
|---|---|---|---|---|---|
| notice_groups n=1000 | 0.977 | 1.421 | 3000 / 1000 | 33000 / 1000 B | 1.000 |
| notice_groups n=100000 | 1.044 | 1.241 | 30 / 10 | 3300000 / 100000 B | 1.114 |
| last_attempt_run n=10000 | 1.013 | 1.234 | 0 / 0 | 0 / 0 | 1.000 |
| output_file_error 4 KiB, 8 keys | 0.451 | 0.672 | 4400 / 4400 | equal | 1.000 |
| command_tail 20000 units | 0.696 | 0.705 | 1520 / 1520 | equal | 1.000 |

rs/rust allocations, peak heap and max RSS equal hand in every cell. rs/llvm `notice_groups` pays the generated binding:
it copies the `Vec<Item>` into 24-byte elements on every call, gets 8-byte `Notice` elements back and converts them.
