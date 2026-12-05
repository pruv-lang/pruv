# Worker phrasebook

Lair commit `8bd72631` supplies the model-facing delegation text. The runner checks
line numbers, first lines and SHA-256 prefixes before making the Node oracle.

| Piece | Lair source |
| --- | --- |
| Digit grouping | `src/backend/delegation/texts.ts:7–9` |
| Contract | `texts.ts:13–57` |
| Report | `texts.ts:59–80` |
| Receive | `texts.ts:82–97` |
| Rules | `texts.ts:99–150` |
| Ability | `texts.ts:152–173` |
| Refuse | `texts.ts:175–208` |
| Tool | `texts.ts:210–230` |
| Follow-up | `texts.ts:232–267` |
| Report markers | `src/shared/delegation-types.ts:403–405` |

The marker functions are copied unchanged from `bench/l3/reportframe` in
both languages. The host handles `engineText`, string-key lookups and number
rounding before `group_digits`. It passes the numeric codes below. `lang = 1`
selects English and every other `i64` value selects Korean. Lookup codes outside
the listed ranges return the empty string.

## Item codes

| Entry | Codes in declaration order |
| --- | --- |
| `contract_text(item, lang)` | 0 `goalHead`, 1 `scopeHead`, 2 `doneHead`, 3 `doneNone`, 4 `returnsHead`, 5 `returnsDefault`, 6 `finishHead`, 7 `finishAll`, 8 `finishNoShell`, 9 `finishParallel`, 10 `finishPartial`, 11 `finishScope`, 12 `reportHow`, 13 `reportFields`, 14 `writeConditions` |
| `report_text(item, lang)` | 0 `done`, 1 `partial`, 2 `blocked`, 3 `formatIssue`, 4 `unstructured`, 5 `empty` |
| `receive_text(item, lang)` | 0 `allDone`, 1 `notDone`, 2 `deliveryOnly` |
| `rules_text(item, lang)` | 0 `none`, 1 `head`, 2 `delegateRoles`, 3 `mainRoles`, 4 `offRoles`, 5 `reviewRounds`, 6 `writeDelegation`, 7 `allow`, 8 `deny`, 9 `lairDevRules`, 10 `devRules`, 11 `userRules`, 12 `targetsLimited`, 13 `contractHow`, 14 `workers`, 15 `engineModes` |
| `rules_name(role, lang)` | 0 `research`, 1 `design`, 2 `implement`, 3 `verify`, 4 `review`, 5 `chores`, 6 `debate`, 7 `docs`, 8 `translate` |
| `rules_frequency(level, lang)` | 0 `low`, 1 `normal`, 2 `high` |
| `ability_text(item, lang)` | 0 `filesScope`, 1 `filesCopy`, 2 `shellReadOnly`, 3 `shellApproval`, 4 `shellCopy`, 5 `writeCopy`, 6 `web`, 7 `noShell`, 8 `noWrite`, 9 `noWeb`, 10 `appTools`, 11 `priorResults`, 12 `followup`, 13 `none` |
| `ability_mode_name(mode, lang)` | 0 `research`, 1 `generate`, 2 `check`, 3 `write` |
| `refuse_text(item, lang)` | 0 `badInput`, 1 `targetRemoved`, 2 `followupFixed`, 3 `followupMode`, 4 `followupBusy`, 5 `writePending`, 6 `followupNotFound` |
| `tool_text(item, lang)` | 0 `done`, 1 `returns`, 2 `continue`, 3 `targetSpeed`, 4 `codes`, 5 `acceptTail`, 6 `acceptTailNoSteer` |
| `followup_text(item, lang)` | 0 `carryHead`, 1 `outcomeDone`, 2 `outcomePartial`, 3 `outcomeBlocked`, 4 `summaryLabel`, 5 `missingLabel`, 6 `evidenceLabel`, 7 `bodyLabel`, 8 `notFull`, 9 `noFormat`, 10 `priority` |

## Parameters

Inputs are UTF-8. Formatter text arguments that are appended or sliced have a
1,048,576-byte bound in Pruv. Numeric formatter arguments are safe JS integers
from −9,007,199,254,740,991 through 9,007,199,254,740,991. Nonzero shell limits
include negative values. A zero shell limit omits the output-limit clause.

