# LMAP-UV · schedtext

Pure port of the schedule text builders and check decisions in `src/backend/schedules.ts` from Lair commit `8abc683d7` (read-only source), plus the command limits in `src/shared/schedules.ts` (lines 11-13). Base: Pruv `6337dc0b`.

## Step 0 · design

- The host passes facts, not Lair objects. Verdicts are enums (`ModelVerdict`, `NotifyVerdict`, `TriggerBad`); wire keys with a name/value argument list (`WireText`) are the port's result, so the localized text stays host work.
- `repeat_text` returns `WireText { key, args }`; numbers become decimal text (`arg_int`, at most 2^53 - 1). `once_shape` is the ONCE regex as byte checks and returns month, day, hour, minute.
- `check_trigger` reads `TriggerIn` (the host reads each `unknown` field into a `Presence` and `isAbsolute` into a bool) and returns `Trigger` with an optional `TriggerBad`. A text slot with `''` is `Presence::Empty` (the host maps it).
- `stop_context_due` is the due condition of `scheduleStopContext`; the line text stays host.
- `describe_stop` returns `Vec<StopPart>` (runs / until / when parts); the head line and the ` · ` joins stay host. `when` goes through `squeeze` (`replace(/\s+/g, ' ')`, JS `\s` per code point) and `clip_value` (120 units).
- `same_trigger` is multiset equality of the folded labels and authors, so no sort is needed (JSON of sorted lowercase lists is equal iff the multisets are).
- `event_prompt` builds the whole block as a `String`. Optional fields are empty strings (the Lair falsy test); `number` is the host's double, and a non-safe integer arrives as a value outside the safe range and prints `0`. The long builder is split into `push_field` / `push_optional` / `push_oid` / `push_number` helpers with `ensures len(result) <= …` so the solver stays inside its limits.
- `precheck_prompt_text` takes the already-clipped body and escapes `<precheck-output` / `</precheck-output` case-insensitively.
- `clip_output` (`clip/`, its own root and `pruv.json`, like `attachslots/attach`) returns a `Clip { mode, head, tail, count }`; the host assembles the omitted and notice lines (`Whole`, `Plain`, `Collected`, `Over`). It needs `tail <= 4000`.
- Hand Rust and Pruv share the same idiomatic shape: enums, `Vec<Struct>`, `Option`, `usize`, bytes as `u8`, chars via `for c in s.chars()`. Packets live only in the harness.
- `space_width`, `space_before`, `trim_start`, `trim_end`, `units_over`, `has_control` and the `trim_*` helpers are copied from [schedpick](../schedpick/) (LMAP-TG); Lair `8abc683d7` does not change those lines.

Entries: `repeat_text`, `check_engine_account`, `check_engine_chat`, `check_model`, `check_notify`, `check_trigger`, `stop_context_due`, `skip_text`, `describe_stop`, `same_trigger`, `event_prompt`, `precheck_prompt_text`, and in `clip/` `clip_output`.

## Known differences (KD)

- `same_trigger` folds ASCII only; JS `toLowerCase` is full Unicode. The judge maps every non-ASCII code point to a caseless private-use character for flagged cases (`kd: true`).
- A UTF-16 cut that splits an astral pair (`clipValue` in `describe_stop`, `headOid.slice(0, 7)` in `event_prompt`): JS keeps a lone surrogate, the port drops the character. The judge answers with the spec cut for flagged cases.
- UTF-16 unit counts are counted from UTF-8 (4-byte sequences are two units); `\u0080-\u009f` is matched as `C2 80`..`C2 9F`.
- Localized text and the `wire` / `WireError` objects stay on the host.

## Oracle

Lair's own code: Node checks the SHA-256 of the exact line ranges of `schedules.ts` at `8abc683d7` (34, 38, 40-41, 44, 48, 177-196, 199, 212-214, 489-491, 493-496, 499-506, 509-513, 519-544, 622-625, 645-649, 652-660, 681-684, 687-705, 714-719, 722-723, 726-729, 735-753, 762-773) and `shared/schedules.ts` 11-13, then runs them type-stripped with stubs for `wire` / `WireError`, `wireLocal`, `engineText` and `isAbsolute`. Cases are fixed grids plus seeded random cases; `--count` reports how many cases JS and the KD spec disagree.

## Run

Needs Node 22.13+, Rust, a built `pruvc` and clang. Lair defaults to `~/Projects/lair` (`LAIR_REPO`, read with `git show 8abc683d7:<path>`) or `--lair-copy DIR` holding the two files under `src/backend/` and `src/shared/` at the pinned commit.

```sh
python3 bench/l3/schedtext/run.py --only cases --seed 1 --random 20000
python3 bench/l3/schedtext/run.py --only mutants
python3 bench/l3/schedtext/run.py --smoke
```

`--smoke` equals `--only perf`: time, allocation count, peak live heap and process max RSS per cell (root and clip runners together), with the ratio to hand Rust.
