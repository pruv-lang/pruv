# LMAP-CE: terminal settings read (Lair @ cabeafa5)

This bench ports Lair's `src/logic/terminal-settings.ts` (the whole file, 31 lines): the storage key, the defaults, the
font size range, `validTerminalFontSize`, `LEGACY_STYLE` and `readTerminalSettings`.

Hand Rust came first (`hand/termsettings.rs`). Pruv follows in `root.pruv` with the same 21 fns in the same order, and its
contracts pin the values. The judge is Node running the Lair lines themselves.

## Pieces (Lair commit cabeafa5)

| Lair lines | what | Port (hand and root.pruv, same order) |
|---|---|---|
| 2 | `TERMINAL_SETTINGS_KEY` | `terminal_settings_key()`, a fn (LMAPAL-G2) |
| 4 | `TERMINAL_SETTINGS_DEFAULTS` | one fn per field: `default_shell_id`, `default_font_size`, `default_composer`, `default_look`, `default_theme` |
| 6-7 | `TERMINAL_FONT_SIZE_MIN` / `MAX` | `terminal_font_size_min()` 10, `terminal_font_size_max()` 24 |
| 10-12 | `validTerminalFontSize` | `valid_terminal_font_size(kind, value)` |
| 15-18 | `LEGACY_STYLE` | `legacy_style(style)` (key → index, -1 when absent), `legacy_look(i)`, `legacy_theme(i)`: a fixed table compared directly |
| 21-31 | `readTerminalSettings` | `legacy` (l23), `includes` (`Array.includes`), the `TerminalSettings` record, one helper per result field (`read_shell_id`, `read_font_size`, `read_composer`, `saved_legacy` for l23 over `saved`, `read_look`, `read_theme`) and `read_terminal_settings(saved, looks, themes)` |

Port notes:
- `saved` is a host `HashMap<String, Field>` read by borrow (R-6f-17, LG-16): a missing key is an absent field, and a
  `Field { kind, text, num, flag }` carries the value's kind code (0 undefined — a key set to `undefined`, 1 string,
  2 integer, 3 boolean, 4 other) and the value the kind carries; the other members hold anything. Map values cannot be
  `String` or `Option<String>` yet (LG16-F2), so a field is a struct. `readTerminalSettings` returns one owned
  `TerminalSettings { shell_id, font_size, composer, look, theme }`. `looks` / `themes` are `Vec<String>`.
- The map form is rs/rust only: rs/llvm refuses a host map with codegen/unsupported_type (lane L follow-up LG16-L1).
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
python3 bench/l3/termsettings/run.py --only cases              # judge (Node 26) vs hand and Pruv, rs/rust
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
- R: `readTerminalSettings` over 6 field tokens (`u` a missing key, `U` a key set to `undefined`) and the two lists. Every field alone over every token kind; the legacy
  grid (look absent / undefined / string / other × style keys, prototype keys, near misses); list membership over 14
  lists (empty, the 8 looks / themes, both, `''`, case misses, duplicates, Hangul / emoji / `é`, a 100-byte name,
  prototype names); then 4000 random records (seed 1).

The harness builds one `saved` map per record for hand and one for Pruv (each with its own `Field`). A `Field` whose kind
does not carry a value gets a decoy (text `x` / `editor` / `paper`, num 20, flag false), so a reader that skips the kind
test shows up.

## Results (2026-12-05, LG-16-F: `saved` as a host map)

- Cases: 6316 (C 1, F 46, R 6269), 0 unexplained differences on rs/rust. No known differences. rs/llvm is not run
  (the host map is refused there, LG16-L1).
- Mutants: 19 of 19 killed, 12 rejected by the verifier (ensures) and 7 by cases (`font_default` 3699, `composer_kind`
  2785, `shell_kind` 1715, `look_no_kind` 786, `legacy_look_absent` 161, `includes_last` 73, `legacy_d2` 45).
- Structure: 21 fns in each, same names in the same order.
- Perf: smoke only, counted in REMEAS-n. Mac (load average about 13), 11 rounds alternating, the PC Linux lane answered
  91 busy. One `read_terminal_settings` per record, M = 100 records × 1000, L = 100,000 records:

| back end | cell | read |
|---|---|---|
| rs/rust | M | 1.441 |
| rs/rust | L | 1.195 |

  Pruv makes about 6.5 allocations per read against hand's 3: `string_to_str(f.text)` of a map-value field copies,
  since STR-COPY-1 borrows only a `String` local, so `includes` and `string_from` each get a copy. Under 1.5x, so not
  chased here.

## Results (2026-12-04, per-field readers before LG-16-F)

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

## Perf (PC Linux, REMEAS-2, K=5)

Measured 2026-12-05 on tree 9b1fc918, `run.py --only perf` 5 times with 15 rounds per run. Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These counted numbers replace the earlier Mac and smoke numbers above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | read cell=L | 1.027 (1.015-1.042) | over hand in every run |
| rs/rust | read cell=M | 1.407 (1.389-1.467) | over hand in every run |
