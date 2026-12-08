# gatepaths (LMAP-UP): request gate decisions and path hide / reveal

Port of the pure half of Lair `src/host/request-gate.ts` at commit `b5bfc4fc3`: the AI sender title clip
(`takeAiSender`), `outsideRecordsRefused`, `readAction`, the remote channel grade table (`REMOTE_CHANNEL_GROUPS`),
the registered-channel check, the AI app-action remote-only checks (`REQUEST_POLICY`, `AI_APP_CHANNEL_GRADES`,
`REMOTE_BROWSER_VIEW_ACTIONS`), the participant path keys (`CONTENT_KEYS`, `PATH_KEY`), `virtualRoot`,
`hideRoots` / `hideProjectPaths` / `revealProjectPaths` per string, and `isProjectRoot`.
Not ported (host): the JSON `walk`, the deps callbacks, `gateRefusal` Error building, async plumbing, the sender / page
Maps. `raised`, `changes_raised`, `browser_view`, `prevent_sleep_set` arrive as flags (the judge computes them with the
real request-raise functions). Non-string request kinds and `__proto__` keys are not modelled.

- `hand/gatepaths.rs`: hand Rust first (`u8` / `usize` walks). `root.pruv`: same fns, same order (61 fns, 22 pub),
  verified on rs/rust and rs/llvm. `harness.rs`: lane trait (hand / Pruv), cases and perf. `judge.mjs`: runs the exact
  Lair lines (39 pieces, 232 lines, each a run of consecutive lines; `run.py` checks it).
- Redesigns: UTF-16 `.length` for the root sort is computed from UTF-8 bytes; regexes are byte scanners;
  `split(root).join(virt)` is a byte replace-all; roots are `Vec<Root>` stable-sorted with `vec_sort_by`.
- Known difference KD-1: a JS slice can leave a lone high surrogate; hand and Pruv drop the whole char (judge strips
  it and counts it, 20 hits).

## Run

```
PRUVC_RS=<release pruvc> python3 bench/l3/gatepaths/run.py
python3 bench/l3/gatepaths/run.py --only cases|mutants|structure|perf [--random N] [--lair-copy DIR]
```
`--lair-copy DIR` holds `src/host/request-gate.ts` and its imports at `b5bfc4fc3` (untracked).

## Result

- cases (Mac, default size): 104708 on rs/rust and rs/llvm, 0 unexplained differences.
- mutants: 34/34 killed. Structure: 61 fns, 22 pub, diff vs hand = 0.

## Perf smoke (PC Linux WSL, 9 alternating rounds, medians; ratio = Pruv / hand)

| cell | calls | rs/rust | rs/llvm | allocs Pruv/hand (rust / llvm) |
|---|---|---|---|---|
| hide_M | 2000 | 0.875 | 0.807 | 190000/190000 / 192000/190000 |
| hide_L | 200 | 0.824 | 0.836 | 19000/19000 / 19200/19000 |
| reveal_M | 4000 | 1.013 | 1.024 | 4736000/4736000 / 4992000/4736000 |
| verdict_tiny | 20000 | 1.083 | 1.142 | 560000 both |
| keys_tiny | 40000 | 1.034 | 0.756 | 0 |
| vroot_tiny | 40000 | 1.033 | 1.737 | 40000 / 80000 vs 40000 |
| clip_tiny | 40000 | 1.001 | 0.988 | 40000 |
| proot_tiny | 100000 | 1.332 | 1.139 | 0 |

Peak heap equals hand except vroot_tiny rs/llvm (102/53 B). vroot_tiny rs/llvm: the extra alloc is the harness copy of
the owned result (`own()` PruvOwned -> String), the same boundary on hide / reveal (+2000 / +256000 allocs).
The channel_group smoke cell was not built (tiny verdict cell covers the table). E
sed -i '' 's/ E$//' README.md
cd /Users/spica4345/Projects/pruv/work/lgapplan
cat >> GAPS.md <<'E'
- LMAPUP-P1 (2026-12-08, LMAP-UP gatepaths, perf smoke, hand/Pruv alternating 9 rounds, PC Linux WSL, medians): cells over 1.0x. rs/rust: proot_tiny 1.332x (allocs 0/0), verdict_tiny 1.083x (560000/560000), keys_tiny 1.034x, vroot_tiny 1.033x, reveal_M 1.013x (allocs equal), clip_tiny 1.001x. rs/llvm: vroot_tiny 1.737x (allocs 80000/40000, peak 102/53: harness own() copy of the owned result), verdict_tiny 1.142x, proot_tiny 1.139x, reveal_M 1.024x (allocs 4992000/4736000). hide_M / hide_L 0.81-0.88x both. Tiny cells: cite LMAPJE-P1 / LMAPTW-P7; table scans on rs/rust cite LMAPEK-P1; proot_tiny is a short byte walk (LMAPHE-S1 shape, no cause isolated). Not profiled beyond the alloc counts. | next: REMEAS-12
- LMAPUP-G1 (2026-12-08, LMAP-UP gatepaths, language gap): substring find and `split(root).join(virt)` are hand byte loops in both hand and Pruv (LMAPHS-G1 / K11); case-insensitive `PATH_KEY` is a byte fold (LMAPEP-P1 family); `char_indices` missing (LMAPRB-P2). `string_push_str` needs a bounded combined length, so every append goes through a guarded `push_range` helper; a `String` field does not coerce to `string_from` / `subview` (own() helper). Unported: non-string request kinds, `__proto__` keys, the JSON walk (host). | next: unassigned
