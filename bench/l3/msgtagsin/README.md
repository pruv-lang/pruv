# msgtagsin

This bench ports the input checks in Lair `dc75b4738` `src/backend/inputs/{multi-send,conversation-tags,reply-summary,browser-origins}.ts` to hand Rust and Pruv. Both use the same types and functions. The UUID and UTF-16 length checks use the same algorithm as [viewinput](../viewinput). Rust byte values and indexes use `u8` and `usize`.

- Batch limits are 16 attachments and 16 targets. `src/shared/session-run.ts:7,11`
- A path is at most 4096 UTF-16 units. `src/backend/inputs/common.ts:42`
- A tag name is 1–24 UTF-16 units after cleaning. A control character in the original is rejected. `src/shared/conversation-color.ts:25`, `src/backend/inputs/common.ts:26`
- An origin is at most 300 UTF-16 units. The three `allow-blocked` IDs are strings of 1–200 UTF-16 units. The other ID fields take the common UUID. `src/backend/inputs/browser-origins.ts:10,16-17`, `src/backend/requests/common.ts:71`
- A model is 1–128 ASCII bytes. The budget and risk tables follow `src/shared/schedule-lists.ts:28,35`; the engine table follows `src/shared/contracts.ts:466`.
- At this pin `browser-origins` reads `allow-blocked`, `list`, `remove` and `remove-grant`. `risk-modes`, `set-risk-mode` and `set-all` are no longer read (`Unsupported`).

## Readers

One function per request, each returning `Result<(), XFail>` with the first failing check in the TypeScript order. Inside a list the original order applies, and duplicates are checked after every target's fields.

| Reader | Failures, in check order |
|---|---|
| `multi_stage_add` | `MultiFail::Object`, `StageId`, `Paths(PathsFail::{Array, Count, Item})` |
| `multi_stage_remove` / `multi_stage_clear` | `Object`, `StageId`, (`AttachmentId`) |
| `multi_send` | `Object`, `StageId`, `Text`, `Targets(TargetsFail::{Array, Count, Object, SessionId, RequestId, BudgetSize, Terminal, DuplicateSession, DuplicateRequest})` |
| `create_tag` | `TagFail::Object`, `NameType`, `Color`, `SessionId`, `NameContent` |
| `update_tag` | `Object`, `TagId`, `NameType`, `Color`, `NothingToChange`, `NameContent` |
| `delete_tag` / `set_session_tag` | `Object`, (`SessionId`), `TagId` |
| `reply_summary_list` / `_get` / `_delete` | `SummaryFail::Object`, `SessionId`, `TurnId`, `Id` |
| `reply_summary_run` | `Object`, `SessionId`, `TurnId`, `Scope`, `TextType`, `Refresh`, `SelectionText` / `ReplyText` |
| `reply_summary_settings_set` | `Object`, `Models(ModelsFail::{Object, Engine, Model})` |
| `browser_origins` | `BrowserFail::Object`, `Unsupported`, `Folder`, `Origin`, `Scope`, `SessionId`, `TurnId`, `AttemptId`, `Risk` |

`reply-summary-settings` reads nothing (Lair answers it for any request), so it has no function; the harness answers it.

## Host boundary

The host reads the original fields and types:

- a required string field is `Option<String>` (`None` for anything that is not a string);
- a field where absent, null and a wrong type differ is `TextField { Absent, Text, Null, Other }`; booleans are `FlagField`;
- a colour is `ColorField`: the host runs Lair's `normalizeConversationColor` and passes `Normalized` when it succeeds;
- a path is `PathItem { value, absolute }` (the host answers `isAbsolute`);
- a target's budget is `SizeField`: the host maps the numbers 1 / 2 / 4 / 8 and the text `unlimited` to `BudgetSize`, anything else present to `Other`;
- the action, risk and allow scope come from `action_of`, `risk_of`, `allow_scope_of`.

`tag_name_clean` returns `TagName::Clean(start, end)`, the UTF-8 byte range of the cleaned name. The number codes the judge compares exist only in `harness.rs`.

## Run

```sh
python3 bench/l3/msgtagsin/run.py --only structure
python3 bench/l3/msgtagsin/run.py --only cases
python3 bench/l3/msgtagsin/run.py --only mutants
python3 bench/l3/msgtagsin/run.py --only perf
```

Node 22.13 or newer, Rust, the `pruvc-rs` compiler and the LLVM build tools are required. The default run executes every lane. The Lair checkout is read from `LAIR_REPO` (default `~/Projects/lair`) with `git show`. On a machine without it, `--prepare-lair-copy bench/l3/msgtagsin/.lair-copy` makes a copy for `--lair-copy`. `run.py` cuts 20 line ranges (173 lines) out of the pinned files and checks each by line number and sha256; `judge.mjs` evaluates those lines with a Valibot stand-in. No Lair source text is committed here.

## Results

2026-12-11, Pruv main `ef91abb7`.

- Cases (Mac): 2 689, of which 1 399 fixed; hand, rs/rust and rs/llvm with 0 unexplained differences. Before the re-pin: 1 290 cases, 0 differences.
- Output change: in the old 1 290-case set, 222 requests with an object used `risk-modes`, `set-risk-mode` or `set-all` (76 accepted, 146 rejected); all are now unsupported. The new set has 261 such cases.
- Mutants: 13/13 killed (4 by the verifier, 9 by cases). Before: 9/9. `permit budget 16` became `permit other budget` because the host now maps the numbers.
- Structure: 0 differences over 21 types and 50 functions.
- Smoke (PC Linux, main `ef91abb7` + this port, 9 alternating rounds, median Pruv / hand time; every cell makes 0 allocations on both sides):

| Cell | rs/rust | rs/llvm |
|---|---|---|
| `origin_ok` L | 0.62x | 1.04x |
| `targets_check` M (8) | 1.09x | 1.13x |
| `targets_check` L (16) | 1.07x | 1.15x |
| `models_check` M (8) | 0.78x | 1.38x |
| `tag_name_clean` M | 0.65x | 0.69x |
| `multi_stage_clear` tiny | 0.84x | 0.91x |

Cells over 1.0x are GAPS rows LMAPABH-P1..P6. Single rounds reached 1.59x (`models_check` rs/llvm); the cause was not profiled.
