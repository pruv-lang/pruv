# Command gates and engine labels

This benchmark ports the pure decisions of Lair commit `dc75b4738`. The host resolves a command id with
`command_index` (`Option<usize>`) and passes table positions in `0..180`. It supplies the web flag and the
`Mode`, and renders any translated text from the returned value.

| Pruv entry | Lair source and lines | Result |
| --- | --- | --- |
| `command_id`, `command_index`, `command_group`, `command_runs`, `command_web`, `command_guest_hidden` | `src/shared/commands.ts` table | One fact of the 180-row table |
| `menu_command_ids` | `src/shared/commands.ts` menu layout and walk | Positions in menu order, no repeats |
| `command_usable` | `src/renderer/command-handlers.ts:74,92-104` | Usable with this web flag and `Mode` |
| `usable_commands` | Table-order pass over the same gate | Strictly increasing positions |
| `needs_workspace` | `src/renderer/command-handlers.ts:111-118` | Whether the command needs a workspace view |
| `login_label` | `src/renderer/engine-label.ts:8-10` | `LoginLabel::{Alias, Local, Remote}` |
| `engine_name` | `src/renderer/engine-label.ts:13-15` | `Option<EngineName>` |
| `origin` | `src/renderer/engine-label.ts:18-20` | `Origin::{Engine, Lair, Verbatim}` |
| `install_busy` | `src/renderer/engine-label.ts:23-26` | Takes `Option<Install>` |

Line 94 of the gate (a screen command without a handler) never fires on the pinned table, so the port has
no handler input; the judge answers every table id as handled and rejects any other lookup. The engine ids
and labels are read from `src/shared/contracts.ts:466,469,472,474,476` and `src/logic/engines.ts:4-6`.
The retired engine list is empty at this pin, so the port has no retired case. The host passes `""` for a
missing alias.

| Known difference | Lair | Port and judge |
| --- | --- | --- |
| KD-1: inherited keys such as `toString`, `constructor`, and `__proto__` | `engineDisplayName` returns a non-string through the prototype | `None`. The judge reports the exact keys it normalizes. `origin` still says `Verbatim`. |

## Tables, shapes and proofs

The tables in `root.pruv` and `hand/cmdgate.rs` were generated from the pinned `commands.ts`; the `T` cases
compare every row again. Both files declare the same 19 functions in the same order, and `run.py` checks
that. Since `8bd72631` the table lost `tool-ask-auto` and `tool-ask-ask` (later positions moved down by two),
`pane-set-1`..`pane-set-9` became web commands and joined the view menu as a submenu, and the login label
was added.

Menu arrays stay `[i64; N]` because separators, system roles and submenu openers are negative entries and
`[usize; N]` literals are refused. Fixed arrays of enums are refused too, so `command_group` is written as
position ranges (the table is sorted by group) and `engine_of` as a compare chain (`match` in hand Rust).

Contracts cover table bounds, the first menu entry (`settings`), membership of `pane-set-1` in both menus
and its usability on the web, the web-only board commands, `command_index("tool-ask-auto") == None`, and the
labels of the short engine ids, install states and login labels.

## Run

Use Python 3, Node with TypeScript stripping (Node 22.18 or newer), Rust, and clang for the LLVM lane. The
runner honors `PRUVC_RS`.

```sh
python3 bench/l3/cmdgate/run.py --hand-only
python3 bench/l3/cmdgate/run.py --only cases
python3 bench/l3/cmdgate/run.py --only mutants
python3 bench/l3/cmdgate/run.py --only perf
```

The Lair files are read with `git show dc75b4738:<path>` and never stored here. On a machine without the
checkout, pass `--lair-copy DIR` holding the five files under their `src/` paths. `commands.ts` is pinned
by line count and SHA-256, and every other judged range by a SHA-256 prefix in `judge.mjs`.

## Performance (smoke only, PC Linux)

2026-12-10, 15 rounds in each of 5 alternating hand / Pruv processes per back end. Ratio = Pruv / hand time.

