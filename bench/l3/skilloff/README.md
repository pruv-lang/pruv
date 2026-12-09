# LMAP-VG · skilloff

Pure port of the memory-only skill-off rules in `src/backend/lair-custom-skills.ts` from Lair commit `afb593333` (read-only source): `pendingGlobalAccountCopies`, `claudeNameTargets` and `customSkillDisableKeys`, with `isGlobalSkill` and `validAccountId` (`src/backend/accounts.ts`). Base: Pruv `b713562f`.

## Step 0 · design

- Records are `Vec<Rec>` with `String` / `Option<String>` fields. Host facts per record, not ported: `global` (the `isGlobalSkill` field read), `project` (the `projectPaths` value after `resolve()`, None when it is not truthy) and `in_run` (`withinPath(root, runReal, true) || samePath(root, runReal)` on the resolved paths: for `claudeNameTargets` false without `scope.runDir`, for `customSkillDisableKeys` taken against `runReal = resolve(runProjectPath ?? '')`, so `run_set` alone carries the no-run skip). `engines.claude` is `claude: Option<String>` (its `destPath`), `engines.codex` is the bool `codex`.
- `claudeAccountCopies` is a flat `Vec<Copy { account, dest }>`; a record owns `copy_lo..copy_hi` in `Object.values` order (account ids are never integer-like keys). `?.[accountId]` is a linear scan of that range.
- The module set `handledAccountCopies` is the host's `handled: Vec<String>`; the port builds a borrowed `HashSet<ref str>` from it and reuses one key buffer for `id|account` (truncate + push).
- `options.names` (a `Map<dest, name>`) is two vectors `name_dest` / `name_key`; the port builds a borrowed `HashMap<ref str, i64>` dest → last index (a later pair wins, as `new Map(pairs)`). `claude.includes(key)` stays a linear scan.
- `options.engine` is `Option<Engine>`; `options.claudeHome` is the host's `basename` (`account: Option<String>`; hand takes `Option<&str>`, K07). `scope` is `scoped: bool` + `account`; `runProjectPath !== undefined` is `run_set`.
- `dirname(dirname(dest))` is a byte walk with Node's posix rules (`grand_dir`): `.` when a step has no slash, `/` for the root, `//` kept for a leading double slash.
- Hand Rust and Pruv share the same shape (usize positions, u8 bytes, no i64 widening in hand). Pruv-only guards the verifier needs and that never fire: `len(r.id) <= 2^30` before the key build, the `len(list) >= 2^40 - 1` bound in `push_target`, `is_char_boundary` at the `/` cut in `grand_dir` (LMAPHA-G1).

Entries: `pending_copies`, `name_targets`, `disable_keys` (+ `valid_account_id`).

## Known differences (KD)

None. Host work, not ported: `resolve`, `withinPath` / `samePath` (the judge stubs them as `startsWith(outer + '/')` / `===` and the cases use absolute normalised paths only, where they agree with Lair's path compare), `basename(claudeHome)`, the record store and the module set's lifetime.

## Oracle

Lair's own code: Node checks the SHA-256 of the exact line ranges at `afb593333` (`lair-custom-skills.ts` 43, 531-538, 601-665; `accounts.ts` 10, 13), then runs them type-stripped with the two path stubs (see the top of `judge.mjs`). Cases are fixed grids (every enabled / global / Claude copy / project / stored key combination against each op, account and engine; every `dirname` shape; dedupe of stored keys and current names; handled keys) plus seeded random record lists.

## Run

Needs Node 22.13+, Rust, a built `pruvc` and clang. Lair defaults to `~/Projects/lair` (`LAIR_REPO`, read with `git show afb593333:<path>`) or `--lair-copy DIR` holding both files at the pinned commit.

```sh
python3 bench/l3/skilloff/run.py --only cases --seed 1 --random 10000
python3 bench/l3/skilloff/run.py --only mutants
python3 bench/l3/skilloff/run.py --smoke
```

`--smoke` equals `--only perf`: time, allocation count, peak live heap and process max RSS per cell, with the ratio to hand Rust. Cells: disable_keys M 400 calls over 2048 records (1/3 global with 2 account copies each, 30% disabled, current names for the disabled copies, engine cycling), L 400 calls over the same records with 64 copies each (Claude only, the account copy is the last); name_targets M 1600 calls (scoped and unscoped alternating); pending_copies M 1000 calls with 4096 handled keys.
