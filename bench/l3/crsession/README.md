# LMAP-FI / LMAP-ZF: Lair `app-action-create-session.ts` (AI create-session extras) in Pruv

This is a port of the decision half of Lair `src/backend/app-action-create-session.ts` at commit **dc75b4738**.
`run.py` takes the exact Lair lines (from `git -C $LAIR_REPO show dc75b4738:...`, default `~/Projects/lair`, or from
`--lair-copy <dir>`): app-action-create-session.ts 13-309, inputs/sessions.ts 21-26 (`SESSION_TITLE_MAX`,
`sessionTitleProblem`) and inputs/common.ts 24-26 (`CONTROL_CHARS`) and 38-39 (`TEXT_MAX`). It checks each range against
a pinned sha256, puts them after a small host prelude in `work/lair/lair.ts`, and makes `spec.ts` from lair.ts plus the
port's rules (KD rows). `judge.mjs` runs every case on both copies in Node. Each case is compared on four lanes: Node
lair.ts, Node spec.ts, hand Rust (`hand/crsession.rs`), and Pruv (`root.pruv`) on rs/rust and rs/llvm.

The prelude stands in for the imports: `wire` / `wireOf` / `wireLocal`, `limitBlocksPicked` (the case's limit answer),
`isLimitedNow` (the case's `limited_now` answer), `createSessionIssue` (the case's schema issue), `cleanWebPolicy` /
`assertFolderChoice` (pass, wire error, or another error), and `joinCardLines`. The harness turns the case text into the
module's enums and records and runs the same host steps around the verdicts.

Changed at dc75b4738 (from efbc399e): `fillCreateAccount` deletes `accountAuto` first and sets it when no account was
given (also on the early return for a same-engine parent without an account); the account picked is the first 'ok' or
'limited' candidate, then (engine login unusable) the first 'logged-out' one; `accountUse` says 'limited' only when
`limitBlocksPicked` and `isLimitedNow`; `createSessionParams` has an `account` property.

## Pieces

Structure vs hand: 0 differences (39 fns, same names, same order; same enums and records).

| Lair (TS) | Pruv `root.pruv` / hand `hand/crsession.rs` |
|---|---|
| `CREATE_SESSION` (13), `resolveThisParent` (35) | `is_create_session(name)`, `this_parent(is_str, value)`; the host writes the id |
| `fillCreateEngine` (46) | `pick_engine(engine: EngineArg, model, owners: Vec<EngineId>, parent, fallback) -> EnginePick` (`Owner(index)` / `UseParent` / `UseFallback` / `Keep` / `Mismatch` / `UnknownModel`); `index_of`, `truthy_engine` |
| `fillCreateAccount` (83) | `account_plan(..) -> AccountPlan` (`Given` = accountAuto cleared; `ParentLogin`, `Try(Candidates)` = accountAuto set); host asks `use` per candidate; `pick_account(uses: Vec<AccountUse>, login_use) -> Option<usize>` |
| `accountUse` (121) | `account_use(f: ref AccountFacts) -> AccountUse` |
| `createSessionLimitWarning` (137) | `warn_account(is_str, account)`, `limit_warning(AccountUse)`; text host |
| `EXTRA_KEYS` (15), `hasCreateExtras` (147), `stripCreateExtras` (152) | `is_extra_key(key)` (host keeps other keys in place), `has_extras(title, tag, text)` |
| `createSessionParams` (26), `TAG_MAX`, `CARD_TEXT_MAX`, `TEXT_MAX` | `title_max` 80, `tag_max` 200, `text_max` 50,000 (inputs/common.ts:39), `card_title_max` 120, `card_text_max` 300, all `usize` (fns: `pub const` is not exported); the schema's key list is host |
| `createSessionPrecheck` (169), `same` (160) | `precheck(ArgKind + text, x3) -> Precheck`; host reads tags only on `NeedTags`; `pick_tag(tag, read_ok, ids, names, shown) -> TagPick`; `same` = JS trim spans + ASCII fold (KD-1) |
| `clip` (23), `createSessionCardLines` (201) | `clip(value, max: usize)` in UTF-16 units from UTF-8 bytes (KD-2), `card_line(value, max)` (trim + clip, '' = undefined) |
| `createSessionShapeProblem` (227), `createSessionValueProblem` (242) | `join_path(keys)`, `clip`, `model_hint(path)`; `value_problem(web: Option<Check>, folder: Check) -> Option<ValueProblem>` |
| `createSessionPlace` (262) | `place_work(f: ref PlaceFacts) -> Option<Place>` |
| `createSessionFollow` (281) | `follow_steps(..) -> Vec<Step>`, `step_action(Step)`, `follow_failure(unknown) -> FollowFailure`; host runs the steps |

Host, not ported: `tx` texts, `wire` objects, `limitBlocksPicked`, `isLimitedNow`, the deps objects,
`createSessionIssue`, `cleanWebPolicy`, `assertFolderChoice`, `readTags`, the step runner, `redact`, `joinCardLines`.

Copied unchanged (cited, XT 96cef898): `session_title_problem` with `space_at`, `space_before`, `has_control`,
`lower` from `bench/l3/textguards/` (root.pruv space_at 14-42, space_before 45-59, has_control 524-545,
session_title_problem 546-591; hand/textguards.rs space_at 19-40, space_before 43-54, has_control 405-422,
session_title_problem 424-459).

## Known differences (each row is pinned by spec.ts cases)

| # | Behaviour | Class | Port |
|---|---|---|---|
| KD-1 | `same` uses `trim().toLowerCase()` (every Unicode letter, `İ` -> 2 units) | accident (tag names are compared loosely; ASCII is the intent) | ASCII A-Z only; spec.ts lowers `[A-Z]` |
| KD-2 | `clip` cuts by UTF-16 units and can keep a lone high surrogate before `…` | accident (UTF-8 cannot hold it) | a cut inside a pair drops the pair; spec.ts strips a trailing high surrogate |

lair.ts and spec.ts differ on 203 of the 15,164 cases (P 19, C 41, Q 143).

## Contracts

`pick_account` and `index_of`: a `Some` index is inside the list; limits exact; `clip` / `card_line` at most
`len + 3` bytes; `join_path` under MAX_TEXT; `follow_steps` at most 3. `precheck` and `units` require each text to be at
most 2^34 bytes (the copied `session_title_problem` bound). The old range ensures on i64 codes are gone because the enum
types carry them; the ones that said more than a range (`pick_engine`: an owner index is inside `owners`, and only with a
model and no engine; `pick_tag`: an index is inside `ids`) cannot be written over an enum payload (no value `match` in
contracts) and are pinned by cases and mutants. `account_plan`'s "1..3 entries" has no meaning for the enum result.

## Results (dc75b4738)

seed 1, `--random 3000`, 2026-12-10:
- structure: 39 fns in root.pruv and in the hand, same names in the same order.
- cases: 15,164 (M 1, R 250, E 4,571, A 1,645, U 1,300, W 634, H 933, P 1,973, C 727, Q 1,402, L 288, F 1,440), of
  which 3,642 fixed (control characters, `"`, `\`, U+2028/9, U+FEFF around every text and table name; empty lists;
  the title limit). A lone surrogate stays host-side (the module takes a Rust `str`). 0 unexplained differences for hand
  and Pruv on rs/rust and rs/llvm.
- mutants: 35 of 35 killed (33 by cases, `text_max_off` and `tag_max_off` rejected by their ensures; Mac).
- perf smoke (PC Linux, tree 22516611 + this change, load 0.2, median of 7 alternating processes; Pruv / hand):

| cell | rs/rust time | rs/llvm time | memory (allocs, peak heap, max RSS) | GAPS rows |
|---|---|---|---|---|
| pick_tag | 0.470x | 0.454x | equal | none |
| pick_account | 1.287x | 18.060x | llvm: 1,000,000 allocs per 1M calls vs 0, peak 64 B vs 0; else equal | LMAPZF-P1, P3 |
| card_line | 1.010x | 0.983x | equal | LMAPZF-P2 |
| account_use | 0.930x | 2.485x | equal | LMAPZF-P4 |

  rs/llvm over 1.5x, causes read from the generated bindings: `pick_account` collects a new Vec for the
  `&Vec<AccountUse>` parameter on every call; `account_use` rebuilds `view_AccountFacts` on every call.
The efbc399e results (2026-12-05: 10,826 cases, 32/32 mutants) and the perf tables below are history for the old
shape.

## How to run

```
python3 bench/l3/crsession/run.py                    # structure + cases + mutants + perf smoke
python3 bench/l3/crsession/run.py --only cases       # Node judge vs hand vs Pruv on rs/rust and rs/llvm
python3 bench/l3/crsession/run.py --only mutants
python3 bench/l3/crsession/run.py --only perf        # smoke, loaded (cells fixed in harness.rs)
python3 bench/l3/crsession/run.py --lair-copy <dir>  # a directory holding DIR/src/backend/... (the three files)
python3 bench/l3/crsession/run.py --hand-only --only cases   # dev: judge the hand alone
bash work/gate/linuxrun.sh -C <worktree> -- 'python3 bench/l3/crsession/run.py --only cases --lair-copy <dir in tree>'
```
The PC lane has no usable Lair checkout: `python3 work/gapfix14c7/prep_lair_copy.py bench/l3/crsession` and pass
`--lair-copy` (never commit the copy).

## Perf history (efbc399e, old i64 shape)

## Perf (PC Linux, REMEAS-3, K=4) — superseded by REMEAS-4 below

Measured 2026-12-05 on tree b8655471, `run.py --only perf` with 15 rounds per run; WSL 1-min load 1.2-1.2 at run start. Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These counted numbers replace the earlier Mac and smoke numbers above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | pick_tag 100000 | 0.409 (0.401-0.416) | at or under hand |
| rs/rust | pick_account 1000000 | 0.887 (0.873-0.905) | at or under hand |
| rs/rust | card_line 1048576 | 0.974 (0.955-0.990) | at or under hand |
| rs/llvm | pick_tag 100000 | 0.456 (0.447-0.462) | at or under hand |
| rs/llvm | pick_account 1000000 | 0.924 (0.908-0.944) | at or under hand |
| rs/llvm | card_line 1048576 | 0.895 (0.880-0.901) | at or under hand |

## Perf (PC Linux, REMEAS-4, K=5) — superseded by REMEAS-8 below

Measured 2026-12-05, 4 runs from REMEAS-3 (tree b8655471) and 1 run on tree 24f89df0, `run.py --only perf --rounds 15`; WSL 1-min load 1.2-16.3 at run start (loaded: 1 of 5 runs started above 8). Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These numbers replace the earlier ones above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | pick_tag 100000 | 0.409 (0.329-0.416) | at or under hand |
| rs/rust | pick_account 1000000 | 0.888 (0.873-1.001) | noise band (under median) |
| rs/rust | card_line 1048576 | 0.986 (0.955-0.991) | at or under hand |
| rs/llvm | pick_tag 100000 | 0.459 (0.447-0.561) | at or under hand |
| rs/llvm | pick_account 1000000 | 0.930 (0.908-0.953) | at or under hand |
| rs/llvm | card_line 1048576 | 0.897 (0.880-0.906) | at or under hand |

## Perf (PC Linux, REMEAS-8, K=5)

Measured 2026-12-06 on main 6e47e545, perf mode of run.py with 15 rounds; WSL 1-min load 1.6-1.9 at run start. Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These numbers replace the earlier smoke figures above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | pick_tag 100000 | 0.428 (0.396-0.450) | at or under hand |
| rs/rust | pick_account 1000000 | 0.872 (0.864-0.901) | at or under hand |
| rs/rust | card_line 1048576 | 0.970 (0.948-1.010) | noise band (under median) |
| rs/llvm | pick_tag 100000 | 0.470 (0.456-0.470) | at or under hand |
| rs/llvm | pick_account 1000000 | 0.916 (0.907-0.922) | at or under hand |
| rs/llvm | card_line 1048576 | 0.908 (0.889-0.954) | at or under hand |
