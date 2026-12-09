# LMAP-VM · schedauto

Pure port of the schedule start pick from Lair commit `b62841135` (read-only source): `pickScheduleStart`
(`src/backend/schedules.ts` 806-817) and `pickAutoStart` (820-883), with `earliestScheduleReset` (60-63) and
`addScheduleLimitRemedies` (68-83) from `src/backend/schedule-credit-stop.ts` ported inline. Base: Pruv `90a050e2`
(worktree HEAD `cc5d4442`, on top of the LMAP-VL commit).

Copied callees (not re-ported, unchanged): `Eng` / `Tier` / `StepPick` / `Step` / `Reason`, `tier_of` with `lower` /
`contains_fold`, `tier_code`, `tier_models` and `pick_start_engine` from [startpick](../startpick/) (root.pruv 1-191,
hand 14-108).

Entries: `pick_schedule_start` (every lane), plus the copied `pick_start_engine` / `tier_models`.

## Host facts (not ported)

- `startCandidates`: the host passes each engine's candidates (`Cand`: account, unusable, metered, credits, credit use,
  reset offered). The port sets `preferred` itself from its preferred account (start-account.ts lines 49 / 59 rule).
- `pickAvailableStartAccount`: the host's answer per engine and model (`Avail`: found, account, blocked, switched,
  blocked-by, reset time in ms). The one-candidate call inside `addScheduleLimitRemedies` is `Cand.alone_pref[row]` /
  `alone_other[row]` (blocked when that candidate is tried alone, preferred / not preferred).
- `refreshStalePreferred`: the port lists the calls (`Picked.refresh`), the host checks staleness and refreshes.
- `choiceAccount`: the port names the account id; the display name is host work.
- `scheduledTargetLimit`: the port answers `PinnedSame` / `PinnedInput`; the host pins that start.
- `isEngineOn` (`EngineTry.on`), `creditsAvailable` / `resetCreditOffered` (bools) and the option callbacks (values).

## Step 0 · design

- `ScheduleStart | undefined` becomes `Way { None, Auto(Start), PinnedSame, PinnedInput }` in hand Rust. Pruv: an enum
  cannot carry a record payload at an entry, so `Picked { way: Way, start: Start, refresh }` with `Way::Nothing` and the
  start beside it (LMAPPLAN109-G2 family). The JS `undefined` (no start at all) is `Way::Nothing`.
- `switched` / `blockedBy` are `Option<Switched>` / `Option<By>` in hand; Pruv `Avail` is flat (`switched` + `sw_from` /
  `sw_reason` / `sw_scope`, `by` + `by_reason` / `by_scope`), LMAPPLAN110-G1.
- The recovery order accounts are `&[Option<String>]` in hand and `accounts: Vec<String>` + `has: Vec<bool>` in Pruv
  (no `Vec<Option<String>>` at an entry).
- `input` / `target` / `options` are records in hand and flat entry args in Pruv (the `&str` / `Option<&str>` borrows
  cannot sit in an entry record); `target` rides on `has_target` + its fields.
- The preferred account is `Option<&str>` borrowed from the input, the target, the engine or the order step in hand; Pruv
  passes a source code (`src_login` / `src_same` / `src_engine` / `src_step`) and reads the text where needed (LMAPIQ-G1
  family: no borrowed `Option<&str>` local).
- The first blocked choice: hand keeps `Option<Start>`; Pruv keeps it flat in `Blocked` (`first` + `from_set` / `from` /
  `reason` / `scope`) because a borrowed record's `Option<record>` field cannot be matched.
- `pickEngine`'s model list is walked in place in Pruv (`try_model` per model: the copied `tier_models` filter, or the one
  step / base model) instead of building a `Vec<String>` of copies; hand builds `Vec<&str>` with `tier_models`.
- `times.sort()[0]` over ISO texts is a minimum over ms numbers (`later_min`); the host turns ms back to ISO.
- Proof guards: `vec_push` needs `len < 2^40`, `tier_models` needs `len(ids) < 2^40 - 1`; the guards never fire for real
  lists and are listed in NOTES.

## Known differences (KD)

- KD-case (inherited from startpick): `tierOf`'s `toLowerCase` folds ASCII only in the port. The judge spec swaps the
  `.toLowerCase()` call for an ASCII lower.
- KD-iso: `earliestScheduleReset`'s ISO text sort is a millisecond sort (same order for years 0000-9999); 0 cases differ
  by construction.

## Oracle

Lair's own code: run.py checks the SHA-256 of the exact line ranges at `b62841135` (`schedules.ts` 793-883,
`schedule-credit-stop.ts` 60-82, `start-engine-pick.ts` 9-28, `role-policy-core.ts` 97-102), Node strips the types and
runs them with the host facts as stubs over the case (judge.mjs header). Every case is answered by the KD spec; `--count`
reports how many cases JS and the spec disagree. Fixed grid: account (none / auto / login / named) x target x script x
tier x start fallback x schedule-fallback option x order over three engines (codex blocked, claude open, grok blocked),
1296 cases; plus seeded random cases (Unicode model names such as `MİNİ` and Kelvin-sign `HAIKU`).

## Run

Needs Node 22.13+, Rust, a built `pruvc` and clang. Lair defaults to `~/Projects/lair` (`LAIR_REPO`, read with
`git show b62841135:<path>`) or `--lair-copy DIR` holding the four files at the pinned commit.

```sh
python3 bench/l3/schedauto/run.py --only cases --seed 1 --random 20000
python3 bench/l3/schedauto/run.py --only mutants
python3 bench/l3/schedauto/run.py --smoke --k 5
```

Smoke cells: `auto_start M` (16 cases, 4 engines on, 6 models x 8 accounts, 30% blocked, 1e5 calls) and `fallback L`
(4 cases, every step blocked, 12-step order, 1e4 calls).

## Results (2026-12-09)

- Cases (PC Linux, linuxrun, seed 1): 1296 fixed + 20000 random = 21296 on hand, rs/rust and rs/llvm, 0 differences.
  `--count`: JS and the KD spec disagree on 427 cases (KD-case 427, KD-iso 0).
- Mutants: 56 / 56 killed (PC Linux linuxrun slot 1). Three equivalent mutants were dropped (see NOTES): a dead
  `src_step` branch in `preferred_copy` (removed from the code), `from_set = true` on a fixed step (the first blocked start
  never has a fixed account) and the default-model dedupe in the tier walk (a second try of the same model changes
  nothing).
- Smoke (PC Linux, K=5, ratio to hand, loaded): `auto_start M` 1.360x / 1.175x, `fallback L` 0.910x / 1.076x (rs/rust /
  rs/llvm); max RSS 1.000x. Cells over 1.0x are GAPS rows LMAPVM-P1..P3.
