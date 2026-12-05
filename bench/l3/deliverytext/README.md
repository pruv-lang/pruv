# LMAP-HC: deliverytext

Delegation result delivery block and direct-request field selection, from Lair `50cca85c`. Pruv base commit: `617773f0`.

| Lair source | Ported |
| --- | --- |
| `src/shared/delivery-text.ts` | turn label / mode / exit / body codes, 500 / 200 / 100 / 8 unit cuts, result cut at 8000 / 6000, command section mask and order, tool-failure line, attributes, closing-tag escape, block and bundle assembly |
| `src/backend/delegation/direct-request.ts` | `selectionFields` presence mask, `retryDirectFields` source codes, `retryTask` source code, `directSameKey` as a field-by-field equality |

`hand/deliverytext.rs` is the hand Rust, `root.pruv` has the same structure, `harness.rs` runs both, `judge.mjs` runs the real Lair functions with fake text tables.

Host side (not ported): `engineText` language tables, `ENGINE_LABELS`, `delegationStatusLabels`, head / steer-tail lookup, `WireError` text. For `same_request` the host passes a non-string task as `""`, `timeoutMinutes` as the JS number's string, presence bits, and `continue` / `continueOf` in separate slots.

## Behaviour

- Retry source codes: none 0, requested 1, direct 2, legacy 3, followed 4. Task source codes: error 0, direct 1, saved text 2.
- As in the original, the block attributes and the task first line are not passed through the closing-tag escape; only the body is.

## Known differences

- KD-1. When a cut (command line, task first line, id, failure message) falls inside a supplementary character, the whole character is dropped. TS keeps the leading surrogate. The result cut has no difference: TS itself drops one unit there.

## Contracts

The codes, masks, retry source, cut lengths and UTF-16 unit counts are pinned. `task_end`, `has_partial`, `same_request` and the string assembly functions state only bounds or input limits; their values are checked by the judge.

## Running

From the repository root. The original source is read with `git show 50cca85c:<path>` from the Lair checkout, or from `--lair-copy DIR` (the two files at their original paths). `PRUVC_RS` picks the compiler.

```sh
python3 bench/l3/deliverytext/run.py --only cases --seed 1
python3 bench/l3/deliverytext/run.py --only mutants
python3 bench/l3/deliverytext/run.py --only perf --cells M,L --rounds 11
```

## Results

PC Linux (2026-12-05), with `--lair-copy`:

- Seed 1: 2,175 cases; seed 7 with `--random 3000`: 9,675 cases. rs/rust and rs/llvm both have 0 unexplained differences (111 KD-1 cases, judged against the spec).
- 3 mutants killed on both back ends: result threshold and retry priority by the verifier (`ensures`), tag escape by 507 differing cases.
- Structure difference between hand Rust and Pruv after normalizing syntax and proof annotations: 0.

Smoke, PC Linux (two runs of 11 rounds, Pruv time / hand Rust time; not counted numbers, REMEAS measures those):

| Cell | Input | rs/rust | rs/llvm |
| --- | --- | ---: | ---: |
| M | 1,000,000 `retry_source` calls | 0.93x, 1.00x | 0.89x, 1.48x |
| L | `escape_close_tag` over about 200 KB with several tags | 0.98x, 0.82x | 0.79x, 0.74x |

rs/llvm M was 1.52x on a loaded Mac. With inlining of the hand callee blocked, the hand time rose from 0.437 ms to 1.517 ms against about 0.68 ms for rs/llvm, so the gap is cross-object inlining (LMAPEH-P1 / LMAPHB-P1 family). Smoke only, owed to REMEAS-n.
