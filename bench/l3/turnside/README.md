# Phone turn-side shapers (turnside)

Pinned Lair commit `dc75b4738`, file `src/remote/phone-shapes.ts` (the judge checks its sha256 and asserts every cut line; the brief's `rewindOf` line range 969-977 includes a blank line, the real end is 976; the header comment of `root.pruv` carries the same ranges as the table).

| Port | TypeScript lines |
| --- | --- |
| `settings_proposal_of(p)` | `settingsProposalItemOf` 564–579 and `settingsProposalOf` 581–585 |
| `draft_of(d)` | `draftOf` 596–598 (`temporary` is never copied) |
| `turn_context_of(s)` | `turnContextOf` 1022–1026 (the `open.state.session` walk is the host's) |
| `rewind_of(t)` | `rewindOf` 969–976 |
| `delegation_file_of(f)` | `delegationFileOf` 1015–1019 |
| private `scrub` and its helpers, `put`, the JSON writer | `put` 44–46, `PATH_START` / `scrub` 1185–1213; copied from `bench/l3/updview` |

`settings_proposal_of`, `draft_of` and `delegation_file_of` write the `JSON.stringify` text of the object the phone gets, keys in Lair's insertion order, in one pass into one reserved `String`. `turn_context_of` returns a typed record (`Option<TurnContext>`) that the host and `rewind_of` read. `rewind_of` returns a verdict enum (`Skip`, `Available`, `Unavailable`, `UnavailableWhy(Why)`); the host writes `{available, reason?}` and owns the two reason texts (the fixed moved text and `이 요청 앞의 파일 상태를 남기지 못해 되돌릴 수 없어. ${beforeMissing}`).

| Shape | Reason |
| --- | --- |
| `SettingValue` (`string | boolean`) as `SVal { Text(String), Flag(bool) }` in `Option<SVal>` fields | Rust shape (repro v4, both back ends). |
| `needs: Option<Needs>` (one-variant enum) | `'recovery-order'` is the only value (repro v4d). |
| `def: Option<Def { apply, page, row }>` per item | The settings catalog lookup is the host's; `None` is an unknown id (written as `apply: "open"` with no `open` member). |
| `RewindIn { .., checkpoint: Option<Slot>, ctx: Option<TurnContext> }` | Option records are nested fields, not top-level parameters (LMAPPLAN119-G1). The context is the result of `turn_context_of`, as the host chains them. |
| `kept_entries: usize` | `kept.entries` is read only for its length (0 when absent or not an array). |
| `revision: usize` | `u32` is not available (LMAPWB-G1). Judged inputs stay within 2^53-1. |
| Writes stop at 2^39 bytes | The guards prove the push bounds without per-element requires; the judged range never reaches them. Same in hand. |

## Known differences

- `turn_context_of`: `settings_assistant` is a plain `bool`. Lair's `approvalSession.settingsAssistant` can be `undefined`, `false` or `true`; the port keeps only `true` / not true. `{projectPath}` and `{projectPath, settingsAssistant:false}` give the same record (the host writes `"settingsAssistant":true` only when set). `runAs: null` is read as no run-as. The judge never feeds `false` or `null` for these.
- `rewind_of` called directly with `ctx.worktree_id = Some("")` is moved where Lair says available; `turn_context_of` never yields `Some("")` (it drops empty ids), so the chain cannot reach it.
- `draft_of` takes `text` as a `String` (a draft without `text` is not judged); a lone surrogate in `text` is already U+FFFD in the UTF-8 packet, and `detail` over 1,000,000 bytes is not judged (`scrub` requires it, as in `updview`); `revision` above 2^53-1 is not judged.
- `scrub` counts UTF-8 bytes where Lair counts UTF-16 units but never cuts mid-pair, so the judged cases show no `KD` rows.

```sh
cd bench/l3/turnside
python3 run.py --lair-copy /path/to/pinned/lair --rounds 5
```

Use `--only structure`, `--only cases`, `--only mutants`, or `--only perf`. Use `PRUVC_RS` or `CLANG` to select an installed compiler. Generated files go in `work/`. Smoke perf cells: `settings_proposal_of_S` (1 item, 1e6), `_M` (12 items, details of 200–400 units, 1e5), `rewind_of_S` (every branch in turn, 1e6), `turn_context_of_S` (1e6), `delegation_file_of_M` (2 KiB / 20 KiB texts with escapes, 1e4), `draft_of_S` (1e6).

The judge's Lair lane runs the exact Lair lines against a fixed fake settings catalog (`SETTINGS`, `isSettingId`); the packet carries the `def` the host would pass.

## Mutants

`run.py` carries text mutants of `root.pruv` (output names and keys of the settings proposal, target/apply/state edges, rewind verdict edges, scrub depth and pass limit, the escape table); each must be killed by a case or the compiler. Not mutated: every key of the plain records (`createdAt`, `items`, `before`, `path`, ...) and the `Mode::None` rewind arm, which the harness cannot send.
