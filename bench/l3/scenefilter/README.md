# bench/l3/scenefilter — LMAP-BT: the scene watch frame filter from Lair

Lair source: `/Users/spica4345/Projects/lair` at commit **e148099a** (e148099a5d44c5884150c11bc2dd87253b4459cd), read only.
Only the pure functions are ported. The `thumbs` WeakMap and the base64 decode stay on the host.

| Piece (Lair e148099a) | Hand Rust (`hand/scenefilter.rs`) | Pruv (`root.pruv`) |
|---|---|---|
| `src/shared/automation-frame.ts` `TASK_FRAME_THUMB_WIDTH/HEIGHT` | `thumb_width()`, `thumb_height()`, `thumb_bytes()` | the same entries (a `pub const` is not host-visible, LMAPAL-G2) |
| `src/backend/automation/filter.ts` `SceneState`, `initialSceneState` | `SceneState` (value code + has-flags), `initial_scene_state()` | same struct and entry |
| filter.ts `similarity` | `similarity(&[u8], &[u8]) -> f64`, one RGB loop stepping 4 | same loop; `f64(difference) / f64(n / 4 * 3 * 255)` |
| filter.ts `testSample` | `test_verdict(..) -> Verdict` (excluded samples joined with end offsets; `includes` = memchr + compare) | same; `find_byte` + `eq_range`, excluded thumbs through `subview` |
| filter.ts `filterFrame` | `filter_frame(SceneState, ..) -> FrameStep`, a pure step | same |

Codes: value 0 in, 1 out, 2 armed; mode 0 first, 1 each; result 0 capture, 1 excluded, 2 no; reason 0 match,
1 excluded, 2 scene, 3 text, 4 unobservable.

Contracts pin the boundary values: `similarity` is `0.0` for empty, unequal or non-whole-pixel input (loop invariant
`difference <= 255 * p`); `test_verdict` pairs result and reason, gives reason 4 exactly when the thumb is not 20,736
bytes, similarity `1.0` without a scene, and reason 0 only with a rule and a found scene; `filter_frame` pins the
invalid-frame step (one more failure, no capture, timer stopped, unobservable at the third), the valid-frame reset,
the not-matching step (armed unless in and first, or each with one outside frame) and the capture conditions
(`matches`, value in, `now - since >= hold_ms`, and previous not in or unobservable).

## Boundary decoding

- `holdSeconds` arrives as `hold_ms = Math.ceil(holdSeconds * 1000)` from the host. `now - since` is an integer, so
  `now - since < holdSeconds * 1000` and `now - since < hold_ms` agree for every finite hold.
- `input.frames` arrives as `frames_has` (`!== undefined`), `frames_finite` (`Number.isFinite`) and an i64. Fractional
  frame counts are outside the domain (the capture counts frames).
- `watch.text` and `sample.text` are plain `str`; the host passes `''` for undefined. TS treats both the same
  (`!watch.text`; `!sample.text?.includes(..)` is true for both undefined and `''` with a non-empty watch text). The
  judge sends undefined, the harness `''`.
- `watch.sceneSampleId` is `scene_set`; the found scene sample is `scene_has` + its thumb.
- `unobservable` undefined reads as false.
- Lone surrogates are not generated for the texts (the harness carries UTF-8).

## Intent / bug / accident

| TS behaviour | Kind | Port |
|---|---|---|
| `similarity` skips the alpha byte and returns 0 for empty, unequal or non-RGBA lengths | intent | same, pinned by `ensures` |
| excluded test is `>= .98` | intent | same (the `>` mutant is equivalent: no difference count over 20,736 bytes gives exactly .98, run.py checks it) |
| an excluded sample matches by equal non-empty text hash, or by thumb | intent | same; an empty hash never matches |
| a thumb of the wrong size is `unobservable` but still reports the scene similarity | intent | same |
| `filterFrame` does not change `previous` | intent | pure step (the judge checks `previous` is unchanged) |
| an equal or lower frame count is an invalid frame | intent | same |
| **KD-1**: `state.frames = input.frames` stores NaN / ±Infinity. With `+Infinity` every later finite frame is `<= Infinity`, so the scene is invalid for good and stays unobservable | bug (`+Infinity`); NaN and `-Infinity` are accidents with no visible effect (the next compare is false) | a non-finite count is stored as no count; the intent is line 34's `Number.isFinite` check. Spec edit: `state.frames = Number.isFinite(input.frames) ? input.frames : undefined;` |
| an outside frame arms the scene unless it is in; `each` also arms from in at the second outside frame | intent | same |

KD rows: KD-1 only. run.py builds `filter.spec.mts` with the KD-1 edit; the port must match the spec copy exactly and
every TS-vs-spec difference must be a KD-1 case (frames `N`/`I`/`J`).

