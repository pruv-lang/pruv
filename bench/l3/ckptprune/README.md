# LMAP-VI · ckptprune

Pure port of the checkpoint prune decision from Lair commit `afb593333` (read-only source), file
`src/backend/checkpoints.ts`. Base: Pruv `50cdd493`.

Pieces (Lair lines):

- `DEFAULT_EXCLUDES` 48 and `isDefaultExcluded` 50-53 → `is_default_excluded`.
- The decision of `doomedEntries` 1242-1328 over host facts → `doomed_entries` (indices of the doomed index rows, in index order).
- From `enforceLimit` 1183-1233: the repo order by latest `at` (1211-1212) → `repo_order`; the oldest-first order of a size
  round (1223) → `oldest_first`; the round count (1224) → `size_round_count` (f64 locals, as in Lair).

Ported callees, cited and not repeated: `releasedCheckpointAttempt`, `referencedCheckpoints` and `CHECKPOINT_KEEP_REQUESTS`
(= 100) live in [ckptkeep](../ckptkeep/). The host passes their answers (`KeyFact.released`, `KeyFact.retained`).

## Step 0 · design

- The host does the I/O and passes facts. Per index row: `Entry { id, key, session, turn, at }` with `at` the host's
  `Date.parse` (`None` for NaN, never doomed: Lair's `!(at <= cutoff)`). Per key (one fact per key):
  `KeyFact { outside, gone, rel, joined_same, missing, released, retained }`: `relative(placesRoot, key)` outside the root,
  `lstat(key)` ENOENT, the relative path with `/`, `key === join(placesRoot, ...parts)`, the three-step lstat walk ended on
  ENOENT, every live owner's attempt released (the loop's own early stop), and the `referencedCheckpoints` of the owners
  the loop passed. `Recent` is `recentCheckpointRequests(session)` when the store gives a list; the protector ids are a
  `Vec<String>`. `doomed_entries` takes the rows the Lair `index` holds (all, or the `keys` subset in key order).
- `ownersOf` is only read as "some owner is live", so the port keeps one `alive_of` bool per key and walks the facts.
- `latest`: the last index of each key (`last_of`), then the ids at those indices, with no walk over a map.
- `keepTurn`: the given recent lists of live sessions, else one reverse walk taking the first `KEEP_REQUESTS` distinct turns
  per live session (the same set as Lair's move-to-end list sliced to its last 100).
- The UUID test is a byte walk over the 73-byte `uuid/uuid` relative path (`parts.length === 2` and both parts match).
- `oldest_first` sorts `Ranked { at, index }` records with a stable key sort (Lair's `sort` is stable; ties keep order);
  `repo_order` takes each group's max `at` (an empty group would be `i64::MIN`; Lair groups are never empty).
- `size_round_count` keeps Lair's f64 arithmetic; the `!(x >= 1.0)` / `!(x <= 2^40)` guards are NaN-safe (both sides).
- Hand Rust and Pruv have the same fns in the same order. Pruv adds only language helpers: constants as fns
  (`size_recent_hold_ms`, `keep_requests`), enum tests by `match` (`is_age`, `is_size`, `is_unreachable`), the `ranked_at`
  sort key fn and `pair_key` (below).

## Entry shape gaps (harness boundary, GAPS rows)

- The keepTurn set is `HashSet<String>` of `session \0 turn` keys built in one reused buffer, where hand Rust keeps a
  `HashSet<(&str, &str)>` of borrowed pairs (K12: owned-key set; no borrowed tuple keys). One set, three sites.
- `live_set` and `protected` start empty and grow by insert, where hand Rust `collect()`s them at the exact size
  (LMAPVA-P1 / P2 capacity family: 2 spots). The other maps and sets start empty on both sides.
- K07 (borrowed keys from entry fields) and K08 (`Vec<String>` element views) are not hit: `HashSet<ref str>` /
  `HashMap<ref str, _>` take `e.key`, `e.id`, `e.session` and `vec_get::<String>(live, v)` directly (R-6g9-22). K10: 0 spots
  (the sort key is in the record).
- rs/llvm: `doomed_entries` takes `live` / `protected_ids` as `&[String]`; the binding views them (`pruv__strings_view`)
  or rebuilds the string table per call (LMAPGC-P1 / LMAPGL-P2 family).

## Oracle

Lair's own code: Node checks the SHA-256 of the exact line ranges at `afb593333` (`checkpoints.ts` 29, 31, 48-53, 1211-1212,
1223, 1224, 1242-1328) and runs them type-stripped inside thin glue (a class holding the `doomedEntries` method; small
functions around the enforceLimit statements). The host world is mocked: `lstat` reads a path → kind table, `relative` /
`join` / `isAbsolute` / `sep` are `node:path`, the store answers the index, delegations and recent lists. The judge reads the
port's facts from the same world, so a fact mistake shows as a difference. Cases: fixed grids (exclude segment pairs, sort
ties, round counts at the target edges, the 99/100/101/150-turn keep edge) plus seeded random worlds (place keys with valid,
bad, nested, trailing-slash and `..` paths; lstat kinds dir/file/link/ENOENT/EACCES; delegation items with and without the
attempt; protected and retained ids; the `keys` subset).

## Run

Needs Node 22.13+, Rust, a built `pruvc` and clang. Lair defaults to `~/Projects/lair` (`LAIR_REPO`, read with
`git show afb593333:src/backend/checkpoints.ts`) or `--lair-copy DIR` holding `src/backend/checkpoints.ts` at the pinned commit.

```sh
python3 bench/l3/ckptprune/run.py --only cases --seed 1 --random 20000
python3 bench/l3/ckptprune/run.py --only mutants
python3 bench/l3/ckptprune/run.py --smoke
```

`--smoke` equals `--only perf`: time, allocation count, peak live heap and process max RSS per cell, with the ratio to hand
Rust. Cells: `doomed age M`, `doomed size M`, `doomed unreachable M` (1000 calls over 20000 rows, 400 keys, 300 sessions),
`excluded M` (1e6 paths), `order M` (4096 repo groups, 100 calls).
