# LMAP-KX: choosing the set and pane that opens a chat

Eleven functions ported from `src/renderer/pane-place.ts` at Lair `8bd72631`.

| Lair | Pruv / hand Rust |
|---|---|
| `firstEmptyChatPane`, `shownHere`, `setsShowing` | `first_empty`, `shown_here`, `sets_showing` |
| `openInEmptyPane`, `placeInEmptyPane` | `open_in_empty`, `place_*` |
| `openInSetOf`, `closeInSetOf` | `find_set`, `open_in_set`, `open_other*`, `close_in_set`, `close_done` |
| `openQuietHere`, `openInNamedPane` | `quiet_here`, `quiet_brief`, `named_*` |
| `setBrief`, `revealAcrossSets` | `brief_field`, `reveal_*` |

The current pane flags are: 0 other, 1 empty chat pane, 2 empty pane to protect in quiet mode,
3 pane showing the target chat. The host performs the same JS `trim()` and ID equality checks as
the original. It passes saved sets in stable rank order and leaves in tree order. `ends` holds the
cumulative leaf count of each set. A set without a layout repeats the previous end.
`sets_showing` returns pairs of a zero-based set position and a one-based pane number.
On an invalid end it returns the pairs collected up to that point. ID 0 in `find_set` is the
current set.

Result codes: 1 focused, 2 opened, 3-5 kept (setting/room/terminal), 6 full, 7 none, 8 changed,
9 elsewhere, 20 ok, 21 last. Codes 10-19 request a host action or the next step:
10 open, 11 place quietly, 12 grow, 13 create a set, 14 create and switch, 15 focus the existing
chat, 16 look up the next fact, 17 open quietly in the current set, 18 place in another set,
19 switch sets.
`harness.rs` shows how a host calls the entries and restores IDs and names.

The Node judge asserts the pinned original line by line, then runs only the needed functions. It
compares the return values of the 11 functions and the order of calls such as placing and
switching. There are no known differences. Node checks the general order and first-leaf choice of
`sets_showing`; the contracts fix only the result size on empty input and the exact pair for a
single match.

## Running

Linux needs Node 22.13+, Python 3, the Rust and LLVM tools and a built `pruvc-rs`. Set
`PRUVC_RS` or `PRUV_CLANG` to point at the tools if needed.

On the machine that has Lair, extract the pinned file into `bench/l3/paneplace/lair_copy`.
The folder is untracked: do not commit it, and delete it afterwards. (`bench/l3/*/work/` is not
usable for this, because it is excluded from git and is not copied to the PC.)

```sh
mkdir -p bench/l3/paneplace/lair_copy/src/renderer
git -C /Users/spica4345/Projects/lair show 8bd72631:src/renderer/pane-place.ts > bench/l3/paneplace/lair_copy/src/renderer/pane-place.ts
bash /Users/spica4345/Projects/pruv/work/gate/linuxrun.sh -C <worktree> -- 'python3 bench/l3/paneplace/run.py --lair-copy bench/l3/paneplace/lair_copy'
rm -rf bench/l3/paneplace/lair_copy
```

Without `--only`, all three stages (`cases`, `mutants`, `perf`) run on both backends. `--seed`,
`--random`, `--rounds` and `--sizes M,L` are also supported. The performance cells are
`first_empty M` and `sets_showing M/L`; each round swaps the order in which hand and Pruv are
measured in the same process. These numbers are smoke only.