## Gaps

- **LMAPBT-G1** (rs/llvm, open): rs/llvm refuses a host entry with an `f64` next to `[i64]` parameters
  (`llvmgen.rs` `f64_llvm_error`; the host-param list has scalar, `ARRAY_F64`, `str`, `array_u8`, `vec<f64>` and flat
  records, not `array`). `test_verdict` is cut on rs/llvm between `@LLVM_LEFT_BEGIN` / `@LLVM_LEFT_END`; its rs/llvm
  T cases run on the hand lane only. Same family as LG-26 and LMAPAR-G1.
- **LMAPBT-P1** (rs/llvm perf, open): `filter_frame` M is ~2.3x hand on rs/llvm in both runs. The generated host
  wrapper packs `SceneState` into an `[i64; 8]`, calls the separate LLVM object (no cross-object inlining) and unpacks
  a `[i64; 9]`; hand inlines the whole step into the loop. The body is not the suspect; read from `root_gen.rs`, not
  timed apart. Not an LG-LLVM-8 cause (per-push / per-byte loops). The rs/llvm `filter_frame` cells stay off the gate.

## Structure

| | Hand | Pruv |
|---|---|---|
| Functions | 12, in the order above | the same 12, same order |
| Loops | `similarity` one loop stepping 4; `includes` memchr loop; `test_verdict` one loop over excluded ends | same |
| Allocation | none | none |

Structure difference: 0 (`run.py --only structure`).

## Results (2026-12-04, Mac)

- Verify: `root.pruv` verifies whole on rs/rust and on rs/llvm (with `test_verdict` cut, LMAPBT-G1).
- Cases: 12,597 (boundaries + 3000 random rounds, seed 1) on rs/rust and rs/llvm: 0 unexplained differences.
  KD-1 TS-vs-spec differences: 3,258; unexplained spec differences: 0. 4,414 rs/llvm Pruv T cases left (LMAPBT-G1).
- Mutants: 18; 17 detected, 1 equivalent (`excluded_gt`, checked by brute force).
- Perf, **Mac only, PC remeasure owed**. Mac load 65-94 (not a quiet lane), two runs; median ns per rep, hand and
  Pruv rounds alternate; ratio = Pruv / hand; allocations 0 / 0 in every cell.

| Cell | n | rs/rust run 1 / 2 | rs/llvm run 1 / 2 |
|---|---|---|---|
| M similarity (1 thumb, 20,736 bytes) | 1 | 1.057 / 0.866 | 0.945 / 0.883 |
| M filter_frame (1 frame) | 1 | 1.036 / 1.018 | 2.389 / 2.281 (LMAPBT-P1, off gate) |
| L similarity (1,000 thumbs) | 1000 | 0.933 / 1.172 | 0.793 / 0.962 |
| L filter_frame (100,000 frames) | 100000 | 1.019 / 0.645 | 1.322 / 1.043 (LMAPBT-P1, off gate) |

The rs/rust swings (0.65-1.17) follow the load; the quiet PC remeasure decides the rs/rust gate cells.

## How to run

```
python3 bench/l3/scenefilter/run.py                     # verify, cases, mutants, structure, perf
python3 bench/l3/scenefilter/run.py --only cases        # judge + both backends
python3 bench/l3/scenefilter/run.py --only mutants
python3 bench/l3/scenefilter/run.py --only perf
python3 bench/l3/scenefilter/run.py --lair-copy DIR     # a dir holding the two Lair files at e148099a
```

Needs `node` (with type stripping), `rustc`, the built `pruvc-rs` and, for rs/llvm, the LLVM tools that
`bench/l3/supervisor/common.py` finds.

## Perf (PC Linux, REMEAS-2, K=5)

Measured 2026-12-05 on tree 9b1fc918, `run.py --only perf` 5 times with the harness's fixed rounds per run. Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These counted numbers replace the earlier Mac and smoke numbers above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | M similarity n=1 | 0.844 (0.822-0.875) | at or under hand |
| rs/rust | M filter_frame n=1 | 1.028 (1.019-1.037) | over hand in every run |
| rs/rust | L similarity n=1000 | 0.968 (0.952-0.981) | at or under hand |
| rs/rust | L filter_frame n=100000 | 1.023 (1.016-1.029) | over hand in every run |
| rs/llvm | M similarity n=1 | 1.010 (1.010-1.012) | over hand in every run |
| rs/llvm | M filter_frame n=1 | 0.829 (0.819-0.865) | at or under hand |
| rs/llvm | L similarity n=1000 | 1.015 (1.013-1.016) | over hand in every run |
| rs/llvm | L filter_frame n=100000 | 0.835 (0.829-0.840) | at or under hand |
