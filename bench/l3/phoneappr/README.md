# Phone approval (phoneappr)

Pinned Lair commit `dc75b4738`. The judge checks the sha256 of every file it reads and asserts the cut lines, then runs the whole of `approvalOf` as Lair and compares `JSON.stringify` of its result.

| Port | Source |
| --- | --- |
| `approval_of(item, lang, structured, more) -> String` | `src/remote/phone-shapes.ts` 759–768 (`approvalOf`) and 834–955 (`approvalBaseOf`) |
| structured / mcp-tool / folded / generic branches | `structured_base`, `mcp_base`, `folded_base`, `generic_base` |

## Copied code

Whole functions (reachability closure) copied from earlier ports, each already judged there:

| From | Root functions |
| --- | --- |
| `bench/l3/phonefold` | `fold_of` (text helpers, plan / chain / single folds) |
| `bench/l3/actview` | `app_action_of`, `answered_by_of`, `present`, `put_i18n`, `put_flag`, `put_raw` |
| `bench/l3/browserappr` | `browser_summary_of`, `browser_approval_parts`, `put_scrubbed` |

JSON writer: where names collide, one definition is kept. `lit` / `uint_val` / `view` are the `phonefold` ones (stronger contracts: 2^39 cap), `text_val` / `push_escaped` are the writer that `actview` carries (originally from `updview`).

## Host side (not ported, both lanes alike)

- `isWireText`'s typeof reads: the host passes `reason_i18n: Option<WireText>`.
- `elicitation` and `content` arrive as their `JSON.stringify` text; `elicitation.message` also arrives as its own text.
- `answers` arrive as pairs already in `Object.keys` order.
- The browser fields are given twice: in `Item` and in `Item.browser: BApproval` (the `browserappr` record: kind, status, origin, url, tab_id, handoff_agent, scope, reason, action). The host fills both from the same approval.
- `wireLocal` (localized step problem / result): the host writes the localized text before the call.
- Defaults of `language`, `structured` and `more` are the host's.

## Behaviour notes

- Branch order: structured `app-action` with a card, then `mcp-tool`, then `app-action` folded (a missing card folds like an empty one), then every other kind.
- The generic and mcp summaries are Korean in both languages; only the structured `app-action` summary follows `lang`.
- `more.browser` replaces `summary` in place and appends the other browser members at the end.

## Shapes

| Shape | Reason |
| --- | --- |
| `questions` + `has_questions`, `answers` + `has_answers` | `Option<Vec<_>>` in an entry record is refused (GAPFIX11-D1). A present empty list still writes `"questions":[]`. Hand Rust mirrors the flags. |
| `Targets { items: Vec<Line> }`, `Chain.path: Vec<Line>`, `Files { items }` | same gap. |

## Out of the judged range (hand and Pruv agree; Lair differs)

- A summary source text over 100000 bytes reads as `""` (`lim`); a scrubbed handoff reason over 500000 bytes gives an empty summary line.
- The limits of the copied functions apply (see their READMEs).
- `KD-TN1`: a cut inside a surrogate pair gives U+FFFD in Pruv and a lone surrogate in Lair; the judge's spec lane is the well-formed text.

## Run

```sh
cd bench/l3/phoneappr
python3 run.py --rounds 9
```

Without `--lair-copy` the judge reads the pinned files with `git show dc75b4738:<path>` from `~/Projects/lair` (set `LAIR_REPO` to move it). Use `--only structure|cases|mutants|perf`, `PRUVC_RS` or `CLANG` to select a compiler. Smoke cells: `approval_of_S` (command, 1e6), `_M` (structured app-action, 5-step plan, 1e5), `_M2` (folded single action, 6 detail lines, 1e5), `_L` (4 questions × 4 options, 4 answers, 1e5), `_B` (browser-action with `more.browser`, 1e5).

`run.py` holds 57 source mutants of the new code (copied functions are mutated in their own folders); each must be rejected by the verifier or change a judged case.
