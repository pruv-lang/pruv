# LMAP-KJ / LMAP-YP · Schedule draft

The entries port draft validation and field selection from Lair commit `dc75b4738`
(`dc75b47387aa08588e86098859d61bbf3e1d59a4`). No Lair text is stored here: `judge.mjs` reads the pinned files and checks
each judged range by line number and sha256 prefix. The ranges are in `src/renderer/schedule-panel.ts` 125-129 (chat
constants), 192-194 (`pickedChatId`), 247 (`listOf`), 252-263 (`timedRepeatOf`), 279-314 (`taskInputOf`), 316-397
(`inputOf`), and `src/shared/schedules.ts` 11, 13, 15, 17-18 (limits). `src/shared/role-policy.ts` 103 gives the three
model tiers of `Tier`; it is not judged.

`hand/scheduledraft.rs` is the hand port. `root.pruv` and `pruv.json` define the proof-checked port. `harness.rs` builds
the drafts, calls the same entries in both implementations and prints the TypeScript spelling of each result. `run.py`
generates fixtures, builds both back ends and compares their results to the pinned TypeScript run by the Node judge.

The host handles translation, project and saved-schedule lookups (the `saved_*` facts), Git and no-folder detection,
model selection (`draft.pick()` gives `pick_problem`), the account id text, DOM, and construction of the schedule. The
entries take valid UTF-8. Trimming uses the ECMAScript whitespace and line terminator set. Command length counts UTF-16
units, whereas the stop condition length counts Unicode code points. Decimal parsing checks the upper bound after each
digit, which permits leading zeros.

## Entries

| Entry | Result |
| --- | --- |
| `split_list(text) -> Vec<Span>` | Half-open byte spans of unique trimmed nonempty comma fields in first-occurrence order. |
| `author_list(text) -> Vec<Span>` | Same traversal, then skip a leading `@` in each span. Empty spans and duplicate text after stripping are valid. |
| `timed_check(kind: TimedKind, date, time, minute: Option<i64>) -> Option<DraftError>` | `minute` is `None` for NaN or a non-integer. |
| `task_check(draft: ref TaskDraft) -> Result<TaskOk, DraftError>` | `kind: None` is the "every" repeat. `every` / `timeout` are `None` when the field does not apply. |
| `ai_check(draft: ref AiDraft, chat: ChatPick) -> Result<AiOk, DraftError>` | `kind: None` is the GitHub repeat. `AiOk` says what the host puts into the request. |
| `chat_choice(chat, missing_id) -> ChatPick` | `New`, `Nothing`, `Missing` (host sends the missing id), `Prefixed` (id starts at byte 2), `Same`. |

`AiOk` fields: `max_runs`, `branch`, `drafts`, `precheck` (`Omit` / `Send` / `Clear`), `attach`, `until` (`Omit` /
`Saved` ISO / `Built` from date and time), `when`, `engine_any` (`Omit` / `Set(tier)` / `Clear`), `account` (`Auto` /
`Saved` id / `Login` = empty string / `Draft` = the draft's own value), `fallback` (`Omit` / `Set(on)` / `Clear`).
Seconds and run counts are `Option<i64>`: rs/llvm refuses `usize` fields inside a `Result` record (GAPS LMAPPLAN145-G1);
the ensures give the ranges. The task and AI kinds are `Option<TimedKind>` and not a payload enum, because rs/llvm
refuses a payload-enum field in a record parameter (GAPS LMAPYP-G1).

`DraftError` variants are named after the translation keys (`workPanels.schedule.` prefix); `CommandFailed`,
`PickProblem` and `PrecheckFailed` stand for host texts. The first error in Lair source order wins.

## Structure (hand vs Pruv)

Same functions in the same order, same types, 0 differences: `space_width`, `space_before`, `trim_start`, `trim_end`,
`trim_span`, `has_text`, `list`, `split_list`, `author_list`, `decimal`, `line_error`, `exceeds`, `timed_check`,
`task_check`, `account_out`, `ai_check`, `chat_choice`. Spelling-only differences: Pruv has no `is_some` / `if let` in
code here, so it writes a `match` where hand Rust writes `is_some()` or `if let`.

## Known differences and proof coverage

| Gap | Scope | Spec judge |
| --- | --- | --- |
| SD-UTF16 | TypeScript can carry lone UTF-16 surrogates. UTF-8 `str` cannot represent them. | Node checks that the pinned list function deduplicates the lone surrogate unchanged and that it fails `isWellFormed()`. This input stays in Node. |
| SD-SET | The verifier proves span bounds and split nonemptiness per span, not that a one-letter input gives one span. | Node asserts the singleton witness; both list entries include `a -> [0,1]` in the differential suite. |

Contracts name the one-byte input `"a"` as a witness so that an always-error body does not satisfy the success ensures.
The success ensures state `len > 0` for required text, not non-emptiness after trimming; the Node judge covers that.
The new rules are ensures too: a tier forces account `Auto`, never yields the account error, and excludes a same chat;
a one-time schedule with a precheck sends it.

## Run

`--lair-copy` takes a directory containing the pinned `src/` tree; without it the runner uses `git show` in the local
Lair checkout. Generated files go to a temporary directory inside the benchmark.

```sh
python3 bench/l3/scheduledraft/run.py --hand-only
PRUVC_RS=/path/to/pruvc python3 bench/l3/scheduledraft/run.py --only cases
PRUVC_RS=/path/to/pruvc python3 bench/l3/scheduledraft/run.py --only mutants
PRUVC_RS=/path/to/pruvc python3 bench/l3/scheduledraft/run.py --only perf
```

9840 cases at the default seed (1350 of them fixed odd-text cases); 9 mutants, all rejected by the verifier or killed
by a case. Perf runs hand and Pruv in separate processes, alternating, and reports time, allocations, peak heap and max
RSS.

## Perf smoke (LMAP-YP)

PC Linux, 2026-12-10, main 4311a671 + this change, 15 rounds in each of 5 alternating processes. Ratio = Pruv / hand.

| back end | cell | time | allocations | peak heap |
|---|---|---|---|---|
| rs/rust | ai_check M | 0.696 | 0 / 0 | 0 / 0 |
| rs/rust | task_check M | 0.834 | 0 / 0 | 0 / 0 |
| rs/rust | split_list L | 0.731 | equal (1900) | equal (68,640 B) |
| rs/llvm | ai_check M | 0.744 | 0 / 0 | 0 / 0 |
| rs/llvm | task_check M | 0.999 | 0 / 0 | 0 / 0 |
| rs/llvm | split_list L | 1.123 (GAPS LMAPYP-P1) | 0.89x | 3.82x (262,144 / 68,640 B, GAPS LMAPYP-P2: runtime string set slots) |

Max RSS 0.999x on both back ends.

## History: REMEAS-10 (PC Linux, K=5), old shapes (Lair 8bd72631, i64 codes, flat `Vec<i64>` spans)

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
