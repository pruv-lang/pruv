# LMAP-AB: Lair common rules block

Port of the whole of Lair `src/backend/common-rules.ts` at commit `657ef63e`. That file manages the
`<!-- lair:rules:start v1 hash=… -->` … `<!-- lair:rules:end -->` block inside a rules file.

## Pieces

| TS | hand Rust (`hand/rules.rs`) | Pruv (`root.pruv`) |
|---|---|---|
| `RULES_START`, `LINE`, `RULES_END`, `COMMON_RULES_LIMIT` | consts | `COMMON_RULES_LIMIT`. The marker text is a literal in `push_start_marker` / `match_start`; `RULES_END` is the literal `"<!-- lair:rules:end -->"`. `MARKER_LEN` / `END_LEN` are its lengths. |
| `blockHash` | `block_hash` → `rulesha::hash12` | `block_hash` → trusted `hash12` (`--rust-extern rulesha=…`) |
| `normalizeBody` | `normalize_body` | `normalize_body` |
| `startMarker` | `push_start_marker` | `push_start_marker` (take/return String) |
| `splitBom` | `split_bom` (BOM length 0/3) | `split_bom`. It also checks `is_char_boundary(text, 3)` at run time. |
| `newlineOf` | `newline_of(&text[from..])` | `newline_of(text, from)` |
| line split `/\r\n\|\n\|\r/` | `split_lines` (byte bounds) | `split_lines -> Vec<i64>`. Its ensures pin the shape: even length, `[0]==from`, last `==len`, monotone, char boundaries, non-overlapping gaps. |
| `findBlock` | `find_block` / `find_in` → `RulesBlock{code,…}` | the same, plus the drivers `find_block_code(text, inout pos)` / `find_block_text(text, k)` (LMAPK-N1) |
| `insertLine` | `insert_line` | `insert_line` |
| `applyBlock` | `apply_block -> Result<String,i64>` | `apply_block` |
| `removeBlock` | `remove_block` | `remove_block` |
| `blockEdited` | `block_edited` (`trim_eq`) | `block_edited`. `trim_eq` is built on the `trim_lo` / `trim_hi` helpers. |

The only structure differences are these:
- `has_at` takes an extra `hi`.
- `newline_of` takes `(text, from)` instead of a slice.
- `trim_lo` / `trim_hi` are helpers.
- The constants are literals.
- `findBlock` is split into the two drivers.

Every other function maps one to one, and the bodies follow the same order.

## How to run

```
export PATH=$HOME/.cargo/bin:$PATH
python3 bench/l3/rulesblock/run.py --only cases --random 500   # judge: TS vs spec vs hand vs Pruv, rs/rust + rs/llvm
python3 bench/l3/rulesblock/run.py --only mutants --random 500
python3 bench/l3/rulesblock/run.py --only perf                 # sizes 2000,200000 lines, 9 rounds
```

The judge (`judge.mjs`) runs the TS file itself. That is lines 6-108 at `657ef63e`, checked line by line, with the i18n import stubbed. `run.py` copies the TS from `~/Projects/lair`, or from the folder given in `--lair-copy`.

## Results (2026-12-04)

- **Verification:** `root.pruv` verifies on rs/rust.
- **Trusted extern:** both back ends accept it.
  - On rs/llvm every cell runs, so no line printed `wait`.
  - **LMAPAB-G1** (dropping blockHash and applyBlock if the extern were refused) was not needed.
- **Cases:** 21643 generated cases (seed 1, `--random 500`).
  - rs/rust and rs/llvm each have 0 unexplained differences.
  - 3541 cases are KD-1. On those, hand and Pruv both match the spec judge.
- **Mutants:** 11 of 11 killed.
  - The verifier rejects 3: `space_vt`, `hex_g` and `crlf_tie`.
  - The cases detect 8: `word_skip`, `lf_every`, `split_cr`, `scan_q7`, `drop_tail`, `empty_after`, `edited_body` and `edited_none`.
- **Perf:** run on PC Linux lane slot 1 (load < 80% when it started). Median of 9 rounds, ratio = Pruv / hand.

| cell | lines | rs/rust | rs/llvm |
|---|---|---|---|
| find | 2000 / 200000 | 0.91 / 0.98 | 0.85 / 0.75 |
| apply | 2000 / 200000 | 0.91 / 0.88 | 0.91 / 0.96 |
| remove | 2000 / 200000 | 0.98 / 0.90 | 0.81 / 0.96 |
| edited | 2000 / 200000 | 0.99 / 0.94 | 0.68 / 0.78 |

Allocations are equal to the hand's, or up to +2 per round in apply and remove (owned String moves through `take`).

## Intent / bug / accident in the TS

- **Intent:**
  - A file with no block gives N / NONE.
  - Two start markers give MULTIPLE. A start marker inside a block gives NESTED. A start with no end gives NO_END.
  - The body is normalized (CRLF/CR become LF, trailing newlines are cut) before it is hashed.
  - apply and remove keep the BOM and the file's newline kind.
  - Applying the same body that is already there returns the text unchanged.
  - blockEdited compares the trimmed start line and the body.
- **Accident (kept):**
  - `newlineOf` counts LF with `/(^|[^\r])\n/g`. A match eats the character before the LF, so an LF right after a counted LF is not counted, and a run `\n\n` counts once.
  - Both ports reproduce this. Mutant `lf_every` shows the judge sees it.
- **Bug:** none found that changes results on valid UTF-8 input.
- **KD-1:** JS `trim()` and `\s` also match Unicode spaces (U+00A0, U+2028, U+FEFF, …). Both ports read ASCII whitespace only. `spec.ts` is the TS with that rule, and it judges those cases.

## Rows

- **LMAPAB-G1:** closed. The trusted extern `rulesha::hash12` is accepted on rs/rust and rs/llvm.
- **LMAPK-N1:** `findBlock` returns a struct with owned String fields. It is exposed as the drivers `find_block_code` (code plus the start/end line through `inout pos`) and `find_block_text(k)`.
- **LMAPAB-N2:** `errorI18n` (WireText) is not ported. Errors are i64 codes 2/3/4, and the judge maps the wire keys to them.
- **LMAPAB-P1 (perf note):**
  - A user trusted fn in the crate turns off the R-6d-2 unchecked `vec_get`, so line-bound reads stay checked.
  - This is not a measured loss: every cell is still ≤ 1.0 against hand.
