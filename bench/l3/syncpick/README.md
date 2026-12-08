# syncpick (LMAP-UT): sync pull picks: remote item check, per-item consider outcome, copy reason, copy title, hydrate field picks

Port of the pure picks of the pull side of Lair `src/backend/sync-engine.ts` at commit `f332d96f1`: `remoteItem` checks (kind / id /
`vvValid` / `vvEqual` / hash / tombstone shape), the decision core of `consider` (`vvLeq` skip, invalid -> skipped, busy ->
deferred, `unsent`, apply-remote / join / remote-wins / local-wins, the own-counter bump `mine`, `merged`, the 4-way `remoteWins`
rule, loser version vector), `needsCopy`, the `makeCopy` text picks (`fromName`, `(충돌 사본 · name)`, conflict title key), the
`applyRemote` setting key check, the `firstPull` reconcile end and the `hydrateSession` field picks (instruction language,
compaction / branch keep, unknown folder drop, project path, attachment keep, execution fields, seenAt).
Not ported (host): the stores, `SyncFolder` / `readItem`, sha256 / `hashBody` / `hashTombstone` / `canonical`, `clean`, `publish`,
`pushBlobs`, `materialize`, `wire`, the unknown-JSON walks of `body.session` / `item.turns` (the host passes typed facts per field).

- `hand/syncpick.rs`: hand Rust first. `root.pruv`: same fns, same order (35 fns, 17 pub), verified on rs/rust and rs/llvm.
  `harness.rs`: lane trait (hand / Pruv), cases and perf. `judge.mjs` runs the exact Lair lines (14 pieces, 181 lines, each a run of
  consecutive lines; `run.py` checks it; `assemble.py` builds the judge tree): `vvLeq`, `vvMerge`, `vvEqual`, `vvValid`, `clean`,
  `safeFileName`, `SYNC_UNSEEN`, `needsCopy`, `hydrateSession` whole, the `remoteItem` and `consider` methods whole (host calls are
  recording stubs), and three one-line / fragment cuts (`makeCopy` title picks, the reconcile line, the setting key line).
- Entries (Rust shape): `item_ok`, `consider(l: Vec<Ver>, r: Vec<Ver>, row_hash: Option<String>, ..) -> Plan{step: Step, vv, loser_vv}`,
  `needs_copy(loser: Vec<TurnText>, has_winner, winner: Vec<TurnText>, tomb: Vec<String>) -> Option<CopyWhy>`, `copy_title`,
  `title_key`, `setting_key_ok`, `reconcile_done`, and the hydrate picks (`keep_instruction`, `compaction_keep`, `branch_keep`,
  `drop_folder`, `project_path`, `use_project_path`, `attachment_kept`, `exec_fields`, `seen_at`).
- Redesigns: the version vector is `Vec<Ver{device: String, n: u64}>` in JS key order (a key keeps its place when its value
  changes, new keys go last) and is scanned linearly (no owned-key maps). syncproj's column-shaped `vv_*` callees are not copied:
  the Shape rule is hard and these entries take `Vec<Ver>`, so the same algorithms are written over `Vec<Ver>` (boundary noted in NOTES).
  `consider` returns a `Step` enum plus both vectors instead of calling the host; `winner: Option<Vec<TurnText>>` is the ut2b
  workaround `has_winner` + `Vec<TurnText>` (GAPFIX11-D1 / K01); `row_hash` and `local.hash` stay owned `Option<String>` (K07).
- Domain (stated, judged inside it): device ids are never integer-like JS keys; counters are safe integers below 2^53-1 (a bump of
  2^53-1 would leave the safe range; hand / Pruv keep it); `vv_ok` is false only for a non-empty vector (`vvValid` of `{}` is true);
  timestamps / hashes are ASCII, so byte order equals the UTF-16 order of `>`; prompts / replies are strings or undefined;
  `isAbsolute` is the POSIX rule (a leading `/`).

## Run

```
PRUVC_RS=<release pruvc> python3 bench/l3/syncpick/run.py
python3 bench/l3/syncpick/run.py --only cases|mutants|structure|perf [--random N] [--lair-copy DIR]
```
`--lair-copy DIR` holds `src/backend/sync-engine.ts` at `f332d96f1` (untracked; never commit it).
