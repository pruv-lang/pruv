# LMAP-J / LMAP-AAE transfer: settings-compare peer decision and window-registry last-focused page

Two pure decisions from Lair, ported from the Lair source at commit **dc75b4738** (read with `git show`, never
copied into the repo). Shape comes from hand Rust (`hand/transfer.rs`, written first). The Pruv port (`root.pruv`)
has the same structure. Node only judges the output. No Electron APIs, no IO.

| Lair source (dc75b4738) | Port | What it decides |
|---|---|---|
| `src/desktop/transfer/settings-compare.ts` 30-36 `peer` | `peer_check` | link: a connection whose phase is exactly `connected` (else peer-offline); feature: host features hold `settings-compare` (else peer-outdated); permission: `full` and not a participant (else denied) |
| same, 39-44 `target` | `target_check` | this computer has no peer: peer-offline, else `peer_check` |
| same, 129 `usable` | `target_check(false, ..).is_ok()` | the AI computer list uses the same decision |
| same, 130 `peers` | `peer_listing` | one listed computer: offline / online but unsupported / supported |
| same, 23-28 `errorResult` | `error_of` | app action code first (`computer-disconnected`, `computer-not-found` -> peer-offline; `computer-version-mismatch` -> peer-outdated; `remote-denied` -> denied), then the carried settings error, then failed |
| `src/desktop/targets/window-registry.ts` 28-41 state, 44-54 `add` + focus listener, 56-64 `remove`, 88-91 `isLive`, 98-104 `pages`, 110-117 `activate`, 135-143 `lastFocused` | `impl Registry` (`new`, `find`, `remove`, `add`, `focus`, `destroy_contents`, `destroy_window`, `is_live`, `activate`, `last_focused`) | the last-focused live, non-staged page (of a target): the highest focus rank, first in registration order on a tie |

`PageRef` is the registry's `PageContext` without the target. `registry_session(events) -> replies` runs one
registry over a list of calls and Electron events.

Not in this bundle: the snapshot `merge` (`blocked`, `hasEngines`, `sameValue`) and the AI offset clamp of
settings-compare.ts, and `fromSender`/`ofContents`/`ordered`/`byWindow`/`adoptAux`/`auxFrontOwner`/`ownerOfAux` of
the registry (the `auxFront` slot is host state).

Boundary decoding (done by the harness, not ported):
- `connection(hostId)` becomes `present` + `phase`; absent `hostFeatures` is an empty list; `permission` null is `""`;
  `participant` (an object or undefined) is a bool;
- the error value of `errorResult` becomes `app_code` (`""` when absent) + `Option<SettingsError>`;
- Electron objects become ids: a window id, a contents id, and the `isDestroyed()` answers (`DestroyContents`,
  `DestroyWindow` events); the window `focus` event is `Focus`. As in Electron, the generated cases never add to or
  focus a destroyed window and never reuse a destroyed contents id.

## Run

```
python3 bench/l3/transfer/run.py --only structure # hand vs Pruv: fns, types, loops / reservations / pushes
python3 bench/l3/transfer/run.py --only cases     # generated + fixed cases, Node judge, hand + Pruv on rs/rust and rs/llvm
python3 bench/l3/transfer/run.py --only mutants   # 18 string mutants of root.pruv (rs/rust)
python3 bench/l3/transfer/run.py --only perf      # M/L smoke vs hand
```

`cases` needs Node 26 (it imports the .ts files directly) and the Lair repo (`$LAIR_REPO`, default
`~/Projects/lair`); on a lane without it pass `--lair-copy DIR` (a folder holding the two files at dc75b4738 under
`src/`). Every judged line range is checked by number and sha256. `run.py` swaps the one value import of
settings-compare.ts (`sameValue` from the backend store, never reached: the fake snapshots have no rows) for a stub,
and writes `spec/window-registry.ts` with the KD-1 fix. Outputs go to `work/` (ignored).

## Structure (checked by `--only structure`): 0 differences over 17 fns and 8 types

Language-forced difference:
- `last_focused`: hand takes `target: Option<&str>`; Pruv takes no `Option<str>`, so it has `has_target: bool,
  target: str` (GAPS LMAPAAE-G1).

TS `lastFocused` builds a `pages()` array first; both ports scan in place. The three maps and the `staged` set of TS
are fields of one entry in both ports (all number-keyed, so no string-keyed map is needed).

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

- cases: 8127 = 7052 generated (3960 settings incl. the full flag grid, 81 errorResult, 3011 registry sessions) +
  1075 fixed (every C0 byte around the compared words and targets, empty / one-element feature lists, the empty
  session, replacing none / stale / foreign / itself, re-add, ids 1 and 2^53-1); rs/rust and rs/llvm: 0 unexplained
  differences, KD-1 judged by spec in 1 case.
- mutants (rs/rust): 18 of 18 killed: 7 rejected by the verifier (`phase_any`, `participant_ok`, `local_peer`,
  `error_order`, `denied_code`, `readd_same_page_id`, `not_found_outdated`); 11 detected by the judge:
  `feature_skip` 806, `includes_last` 175, `focus_strict` 45, `tie_last` 4, `no_inherit` 6, `keep_replaced` 100,
  `staged_listed` 707, `readd_keeps` 606, `find_skips_newest` 916, `staged_last_of_target` 200,
  `rank_after_remove` 2. A `find` that returns the last match is equivalent (contents ids are unique), so it is not
  in the list.
- perf smoke (PC WSL, 9 alternating rounds, Pruv / hand; no quiet measurement). Every cell over 1.0x has a GAPS row
  (LMAPAAE-P1..P7):

| cell | rs/rust | rs/llvm |
|---|---|---|
| settings M (1e4 calls) | 1.071 | 1.263 |
| settings L (1e6 calls) | 0.994 | 1.176 |
| registry M (1e4 events) | 1.044 | 1.092 |
| registry L (1e6 events) | 1.047 | 1.081 |

  Allocation counts are equal in every cell. Peak heap is equal except rs/llvm registry (+384 bytes).
