# rulestext (LMAP-OK)

The pure decision half of Lair `src/backend/delegation/rules-text.ts` (commit 33d3e35c, lines 14-151) ported to Pruv with a
hand Rust reference in `hand/rulestext.rs`. Pinned Lair copies for the judge are in `lair-copy/` (`rules-text.ts`,
`role-policy.ts` lines 119-126); `judge.mjs` asserts their SHA-256 and runs the real TypeScript against fakes.

## Pieces
`delegateOffered`, the gate of `requestRulesBlock`, `readModeDelegationRefusal`, `targetLabel` (as a part mask) and the line plan of
`delegationRulesBlock` (`rolesWith`, the delegated list, the merge of workers by `(label, caps)`, per-engine mode lines, the order
and presence of the fixed lines). Text tables, i18n, policy resolving, app tool names and the host's canonical engine / mode order
stay on the host: the core returns codes and plans only.

## Entries (wire tags)
| tag | entry | wire input -> output |
|---|---|---|
| O | `delegate_offered` | class(0 claude,1 grok,2 codex,3 ACP,4 other) exec temporary participant new_thread -> 0/1 |
| G | `rules_gate` | has_main has_engine invalid has_tool offered codex exec -> 0 none, 1 block, 2 read-only block |
| R | `read_refusal` | codex request_mode(1 research,2 plan,0 other) delegate_is_research -> 0/1 |
| L | `target_label_parts` | engine model effort speed flags -> part mask (1 engine, 2 model, 4 effort, 8 speed tail) |
| W | `roles_with` | use codes, default-is-research flags, wanted use, read_only -> flag per role |
| D | `delegated_plan` | per-role flags/counts -> 5 numbers per role [kind, more, label parts, worker parts, engine from main] |
| M | `merge_workers` | interned label ids, cap ids, mode codes -> per group [first index, mode count, modes in first-seen order] |
| E | `engine_mode_lines` | allowed flags, mode bits, read_only, allow_write, exec -> surviving mode bits per engine |
| P | `lines_plan` | flags and counts -> `[kind, argument]` pairs in print order |

Lists are comma-joined, `-` is empty; the expected value is the last field. Every expected value is read back from the real
`requestRulesBlock` output (lines, merged worker groups, engine mode lines), not recomputed in the judge.

## Run
`python3 bench/l3/rulestext/run.py --lair-copy bench/l3/rulestext/lair-copy --random 1500 --perf --rounds 3` with
`PRUVC_RS=<pruvc>` on Linux (Mac falls back to `pruvc-rs/target/release/pruvc`). It runs the judge, hand Rust, Pruv on rs/rust and rs/llvm
(proofs verified) and 16 mutants. Use `--hand-only` or `--no-verify` for quick loops.

## Notes
- Hand Rust walks indices as `usize` and never widens them to `i64`; only wire values are `i64` (LMAPHE-S1).
- Strings never enter the core, so no Unicode / UTF-8 handling is needed here (the host keeps labels and text).
- `merge_workers` is quadratic by design (groups x workers); the entry requires `len <= 524288` and the proof bounds the output length.
- Known differences from Lair: none unexplained. Intent: the host owns text and order. Bug: none found. Accident: `targetLabel` joins
  non-empty parts with one space; model/effort empty strings count as absent (mask bit 0), matching the TS truthiness.

## Result (PC Linux, 15,447 cases)
hand / rs/rust / rs/llvm 0 mismatches, proofs OK, mutants 16/16 killed. Smoke (3 rounds, smoke only): rs/rust lines_plan 1.005x,
merge_workers 0.603x, roles_with 0.989x, tiny 0.978x; rs/llvm lines_plan 0.775x, merge_workers 0.851x, roles_with 0.782x, tiny 2.695x
(LMAPOK-P1: cross-object tiny call, the known LMAPJE-P1 / KR-P1 shape; owed to REMEAS-n).

## Structure vs hand Rust (generated rs/rust body: while / push counts)
merge_workers 5/5 vs 5/5 (hand exits with `break`, Pruv with `g = m`), roles_with 1/1 vs 1/2, delegated_plan 1/10 vs 1/12,
engine_mode_lines 1/1 vs 1/1, lines_plan straight-line pushes 34 (hand). Extra pushes in Pruv come from the if/else split of a
conditional push; loop shape is identical.

## Perf (PC Linux, REMEAS-11, K=5)

Measured 2026-12-06 on main 2437b2e7, perf mode of run.py (15 rounds); WSL 1-min load 0.1-2.5 at run start. Ratio = Pruv / hand,
median (min-max) of the per-run ratios.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | lines_plan M | 0.985 (0.981-1.004) | noise band (under median) |
| rs/rust | merge_workers L (1000 workers, ~40 groups) | 0.583 (0.575-0.598) | at or under hand |
| rs/rust | roles_with M | 1.002 (0.992-1.014) | noise band (over median) |
| rs/rust | delegate_offered+rules_gate tiny | 0.999 (0.948-1.033) | noise band (under median) |
| rs/llvm | lines_plan M | 0.769 (0.766-0.793) | at or under hand |
| rs/llvm | merge_workers L (1000 workers, ~40 groups) | 0.870 (0.859-0.896) | at or under hand |
| rs/llvm | roles_with M | 0.772 (0.756-0.781) | at or under hand |
| rs/llvm | delegate_offered+rules_gate tiny | 2.634 (2.579-2.731) | over hand in every run |
