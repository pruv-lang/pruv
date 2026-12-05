# LMAP-EU — records restore and upgrade backup decision halves (Lair `restore.ts`, `backup.ts`)

Lair commit `5ee126a9`. The fs / sqlite / hashing / wire-text halves stay in the host; the port keeps the decisions.

| Piece | Lair file:line | Here |
|---|---|---|
| `MANIFEST_LIMIT`, `STORE_VERSION`, `ARCHIVE_VERSION` | `restore.ts:20`, imports | `manifest_limit()`, `store_version()` 66, `archive_version()` 1 |
| `safeEntry` | `restore.ts:74` | `safe_entry(path: str, archive: bool) -> bool` (+ `utf16_len`, `hex_lower`, `hex64`) |
| inspectRecordsBackup manifest shape | `restore.ts:90-171` | `manifest_code(..25 flags / values..) -> i64` (0 ok, 1 notManifest, 2 notOurManifest, 3 backupUnverified, 4 attachmentsShape, 5 newerBackup, 6 archiveShape, 7 archiveNewer, 8 TypeError) |
| inspectRecordsBackup per file / tables / bytes | `restore.ts:90-171` | `file_item_ok(path, size_safe, sha, archive)`, `tables_match(..)`, `bytes_sum(sizes) -> i64` |
| `findJobUpgradeBackup` | `restore.ts:179` | `job_backup_pick(job_id, format, names, is_dir, has_manifest, kinds, created, created_str, updates, update_str) -> i64` (index or -1; `ms_from_iso` of `../lib/isotime.pruv`) |
| applyRestorePlan branches, plan path, inside data | `restore.ts:368-451` | `apply_result(read, swapping_phase, fail_at, rollback_failed) -> i64` (`key * 8 + outcome * 2 + ok`), `plan_path_ok(path)`, `inside_data(path, data)` |
| `LEFTOVER`, leftoverContents | `restore.ts:28`, `454-474` | `leftover_parse(name) -> i64` (`stamp * 2 + kind`), `leftover_bits(name)` (+ `has_prefix`), `leftover_contents(names)` |
| listRestoreLeftovers order, removeRestoreLeftover | `restore.ts:480-520` | `leftover_order(ms) -> Vec<i64>` (stable, newest first), `remove_code(..) -> i64` (1 pick, 2 planned, 3 gone, 4 rethrow, 5 notLeftover, 0 go on) |
| readLastRestore outcome | `restore.ts:541` | `restore_outcome(text) -> i64` (restored 0, rolled-back 1, stuck 2, -1) |
| tagOutcome, backupOutcomeOf | `backup.ts:102`, `107` | `tag_outcome(is_object, has_key)`, `outcome_of(kind_is_str)` |
| `UPDATE_JOB_ID`, upgradeBackupFolder, upgradeBackupName | `backup.ts:519-530` | `update_job_id(id)`, `upgrade_backup_folder(dir) -> String`, `upgrade_name(name) -> i64` (`from * 2^31 + to` or -1) |

Files: `hand/restorerec.rs` (hand Rust, written first; `iso_parse` / `digits` / `days_from_civil` copied from
`bench/l3/recordpick/hand/recordpick.rs`), `root.pruv` (the port, same fns in the same order; hand's `digit_run` is
root's `run_end` / `run_value`), `harness.rs` (cases + perf), `judge.mjs` (Node judge), `run.py` (runner), `pruv.json`.

## Intent / bug / accident

| Row | TS | Port | Kind |
|---|---|---|---|
| KD-1 | `Date.parse(createdAt)` takes non-ISO texts (`Dec 1 2026`, `2026-12-01T00:00Z`) | ISO only (`ms_from_iso`); others skip the backup | accident (the manifest writer only writes ISO) |
| KD-2 | listRestoreLeftovers sorts by `createdAt.localeCompare` (text) | `leftover_order` sorts by ms, stable, newest first | accident (text order differs from time order for years >= 10000) |
| KD-3 | `bytes += size` float sum, inexact past 2^53 | i64 sum; past 2^62 returns -1 | intent of the port (no silent rounding) |
| KD-4 | `Number(match)` of any digit run | each number saturates at 2^31 - 1 | accident (only `to === format` and `from > 66` read them; both keep their answers for real formats) |

## Run

`python3 run.py` (all), or `--only cases|mutants|structure|perf`; `--lair-copy DIR` reads `src/backend/restore.ts` and
`backup.ts` from DIR instead of `git show 5ee126a9:` in `/Users/spica4345/Projects/lair`. Node 22.6+ (type stripping).

- Judged kinds: `run.py` copies the Lair line ranges in `PIECES` (each checked by sha256[:16]) after a header of stubs
  (`HEADER`: realpath / readdir / readManifestObject / readFileSync / lastRestoreFile / isWireText reading the case's
  world), writes `work/lair/restore.ts` and `spec.ts` (= restore.ts with KD-1 and KD-4 edited in), and `judge.mjs` prints
  `<ts>\t<spec>` per case; the hand and Pruv lanes must equal spec. Kinds S safeEntry, J findJobUpgradeBackup,
  U upgradeBackupName, V UPDATE_JOB_ID, F upgradeBackupFolder, X LEFTOVER, R readLastRestore, T tagOutcome /
  backupOutcomeOf.
- Hand-compared kinds (Gaps): manifest_code, tables_match, file_item_ok, bytes_sum, plan_path_ok, inside_data,
  apply_result, leftover_bits / contents / order, remove_code, restore_outcome are compared Pruv vs hand only, on
  boundary inputs (`hand_lines`).

## Gaps

- inspectRecordsBackup, applyRestorePlan, leftoverContents, listRestoreLeftovers and removeRestoreLeftover are not
  judged on the Lair lines (their fs / sqlite / hashing stubs did not fit the time cap); their port fns are checked
  against the hand Rust only, so KD-2 and KD-3 are shown by the hand lane, not by a ts / spec pair.
- upgradeBackupFolder is judged only on normalized absolute dirs without a trailing '/' (the host passes realpath
  output; `join` / `basename` differ on other texts).

## Perf (PC Linux, REMEAS-5, K=5)

Measured 2026-12-05/06, tree a7aae6ab, `bench/l3` perf mode of run.py, 15 rounds where the harness takes a round count; WSL 1-min load 1.4-2.4 at run start. Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These numbers replace the earlier ones above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | safe_entry n=100000 | 0.970 (0.956-0.987) | at or under hand |
| rs/rust | upgrade_name n=100000 | 1.321 (1.314-1.380) | over hand in every run |
| rs/rust | job_backup_pick n=1000 | 0.885 (0.875-0.896) | at or under hand |
| rs/llvm | safe_entry n=100000 | 0.965 (0.926-0.990) | at or under hand |
| rs/llvm | upgrade_name n=100000 | 0.957 (0.929-1.018) | noise band (under median) |
| rs/llvm | job_backup_pick n=1000 | 0.884 (0.873-0.909) | at or under hand |
