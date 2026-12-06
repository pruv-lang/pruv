# LMAP-GQ: image attachment limit decisions

Node runs the TypeScript of Lair commit `85998d42`; its results are compared with hand Rust and with Pruv on `rs/rust` and `rs/llvm`. The source ranges below are pinned by line number, first-line prefix and the first 16 hex digits of SHA-256.

| Lair source | Port | Entry points |
|---|---|---|
| `engine-images.ts` l8-42, l58-62 | extension, MIME, per-engine limits | `takes_image`, `has_limit`, `max_bytes`, `max_total`, `max_count`, `by_path`, `sure_vision` |
| `engine-image-fit.ts` l22-43 | JPEG shrink candidates, over-size ones first, largest pick, copy acceptance | `shrinkable_name`, `first_pass`, `next_shrink`, `reduced_size` |
| same file l45-54 | admit in attachment order, drop unsent copies | `admit`, `harness.rs` |
| same file l67-77, `engine-contract.ts` l40 | skip the record, count a drop, or add it | `note_code`, `activity_limit` |
| `engine-image-fit.ts` l93-108 | run condition, any-image test, clearing `delivered` when OCR stays | `turn_gate`, `takes_image`, `harness.rs` |

The limit and MIME callees are copied from the two implementations in `bench/l3/engimages/`. The limit table is Lair `engine-images.ts` l35-42. Engine codes: 0 agy, 1 claude, 2 codex, 3 kiro, 4 opencode, 5 qwen, 6 grok, 7 cursor, 8 gemini. Codes outside 1-6 have no limit entry; in turn inputs 0 also means no engine.

Not ported (host side): file `stat`, image shrinking, `sheetAttachments`, notice text, abort signals. The judge uses a fake `stat` that returns the recorded size and copies that carry only a byte length. Node's POSIX `extname` and `AbortSignal.any` / `timeout` are the real ones.

| Known difference | Input model |
|---|---|
| Duplicate attachment ids | TypeScript merges them in its Map and Set. Compared inputs give every attachment its own id. |
| Sizes | Compared inputs are non-negative JS safe integers. The Pruv contracts take up to 2^53. |
| More than 2^20 images | Outside the array length the `next_shrink` and `admit` contracts accept. |

The `next_shrink` contract pins eligibility, maximality and tie order of a returned index. It does not state that a shrink must be tried whenever the total exceeds the cap, and the `admit` contract does not bound the sum of the admitted sizes (no sum in contracts). The TypeScript comparison and the mutants cover both; the harness also asserts the admitted total.

## Run

```sh
python3 bench/l3/imagefit/run.py --only cases
python3 bench/l3/imagefit/run.py --only mutants
python3 bench/l3/imagefit/run.py --only perf --cells M,L --rounds 11
```

Node needs TypeScript type stripping. `--lair-copy DIR` reads the three files at that commit from `DIR/src/backend/` instead of the default Lair checkout. `PRUVC_RS` sets the compiler path. The default case run includes fixed boundaries and 3,000 random cases; `--seed`, `--random` and `--mutants a:b` select inputs and mutants, and `--no-verify` runs without proofs for diagnosis. Outputs go to `work/`.

The perf cells are smoke measurements. M calls `admit` on 10 images 1,000,000 times. L takes 10,000 shrinkable images on claude and halves the picked size until `next_shrink` returns -1. The two implementations alternate their order each round; time and allocation counts are reported.

## Perf (PC Linux, REMEAS-4, K=5) — superseded by REMEAS-8 below

Measured 2026-12-05, tree 24f89df0, `run.py --only perf --rounds 15`; WSL 1-min load 6.0-16.6 at run start (loaded: 3 of 5 runs started above 8). Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These numbers replace the earlier ones above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | next_shrink cell=L | 1.009 (1.007-1.014) | over hand in every run |
| rs/rust | admit cell=M | 1.222 (1.174-1.235) | over hand in every run |
| rs/llvm | next_shrink cell=L | 0.975 (0.972-0.980) | at or under hand |
| rs/llvm | admit cell=M | 1.214 (1.168-1.220) | over hand in every run |

## Perf (PC Linux, REMEAS-8, K=5)

Measured 2026-12-06 on main 6e47e545, perf mode of run.py with 15 rounds; WSL 1-min load 0.1-6.7 at run start. Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These numbers replace the earlier smoke figures above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | next_shrink cell=L | 1.010 (0.944-1.014) | noise band (over median) |
| rs/rust | admit cell=M | 1.221 (1.179-1.235) | over hand in every run |
| rs/llvm | next_shrink cell=L | 0.979 (0.971-1.074) | noise band (under median) |
| rs/llvm | admit cell=M | 1.217 (1.197-1.226) | over hand in every run |
