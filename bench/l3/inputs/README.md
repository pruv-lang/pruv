# bench/l3/inputs — LMAP-B: UTF-16 input checks from Lair

Lair source: `/Users/spica4345/Projects/lair` at commit **657ef63e** (657ef63e1320da98ee1498670afb17dae220bfff), read only.
Only the pure checks are ported; no IO.

| Piece (Lair 657ef63e) | Hand Rust (`hand/inputs.rs`) | Pruv (`root.pruv`) |
|---|---|---|
| `src/backend/inputs/common.ts` `validEffort` | `valid_effort(Option<&[u16]>) -> bool` | not ported: `Option<ref [u16]>` is `parse/small_int_unsupported` (P11), gap LMAPB-G1. The hand lane is judged; the Pruv lane prints `blocked` |
| `src/backend/migrate/memory-split.ts` `clip` | `clip(&[u16], i64) -> &[u16]` + driver `clip_len_test` | `clip(text: [u16], max) -> ref [u16] from(text)` + `pub clip_len_test` (a `ref` result is not a host entry, as LMAPA-G3) |
| `src/backend/transfer/schema.ts` `plainFileName` (with `UNSAFE_CHARS`, `RESERVED`) | `plain_file_name(&[u16]) -> bool` | `pub fn plain_file_name(name: [u16]) -> bool` |

## Boundary decoding

- A JS string is UTF-16 code units, so every string is `&[u16]` / `[u16]` (P2). Lone surrogates are legal inputs; the
  harness reads them as hex of u16 units, never through UTF-8.
- `validEffort(effort: unknown)`: the JSON layer gives `Some(units)` for a string and `None` for anything else
  (number, null, undefined, boolean, array, object with `length`).

## Intent / bug / accident

| TS behaviour | Kind | Port |
|---|---|---|
| effort: a string of 1..=40 UTF-16 units | intent | hand: same |
| clip: first `max` units, one fewer when unit `max-1` is a high surrogate (D800..DBFF) | intent | same, contracts pin all three cases |
| clip: a low surrogate or lone high surrogate inside the kept part stays | intent (only the cut end is fixed) | same |
| clip: `max == 0` gives `""` (`charCodeAt(-1)` is NaN) | intent | `if max > 0` guard, result length 0 |
| clip: negative `max` slices from the end (`slice(0, -k)`) | accident, not ported | `requires max >= 0`; callers pass the positive caps `SECTION_CAP`, `TEXT_CAP` |
| name: 1..=255 units, no `<>:"|?*\/` or U+0000..U+001F, no trailing `.`/space, no device name | intent | same |
| `RESERVED` with `/i` (non-unicode): folds ASCII letters only, so `ſon`, Kelvin `K`, `İ` are not reserved | intent | ASCII A-Z fold, cases include those letters |
| `name !== '.'`, `name !== '..'`, `basename(name) === name` | redundant: cannot fail after the unsafe-char and trailing-dot checks | dropped (same as LMAP-A's Tab check) |

Known differences: none. Every case is judged by the TS output.

## Structure vs hand

Same functions, loops, borrows, subslices and early returns; 0 allocations in both. Diff = 0 except the note below.

| Spot | Hand | Generated Rust | Note |
|---|---|---|---|
| `clip` | `&text[..max-1]` / `&text[..max]` | `subview` → `get_unchecked(0..max-1)` / `(0..max)` | same borrow of `text` |
| `unsafe_unit` param | `u16` | `i64` (unit read widens to i64) | as LMAP-A `ext_is`; a zero-cost widening |
| entry guards | none | `requires` check and the length bound check at `pub` entries | the usual entry checks |

## Results (PC Linux lane, slot 3)

- Cases: 8665 (E 773, C 3070, F 4822; boundaries + random, seed 1). rs/rust and rs/llvm: **0 unexplained differences**,
  0 known differences. Pruv lane `blocked` for the 773 effort cases (LMAPB-G1).
- Mutants: 14/14 killed — 9 rejected by the verifier (8 `ensures`, 1 `index_oob`), 5 detected by the cases (spec and body
  edited together).
- Perf (median ns of 9 rounds, ratio = Pruv / hand, allocs 0/0, lane load 5.3 on 20 cpus):

| Backend | Cell | n | Pruv | Hand | Ratio |
|---|---|---|---|---|---|
| rs/rust | clip | 1e4 | 13234 | 14405 | 0.919 |
| rs/rust | plain | 1e4 | 179869 | 194976 | 0.923 |
| rs/rust | clip | 1e6 | 1348511 | 1351183 | 0.998 |
| rs/rust | plain | 1e6 | 20697737 | 21452764 | 0.965 |
| rs/llvm | clip | 1e4 | 17276 | 14920 | 1.158 |
| rs/llvm | plain | 1e4 | 179061 | 202334 | 0.885 |
| rs/llvm | clip | 1e6 | 1805106 | 1555052 | 1.161 |
| rs/llvm | plain | 1e6 | 20462266 | 22864067 | 0.895 |

rs/llvm `clip` 1.16: the tiny `clip_len_test` is a call into another object per item and is not inlined (LLVM gap G4,
measured, not worked around).

## How to run

```
python3 bench/l3/inputs/run.py --only cases      # judge + both backends
python3 bench/l3/inputs/run.py --only mutants
python3 bench/l3/inputs/run.py --only perf
```

The judge reads the three files with `git show 657ef63e:<file>` from the Lair repo. On a host without it (the PC Linux
lane), pass `--lair-copy DIR` with those files at the same paths. The judge (`judge.mjs`, Node 22.13+) cuts the exact
source of each check out of the files and runs it with the types stripped. Build outputs go to `work/` (ignored).
