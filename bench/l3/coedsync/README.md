# LMAP-VR · coedsync

Pure port of four co-edit sync decisions in `src/backend/coedit.ts` from Lair commit `edf5b7659` (read-only source): the history window of `commit` (516-528), `replacement` (531-542), the `recheck` decision (720-734) and the `sweep` idle filter (766-777, line 771). Constants: `COEDIT_HISTORY_MAX` = 2000 and `COEDIT_PEER_TIMEOUT_MS` = 45000 (`shared/comments-types.ts:14,17`). No callee is ported here (coedpeer `bench/l3/coedpeer` holds the `scopeRole` cache step; `recheck` gets its answers from the host).

## Step 0 · design

- The host keeps what is not a decision: the CodeMirror `ChangeSet` (`toJSON`, `apply`, `ChangeSet.of`), the history array (`push`, `splice`), `buf.doc.toString()`, `Date.now()`, the awaited `deps.scope` answers, `deps.emit`, the peers `Map` writes, `deliverPeers`, `settle` and the timers.
- `window(history_len, version, history_base) -> Window { version, drop, history_base }`: `history_len` is the length after the push; the host drops `drop` updates from the front.
- `replacement(old: &str, next: &str) -> Option<Change { from, to, insert }>`: common prefix and suffix are compared as UTF-8 bytes (`u8` / `usize`), stepped back to character starts, and the positions are counted once in UTF-16 units over `old[..to]` (`for c in s.chars()`); no `[u16]` copy. The TS splits no surrogate pair; on UTF-8 that is the character-start step. One TS detail is kept exactly: the suffix bound `limit - prefix` uses the prefix *before* its split-pair step, so when both first differing characters are astral with the same high surrogate (`half`), the suffix may not reach into that character.
- `recheck(peers) -> Recheck { removed, role_set: Vec<RoleSet { at, role }>, stale, changed }` over the peers in map order, with the host's per-participant `scopeRole` answer (`Gone` / `Stale` / `Has(role)`); the host deletes `removed` (one `closed` event each) and writes `role_set` roles. The `buf.peers.has` re-check guards concurrent deletes across awaits: the host leaves such peers out.
- `sweep(last_seen: &[i64], now) -> Vec<usize>`: the peers to delete, in map order; the TS `changed` flag is a non-empty result. `now - lastSeen > 45000` is `last < now - 45000` (no subtraction on the host value; `now` within ±2^53).
- Hand Rust and Pruv share the shape. Differences, all language gaps (rows in `work/lgapplan/GAPS.md`, LMAPVR-*):
  - `Answer` is fieldless in Pruv with a separate `answer_role` field: `Has(role: Role)` in a Vec element record is refused on rs/llvm (LMAPPLAN111-G1).
  - `recheck` takes `Vec<Peer>` (Rust `&Vec<Peer>`): a record is not an array element (`[Peer]`, type/type_argument).
  - Pruv widens a `[u8]` element read to `i64`, so the `tail` helper call is `tail(u8(a[i]))`; there is no `char::len_utf16`, so the unit count is `if i64(c) >= 65536 { 2 } else { 1 }`.

Entries: `window`, `replacement`, `recheck`, `sweep`.

## Known differences (KD)

None in the judged domain. Lone surrogates cannot reach a Rust `str` (the host's text comes from a valid UTF-8 decode), so the TS pair rule is exercised only on valid pairs. Clock values are within ±2^53; versions / bases below 2^53.

## Oracle

Lair's own code: `run.py` checks the SHA-256 of the exact line ranges of `coedit.ts` at `edf5b7659` (516-528, 531-542, 720-734, 766-777), puts them into one `class Coedit`, and `judge.mjs` runs it type-stripped with stubs (a recording `ChangeSet.of`, a stub `changes` for `commit`, per-case `Date.now`, `scopeRole` answers per peer, `deps.emit`, `run` / `deliverPeers` / `settle`). The judge also checks that each change rebuilds `next`, that every removed peer got exactly one `closed` event and that the sweep's `changed` flag equals a non-empty result. Ops: `W` window, `R` replacement (texts with ASCII, 2-/3-byte, BMP and astral characters sharing high surrogates), `K` recheck, `S` sweep. Fixed grids plus seeded random rounds.

## Run

Needs Node 22.13+, Rust, a built `pruvc` and clang. Lair defaults to `~/Projects/lair` (`LAIR_REPO`, read with `git show edf5b7659:<path>`) or `--lair-copy DIR` holding `src/backend/coedit.ts` at the pinned commit.

```sh
python3 bench/l3/coedsync/run.py --only cases --seed 1 --random 10000
python3 bench/l3/coedsync/run.py --only mutants
python3 bench/l3/coedsync/run.py --smoke --k 5 --rounds 3
```

`--smoke` equals `--only perf`: time, allocation count, peak live heap and process max RSS per cell, with the ratio to hand Rust.

## Results (PC Linux, linuxrun slot 1, 2026-12-09)

- Cases: 16210 (`K` 2525, `R` 10031, `S` 2510, `W` 1144; 10000 seeded random, seed 1), 0 differences on hand, rs/rust and rs/llvm.
- Mutants: 12 of 12 killed (6 by the verifier, 6 by cases).
- Smoke (`--release`, K=5 x 3 rounds; ratio to hand time, allocs and peak heap equal on every cell):

| cell | hand ns | rs/rust | rs/llvm |
|---|---|---|---|
| replacement M (64 KiB, 1e4) | 305999475 | 0.871x | 0.968x |
| replacement L (1 MiB, 1e2) | 48913490 | 0.875x | 0.970x |
| recheck M (64 peers, 1e6) | 269367963 | 0.976x | 0.942x |
| sweep M (64, 1e6) | 75641594 | 1.013x | 1.008x |
| window S (1e7) | 10231172 | 1.030x | 1.022x |
| max RSS | 4096000 B | 1.000x | 1.000x |

Smoke only; the cells over 1.0x are GAPS rows LMAPVR-P1 / P2, owed to REMEAS-n.
