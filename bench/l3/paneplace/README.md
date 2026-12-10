# paneplace: choosing the set and pane that opens a chat

Port of the placement functions in `src/renderer/pane-place.ts` at Lair `dc75b4738`, with the pane cap read from
`src/logic/pane-layout-tree.ts` and `src/shared/session-run.ts`. Hand Rust (`hand/paneplace.rs`) was written first;
`root.pruv` follows it function by function (27 functions, same names, same order; `run.py` checks this).

| Lair | hand Rust and Pruv |
|---|---|
| `MAX_LEAVES` | `max_leaves` |
| `emptyPaneSetting` | `empty_pane_setting` |
| `firstEmptyChatPane` | `first_empty` |
| `shownHere` | `shown_here` |
| `setsShowing` | `sets_showing` |
| `openInEmptyPane` | `open_in_empty` |
| `placeInEmptyPane` | `place_start`, `place_terminal`, `place_empty`, `place_mode`, `place_created`, `place_grown`, `place_added` |
| `openInSetOf` | `open_in_set`, `open_other`, `open_other_done` |
| `closeInSetOf` | `find_set`, `close_done` |
| `openQuietHere` | `quiet_here`, `quiet_brief` |
| `openInNamedPane` | `named_start`, `named_available`, `named_done` |
| `setBrief` | `brief_field` |
| `placeDroppedSession` | `leaf_shown`, `drop_start` |
| `goToPlace`, `revealAcrossSets` | `reveal_start` |

## What the host passes

- A current pane is `Pane { terminal, showing_new, focused, typed, budget, shows }`. `typed` is "the new-chat draft is
  not empty after JS `trim()`", `budget` is "the pane has a stored budget choice", `shows` is "this pane shows the
  target chat (as a chat or as an engine terminal)". Text and id comparisons stay in the host.
- Saved sets come in stable rank order, leaves in tree order. `ends` holds the cumulative leaf count of each set; a set
  without a layout repeats the previous end. `sets_showing` returns `SetPlace { set, pane }` with a zero-based set
  position and a one-based pane number. On an end that is out of range it returns what it collected so far.
- A leaf of the set a chat is dropped on is `SavedLeaf { chat, terminal }`: whether the entry's own chat id, or its
  terminal's chat id, is the dropped chat.
- `Step` is either a final result (`Focused`, `Opened`, `Kept(reason)`, `Full`, `Changed`, `Elsewhere`) or the next
  host action (`Open`, `PlaceQuietly`, `Grow`, `CreateSet`, `CreateAndSwitch`, `FocusExisting`, `LookUp`, `PlaceInSet`,
  `SwitchSets`). `harness.rs` shows how a host drives it.
- A dropped chat on the current set runs the placement chain with `drop_grow`: draft and budget panes are not treated
  as empty, the empty-pane setting is ignored, and no pane is added at the 16-pane cap.

## Checks

`judge.mjs` cuts 17 line ranges from the three pinned files, checks each by sha256, and runs them against a stub host.
It compares return values and the order and arguments of host calls (including the `'human'` argument of `openSession`
and `switchTo`, and `carry` of `growPane`). No known differences.

- Cases (Mac): 4505 boundary + 2992 fixed + 51000 random (seed 1) = 58497, on rs/rust and rs/llvm, 0 differences.
  The fixed cases put U+0000-U+001F, `"`, `\`, U+2028, U+2029, U+FEFF, a lone surrogate and the empty text into the
  draft text and the chat id (both are compared or trimmed by the host), and run 0 / 1 / 16 / 17 panes of one kind.
- Mutants (Mac): 12, on both back ends. The verifier rejects all 12, and an unverified build of each also fails cases.

Contracts state the first matching pane for `first_empty`, `find_set`, the existence tests, and the exact answer of
every decision function. For `sets_showing` they state only the length bound, the empty input and the single-leaf
match; order and first-leaf choice in general are checked by cases.

## Running

Needs Node 22.13+, Python 3, the Rust and LLVM tools and a built `pruvc-rs` (`PRUVC_RS` / `PRUV_CLANG` override).

```sh
python3 bench/l3/paneplace/run.py                      # cases, mutants, perf smoke; reads Lair from $LAIR_REPO or ~/Projects/lair
python3 bench/l3/paneplace/run.py --only cases
```

On a machine without the Lair repository, make a copy of the three pinned files where it is available and pass it
with `--lair-copy` (keep the copy untracked):

```sh
for f in src/renderer/pane-place.ts src/logic/pane-layout-tree.ts src/shared/session-run.ts; do
  mkdir -p "bench/l3/paneplace/lair_copy/$(dirname $f)"
  git -C "$LAIR_REPO" show "dc75b4738:$f" > "bench/l3/paneplace/lair_copy/$f"
done
python3 bench/l3/paneplace/run.py --lair-copy bench/l3/paneplace/lair_copy
```

## Perf smoke

PC Linux, 2026-12-10, tree 14a40073 (main 62493837 base) plus this change, 9 alternating rounds, loaded (1-min load
7.7); smoke only, not a counted measurement. Ratio = Pruv / hand. `M` = 10000, `L` = 1000000 panes or leaves.

| back end | cell | time | allocations | peak heap | max RSS |
|---|---|---|---|---|---|
| rs/rust | first_empty M | 1.012x | 0 / 0 | 1.000x | 1.000x |
| rs/rust | sets_showing M | 0.943x | 8 / 8 | 1.000x | 1.000x |
| rs/rust | sets_showing L | 0.987x | 14 / 14 | 1.000x | 1.000x |
| rs/llvm | first_empty M | 1.261x | 1 / 0 | 1.988x | 1.000x |
| rs/llvm | sets_showing M | 0.991x | 8 / 8 | 1.000x | 1.000x |
| rs/llvm | sets_showing L | 1.057x | 14 / 14 | 1.000x | 1.000x |

The extra allocation in rs/llvm `first_empty` is the generated host binding copying the `Vec<Pane>` on every call.

## History: REMEAS-10 (Lair 8bd72631, flag-code shape)

These cells measured the earlier port, which passed panes as integer flags; they do not describe the current code.
PC Linux, 2026-12-06, main 2e90513a, 15 rounds, K=5; ratio = Pruv / hand, median (min-max).

| back end | cell | ratio |
|---|---|---|
| rs/rust | first_empty M | 1.000 (1.000-1.007) |
| rs/rust | sets_showing M | 0.641 (0.636-0.643) |
| rs/rust | sets_showing L | 0.640 (0.595-0.663) |
| rs/llvm | first_empty M | 1.000 (0.998-1.002) |
| rs/llvm | sets_showing M | 1.019 (1.008-1.023) |
| rs/llvm | sets_showing L | 1.005 (0.959-1.042) |
