# LMAP-TG · schedpick

Pure port of the schedule decisions in `src/backend/schedules.ts` from Lair commit `6fc47362c` (read-only source), plus the limits in `src/shared/schedules.ts`. Base: Pruv `f3f5ffa2`.

## Step 0 · design

- The host passes facts, not Lair objects. Every `unknown` field is read by the host into an `Option` plus a `*_bad` flag (present but not the right type, or not an integer). Verdicts are enums (`RepeatCheck`, `LocalCheck`, `PrecheckCheck`, `GithubCheck`, `StopCheck`, `DoneReason`); wire keys and message text are the host's.
- `pick_run` takes the due list **sorted ascending from the host** (the host runs `occurrencesBetween(repeat, max(nextAt, windowStart) - 1, now, …)`); the judge asserts the arguments of that call and that the list is strictly ascending in `(from, now]`. The port does no sorting. It returns `RunPick { run, at, trigger, skipped: Vec<Skip> }` (`run == false` means no run).
- `once_parts(&str) -> Option<OnceAt>` is the calendar half of `onceMs` (ONCE shape, leap rule, years under 100 refused because `new Date(y, …)` maps 0..99 to 1900+). The host turns the parts into local ms (`localMs`), and passes `Option<i64>` (`once_ms`, `until_ms`) into `check_repeat` / `check_stop`.
- `check_stop` gets the `when` text already NFC-normalized by the host. The controls Lair replaces with a space (`[\u0000-\u0008\u000b-\u001f\u007f-\u009f  ]`) are trimmed together with JS whitespace (`wide`), then the UTF-16 unit count must be 1..500.
- `runs_reached` is copied unchanged from [policy](../policy/) (LMAP-K, Lair `657ef63e` line 417).
- Hand Rust walks bytes as `u8` / `usize` and never widens them to `i64` (LMAPHE-S1). A `Vec<String>` element is used only as a direct fn argument (LMAPFA-G1): `label_bad` is that small helper.
- `trim_*` are the roletarget copies with a `wide` flag added.

Entries: `pick_run`, `once_parts`, `check_repeat`, `check_local_command`, `check_precheck`, `check_github_repeat`, `check_stop`, `same_chat_usable`, `done_reason`, `until_passed`, `runs_reached`, `trim_runs`.

## Known differences (KD)

- Local time and DST stay on the host: `occurrencesBetween`, `nextOccurrence`, `localMs`, `localNumber` are not ported (the host supplies the due list and the ms values).
- UTF-16 unit counts are counted from UTF-8 (4-byte sequences are two units).
- `CONTROL` / `COMMAND_CONTROL` ranges `\u0080-\u009f` are matched as the UTF-8 sequences `C2 80`..`C2 9F`.
- NFC `normalize` is the host's.

## Oracle

Lair's own code: Node checks the SHA-256 of the exact line ranges of `schedules.ts` (14, 16-17, 32-33, 36-37, 39, 67-75, 123-152, 317-385, 495-521, 540-542, 548-568, 571-574, 577-582, 585-588, 615-624, 705-709) and `shared/schedules.ts` 7-16, then runs them with `TZ=UTC`. Stubs: `localMs` (`Date.UTC`), `occurrencesBetween`, `wire` / `WireError`.

## Run

Needs Node 22.13+, Rust, a built `pruvc` and clang. Lair defaults to `~/Projects/lair` (`LAIR_REPO`) or `--lair-copy DIR` holding the two files under `src/backend/` and `src/shared/` at the pinned commit.

```sh
python3 bench/l3/schedpick/run.py --only cases --seed 1 --random 20000
python3 bench/l3/schedpick/run.py --only mutants
python3 bench/l3/schedpick/run.py --smoke
```

`--smoke` equals `--only perf`: time, allocation count, peak live heap and process max RSS per cell, input construction included, with the ratio to hand Rust.