| Entry | Parameters in order |
| --- | --- |
| `report_marker`, `report_version`, `report_end` | None |
| `group_digits` | `value: i64` |
| `contract_scope_line` | `folder: str`, `lang: i64` |
| `contract_shell_line` | `shell: str`, `lang: i64` |
| `contract_finish_shell` | `limit: i64`, `lang: i64` |
| `contract_report_example` | `run_id: str`, `lang: i64` |
| `report_line` | `state: str`, `summary: str`, `lang: i64` |
| `report_missing` | `items: str`, `lang: i64` |
| `receive_still_running` | `id: str`, `mode: str`, `minutes: i64`, `lang: i64` |
| `rules_review_rounds_meaning` | `rounds: i64`, `lang: i64` |
| `rules_main_applies` | `apply: str`, `lang: i64` |
| `rules_receive_how` | `delegate: str`, `lang: i64` |
| `rules_followup_how` | `limit: i64`, `delegate: str`, `lang: i64` |
| `rules_auto` | `label: str`, `lang: i64` |
| `rules_role_target` | `role: str`, `name: str`, `target: str` |
| `rules_more` | `count: i64`, `lang: i64` |
| `ability_line` | `label: str`, `modes: str`, `have: str`, `lack: str`, `lang: i64` |
| `refuse_bad_done` | `max: i64`, `chars: i64`, `lang: i64` |
| `refuse_bad_returns` | `chars: i64`, `lang: i64` |
| `refuse_role_off` | `role: str`, `lang: i64` |
| `refuse_role_main` | `role: str`, `lang: i64` |
| `refuse_no_target` | `reason: str`, `lang: i64` |
| `refuse_followup_superseded` | `latest: str`, `lang: i64` |
| `refuse_chain_limit` | `limit: i64`, `lang: i64` |
| `followup_outcome` | `state: str`, `lang: i64` |
| `followup_baseline` | `attempt: i64`, `applied: bool`, `lang: i64` |
| `followup_chain_line` | `count: i64`, `limit: i64`, `prev_id: str`, `lang: i64` |
| `followup_remaining` | `n: i64`, `lang: i64` |

`contract_shell_line` and `rules_review_rounds_meaning` return `str`, as do
the lookups and markers. Hand Rust returns a borrowed static string. Pruv
allocates one owned String per call at the pub entry for such a `str` result,
which counts toward the allocation measurements. Other formatters return one
owned string built with a pre-sized buffer.

**KD-1.** Lair's `slice(0, 8)` uses UTF-16 units and can leave a lone high
surrogate. The ports drop the whole astral character in that case and borrow
the resulting UTF-8 prefix. The Node judge compares both the unmodified Lair
behavior and the boundary-adjusted spec.

## Running

From this directory, with a Node version that supports TypeScript stripping
and the compiler toolchain used by `reportframe`:

```sh
python3 run.py --lair-copy DIR
python3 run.py --lair-copy DIR --only judge
python3 run.py --lair-copy DIR --only hand
python3 run.py --lair-copy DIR --only perf --cells finish,ability,group,lookup
```

`DIR` is an untracked copy of `src/backend/delegation/texts.ts` and
`src/shared/delegation-types.ts` at `8bd72631`, at their original paths. It is
for the PC lane, which has no Lair checkout, and is deleted afterwards. The
perf run accepts the option but does not read the source.

Without `--lair-copy`, source comes from the Lair checkout at
`/Users/spica4345/Projects/lair` via `git show`. The judge can also run
directly with `node judge.mjs work/lair work/cases.json`. Results are UTF-8
hex with a hyphen for empty output. Both rs/rust and rs/llvm compare with the
spec. The mutant run rejects or detects changes to grouping, the shell mode,
the UTF-16 cut, the review boundary and a table item.

## Structure

| Part | Hand Rust and Pruv |
| --- | --- |
| Report constants | Three functions reused from reportframe |
| Text tables | Eleven lookups with direct item comparisons |
| Formatters | Twenty-six table formatters plus digit grouping |
| Helpers | UTF-16 prefix scan and digit append into the caller's buffer |
| Structure check | Function names and source order must match |
| Perf smoke | Per round, each lane runs 10,000 calls. `finish` uses a nonzero limit, `ability` uses 100-byte arguments, `group` uses one integer, and `lookup` reads one table item. The harness reports median time and allocation counts. |

## Results

PC Linux (2026-12-06), with `--lair-copy`:

- Default seed: 4,527 cases; seed 7 with `--random 8000`: 9,527 cases. rs/rust and rs/llvm both have 0 unexplained differences (46 and 90 KD-1 cases, judged against the spec).
- 5 mutants killed on rs/rust: digit group width by the verifier (`invariant_preserved`); shell mode, UTF-16 cut and review boundary by the verifier (`ensures`); the table item by 1 differing case.
- Structure check: 43 functions in `root.pruv` and in the hand Rust, same names in the same order. The 4 pinned source ranges match.

Smoke, PC Linux (two runs, Pruv time / hand Rust time; no gate, not counted numbers, REMEAS measures those):

| Cell | rs/rust | rs/llvm | Allocations per round (hand / Pruv) |
| --- | ---: | ---: | ---: |
| finish | 0.69x, 0.69x | 0.65x, 0.64x | 10,000 / 10,000 |
| ability | 0.98x, 1.12x | 0.93x, 0.76x | 10,000 / 10,000 |
| group | 0.71x, 0.77x | 0.72x, 0.73x | 10,000 / 10,000 |
| lookup | 9.60x, 17.30x | 25.64x, 26.54x | 0 / 10,000 |

- `lookup`: the pub `-> str ! alloc` literal entry returns an owned String, one allocation and copy per call, while the hand Rust returns `&'static str` (about 0.6 ns per call). STR-LIT-1 gives the `&'static str` twin only at internal borrow sites, not at the pub entry. GAPS rows: LMAPBH-G1 (`bench/l3/enginever/README.md`) and LMAPBJ-A1 (`docs/RUST_SHAPE_RESET.md`, closed there for borrow sites by STR-LIT-1). Not worked around.
- `ability` rs/rust 1.12x in the second run (0.98x in the first): smoke only, owed to REMEAS-n.
