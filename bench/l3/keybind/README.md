# Lair keybindings

Hand Rust and proof-checked Pruv ports of Lair `src/logic/keybindings.ts` at
`dc75b4738`. The Node judge checks SHA-256 of the logic module and both shared
table modules before executing their pinned TypeScript. It needs Node with
`stripTypeScriptTypes` (Node 22.13 or later), Python 3, rustc, Clang for LLVM,
and a prebuilt rs compiler.

```sh
python3 bench/l3/keybind/run.py --only cases [--lair-copy DIR]
python3 bench/l3/keybind/run.py --only mutants [--lair-copy DIR]
python3 bench/l3/keybind/run.py --perf [--rounds 9] [--lair-copy DIR]
```

Set `PRUVC_RS` to select the compiler. Without `--lair-copy` the three sources
are read with `git show` from `LAIR_REPO`; a copy directory must contain the
pinned `src/` paths. The default seed is 2026 and the default random count is 200.
The run directory (with the eight generated mutant copies) is ignored.
The judge distinguishes an executed mismatch from a verification, build or runner
failure. Aggregate comparisons preserve the order of override and leader entries.

| Pieces | Hand Rust and Pruv structure |
| --- | --- |
| Key grammar, menus, event names, aliases | `Key { mods: Mods, code: usize }`, `parse_key -> Option<Key>`, event modifiers as an `EventMods` record, `Option` where there is no key. |
| Protected and browser classes | Constant code predicates over a dense concrete-code domain; `Option<Issue>` and `Option<WebClass>`. |
| Command table and defaults | One `Bind` per command with string lists and a `WebMode` enum; a default is a `KeyRef { list, index }`, so its original spelling is kept. |
| Effective keys, cleaning, conflicts, validation, sanitization | `Vec<OverrideEntry>` in, `Vec<Entry { command, keys: Vec<StoredKey> }>` out; refusals are `Option<Reject>` with a `RejectKind` enum. |
| Leader grammar, labels, event routing, validation and sanitization | `LeaderToken`, `LeaderStatus`, `LeaderEntry`, `Vec<LeaderChange>`. Exact Shift matches precede fallback. Validation keeps input error order and sanitization removes duplicates in reverse command order. |
| Record boundaries and output | The host reads unknown values and enumerates records. Flat packets exist only in the test harness; the judge rebuilds JS objects. |

The two ports pair 94 functions by name, in the same order, with the same data
types. One signature difference remains: the hand port bundles borrowed
arguments in `BindFacts`, `OverrideInput` and `LeaderInput`, while the Pruv
functions take the same fields as separate parameters, because a borrowing struct
cannot cross a host entry (LMAPZA-G1). The hand port walks bytes as `u8` with
`usize` indexes; Pruv indexes byte views with signed integers. Its compiler
requires direct text calls for `Vec<String>` elements, so both ports use small
comparison helpers there. Pruv also carries proof-driven length and range guards
that the hand port omits. Both repair loops use the pinned table's disjoint
concrete defaults, audited by the judge on all four platforms, to bound repairs.
The ABI allows up to 1,000 command rows and 1,000 override and leader entries.
The direct conflict cell uses normalized map input, as the internal Lair
validation caller does. Override validation and sanitation accept longer raw
key lists and cover the case where filtering them leaves a valid short list.

| KD | Classification | Difference and asserted examples |
| --- | --- | --- |
| KD-1 | Intentional grammar boundary | ASCII trim rejects NBSP, em space and BOM around key names. |
| KD-2 | JS case-folding accident | ASCII case lookup rejects Kelvin sign in `Ctrl+K`. |
| KD-3 | Raw fallback accident | The web list ignores unparsed `Cmd+Q` and `Shift+Cmd+B` even on macOS. Concrete text fallback still preserves the input. |
| KD-4 | Object prototype bug | Event and numpad tables reject inherited names such as `constructor`, `toString` and `__proto__`. |

