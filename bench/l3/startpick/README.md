# LMAP-VH · startpick

Pure port of the start-account pick, the model-scoped limit windows, the listed-model lookup and the start-engine pick from Lair commit `afb593333` (read-only source). Base: Pruv `50cdd493`.

Pieces (Lair lines):

- `src/logic/start-pick.ts`: `liveWindow` 68-75, `lacksModel` 78-83, `blockOf` 86-114, `rate` 116-136, `loginFirst` 139, `blockedResult` 141-150, `pickStartAccount` 152-154, `pickAvailableStartAccount` 157-159, `selectStartAccount` 161-190.
- `src/logic/limit-scope.ts` 8-22: `scopeMatchesModel`, `windowAppliesToModel`.
- `src/logic/listed-model.ts` 8-23: `listedModel` (exact, `STORED_MODEL_FALLBACKS`, the B-1124 family tail at 11-12) and `engineListedModel`.
- `src/logic/start-engine-pick.ts` 9-32: `pickStartEngine`, `tierModels`, `pickTierModel`.

Entries: `pick_start_account`, `pick_available_start_account`, `scope_matches_model`, `engine_listed_model`, `pick_start_engine`, `tier_models`, `pick_tier_model`.

## Step 0 · design

- The host passes facts, not Lair objects. Times are ms (`Date.parse` on the host): `Win.resets_at` / `checked_at` / `Cand.limit_resets_at` are `Option<i64>` (`None` when the text does not parse), and `Win.resets_given` keeps the truthiness of `resetsAt` (a given but unparsable reset is not live). `creditsAvailable(limits)` is the bool `Cand.credits`. The labelI18n default-named lookup is `Model.named`. Effort, speed and window scope `""` are `None` (JS truthiness); an account `""` stays `Some`. The result `resetAt` is ms (the host calls `toISOString`).
- `rate` + `blockOf` walk each candidate's windows once (applied, full, max used, the latest known reset) and then the account block. `selectStartAccount` reads only `order[0]`, so the three sorted lists become one pass that keeps the best room (smallest max used, then `loginFirst`), the first credit candidate and the first unknown (`loginFirst`). `blockedResult` data (any blocked, all known, earliest reset, the block of mine or of the first candidate) is gathered in the same pass. No `Rated` list is allocated.
- `Block.scope` is the index of the first full window; the scope text is copied only into the result.
- `scope_matches_model` folds ASCII while comparing bytes and strips the trailing `[..]` by index, with no lowered copies.
- `engine_listed_model` returns the entry index (`Option<usize>`); `family` walks the bytes of `^claude-(opus|sonnet|haiku)-\d+(?:-\d+)*$`.
- `pick_start_engine` takes the host's `pickAccount` answer per order line (`StepPick`: missing, blocked, open) and returns the line index; the walk stops at the first open line and reads no later answer, so a lazy host callback gives the same result. The host builds `{ engine, model, account }`.
- Copied callees (unchanged logic, cited): `is_request_only` / `request_only_id` / `request_only_count` and the evidence end of `evidence_alive` from [limitmerge](../limitmerge/) (the ISO parse moved to the host, so the body takes ms); `tier_of` with `lower` / `contains_fold` and the tier codes from [rolepick](../rolepick/); the exact + stored-fallback half of `listed_index` from [modelpick](../modelpick/), walked over model records, plus the family tail.
- Hand Rust and Pruv have the same fns in the same order. Pruv adds only language helpers: constants as fns (no `pub const`), enum tests by `match` (`is_usage_limit`, `is_checking`, `is_open`, `eng_code`, `in_tried`, `seen_before`; enum `==` is contract-only), and one-liners hand Rust gets from std (`digit`, `word_at`, `later`, `has_account`, `login_before`, `is_default`, `copy_text`).

## Entry shape gaps (harness boundary, GAPS rows)

- `Win.used` is the order key of the f64 `usedPercent` (bits; negatives XOR `i64::MAX`; the host normalizes `-0`), because a nested f64 record field is refused (LMAPPLAN109-G1). `>= 100` is `used >= key(100.0)`.
- `Cand.models`, `Model.efforts`, `Model.speeds` are `Vec` + `has_*` (`Option<Vec<_>>` fields are refused: GAPFIX7-C / GAPFIX11-D1).
- `pick_available_start_account` returns `Avail { some, pick }` (an `Option<Pick>` result is refused: LMAPPLAN109-G2); the harness turns it back into `Option<Pick>`.
- `tier_models` / `pick_tier_model` return owned `String`s where hand Rust returns `&str` (K07).

## Known differences (KD)

- KD-case: case folding is ASCII; JS `toLowerCase` is full Unicode (the Kelvin sign and `İ` give ASCII letters). The judge spec folds ASCII only.
- KD-room: rooms are compared as `max used` ascending; JS sorts by `100 - max`, so distinct maxima that round to the same `100 - x` tie there and fall to `loginFirst`. The judge spec uses `-max`.
- KD-minutes: evidence minutes are clamped to ±3e11 for the i64 end; no time in the JS Date range can tell the difference. Minutes are integers (the host's `Option<i64>`).

## Oracle

Lair's own code: Node checks the SHA-256 of the exact line ranges at `afb593333` (`limit-now.ts` 3, 10-23, 47-60; `engine-model.ts` 35; `role-policy-core.ts` 97-102; `limit-scope.ts` 5-22; `listed-model.ts` 8-23; `start-pick.ts` 55-190; `start-engine-pick.ts` 6-32), then runs them type-stripped. Every case is answered by the KD spec; `--count` reports how many cases JS and the spec disagree, per KD. Cases are fixed grids (scopes x ids x labels, listed sets, tiers, engine orders, stale and 100 % edges) plus seeded random picks.

## Run

Needs Node 22.13+, Rust, a built `pruvc` and clang. Lair defaults to `~/Projects/lair` (`LAIR_REPO`, read with `git show afb593333:<path>`) or `--lair-copy DIR` holding the seven files above at the pinned commit.

```sh
python3 bench/l3/startpick/run.py --only cases --seed 1 --random 20000
python3 bench/l3/startpick/run.py --only mutants
python3 bench/l3/startpick/run.py --smoke
```

`--smoke` equals `--only perf`: time, allocation count, peak live heap and process max RSS per cell, with the ratio to hand Rust.
