# LMAP-J transfer: settings-compare peer decision and window-registry last-focused page

Two pure decisions from Lair, ported from the Lair source at commit **657ef63e**
(657ef63e1320da98ee1498670afb17dae220bfff, `/Users/spica4345/Projects/lair`, read only). Shape comes from hand Rust
(`hand/transfer.rs`, written first). The Pruv port (`root.pruv`) has the same structure. Node only judges the output.
No Electron APIs, no IO.

| Lair source (657ef63e) | Port | What it decides |
|---|---|---|
| `src/desktop/transfer/settings-compare.ts` `peer` | `peer_check` | link: a connection whose phase is exactly `connected` (else peer-offline); feature: host features hold `settings-compare` (else peer-outdated); permission: `full` and not a participant (else denied) |
| same, `target` | `target_check` | this computer has no peer: peer-offline, else `peer_check` |
| same, `usable` | `peer_check(..).is_ok()` | the AI computer list uses the same decision |
| same, `peers` | `peer_listing` | one listed computer: offline / online but unsupported / supported |
| same, `errorResult` | `error_of` | app action code first (`computer-disconnected`, `computer-not-found` -> peer-offline; `computer-version-mismatch` -> peer-outdated; `remote-denied` -> denied), then the carried settings error, then failed |
| `src/desktop/targets/window-registry.ts` `add`, `remove`, focus listener, `isLive`, `activate`, `lastFocused` | `Registry` + `add`, `remove`, `focus`, `is_live`, `activate`, `last_focused` | the last-focused live, non-staged page (of a target): the highest focus rank, first in registration order on a tie |

Not in this bundle: the snapshot `merge` (`blocked`, `hasEngines`, `sameValue`) and the AI offset clamp of
settings-compare.ts, and `fromSender`/`ofContents`/`ordered`/`byWindow` of the registry.

Boundary decoding (done by the harness, not ported):
- `connection(hostId)` becomes `present` + `phase`; absent `hostFeatures` is an empty list; `permission` null is `""`;
  `participant` (an object or undefined) is a bool;
- the error value of `errorResult` becomes `app_code` (`""` when absent) + `Option<SettingsError>`;
- Electron objects become ids: a window id, a contents id, and the `isDestroyed()` answers (`destroy_contents`,
  `destroy_window`); the window `focus` event is `focus(window)`. As in Electron, the cases never add to or focus a
  destroyed window and never reuse a destroyed contents id.

## Run

```
python3 bench/l3/transfer/run.py --only cases     # generated cases, Node judge, hand + Pruv on rs/rust and rs/llvm
python3 bench/l3/transfer/run.py --only mutants   # 13 string mutants of root.pruv (rs/rust)
python3 bench/l3/transfer/run.py --only perf --rounds 21 --sizes 10000,1000000   # M/L cell vs hand
```

`cases` needs Node 26 (it imports the .ts files directly) and the Lair checkout to read 657ef63e with `git show`; on a
lane without it pass `--lair-copy DIR` (a folder holding the two files at 657ef63e under `src/`). `run.py` swaps the
one value import of settings-compare.ts (`sameValue` from the backend store, never reached: the fake snapshots have no
rows) for a stub, and writes `spec/window-registry.ts` with the KD-1 fix. Outputs go to `work/` (ignored).

## Structure table (hand Rust vs Pruv Rust output): 0 differences

