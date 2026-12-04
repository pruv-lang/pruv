# LMAP-CE: terminal settings read (Lair @ cabeafa5)

This bench ports Lair's `src/logic/terminal-settings.ts` (the whole file, 31 lines): the storage key, the defaults, the
font size range, `validTerminalFontSize`, `LEGACY_STYLE` and `readTerminalSettings`.

Hand Rust came first (`hand/termsettings.rs`). Pruv follows in `root.pruv` with the same 19 fns in the same order, and its
contracts pin the values. The judge is Node running the Lair lines themselves.

## Pieces (Lair commit cabeafa5)

| Lair lines | what | Port (hand and root.pruv, same order) |
|---|---|---|
| 2 | `TERMINAL_SETTINGS_KEY` | `terminal_settings_key()`, a fn (LMAPAL-G2) |
| 4 | `TERMINAL_SETTINGS_DEFAULTS` | one fn per field: `default_shell_id`, `default_font_size`, `default_composer`, `default_look`, `default_theme` |
| 6-7 | `TERMINAL_FONT_SIZE_MIN` / `MAX` | `terminal_font_size_min()` 10, `terminal_font_size_max()` 24 |
| 10-12 | `validTerminalFontSize` | `valid_terminal_font_size(kind, value)` |
| 15-18 | `LEGACY_STYLE` | `legacy_style(style)` (key → index, -1 when absent), `legacy_look(i)`, `legacy_theme(i)`: a fixed table compared directly |
| 21-31 | `readTerminalSettings` | `legacy` (l23), `includes` (`Array.includes`), and one reader per result field: `read_terminal_shell_id`, `read_terminal_font_size`, `read_terminal_composer`, `read_terminal_look`, `read_terminal_theme` |

Port notes:
- The host reads `saved` per field (LG-16) and passes a kind code and a value for each field: 0 undefined (key absent or
  set to `undefined`), 1 string, 2 integer, 3 boolean, 4 other. Fields whose kind does not carry the value get any value.
- The result struct has `String` fields (LMAPAH-G1), so there is one reader per field, each taking the same 14 params
  (6 kind/value pairs, `looks`, `themes`). `looks` / `themes` are `Vec<String>`.
- `validTerminalFontSize(value)` becomes `valid_terminal_font_size(kind, value)`. The host maps every value that is not
  an integer number to kind 4 "other": non-integer numbers, NaN, ±Infinity, strings, booleans, null, objects (including
  `new Number(13)`), arrays, functions, bigint (`10n`) and symbol. Kind 0 covers `undefined`. Integer numbers outside
  i64 (e.g. `1e20`) are out of scope; the host maps them to "other", which gives the same verdict (false) since they lie
  outside 10..24.
- `LEGACY_STYLE[style]` is a plain object lookup, so `toString`, `__proto__`, `constructor`, `hasOwnProperty`,
  `valueOf` reach the prototype. `legacy?.[0]` / `[1]` on those is `undefined`, so `??` falls back to the default — the
  same as the port's "not a key". This is an accident with no visible effect, so there is no known difference (the
  cases include those keys).
- Contracts spell literal matches as byte equalities (no `eq_range`, no `str` fn in contracts). The readers pin the
  default and a legacy hit (`style: "paper"` → look `card`, theme `paper`); no contract holds for an always-default
  result.

## Run

```
python3 bench/l3/termsettings/run.py --only cases              # judge (Node 26) vs hand and Pruv, rs/rust and rs/llvm
python3 bench/l3/termsettings/run.py --only mutants            # root.pruv mutants on rs/rust
python3 bench/l3/termsettings/run.py --only perf --rounds 11   # M and L cells vs hand
```

`cases` needs Node 26 and the Lair checkout (`git show cabeafa5:src/logic/terminal-settings.ts`), or `--lair-copy DIR`
holding the file at that commit. Outputs go to `work/`, which is ignored. Every run also checks the structure: the fn
names in `root.pruv` and in hand, in order.

The judge (`judge.mjs`) runs lines 1-31, asserted against the file at cabeafa5 by line number, first line and hash
(`12e4aca73aceab2d`). An export line for `LEGACY_STYLE` follows. Nothing is imported.

Case kinds:
- C: the key, the five defaults and the font size range.
- F: `validTerminalFontSize` over the integers -1, 0, 1, 9, 10, 11, 13, 23, 24, 25, 100, -10, -24, 2^31, 2^53,
  2^53+1, 2^63-1, -2^63 and `-0`; `undefined`, booleans, strings and 20 other values.
- R: `readTerminalSettings` over 6 field tokens and the two lists. Every field alone over every token kind; the legacy
  grid (look absent / undefined / string / other × style keys, prototype keys, near misses); list membership over 14
  lists (empty, the 8 looks / themes, both, `''`, case misses, duplicates, Hangul / emoji / `é`, a 100-byte name,
  prototype names); then 4000 random records (seed 1).

The harness gives a field whose kind does not carry its value a decoy (shell `x`, look `editor`, theme `paper`, style
`paper`, font 20, composer false), so a reader that skips the kind test shows up.

## Results (2026-12-04)

- Cases: 6316 (C 1, F 46, R 6269), 0 unexplained differences on rs/rust and on rs/llvm. No known differences.
- Mutants: 16 of 16 killed, 14 rejected by the verifier (ensures) and 2 by cases (`legacy_d2` 45 cases,
  `includes_last` 73 cases).
- Structure: 19 fns in each, same names in the same order.
- Perf (Mac only, PC remeasure owed: the PC lane answered 91 busy). Median ns, Pruv / hand, 21 rounds alternating;
  M = 100 records × 1000, L = 100,000 records; looks / themes 8 names; 1 allocation per read on both sides.

| back end | cell | look | theme |
|---|---|---|---|
| rs/rust | M | 0.973 | 0.962 |
| rs/rust | L | 1.004 | 0.884 |
| rs/llvm | M | 1.806 | 1.587 |
| rs/llvm | L | 1.381 | 1.225 |

  An 11-round run before gave rs/rust look L 1.062 (Mac load average near 40-90 at the time). rs/llvm is over 1.05 in
  every cell: open gaps LG-LLVM-9 (rs/llvm per-loop cost) and LMAPBZ-P1 (`string_eq` pick loop, 1.10-1.13x). The rs/llvm
  cells are recorded and kept off the gate.
