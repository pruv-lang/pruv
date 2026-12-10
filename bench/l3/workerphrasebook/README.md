# Worker phrasebook

Lair commit `dc75b4738ee4` supplies the model-facing delegation text. The runner
checks line numbers and SHA-256 prefixes of the pinned ranges before making the
Node oracle.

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
| Report markers | `src/shared/delegation-types.ts:405–407` |

The marker functions are copied unchanged from `bench/l3/reportframe` in
both languages. The host handles `engineText`, string-key lookups (Lair key to
enum variant, `'ko'` / `'en'` to `Lang`) and number rounding before
`group_digits`.

## Enums

`Lang { Ko, En }` selects the language. Each text table has one unit enum whose
variants are the Lair keys in UpperCamelCase, in declaration order. Each lookup
returns a static string from one `match` arm, with one length contract per
(item, language) pair.

| Entry | Enum | Variants |
| --- | --- | --- |
| `contract_text(item: ContractItem, lang: Lang)` | `ContractItem` | `GoalHead`, `ScopeHead`, `DoneHead`, `DoneNone`, `ReturnsHead`, `ReturnsDefault`, `FinishHead`, `FinishAll`, `FinishNoShell`, `FinishParallel`, `FinishPartial`, `FinishScope`, `ReportHow`, `ReportFields`, `WriteConditions` |
| `report_text(item: ReportItem, lang: Lang)` | `ReportItem` | `Done`, `Partial`, `Blocked`, `FormatIssue`, `Unstructured`, `Empty` |
| `receive_text(item: ReceiveItem, lang: Lang)` | `ReceiveItem` | `AllDone`, `NotDone`, `DeliveryOnly` |
| `rules_text(item: RulesItem, lang: Lang)` | `RulesItem` | `None`, `Head`, `DelegateRoles`, `MainRoles`, `OffRoles`, `ReviewRounds`, `WriteDelegation`, `Allow`, `Deny`, `LairDevRules`, `DevRules`, `UserRules`, `TargetsLimited`, `ContractHow`, `Workers`, `EngineModes` |
| `rules_name(role: Role, lang: Lang)` | `Role` | `Research`, `Design`, `Implement`, `Verify`, `Review`, `Chores`, `Debate`, `Docs`, `Translate` |
| `rules_frequency(level: Frequency, lang: Lang)` | `Frequency` | `Low`, `Normal`, `High` |
| `ability_text(item: AbilityItem, lang: Lang)` | `AbilityItem` | `FilesScope`, `FilesCopy`, `ShellReadOnly`, `ShellApproval`, `ShellCopy`, `WriteCopy`, `Web`, `NoShell`, `NoWrite`, `NoWeb`, `AppTools`, `PriorResults`, `Followup`, `None` |
| `ability_mode_name(mode: Mode, lang: Lang)` | `Mode` | `Research`, `Generate`, `Check`, `Write` |
| `refuse_text(item: RefuseItem, lang: Lang)` | `RefuseItem` | `BadInput`, `TargetRemoved`, `FollowupFixed`, `FollowupMode`, `FollowupBusy`, `WritePending`, `FollowupNotFound` |
| `tool_text(item: ToolItem, lang: Lang)` | `ToolItem` | `Done`, `Returns`, `Continue`, `TargetSpeed`, `Codes`, `AcceptTail`, `AcceptTailNoSteer` |
| `followup_text(item: FollowupItem, lang: Lang)` | `FollowupItem` | `CarryHead`, `OutcomeDone`, `OutcomePartial`, `OutcomeBlocked`, `SummaryLabel`, `MissingLabel`, `EvidenceLabel`, `BodyLabel`, `NotFull`, `NoFormat`, `Priority` |

## Parameters

Inputs are UTF-8. Formatter text arguments that are appended or sliced have a
1,048,576-byte bound in Pruv. Numeric formatter arguments are safe JS integers
from −9,007,199,254,740,991 through 9,007,199,254,740,991, because Lair can pass
any of them. The shell output limit is `Option<i64>`: `None` and `Some(0)` omit
the output-limit clause, as Lair's `limit ? … : …` does.

