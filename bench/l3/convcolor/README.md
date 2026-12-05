# LMAP-CC: conversation color check: `isConversationColor`, `normalizeConversationColor` and the color constants (Lair @ cabeafa5)

The conversation color check of Lair (`src/backend/conversation-color.ts`) and every constant of
`src/shared/conversation-color.ts` (the file has no functions).

Hand Rust came first (`hand/convcolor.rs`). Pruv follows with the same 21 fns in the same order (`root.pruv`). The judge is
Node running the Lair lines themselves.

## Pieces (Lair commit cabeafa5)

| Lair lines | what | Port (hand and root.pruv, same order) |
|---|---|---|
| shared 5 | `CONVERSATION_COLORS` (16 names) | `conversation_colors() -> Vec<String>` over `color_at(i)` |
| shared 9 | `CONVERSATION_LEGACY_COLORS` (9 names) | `conversation_legacy_colors() -> Vec<String>` over `legacy_color_at(i)` |
| shared 16 | `DEFAULT_CONVERSATION_COLOR` `'blue'` | `default_conversation_color() -> String` |
| shared 25, 28 | `CONVERSATION_TAG_NAME_MAX` 24, `CONVERSATION_TAG_MAX` 64 | `conversation_tag_name_max() -> i64`, `conversation_tag_max() -> i64` |
| shared 31, 35 | `CONVERSATION_COLOR_STYLES` (4), `CONVERSATION_COLOR_STRENGTHS` (3) | `conversation_color_styles()`, `conversation_color_strengths()` `-> Vec<String>` |
| shared 37 | `DEFAULT_CONVERSATION_COLOR_STRENGTH` `'medium'` | `default_conversation_color_strength() -> String` |
| shared 13 | `CONVERSATION_HEX_PATTERN` `/^#[0-9a-f]{6}$/` | `is_lower_hex_color(t: [u8])`: length 7, `#`, 6 lowercase hex bytes (no `m` flag, so no trailing newline) |
| backend 4-10 | `PRESETS`, `LEGACY`, `isConversationColor(value: unknown)` | `is_conversation_color(is_string: bool, value: str) -> bool`; `is_preset` / `is_legacy` compare the 25 names directly |
| backend 13-17 | `normalizeConversationColor(value: unknown)` | `normalize_conversation_color(is_string: bool, value: str) -> Option<String>`; `is_hex_color` (either case) then `lower_hex` (ASCII A-Z +32) |

The host passes `typeof value === 'string'` and the text (`''` when it is not a string). A `new String('red')`, numbers,
`null`, `undefined`, arrays and objects are all non-strings (judged).

Port notes:
- Constants are fns (`pub const` is not exported, LMAPAL-G2). The check compares the names directly in a fixed `||` chain
  in both hand and Pruv and never calls a list fn per value (STRCOPY-F1).
- Bytes: the value is UTF-8 `str` read as bytes. Every name and the hex pattern are ASCII; the TS `toLowerCase()` only runs
  on a value that already matched `#` + 6 ASCII hex, so ASCII lowering is exact. No known differences, no spec judge.

## Run

```
python3 bench/l3/convcolor/run.py --only cases     # judge (Node 26) vs hand and Pruv, rs/rust and rs/llvm
python3 bench/l3/convcolor/run.py --only mutants   # 14 root.pruv mutants
python3 bench/l3/convcolor/run.py --only perf      # M (100 values) and L (100,000 values) cells vs hand
```

`cases` needs Node 26 and the Lair checkout (`git show cabeafa5:<file>`), or `--lair-copy DIR` holding
`src/shared/conversation-color.ts` and `src/backend/conversation-color.ts` at that commit. The judge's `lair.ts` holds
shared lines 1-37 and backend lines 4-17 (51 lines, 2 ranges), each range asserted by line number, first line and sha256
prefix; the backend's import line is dropped. Outputs go to `work/`, which is ignored. Every run also checks the
structure: the fn names in `root.pruv` and in hand, in order.

## Results (2026-12-04)

- cases: 4,639 cases, 0 differences on rs/rust and rs/llvm.
- mutants: 14 of 14 killed (3 by the judge, 11 refused by the verifier).
- perf (Mac only, loaded; PC remeasure owed), ratio = Pruv / hand, allocations equal:

| cell | rs/rust | rs/llvm |
|---|---|---|
| is M | 0.616 / 0.670 | 1.019 / 1.002 |
| is L | 0.920 | 0.948 |
| norm M | 1.067 / 0.862 | 1.027 / 1.012 |
| norm L | 0.937 | 1.033 |

(two numbers = first run, M re-run of 31 rounds). The generated `lower_hex` / `normalize` match hand line for line; the first
norm M 1.067 did not repeat.

## Perf (PC Linux, REMEAS-2, K=5)

Measured 2026-12-05 on tree 9b1fc918, `run.py --only perf` 5 times with 15 rounds per run. Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These counted numbers replace the earlier Mac and smoke numbers above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | is cell=L | 0.974 (0.965-0.982) | at or under hand |
| rs/rust | norm cell=L | 0.940 (0.937-0.950) | at or under hand |
| rs/rust | is cell=M | 0.844 (0.825-0.856) | at or under hand |
| rs/rust | norm cell=M | 0.897 (0.894-0.919) | at or under hand |
| rs/llvm | is cell=L | 1.012 (0.978-1.030) | noise band (over median) |
| rs/llvm | norm cell=L | 0.983 (0.970-0.992) | at or under hand |
| rs/llvm | is cell=M | 0.974 (0.956-0.986) | at or under hand |
| rs/llvm | norm cell=M | 0.933 (0.920-0.936) | at or under hand |
