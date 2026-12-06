# Lair keybindings

Hand Rust and proof-checked Pruv ports of Lair `src/logic/keybindings.ts` at
`8bd72631`. The Node judge checks SHA-256 of the logic module and both shared
table modules before executing their pinned TypeScript. It needs Node with
`stripTypeScriptTypes` (Node 22.13 or later), Python 3, rustc, Clang for LLVM,
and a prebuilt rs compiler.

```sh
python3 bench/l3/keybind/run.py --only cases [--lair-copy DIR]
python3 bench/l3/keybind/run.py --only mutants [--lair-copy DIR]
python3 bench/l3/keybind/run.py --perf --rounds 3 [--lair-copy DIR]
```

Set `PRUVC_RS` to select the compiler. The export must contain the pinned
`src/` paths. The default seed is 2026 and the default random count is 200.
The run directory (with the four generated mutant copies) is ignored.
The judge distinguishes an executed mismatch from a verification, build or runner
failure. Aggregate comparisons preserve the order of override and leader entries.

| Pieces | Hand Rust and Pruv structure |
| --- | --- |
| Key grammar, menus, event names, aliases | Borrowed byte ranges, integer modifier masks and key indices. Event and numpad results use one optional string entry per field. |
| Protected and browser classes | Constant code predicates and a dense concrete-code domain. |
| Defaults, effective keys, clean/compare, conflict and override validation/sanitization | Parallel fact/input columns, ordered command slots with flat key ranges, dense owners and used codes. Defaults retain their original spellings. |
| Leader grammar, labels, event routing, validation and sanitization | Numeric token identities and seven ordered slots. Exact Shift matches precede fallback. Validation retains input error order and sanitization removes duplicates in reverse command order. |
| Record boundaries and output | Host reads unknown values and enumerates records. Entries return integer rejection codes, command IDs and key IDs/references. The judge rebuilds JS objects. |

The two ports pair 84 functions by name and share their types, loops and
sentinel results. The hand port walks bytes as `u8` with `usize` indexes;
Pruv indexes byte views with signed integers and represents byte reads as
integers. Its compiler requires direct text calls for `Vec<String>` elements,
so both ports use small comparison helpers there. Pruv also carries
proof-driven length and range guards that the hand port omits. Both repair
loops use the pinned table's disjoint concrete defaults, audited on all four
platforms, to bound repairs.
The ABI allows up to 1,000 command rows and 1,000 keys in each default column.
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
| LGRECOUT-L1 | The paired struct-with-text ABI cell is off on LLVM. Both lanes judge the two per-field entries. |
| LMAPFA-G1 | A borrowed `Vec<String>` element binding was rejected. Pass the element directly to a text helper. |
| LMAPEK-P1 | Generated Rust retains a representation length check on each `Vec<String>` element read. |

The smoke mode alternates the two implementations and prints ratios for normalize,
event, validate, sanitize and conflict. The three L cells load all 182
commands with two keys each. Validation can stop at a fixed command. Timings
exclude wire encoding and object reconstruction. Only smoke timings exist
(PC Linux, loaded machine); counted numbers are owed to a quiet remeasure.

Verified with the default seed and 200 random iterations. Both backends each
matched all 17,843 cases in hand and Pruv, including 10 assertions for the
four KD rows. Both killed all four mutants, with 26, 240, 21 and 21 runtime
mismatches in the order shown by the driver.

## Perf (PC Linux, REMEAS-7, K=5)

Measured 2026-12-06 on main 24a2956d, perf mode of run.py with 15 rounds; WSL 1-min load 0.8-0.9 at run start. Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These numbers replace the earlier smoke figures above.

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
