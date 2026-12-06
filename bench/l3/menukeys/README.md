# LMAP-KU menukeys

Pure menu-open and keyboard decisions from Lair's `src/renderer/context-menu.ts` at **8bd72631**.
The handwritten Rust and Pruv modules take host facts and return decisions. The host performs
DOM operations, positioning, registry lookups, timer handling, and action callbacks.

| Lair lines | Port | Decision |
|---|---|---|
| 53–58, 512 | `kept_groups` | Indexes of positive-size groups in input order |
| 53–58, 700, 704 | `any_group` | Whether a positive-size group exists |
| 632–647 | `activate_code` | 0 ignore, 1 focus, 2 open submenu, 3 close and run |
| 664–666, 722–728 | `reopen_blocked` | Same anchor and elapsed time below 600 ms |
| 699–703 | `selection_extra_applies` | Append selection groups when all eligibility checks pass |
| 706–710 | `open_flags` | Anchor, choose origin, and restore focus |
| 511–525 | `open_decision` | 1 empty, 2 hook guard, 3 post-close guard, 4 missing main, 0 open |
| 733–796 | `menu_key` | Keyboard action and optional index |
| 781–788 | `typeahead` | First matching index in rotation order |
| 849–879 | `context_event_gate` | 0 ignore, 1 prevent default, 2 try mouse opening, 3 prevent default and fire long press |

## Host decoding

- Pass `[]` for an absent submenu and `[n]` for a flat submenu. Pass group sizes for nested menus.
  `activate_code.ready` means item and state exist. `menu_key.facts.ready` means state and main exist.
- Pass elapsed milliseconds floored to an integer and a large elapsed value for initial timestamps of
  negative infinity. Compare anchor and state identity in the host. Sample the callback outcomes in
  the order of the show guards and run each callback only when reached.
- Key codes 0–13 are ContextMenu, F10, ArrowDown, ArrowUp, Home, End, ArrowRight, ArrowLeft,
  Escape, Enter, Space, Tab, another key with UTF-16 length 1, and all other keys. Use index `-1`
  for no current item in the chosen level. The bounds are `-1 <= index < count <= 1000000`.
- Key actions 0–8 are ignore, close with refocus, close without refocus, focus target, handled
  no-op, open current submenu, close submenu and focus owner, activate current, and type-ahead.
  Actions 1 and 3–8 consume the event. Action 3 carries the focus target and action 8 carries the
  current index. All other targets are `-1`.
- For type-ahead, take JavaScript `label.charAt(0).toLowerCase()` and `key.toLowerCase()`.
  Encode an empty label as `-1`, one UTF-16 unit as `u0`, and two as `65536 + u0*65536 + u1`.
  The judge encodes these values for both harness lanes. Cases include dotted capital I, the Kelvin sign,
  a supplementary character, NUL, and empty labels.
- The host handles a missing context-event target before calling the port. Pointer kind is 0 for
  empty or undefined, 1 for touch, and 2 for other. Pending press means a press exists, is unopened,
  and has a live timer. For gate result 2, the host prevents default only if the attempted opening succeeds.

## Run

```sh
python3 bench/l3/menukeys/run.py --only cases
python3 bench/l3/menukeys/run.py --only mutants
python3 bench/l3/menukeys/run.py --only perf --rounds 4
```

Cases and mutants need Node with `node:module.stripTypeScriptTypes`, Rust, and the Rust Pruv compiler.
The LLVM lane also uses clang. The driver reads the pinned git object from `~/Projects/lair` by default.
Use `--lair-copy PATH` for a checkout containing the pinned file and `--seed` or `--random` to vary
seeded fixtures. Use `PRUVC_RS` to select a compiler binary. Outputs go to ignored `work/`.

The judge checks the copied TypeScript line by line, strips types, and runs the checked slices with
small fakes. It observes focus, consume, close, activation, and open calls. The show prefix runs
through the main-level guard before returning control to the fake renderer. Lines 881–885 are pinned
as adjacent context and belong to the separate host keyboard-open handler. Fixtures exercise
boundary windows, empty levels, wraps in both directions, overlapping guards, and seeded inputs.

## Hand Rust vs Pruv structure

| Functions | Types and ownership | Loops | Allocation sites | Structural differences |
|---|---|---|---|---|
| `kept_groups` | borrowed i64 slice, owned vector result | one forward scan | empty vector and one reserve, then push | 0 |
| `any_group` | borrowed i64 slice | one forward scan with early return | none | 0 |
| `typeahead` | borrowed i64 slice, scalar result | two forward scans with early return | none | 0 |
| `activate_code`, `reopen_blocked`, `selection_extra_applies`, `open_decision`, `context_event_gate` | scalar values | none | none | 0 |
| `open_flags`, `menu_key` | scalar values and by-value structs | none | none | 0 |

Both sides walk slices with `usize` counters and cast to i64 where a position leaves the loop. On LLVM the generated
vector ABI is read via `as_slice()` in the harness. `KeyFacts` compiles as a struct at the public entry.
The smoke cells alternate lane order each round. `tiny` uses a wrapping ArrowDown and `M` scans 1,024
entries with its match at index 1,019.

## Known differences and contract gaps

There are no known behavioral differences within the decoded host domain. Negative group sizes
are treated like empty groups in synthetic fixtures because JavaScript array lengths are nonnegative.

All ten public entries pass verification. `kept_groups` proves that output entries are valid,
positive, and strictly increasing, and that the result is nonempty iff there is a positive group.
The stronger completeness property that every positive group appears was attempted with a
quantified loop invariant. The verifier returned `verify_unknown` during invariant preservation.
The judge checks complete output and catches the mutant that drops later positive groups.
`typeahead` verifies matches, misses, and firstness across both halves. The scalar decisions and
key-action contracts cover each code, time threshold, and wrap case.

LG-USIZE: positions usize, bytes u8

## Perf (PC Linux, REMEAS-10, K=5)

Measured 2026-12-06 on main 2e90513a, perf mode of run.py with 15 rounds; WSL 1-min load 4.6-4.8 at run start. Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These numbers replace the earlier smoke figures above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | tiny | 0.810 (0.773-0.810) | at or under hand |
| rs/rust | M | 0.998 (0.992-1.001) | noise band (under median) |
| rs/llvm | tiny | 1.000 (1.000-1.000) | at or under hand |
| rs/llvm | M | 1.011 (1.004-1.018) | over hand in every run |
