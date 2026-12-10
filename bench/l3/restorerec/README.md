# LMAP-EU / LMAP-ZI — records restore and upgrade backup decision halves (Lair `restore.ts`, `backup.ts`)

Lair commit `dc75b4738`. The fs / sqlite / hashing / wire-text halves stay in the host; the port keeps the decisions.
LMAP-ZI moved the pin from 5ee126a9 and re-ported it in Rust shape: enums for kinds and verdicts, records for the
manifest facts, table rows and backup folders, `Option` for "none", `usize` positions.

| Piece | Lair file:line | Here |
|---|---|---|
| `MANIFEST_LIMIT`, `STORE_VERSION`, `ARCHIVE_VERSION` | `restore.ts:21`, `store.ts:6107`, imports | `manifest_limit()`, `store_version()` 67, `archive_version()` 1 |
| `safeEntry` | `restore.ts:75` | `safe_entry(path, archive) -> bool` (+ `utf16_len`, `hex_lower`, `hex64`) |
| inspectRecordsBackup manifest shape | `restore.ts:91-177` | `manifest_problem(ref ManifestFacts) -> Option<ManifestProblem>` (`None` passes; `TypeError` = a `null` manifest) |
| inspectRecordsBackup per file / tables / bytes | `restore.ts:91-177` | `file_item_ok(path, size_safe, sha, archive)`, `tables_match(Vec<TableRow>, Vec<TableRow>)`, `bytes_sum(sizes) -> Option<i64>` |
| copied DB compare | `restore.ts:435` | `copy_matches(schema_same, version_same, a, b)` (the host compares the schema text and userVersion) |
| inside the data folder (first check of inspectRecordsBackup) | `restore.ts:94-98` | `inside_data(path, data) -> bool`; the order against the other checks of inspect (`:92`, `:99`) stays in the host |
| `requireSameRecordsBackup` | `restore.ts:184-188` | `same_backup(path, plan_path, fingerprint, plan_fingerprint)`; the host computes the fingerprint and calls it only when the plan has one |
| `findJobUpgradeBackup` | `restore.ts:196` | `job_backup_pick(job_id, format, Vec<BackupDir>) -> Option<usize>` (`ms_from_iso` of `../lib/isotime.pruv`; `upgrade_backup_folder` is the host's call) |
| applyRestorePlan branches, plan path | `restore.ts:388-473` | `apply_result(PlanRead, swapping_phase, Option<FailAt>, rollback_failed) -> Option<ApplyResult>`, `plan_path_ok(path)` |
| `LEFTOVER`, leftoverContents | `restore.ts:29`, `502-550` | `leftover_parse(name) -> Option<Leftover>`, `leftover_parts(name) -> Parts` (+ `has_prefix`), `leftover_contents(names) -> Parts` |
| listRestoreLeftovers order, removeRestoreLeftover | `restore.ts:502-550` | `leftover_order(ms) -> Vec<usize>` (stable, newest first), `remove_stop(..) -> Option<RemoveStop>` (`None` = go on) |
| readLastRestore outcome | `restore.ts:563` | `restore_outcome(text) -> Option<Outcome>` |
| tagOutcome, backupOutcomeOf | `backup.ts:102`, `107` | `tag_outcome(is_object, has_key)`, `outcome_of(kind_is_str)` |
| `UPDATE_JOB_ID`, upgradeBackupFolder, upgradeBackupName | `backup.ts:521-532` | `update_job_id(id)`, `upgrade_backup_folder(dir) -> String`, `upgrade_name(name) -> Option<Upgrade>` (+ `digit_run`) |

Host only at this pin (no port fn): the log lines of `finish` (`restore.ts:396-401`) and `digestSchema` in backup.ts's
`startCopyCheck`.

Files: `hand/restorerec.rs` (hand Rust, written first; `iso_parse` / `digits` / `days_from_civil` copied from
`bench/l3/recordpick/hand/recordpick.rs`), `root.pruv` (the port, same fns in the same order), `harness.rs` (cases +
perf, one file for rs/rust and rs/llvm), `judge.mjs` (Node judge), `run.py` (runner), `pruv.json`.

## Intent / bug / accident

| Row | TS | Port | Kind |
|---|---|---|---|
| KD-1 | `Date.parse(createdAt)` takes non-ISO texts (`Dec 1 2026`, `2026-12-01T00:00Z`) | ISO only (`ms_from_iso`); others skip the backup | accident (the manifest writer only writes ISO) |
| KD-2 | listRestoreLeftovers sorts by `createdAt.localeCompare` (text) | `leftover_order` sorts by ms, stable, newest first | accident (text order differs from time order for years >= 10000) |
| KD-3 | `bytes += size` float sum, inexact past 2^53 | i64 sum; past 2^62 returns `None` | intent of the port (no silent rounding) |
| KD-4 | `Number(match)` of any digit run | each number saturates at 2^31 - 1 | accident (only `to === format` and `from > STORE_VERSION` read them; both keep their answers for real formats) |

## Contracts

Every ensures of the LMAP-EU port is restated over the new results (`run_end` / `run_value` are now `digit_run`, with
both ensures). Dropped, because the type now says it: the result ranges of the old integer codes (manifest 0..8, remove
0..5, outcome -1..2, parts bit mask 0..63) and the equal-length requires of the parallel arrays (`tables_match`,
`job_backup_pick`). Changed with Lair: `inside_data`'s "the next byte is not `/`" ensures now holds only when `data`
does not end in `/`. New requires: `utf16_len` takes texts up to 2^30 bytes (`safe_entry` rejects over 16384 first).

## Run

`python3 run.py` (all), or `--only cases|mutants|structure|perf`; the Lair lines come from `git show dc75b4738:` in
`$LAIR_REPO` (default `~/Projects/lair`), or `--lair-copy DIR` reads `src/backend/restore.ts`, `backup.ts` and `store.ts`
from DIR. Node 22.6+ (type stripping).

- Judged kinds: `run.py` copies the Lair line ranges in `PIECES` (each checked by sha256[:16]) after a header of stubs
  (`HEADER`: realpath / readdir / readManifestObject / readFileSync / lastRestoreFile / isWireText reading the case's
  world, the error classes, `recordsBackupFingerprint` giving the case's fingerprint), writes `work/lair/restore.ts` and
  `spec.ts` (= restore.ts with KD-1 and KD-4 edited in), and `judge.mjs` prints `<ts>\t<spec>` per case; the hand and
  Pruv lanes must equal spec. `STORE_VERSION` is read from `store.ts`; the inside-data block is wrapped in a function.
  Kinds S safeEntry, J findJobUpgradeBackup, U upgradeBackupName, V UPDATE_JOB_ID, F upgradeBackupFolder, X LEFTOVER,
  R readLastRestore, T tagOutcome / backupOutcomeOf, N inside data, G requireSameRecordsBackup.
- Hand-compared kinds (Gaps): manifest_problem, tables_match, copy_matches (`restore.ts:435`), file_item_ok, bytes_sum,
  plan_path_ok, inside_data, apply_result, leftover_parts / contents / order, remove_stop, restore_outcome are compared
  Pruv vs hand only, on boundary inputs (`hand_lines`, `fixed_hand`).
- Fixed cases: every text input with each U+0000..U+001F, `"`, `\`, U+2028, U+2029 and U+FEFF before and after it, the
  empty text and empty lists.

## Gaps

- inspectRecordsBackup (past its inside-data block), applyRestorePlan, leftoverContents, listRestoreLeftovers and
  removeRestoreLeftover are not judged on the Lair lines (their fs / sqlite / hashing stubs did not fit the time cap);
  their port fns are checked against the hand Rust only, so KD-2 and KD-3 are shown by the hand lane, not by a ts / spec
  pair.
- upgradeBackupFolder is judged only on normalized absolute dirs without a trailing '/' (the host passes realpath
  output; `join` / `basename` differ on other texts).
- A lone UTF-16 surrogate cannot be a Rust `str`: the host decides what to pass before any entry.

## Perf smoke, LMAP-ZI (PC Linux, 2026-12-10, 9 rounds, one process per cell)

Ratio = Pruv / hand time. Cells over 1.0x have their own rows in the gap list. Max RSS was equal in every cell (about
12 MB, the floor a child process of the runner starts at). rs/rust allocates nothing in these cells.

| cell | rs/rust | rs/llvm | rs/llvm allocs / peak heap (hand 0 / 0) |
|---|---|---|---|
| safe_entry n=100000 | 1.135 | 1.269 | 0 / 0 |
| upgrade_name n=100000 | 1.359 | 1.031 | 0 / 0 |
| job_backup_pick (200 folders) | 0.999 | 1.453 | 1 per call / 24000 B |
| job_backup_pick_L (10000 folders) | 1.048 | 1.399 | 1 per call / 1.2 MB |
| tables_match_L (1000 tables) | 1.026 | 2.282 | 1 per call / 72000 B |

`tables_match_L` on rs/llvm: the generated binding copies the first `Vec<TableRow>` into a view Vec and passes the second
as a host view, which converts an element on every read (`view_TableRow` inside the inner loop; about 1M reads a call).

The table below is history from the 5ee126a9 port (tree a7aae6ab, integer codes and parallel arrays).

## Perf (PC Linux, REMEAS-5, K=5)

Measured 2026-12-05/06, tree a7aae6ab, `bench/l3` perf mode of run.py, 15 rounds where the harness takes a round count; WSL 1-min load 1.4-2.4 at run start. Ratio = Pruv / hand,
median (min-max) of the per-run ratios.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | safe_entry n=100000 | 0.970 (0.956-0.987) | at or under hand |
| rs/rust | upgrade_name n=100000 | 1.321 (1.314-1.380) | over hand in every run |
| rs/rust | job_backup_pick n=1000 | 0.885 (0.875-0.896) | at or under hand |
| rs/llvm | safe_entry n=100000 | 0.965 (0.926-0.990) | at or under hand |
| rs/llvm | upgrade_name n=100000 | 0.957 (0.929-1.018) | noise band (under median) |
| rs/llvm | job_backup_pick n=1000 | 0.884 (0.873-0.909) | at or under hand |