| Entry | Parameters in order |
| --- | --- |
| `report_marker`, `report_version`, `report_end` | None |
| `group_digits` | `value: i64` |
| `contract_scope_line` | `folder: str`, `lang: Lang` |
| `contract_shell_line` | `shell: str`, `lang: Lang` |
| `contract_finish_shell` | `limit: Option<i64>`, `lang: Lang` |
| `contract_report_example` | `run_id: str`, `lang: Lang` |
| `report_line` | `state: str`, `summary: str`, `lang: Lang` |
| `report_missing` | `items: str`, `lang: Lang` |
| `receive_still_running` | `id: str`, `mode: str`, `minutes: i64`, `lang: Lang` |
| `rules_review_rounds_meaning` | `rounds: i64`, `lang: Lang` |
| `rules_main_applies` | `apply: str`, `lang: Lang` |
| `rules_receive_how` | `delegate: str`, `lang: Lang` |
| `rules_followup_how` | `limit: i64`, `delegate: str`, `lang: Lang` |
| `rules_auto` | `label: str`, `lang: Lang` |
| `rules_role_target` | `role: str`, `name: str`, `target: str` |
| `rules_more` | `count: i64`, `lang: Lang` |
| `ability_line` | `label: str`, `modes: str`, `have: str`, `lack: str`, `lang: Lang` |
| `refuse_bad_done` | `max: i64`, `chars: i64`, `lang: Lang` |
| `refuse_bad_returns` | `chars: i64`, `lang: Lang` |
| `refuse_role_off` | `role: str`, `lang: Lang` |
| `refuse_role_main` | `role: str`, `lang: Lang` |
| `refuse_no_target` | `reason: str`, `lang: Lang` |
| `refuse_followup_superseded` | `latest: str`, `lang: Lang` |
| `refuse_chain_limit` | `limit: i64`, `lang: Lang` |
| `followup_outcome` | `state: str`, `lang: Lang` |
| `followup_baseline` | `attempt: i64`, `applied: bool`, `lang: Lang` |
| `followup_chain_line` | `count: i64`, `limit: i64`, `prev_id: str`, `lang: Lang` |
| `followup_remaining` | `n: i64`, `lang: Lang` |

`contract_shell_line` and `rules_review_rounds_meaning` return `str`, as do
the lookups and markers; both back ends bind them as `&'static str`, with no
allocation. Other formatters return one owned string built with a pre-sized
buffer (`PruvText` on rs/llvm, GAPS K14G2-S1; the harness reads it with
`.as_str()`).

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
`src/shared/delegation-types.ts` at `dc75b4738`, at their original paths. It is
for the PC lane, which has no Lair checkout, and is deleted afterwards. The
perf run accepts the option but does not read the source.

Without `--lair-copy`, source comes from the Lair checkout at
`/Users/spica4345/Projects/lair` via `git show`. The judge can also run
directly with `node judge.mjs work/lair work/cases.json`. Results are UTF-8
hex with a hyphen for empty output. Both rs/rust and rs/llvm compare with the
spec. The mutant run rejects or detects changes to grouping, the shell mode,
the UTF-16 cut, the review boundary, two swapped `ToolItem` arms, the previous
English `codes` text, a swapped language test and the zero shell limit.

## Structure

| Part | Hand Rust and Pruv |
| --- | --- |
| Report constants | Three functions reused from reportframe |
| Types | `Lang` and eleven unit enums, one per table |
| Text tables | Eleven lookups, one `match` arm per item |
| Formatters | Twenty-six table formatters plus digit grouping |
| Helpers | UTF-16 prefix scan and digit append into the caller's buffer |
| Structure check | Function names and source order must match |
| Perf smoke | Per round, each lane runs 10,000 calls. `finish` uses a nonzero limit, `ability` uses 100-byte arguments, `group` uses one integer, and `lookup` reads one table item. Each lane runs in its own process; the runner reports median time, allocations, peak heap and max RSS. |

## Results

PC Linux (2026-12-10, compiler of main `3f4bc749`), with `--lair-copy`:

- Default seed: 9,227 cases; seed 7 with `--random 8000`: 14,227 cases. Each includes 5,310 fixed cases (every `str` parameter with each of U+0000-U+001F, `"`, `\`, U+2028, U+2029 and U+FEFF alone, appended to and prepended by plain text; the empty string; shell-limit and shell-mode edges; the 8-unit cut). rs/rust and rs/llvm both have 0 unexplained differences (47 and 82 KD-1 cases, judged against the spec).
- 8 mutants killed on rs/rust: seven rejected by the verifier (digit group width, shell mode, UTF-16 cut, review boundary, swapped `ToolItem` arms, swapped language test, zero shell limit); the previous English `codes` text by 1 differing case.
- Structure check: 43 functions in `root.pruv` and in the hand Rust, same names in the same order. The 4 pinned source ranges match.
- A lone surrogate cannot be a Rust `&str`; the host's UTF-8 conversion handles it before the port.

Smoke, PC Linux (two runs, Pruv time / hand Rust time; no gate, not counted numbers, REMEAS measures those):

| Cell | rs/rust | rs/llvm | Allocations per round (hand / Pruv) |
| --- | ---: | ---: | ---: |
| finish | 0.83x, 0.82x | 0.75x, 0.75x | 10,000 / 10,000 |
| ability | 0.97x, 0.96x | 0.89x, 0.86x | 10,000 / 10,000 |
| group | 0.81x, 0.80x | 0.73x, 0.75x | 10,000 / 10,000 |
| lookup | 1.00x, 1.00x | 1.22x, 1.22x | 0 / 0 |

Peak heap is equal in every cell (259 / 426 / 24 / 0 bytes) and max RSS is equal for both lanes. rs/llvm `lookup` over 1.0x is GAPS row LMAPYF-P1 (about 0.15 ns per call).
