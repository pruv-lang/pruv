# LMAP-VO · coedpeer

Pure port of the co-edit peer decisions in `src/backend/coedit.ts` from Lair commit `b62841135` (read-only source): `colorOf` (278-280), `roleOf` (283-290), `needEdit` (292-297), the `peerOf` same-source check (300-308), `nameOf` (310-313), `nameWire` (316-320), `peersOf` (323-327), `behind` (566-572) and the `scopeRole` cache decision (737-755). Constants: `COEDIT_COLORS` = 8 (`shared/comments-types.ts:19`), `SCOPE_CACHE_MS` = 3000 (`coedit.ts:23`), prune threshold 500 (`coedit.ts:751`). Base: Pruv `4bf332f5`. No callee was ported before.

## Step 0 · design

- The host keeps what is not a decision: the sha256 digest (it passes the first byte, `hash0`), `Date.now()`, the `deps.scope` / `deps.projectRegistered` calls, the peers Map and the scope cache Map, the `peerOf` writes (`peer.actor = actor`, `lastSeen`), `WireError` text, `buf.doc.toString()` and `history.slice`.
- `CollabActor` is an enum `Actor { Owner { key, place, read_only }, Participant { key, person_id, name } }` (Pruv: a payload enum with the same fields), read by every entry. `access` is not read by these lines and is not carried.
- `color_of(kind, hash0) -> u8`: 0 for owners, else `hash0 % 7 + 1`.
- `role_of` / `need_edit` return `Result<RoleOf, Refuse>` / `Result<Role, Refuse>` with `Refuse { SharedProjectOnly, ViewOnlyDevice, NoEditPermission, MixedLineEndings }` in the TS refusal order; the host passes `registered` and the participant's `Scope { owner, role: Option<Access> }` (asked only when registered).
- `same_peer(peer, actor) -> bool` is the `peerOf` check (owners match by key; participants by key and person id); the host throws `disconnected` when there is no peer or it is false.
- `name_of -> String`, `name_wire -> Option<Wire>` (`Owner`, `OwnerWindow`, `OwnerAt { place }`), `peers_of(&[Peer], for_participants) -> Vec<PeerOut>` in insertion order.
- `behind(version, buf_version, history_base) -> Behind { Updates { from }, Same, Reset }`: `from` is the slice start the host passes to `history.slice`; positions are `usize` (Lair counts are integers 0..1e9).
- `scopeRole` is a loop over awaits, so the port is a step machine the host drives: `scope_begin(registered)`, `scope_lookup(attempt, cached_at, now)` (`Hit` / `Fetch` / `Stale` after two tries), `scope_fetched(fetched, gen_before, gen_now, registered)` (`NotShared` / `Retry` / `Store`), and `scope_prune(ats, now) -> Vec<usize>` (the cache positions to delete once it holds over 500 entries).
- Hand Rust and Pruv share the shape. Differences, all language gaps (rows in `work/lgapplan/GAPS.md`, LMAPVO-*):
  - `Wire` is a struct `{ key: WireKey, place }` in Pruv (`place` empty unless `OwnerAt`): an `Option` of a payload enum with a `String` field is refused (LMAPPLAN108-G1).
  - `peers_of` takes `Vec<Peer>` (Rust `&Vec<Peer>`): a record holding owned fields cannot be an array element (`[Peer]`).
  - `name_of` has a 2^40 text-length guard before `string_with_capacity` (LMAPTO-G3); no input reaches it.

Entries: `color_of`, `role_of`, `need_edit`, `same_peer`, `name_of`, `name_wire`, `peers_of`, `behind`, `scope_begin`, `scope_lookup`, `scope_fetched`, `scope_prune`.

## Known differences (KD)

None. Every name and key is compared as JS strings (carried as UTF-8 hex), and versions, anchors and clock values are integers below 2^53. Domain: `version` / `buf.version` / `historyBase` are integers in 0..1e9 (`contracts.ts` checks them); clock values are within ±2^53.

## Oracle

Lair's own code: `run.py` checks the SHA-256 of the exact line ranges of `coedit.ts` at `b62841135` (23, 278-280, 283-290, 292-297, 300-308, 310-313, 316-320, 323-327, 566-572, 737-755), puts the methods into one `class Coedit` with the fields `scopeRole` reads, and `judge.mjs` runs it type-stripped with stubs (real `createHash`, `wire`, `WireError`, `COEDIT_COLORS`, a per-case `Date.now` clock, scripted `deps.scope` / `deps.projectRegistered`). Ops: `C` colour, `N` name + name key, `L` peer list, `S` same source, `E` roleOf + needEdit, `B` behind, `Q` a whole `scopeRole` call with its cache before and after (the harness drives the step entries the way the host loop does). Fixed grids plus seeded random rounds.

## Run

Needs Node 22.13+, Rust, a built `pruvc` and clang. Lair defaults to `~/Projects/lair` (`LAIR_REPO`, read with `git show b62841135:<path>`) or `--lair-copy DIR` holding `src/backend/coedit.ts` at the pinned commit.

```sh
python3 bench/l3/coedpeer/run.py --only cases --seed 1 --random 10000
python3 bench/l3/coedpeer/run.py --only mutants
python3 bench/l3/coedpeer/run.py --smoke --k 5 --rounds 3
```

`--smoke` equals `--only perf`: time, allocation count, peak live heap and process max RSS per cell, with the ratio to hand Rust.

## Results (PC Linux, linuxrun slot 2, `--release`, K=5 x 3 rounds, base `4bf332f5`)

Cases: 58081 (fixed grids + 10000 random rounds, seed 1), 0 differences on hand / rs/rust / rs/llvm. Mutants: 18 of 18 killed (4 by the verifier, 14 by cases).

| cell | hand ns / allocs / peak B | rs/rust | rs/llvm |
|---|---|---|---|
| peers M (16 peers, 1e6 calls) | 1189443062 / 34500000 / 2941 | 0.984x, 34500000 / 3069 | 1.011x, 34500000 / 3325 |
| behind M (1e7 calls) | 10762164 / 0 / 0 | 0.982x | 1.471x |
| scope role M (1e6 decisions, 3 in 4 hits, 501-entry prune) | 80055153 / 1500000 / 1024 | 0.778x | 0.795x |
| max RSS B | 1966080 | 1.000x | 1.083x |

The `peers M` peak heap is the struct `Wire` in each `PeerOut` (LMAPVO-G1); `behind M` on rs/llvm is the enum result written through an out pointer per cross-object call (the rs/rust lane with the same source is 0.982x). Rows: `work/lgapplan/GAPS.md` LMAPVO-*.
