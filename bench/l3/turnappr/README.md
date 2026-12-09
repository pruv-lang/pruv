# turnOf approval part (turnappr)

Pinned Lair commit `dc75b4738`. The judge checks the sha256 of every file it reads, asserts the cut lines, runs `turnOf` lines 1050-1068 of `src/remote/phone-shapes.ts` as Lair on an empty object and compares `JSON.stringify` of the result.

| Port | Source |
| --- | --- |
| `turn_approvals_of(items, exec_approval, ctx, structured, browser, waits) -> String` | `src/remote/phone-shapes.ts` `turnOf` 1050-1068 |
| `is_manual`, `push_approvals`, `can_raise_of` | 1051-1060 |
| `push_waits` | 1061 |
| `push_autos`, `auto_base_of` | 1063-1068; `approvalBaseOf(item, language, false)` 834-955, only the six fields `autoApprovalOf` reads |

## Copied code

| From | Lines | What |
| --- | --- | --- |
| `bench/l3/phoneappr/root.pruv` (LMAP-XA) | 1-2802 | `approval_of` (now private) and everything it reaches |
| `bench/l3/browserappr/root.pruv` | 36-39, 1042-1119 | `WKind`, `WState`, `Auto`, `Wait`, `browser_waits_of` and its writers (phoneappr's JSON writer helpers are kept) |
| `bench/l3/raiseverdict/root.pruv` | 25-37 | `raise_to_full_allowed` |
| `bench/l3/phonemore/root.pruv` | 35, 225-243 | `Base`, `auto_approval_of` |

Hand Rust (`hand/turnappr.rs`) copies the same functions from the hand files of those folders.

## Host side (not ported, both lanes alike)

- `unlistedAutoApprovals(turn)` (`src/logic/approval-rows.ts`): the host passes `rowless: bool` per record.
- Building `TurnContext` and loading the `Turn`; the host passes the truthiness of `settingsAssistant` / `runAs`.
- A missing context is `Ctx { lang: None, session: None }` (the TS reads only `context?.language` and `context?.approvalSession`).
- Everything the phoneappr README lists (`isWireText` typeof reads, `elicitation` / `content` JSON texts, `wireLocal`).

## Shapes

| Shape | Reason |
| --- | --- |
| `Vec<AItem { item, auto, rowless }>` | `Item` has no `auto` flag. Accepted on both back ends (work/lmapplan127/repro g3). |
| `ctx: Ctx` instead of `Option<Ctx>` | a top-level `Option<record>` entry param is refused (LMAPPLAN119-G1); the two forms mean the same here. |
| `raise_to_full_allowed(kind: str, .., execution_approval: str)` | the copied callee is string-shaped; called with the static names of `Kind` and `Mode`. |
| phoneappr / browserappr shape rows | copied, not new. |

## Out of the judged range

As in the READMEs of the copied folders (`lim` caps, `KD-TN1`: a cut inside a surrogate pair gives U+FFFD).

## Run

```sh
cd bench/l3/turnappr
python3 run.py --rounds 9
```

`--lair-copy DIR` reads the pinned files from a directory; without it `git show dc75b4738:<path>` from `~/Projects/lair` (`LAIR_REPO` moves it). `--only structure|cases|mutants|perf`; `PRUVC_RS` / `CLANG` select a compiler. Smoke cells: `turn_approvals_S` (1 pending command), `turn_approvals_M` (5 manual, 5 auto, 3 waits), `turn_approvals_L` (50 manual, 50 auto, 20 waits).

`run.py` holds 44 source mutants of the new code; each must be rejected by the compiler or change a judged case.
