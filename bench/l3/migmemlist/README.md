# migmemlist (LMAP-SG)

Pure port of `src/renderer/migrate-memory-list.ts` at Lair `ba0065e5`, using Pruv base `94a62b10`. It covers the tool and app name tables, origin line, apply-code table, Unicode code-point snippet, scope options, effective text and sensitivity verdicts, scope usage and run-button verdict, and apply items with their 80-code-point snapshot titles. The pinned source ranges are in `lair-lines.json`.

The host supplies translated labels, formatted numbers, candidate rows, scope options and ordered unique picked keys. It handles DOM and row state, the stale/closed/busy apply guards, requests and their results, and sensitive-text detection. The judge gets the draft Boolean from Lair's `sensitiveReason(normalizeMemoryText(draft) ?? '')`. An apply item carries its selected scope key for the snapshot label. Its edited text is the raw draft, while the title uses the normalized draft. A missing scope uses the first option, and duplicate lookup keys follow the TypeScript Map's last-value rule.

## Shape and gaps

- Normalization and its helper functions come unchanged from [bench/l3/memtext](../memtext). Hand Rust uses `u8` and `usize` for byte walks (LMAPHE-S1). Hand clipping uses `char_indices`. Pruv counts UTF-8 leading bytes and guards the slice boundary (LMAPRB-P2).
- LMAPSC-G1 / R-6p-21 — `Effective.why` uses the `Unset` variant at the Pruv entry. Hand Rust uses `Option<Why>`.
- GAPFIX-4 — the bar uses `bar_lines`, `bar_over` and `bar_verdict` entries for the usage lines, exceeded keys and scalar verdict. The harness composes them in that order, including in the smoke cell.
- LMAPKG-G1 — the port scans the host's row and option vectors by key. Usage contributions are collected once from picked rows and summed per option. The port appends fresh output records in display order (MAIN-RI1).
- GAPFIX-3C / GAPFIX3C-N1 / LMAPRV-P1 — `bar` and `apply_items` retain record-vector parameters and are off-gate on rs/llvm. Their smoke runner includes both back ends. The typed ABI for vectors with owned fields (LGOWNOUT-L1; LMAPAM-P1 for owned record inputs) remains to be checked on this base. Scope options and apply results carry owned fields. Scope options also stay off the rs/llvm gate pending the ABI check.
- The bar uses a wide sum so adding even two maximum `u32` row counts does not wrap. List contracts cover the judged range of up to 400 rows and picked keys, with up to 401 scope options. The single-row effective entry admits drafts up to the `u32` byte bound.

## Known differences

- The copied memtext normalizer handles ASCII whitespace and U+2028/U+2029 during line joining. JavaScript also handles other Unicode whitespace. The judge checks the pinned TypeScript result for a draft containing only U+00A0 and checks the copied normalizer's one-character verdict separately.
- Tool and app lookups fall back to the raw name for keys inherited from the TypeScript table's object prototype. The judge checks the TypeScript string coercion and the intended raw-name fallback for an origin tool of `__proto__`.
- The benchmark exchanges valid UTF-8. JavaScript strings containing lone UTF-16 surrogates are outside this text boundary.

## Run

From the Pruv worktree root, with a built `pruvc-rs`, Rust, and Node with `stripTypeScriptTypes`:

```sh
python3 bench/l3/migmemlist/run.py cases
python3 bench/l3/migmemlist/run.py mutants
python3 bench/l3/migmemlist/run.py perf --rounds 9 --rss
```

Pass `--lair-copy` to override `.sub/sg`. The Node judge checks the source lines and evaluates the pinned TypeScript with a minimal DOM and i18n stand-in. It compares the generated cases with hand Rust and Pruv on rs/rust and rs/llvm. The mutant runner counts only observed differences against a correct hand result. Build or runner errors are reported separately.

Smoke cells cover bar and apply (0–400 rows, half picked, 1–8 scopes), snippet (0–400 code points), effective drafts (0–2000 code points), and the small origin and code tables. `--rss` records process max RSS on Linux. Time and memory targets are both 1.0× hand Rust.

## Status

- Differential cases: 2275 on rs/rust and rs/llvm, 0 hand and 0 Pruv mismatches.
- Judge-killed mutants: 41/41 on both back ends.
- `effective` and `sensitive_now` take flat facts at the Pruv entry (a record with a `String` field has no C ABI on rs/llvm, LMAPSG-G1). Hand Rust keeps `&RowFacts`; the harness converts.
- `push_text` / `copy_text` wrap `string_push_str` / `string_from` for `String` field places and the 2^40 length bound (LMAPSG-G2).
- Smoke (PC Linux, 9 rounds, `--rss`), time / RSS relative to hand Rust: rs/rust bar 1.02x / 1.50x, apply_items 0.95x / 1.44x, snippet 1.81x, effective 1.01x, origin_text 1.25x, memory_code 0.95x. rs/llvm bar 2.19x / 1.54x, apply_items 2.00x / 1.44x, snippet 2.43x, effective 0.97x, origin_text 3.58x, memory_code 0.97x. Rows over 1.0x are in `work/lgapplan/GAPS.md` as LMAPSG-P1.
- Record-vector in-place edits stay in the host (MAIN-RI1); the port builds fresh output records (0 in-place cases here).
- No audit: no new semantics beyond the existing gap rows.