| Gap | Effect here |
| --- | --- |
| LMAPZA-G1 | A borrowing struct cannot be a host entry parameter, so the three argument bundles of the hand port are separate parameters in Pruv. |
| LMAPZA-G2 | The LLVM back end refuses a host result holding a nested record with a `usize` field, so `Reject` and `Conflict` carry `source`, `mods` and `code` directly, in both ports. |
| LMAPFA-G1 | A borrowed `Vec<String>` element binding was rejected in the earlier port; the element is still passed directly to a text helper (not rechecked). |
| LMAPEK-P1 | Generated Rust checks representation lengths of the string lists at each public entry. |

The smoke mode alternates the two implementations and prints time, allocations,
peak heap and max RSS ratios for normalize, event, validate, sanitize and
conflict. The three L cells load all 180 commands with two keys each.
Validation can stop at a fixed command. Timings exclude wire encoding and object
reconstruction.

Verified with the default seed and 200 random iterations. Both backends each
matched all 20,765 cases (1,866 fixed) in hand and Pruv, including 28 assertions
for the KD rows. Both killed all eight mutants.

## Perf smoke (PC Linux, dc75b4738)

Measured 2026-12-10, median of 9 alternating processes, WSL 1-min load about 3.
Ratio = Pruv / hand. Max RSS is equal in every cell. These are smoke numbers; a
quiet remeasure is still owed.

| back end | cell | time | allocations (Pruv / hand) | peak heap bytes (Pruv / hand) |
|---|---|---|---|---|
| rs/rust | normalize_key M | 0.922 | 1 / 1 | 32 / 32 |
| rs/rust | key_from_event M | 0.997 | 2 / 2 | 64 / 64 |
| rs/rust | validate_overrides L | 1.513 | 24 / 24 | 1056 / 1056 |
| rs/rust | sanitize_overrides L | 1.157 | 284 / 284 | 35936 / 35936 |
| rs/rust | find_conflict L | 1.155 | 188 / 188 | 41728 / 41728 |
| rs/llvm | normalize_key M | 0.891 | 1 / 1 | 32 / 32 |
| rs/llvm | key_from_event M | 0.836 | 2 / 2 | 64 / 64 |
| rs/llvm | validate_overrides L | 2.359 | 61 / 24 | 3272 / 1056 |
| rs/llvm | sanitize_overrides L | 2.344 | 1420 / 284 | 141928 / 35936 |
| rs/llvm | find_conflict L | 1.953 | 604 / 188 | 76696 / 41728 |

Rust back end overhead comes from the public entry walking every string list to
check its length. LLVM overhead comes from the host bindings building a view
(one allocation per non-empty string list) for each `Bind` the program reads.

## Earlier measurement (8bd72631, previous port shape, REMEAS-7, K=5)

Measured 2026-12-06 on main 24a2956d, perf mode of run.py with 15 rounds; WSL 1-min load 0.8-0.9 at run start. Ratio = Pruv / hand,
median (min-max) of the per-run ratios. Kept as a record; it does not describe the current code.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | normalize_key M | 0.900 (0.830-0.930) | at or under hand |
| rs/rust | key_from_event M | 1.050 (0.990-1.190) | noise band (over median) |
| rs/rust | validate_overrides L | 0.970 (0.960-1.090) | noise band (under median) |
| rs/rust | sanitize_overrides L | 1.020 (0.780-1.050) | noise band (over median) |
| rs/rust | find_conflict L | 1.000 (0.940-1.100) | noise band (under median) |
| rs/llvm | normalize_key M | 0.890 (0.880-0.930) | at or under hand |
| rs/llvm | key_from_event M | 0.850 (0.820-0.960) | at or under hand |
| rs/llvm | validate_overrides L | 0.950 (0.940-1.060) | noise band (under median) |
| rs/llvm | sanitize_overrides L | 0.970 (0.930-1.000) | at or under hand |
| rs/llvm | find_conflict L | 0.970 (0.900-1.000) | at or under hand |
