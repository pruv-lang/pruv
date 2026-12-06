
# LMAP-KJ · Schedule draft

The entries port draft validation and field selection from Lair commit `8bd72631`.
`lair-lines.ts` preserves the original source, including comments, for line-by-line
verification by `judge.mjs`. The excerpt covers `schedule-panel.ts` lines
126–130 (chat constants), 277, 282–293, 309–343, and 345–420. The constants
from `src/shared/schedules.ts` are `PRECHECK_COMMAND_MAX` (2000, line 9),
`COMMAND_CONTROL` (line 11), `SCHEDULE_EVERY_MAX` (86400, line 13),
`LOCAL_TIMEOUT_MAX` (3600, line 15), and `LOCAL_TIMEOUT_DEFAULT` (60, line 16).

`hand/scheduledraft.rs` is the hand port. `root.pruv` and `pruv.json` define
the proof-checked port. `harness.rs` calls the same entries in both implementations.
`run.py` generates and transports fixtures, builds the selected backends, and
compares their results to the pinned TypeScript evaluated by the Node judge.

The host handles translation, project and saved-prompt lookups, Git and
no-folder detection, model selection, DOM, and construction of the schedule.
The Node judge stubs those operations and projects the TypeScript result down
to the entry outputs. The entries take valid UTF-8. Trimming uses the
ECMAScript whitespace and line terminator set. Command length counts UTF-16
units, whereas the stop condition length counts Unicode code points. Decimal
parsing checks the upper bound after each digit, which permits leading zeros.

## Entries

| Entry | Result |
| --- | --- |
| `split_list(text)` | Flat half-open byte spans of unique trimmed nonempty comma fields in first-occurrence order. |
| `author_list(text)` | Same traversal, then skip a leading `@` in each returned span. Empty spans and duplicate text after stripping are valid. |
| `timed_check(kind, date, time, minute)` | Error code or zero. Kinds 0–4 are once, hourly, daily, weekdays, weekly. The host maps NaN or noninteger minutes to −1. |
| `task_check(...)` | `{code, every_seconds, timeout_seconds}`. Kind 5 is every. Seconds are zero when the field is inapplicable, including every when woken and timeout for scripts. |
| `ai_check(...)` | `{code, max_runs, flags}`. Kind 5 is GitHub. Events 0–2 are PR opened, checks failed, issue labeled. Absent max runs is zero. |
| `chat_choice(chat, missing_id)` | 0 new, 1 none, 2 same with supplied missing ID, 3 same with ID starting at byte 2 of chat, 4 same without ID. |

Task and AI payload fields are zero on error. Command and precheck states
0–2 are ready, loading, failed. In AI flags, bit 0 includes branch, 1 includes
drafts, 2 includes precheck, 3 attaches precheck output, 4 clears precheck,
5 reuses saved ISO, 6 builds until from date and time, and 7 includes when.
The host supplies the remaining fields, including labels and anyone inclusion.

## Error codes

Unqualified translation keys below have prefix `workPanels.schedule.`.
The first error encountered in the Lair source order wins.

| Code | Source key or host field |
| --- | --- |
| 0 | Success |
| 1 | `common.prompt.nameRequired` |
| 2 | `err.folder` |
| 3 | `err.dateTime` |
| 4 | `err.minute` |
| 5 | `err.time` |
| 6 | `local.err.interval` |
| 7 | `local.err.timeout` |
| 8 | `local.loading` |
| 9 | `script.loading` |
| 10 | Host `commandError` |
| 11 | `local.err.command` |
| 12 | `local.err.oneLine` |
| 13 | `local.err.tooLong` |
| 14 | `err.prompt` |
| 15 | `ghNoGit` |
| 16 | `err.labels` |
| 17 | Host `choice.problem` |
| 18 | `err.account` |
| 19 | `precheck.loading` |
| 20 | Host `precheckError` |
| 21 | `precheck.err.oneLine` |
| 22 | `precheck.err.tooLong` |
| 23 | `stop.errMaxRuns` |
| 24 | `stop.errUntil` |
| 25 | `stop.errWhen` |

## Known differences and proof coverage

| Gap | Scope | Spec judge |
| --- | --- | --- |
| SD-UTF16 | TypeScript can carry lone UTF-16 surrogates. UTF-8 `str` cannot represent them. | Node checks that the pinned list function deduplicates the lone surrogate unchanged and that it fails `isWellFormed()`. This input stays in Node. |
| SD-SET | The verifier proves output span bounds and split nonemptiness per span. It did not prove a singleton output from insertion of a borrowed dynamic subview into an empty set. The literal-key absence invariant left `fresh = false` possible. A subview directly inside the membership invariant was rejected with `view_context`. | Node asserts the singleton witness independently. Both list entries include `a → [0,1]` in the differential suite, so an always-empty body fails the case judge. |

Trimming scans from both ends in both versions. Several internal contracts name
the one-byte input `"a"` as a witness. They carry no run-time cost and are there
so that an always-error body does not satisfy the success ensures on `task_check`
and `ai_check`. The success ensures state `len > 0` for required text, not
non-emptiness after trimming; the Node judge covers that.

## Run

From the Pruv checkout, use Node with `stripTypeScriptTypes` support, Python 3,
Rust, a prebuilt Rust Pruv compiler, and the repository's LLVM link toolchain.
`--lair-copy` takes the directory containing the pinned `src/` tree. When omitted,
the runner reads the two pinned files with `git show` in the local Lair checkout.
Generated inputs and executables use a temporary directory inside the benchmark.

```sh
python3 bench/l3/scheduledraft/run.py --hand-only --lair-copy /path/to/lair-copy
PRUVC_RS=/path/to/pruvc python3 bench/l3/scheduledraft/run.py --lair-copy /path/to/lair-copy --only cases
PRUVC_RS=/path/to/pruvc python3 bench/l3/scheduledraft/run.py --lair-copy /path/to/lair-copy --only mutants
PRUVC_RS=/path/to/pruvc python3 bench/l3/scheduledraft/run.py --lair-copy /path/to/lair-copy --only perf
```

The default run includes seeded random and boundary cases, Rust-backend
mutants, and smoke timings on both backends. Cases require zero unexplained
differences. Mutants must fail verification or disagree with the judge.
Perf alternates hand and Pruv order for AI M, task M (long command), and
split L. It checks matching checksums and reports medians without a speed gate.

## Perf (PC Linux, REMEAS-10, K=5)

Measured 2026-12-06 on main 2e90513a, perf mode of run.py with 15 rounds; WSL 1-min load 1.1-1.3 at run start. Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These numbers replace the earlier smoke figures above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | ai_check M | 0.682 (0.671-0.708) | at or under hand |
| rs/rust | task_check M | 0.839 (0.804-0.849) | at or under hand |
| rs/rust | split_list L | 0.755 (0.749-0.761) | at or under hand |
| rs/llvm | ai_check M | 0.692 (0.685-0.697) | at or under hand |
| rs/llvm | task_check M | 1.008 (0.992-1.036) | noise band (over median) |
| rs/llvm | split_list L | 1.375 (1.348-1.528) | over hand in every run |
