# LMAP-UW · actionpick

Pure port of the action-name hints, irreversibility test, clips, duplicate-instruction material, result text and approval-card decision in `src/backend/app-actions.ts` from Lair commit `8abc683d7` (read-only source). Base: Pruv `258d810d`.

## Step 0 · design

- The host passes facts, not Lair objects: `Detail` (the `message` / `error` / `reason` strings it read from `unknown`, plus the conflict count), `DupArgs` (eight `Option<String>`, `None` when the value is not a string), `CardFacts` (approve-plan name, question / elicitation approval, auto, effect, screen grade, cardless, remote computer) and the table effect. `REVERSIBLE_PAIR` is a bool.
- `near_action_names` scans `raw` once for the `[a-z0-9]` runs after the first `.` (`Vec<Span>`, at least 3 bytes), scores each catalog name into a `Vec<Hit>`, and uses `vec_sort_by` (stable, so the catalog order is the tie order). Case folding is ASCII, applied while comparing bytes (no lowered copies). `name.length` is the UTF-16 length counted from UTF-8.
- `is_irreversible` compares the `-` parts of `kind` with the ten words, which is what the regex `(^|-)(…)($|-)` finds.
- `clip` counts UTF-16 units from UTF-8 bytes. `clip_bytes` backs off to a char boundary and then drops every trailing U+FFFD (`EF BF BD`), like the TS `replace(/�+$/, '')`; for valid UTF-8 input this equals the TS, including a real U+FFFD before the cut.
- `dup_material` matches the action name on bytes, trims with the JS whitespace set and builds the `\0` joined text with one `String`.
- `outcome_line` / `outcome_detail` pick the first present field (an empty string still wins), trim, squeeze `\s+` (JS whitespace per code point), clip to 160, add the conflict count text and clip the joined text to 300. Results are owned `String`s (borrowed results are K07).
- `effect_of` is the screen-grade map, `needs_card` the decision expression; both take host facts.
- Hand Rust and Pruv share the same shape (enums, `Vec<Struct>`, `Option`, `usize`; bytes as `u8`, chars via `for c in s.chars()`). Packets live only in the harness.
- `space_width`, `space_before`, `trim_start`, `trim_end`, `units_over`, `units_prefix`, `js_space`, `squeeze`, `trim_range_empty` are copied from [schedtext](../schedtext/) (LMAP-UV), which copied them from schedpick.

Entries: `near_action_names`, `is_irreversible`, `clip`, `clip_bytes`, `dup_material`, `outcome_label`, `outcome_line`, `outcome_detail`, `effect_of`, `needs_card`.

## Known differences (KD)

- A UTF-16 cut that splits an astral pair (`clip`, so `outcome_line` / `outcome_detail`): JS keeps a lone surrogate, the port drops the character. The judge answers flagged cases with a variant whose `clip` cuts at a whole character.
- `near_action_names` folds ASCII only; JS `toLowerCase` is full Unicode (`İ`, the Kelvin sign and others produce ASCII). The judge maps every non-ASCII code point of flagged cases to a caseless private-use code point of the same UTF-16 length.
- UTF-16 unit counts are counted from UTF-8 (4-byte sequences are two units).
- Host work, not ported: `appActionEffect`, `defaultAppActionBase`, `screenGrade`, `remoteComputerOf`, `CARDLESS_ACTIONS`, the session lookup behind the question / elicitation fact, `isRecord` reads of `args` / `result`, redaction and the catalog store.

## Oracle

Lair's own code: Node checks the SHA-256 of the exact line ranges of `app-actions.ts` at `8abc683d7` (260-268, 270, 273, 275, 278-280, 282, 298-299, 756-760, 913-929, 934-944, 947-949, 957-965, 968-971, and the methods 1303-1307 and 1310-1320 wrapped in a class), then runs them type-stripped with stubs for the host helpers. Cases are fixed grids plus seeded random cases; `--count` reports how many cases JS and the KD spec disagree.

## Run

Needs Node 22.13+, Rust, a built `pruvc` and clang. Lair defaults to `~/Projects/lair` (`LAIR_REPO`, read with `git show 8abc683d7:<path>`) or `--lair-copy DIR` holding `src/backend/app-actions.ts` at the pinned commit.

```sh
python3 bench/l3/actionpick/run.py --only cases --seed 1 --random 20000
python3 bench/l3/actionpick/run.py --only mutants
python3 bench/l3/actionpick/run.py --smoke
```

`--smoke` equals `--only perf`: time, allocation count, peak live heap and process max RSS per cell, with the ratio to hand Rust.