| Cell | rs/rust | rs/llvm |
| --- | --- | --- |
| `usable_commands` M | 1.370 | 1.300 |
| `usable_commands` L | 1.368 | 1.295 |
| `command_usable` M | 1.373 | 1.288 |
| `command_usable` L | 1.367 | 1.292 |
| `needs_workspace` M | 1.310 | 1.084 |
| `needs_workspace` L | 1.325 | 1.085 |
| `origin` M | 0.951 | 0.927 |
| `origin` L | 0.956 | 0.919 |
| `command_index` M | 0.989 | 1.191 |
| `command_index` L | 1.002 | 1.197 |

Allocation counts and peak heap are equal in every cell; max RSS is 1.000x on both back ends. The target
stays 1.0x. The menu gates are 1.29-1.37x because hand Rust searches the menu with `slice::contains` and
Pruv has only the element loop; `needs_workspace` on rs/rust is 1.31-1.33x because hand Rust uses range
patterns in `matches!` and Pruv writes the comparison chain. With the same loop and chain in hand Rust those
cells measured about 1.0x (a check on a loaded Mac, not kept in the source). Both are missing language
features and are listed in the project gap list (LMAPYQ-G1, G2).

## History: performance of the old shapes (smoke only, PC Linux)

Nine rounds, median Pruv time over median hand time. These are smoke numbers, not acceptance numbers:
the target stays hand Rust 1.0x.

| Cell | rs/rust M | rs/rust L | rs/llvm M | rs/llvm L |
| --- | --- | --- | --- | --- |
| `usable_commands` | 0.796 | 0.861 | 0.725 | 0.732 |
| `needs_workspace` | 0.995 | 1.026 | 0.065 | 0.064 |
| `command_usable` | 0.802 | 0.807 | 0.724 | 0.768 |
| `origin_code` | 1.079 | 1.092 | 0.786 | 0.779 |

The cells over 1.0x are rs/rust `origin_code` (M, L) and `needs_workspace` (L); they are owed to a
later re-measurement. No cell reaches 1.5x. The cause of the very low rs/llvm `needs_workspace` ratio
has not been isolated, so it is not claimed as a speedup.

## History: perf of the old shapes (PC Linux, REMEAS-7, K=5)

Measured 2026-12-06 on main 24a2956d, perf mode of run.py with 15 rounds; WSL 1-min load 1.6-2.0 at run start. Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These numbers belong to the integer-coded port of Lair `8bd72631`.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | usable_commands M | 0.813 (0.787-0.817) | at or under hand |
| rs/rust | needs_workspace M | 1.001 (0.993-1.004) | noise band (over median) |
| rs/rust | command_usable M | 0.787 (0.769-0.801) | at or under hand |
| rs/rust | origin_code M | 1.085 (1.080-1.108) | over hand in every run |
| rs/rust | usable_commands L | 0.802 (0.790-0.809) | at or under hand |
| rs/rust | needs_workspace L | 1.003 (0.999-1.005) | noise band (over median) |
| rs/rust | command_usable L | 0.796 (0.785-0.803) | at or under hand |
| rs/rust | origin_code L | 1.083 (1.078-1.100) | over hand in every run |
| rs/llvm | usable_commands M | 0.724 (0.711-0.747) | at or under hand |
| rs/llvm | needs_workspace M | 0.067 (0.054-0.068) | at or under hand |
| rs/llvm | command_usable M | 0.736 (0.729-0.743) | at or under hand |
| rs/llvm | origin_code M | 0.786 (0.784-0.791) | at or under hand |
| rs/llvm | usable_commands L | 0.728 (0.718-0.734) | at or under hand |
| rs/llvm | needs_workspace L | 0.066 (0.064-0.067) | at or under hand |
| rs/llvm | command_usable L | 0.743 (0.731-0.749) | at or under hand |
| rs/llvm | origin_code L | 0.794 (0.779-0.799) | at or under hand |