| Function | Types / ownership | Loops | Allocation / copies |
|---|---|---|---|
| `same` | two `&str`, byte compare | one index loop | none |
| `includes` | `&[String]`, `&str` | one index loop | none |
| `peer_check`, `target_check` | flags + `&str` + `&[String]` -> `Result<(), SettingsError>` (scalar `Ok`) | none | none |
| `peer_listing` | -> `Listing` enum | none | none |
| `error_of` | `&str`, `Option<SettingsError>` -> `SettingsError` | none | none |
| `Registry` | `Vec<Entry>` (insertion order = Map order) + two counters; `Entry` owns its target `String` and keeps the rank | - | `Vec::new` |
| `find` | `&Registry` -> index or -1 | one index loop | none |
| `add` | `&mut Registry`; remove, then push | via `find` | one `String` copy of the target, the push |
| `remove` | `&mut`; `drain(i..i+1)` | via `find` | none |
| `focus` | `&mut`; each entry on the window gets `++sequence` | one index loop | none |
| `destroy_contents`, `destroy_window` | `&mut`; set the flag | via `find` / one loop | none |
| `is_live` | `&Registry`, `PageRef` (Copy) | via `find` | none |
| `activate` | `&mut`, `PageRef`, `Option<PageRef>`; rank read before the remove | via `find` | none |
| `last_focused` | `&Registry`, `has_target: bool`, `&str` -> `Option<i64>` page id | one index loop, in place | none |
| `list_of`, `error_code` | harness drivers: joined `&str` + ends -> `Option<Vec<String>>` | one loop | `with_capacity` / `vec_reserve`, one `String` per word |
| `peer_test`, `registry_session_test` | harness drivers (`_test`), `&mut [i64]` out | one event loop | `Registry` |

Hand Rust has the registry functions as `impl Registry` methods; Pruv has free functions with `inout reg`. TS
`lastFocused` builds a `pages()` array first; both ports scan in place. The three maps and the `staged` set of TS are
fields of one entry in both ports (all number-keyed, so no string-keyed map is needed: LG-16 is not hit).

## Intent / bug / accident

- Peer. Intent: link, then feature, then permission, the first failure wins. Kept exactly: the words compare exactly
  (`Connected`, `full ` and `Settings-compare` fail); an absent feature list is empty; any participant is denied.
- Target. Intent: this computer is never a peer (peer-offline, even when a connection would pass).
- Listing. Intent: `supported` needs `online`, permission is not looked at (so listing can say supported while
  `usable` is false). Kept.
- errorResult. Intent: the app action code is more precise than the carried error. Kept: an unknown code
  (`unconfirmed`, near misses) falls through to the carried settings error; a `null` rejection gives failed.
- Registry. Intent: the most recently focused live page, staged pages hidden, a replacing page inherits the rank of the
  page it replaces. Kept: focus ranks every page of the window in registration order (the last one wins on that
  window); a re-add of a contents moves its page to the end; ties keep the first page; a stale or foreign page id does
  nothing; `activate` with a replacing contents whose page id no longer matches still takes its rank.
- One bug becomes a known difference (below).

## Known differences (judged by the spec, not by TS)

| Id | TS | Port | Spec judge |
|---|---|---|---|
| KD-1 | `activate(ctx, ctx)` (a page replacing itself) removes the page, then `order.set` leaves a rank for a contents with no entry. A later `activate(p, replacing)` whose replacing contents is that one inherits the orphan rank | the rank lives in the entry, so it goes with the page: no rank is inherited | `spec/window-registry.ts` = the TS with `&& entries.has(ctx.contentsId)` on that `order.set` (`judge.mjs` second column) |

## Results (seed 1, 3000 random per kind)

- cases: 7052 (4480 settings incl. the full flag grid, 81 errorResult, 2491 registry sessions); rs/rust and rs/llvm:
  0 unexplained differences, KD-1 judged by spec in 1 case (the hand-made session; random sessions rarely reach it).
- mutants (rs/rust): 13 of 13 killed: 5 rejected by the verifier (`ensures`): `phase_any`, `participant_ok`,
  `local_peer`, `error_order`, `denied_code`; 8 detected by the judge: `feature_skip` 709, `includes_last` 175,
  `focus_strict` 45, `tie_last` 3, `no_inherit` 5, `keep_replaced` 99, `staged_listed` 706, `readd_keeps` 605.
- perf: carried (quiet Linux lane busy); a noisy Mac run had equal allocations and ratios 0.50-1.16. See
  work/lmapj/NOTES.md on main.
