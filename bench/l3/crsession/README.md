# LMAP-FI: Lair `app-action-create-session.ts` (AI create-session extras) in Pruv

This is a port of the decision half of Lair `src/backend/app-action-create-session.ts` at commit **efbc399e** (the file
is the same at d4ba65e3). `run.py` takes the exact Lair lines (from `git show efbc399e:...` in
/Users/spica4345/Projects/lair, or from `--lair-copy <dir>`): app-action-create-session.ts 13-304, inputs/sessions.ts
21-26 (`SESSION_TITLE_MAX`, `sessionTitleProblem`) and inputs/common.ts 24-26 (`CONTROL_CHARS`) and 38-39 (`TEXT_MAX`).
It checks each range against a pinned sha256, puts them after a small host prelude in `work/lair/lair.ts`, and makes
`spec.ts` from lair.ts plus the port's rules (KD rows). `judge.mjs` runs every case on both copies in Node. Each case is
compared on four lanes: Node lair.ts, Node spec.ts, hand Rust (`hand/crsession.rs`), and Pruv (`root.pruv`) on rs/rust
and rs/llvm.

The prelude stands in for the imports: `wire` / `wireOf` / `wireLocal`, `limitBlocksPicked` (the case's limit answer),
`createSessionIssue` (the case's schema issue), `cleanWebPolicy` / `assertFolderChoice` (pass, wire error, or another
error), and `joinCardLines`. The harness runs the same host steps around the module's verdicts.

## Pieces

| Lair (TS) | Pruv `root.pruv` / hand `hand/crsession.rs` |
|---|---|
| `CREATE_SESSION` (13), `resolveThisParent` (34) | `is_create_session(name)`, `this_parent(is_str, value)`; the host writes the id |
| `fillCreateEngine` (46) | `pick_engine(engine, model, owners, parent, fallback)` over engine codes (-1 absent, -2 not a string, 0 '', 1..10 ENGINE_IDS, 11 other) -> owners index / USE_PARENT / USE_FALLBACK / KEEP / MISMATCH / UNKNOWN_MODEL |
| `fillCreateAccount` (82) | `account_plan(..)` -> `[STOP]` or `[GO, CAND_PARENT?, CAND_FALLBACK?]`; host asks `use` per candidate; `pick_account(uses, login_use)` -> index or -1 |
| `accountUse` (117) | `account_use(has_account, removed, found, found_engine, engine, blocked, login_required, limited)` -> OK / LIMITED / LOGGED_OUT / UNUSABLE |
| `createSessionLimitWarning` (133) | `warn_account(is_str, account)`, `limit_warning(use)`; text host |
| `EXTRA_KEYS` (15), `hasCreateExtras` (143), `stripCreateExtras` (148) | `is_extra_key(key)` (host keeps other keys in place), `has_extras(title, tag, text)` |
| `createSessionParams` (25), `TAG_MAX`, `CARD_TEXT_MAX`, `TEXT_MAX` | `title_max` 80, `tag_max` 200, `text_max` 50,000 (inputs/common.ts:39), `card_title_max` 120, `card_text_max` 300 (fns: `pub const` is not exported) |
| `createSessionPrecheck` (165), `same` (156) | `precheck(kinds + texts)` -> OK / NEED_TAGS / TITLE_BAD / TEXT_BAD / TAG_BAD; host reads tags only on NEED_TAGS; `pick_tag(tag, read_ok, ids, names, shown)` -> index / UNREADABLE / AMBIGUOUS / MISSING; `same` = JS trim spans + ASCII fold (KD-1) |
| `clip` (22), `createSessionCardLines` (197) | `clip(value, max)` in UTF-16 units from UTF-8 bytes (KD-2), `card_line(value, max)` (trim + clip, '' = undefined) |
| `createSessionShapeProblem` (223), `createSessionValueProblem` (238) | `join_path(keys)`, `clip`, `model_hint(path)`; `value_problem(web_given, web_kind, folder_kind)` -> NONE / WEB / FOLDER / RETHROW |
| `createSessionPlace` (258) | `place_work(created, chat_folder, made, fallback, isolation, no_folder, project_path)` -> NONE / PENDING / FOLDER |
| `createSessionFollow` (277) | `follow_steps(has_title, has_tag, has_text)`, `step_action(step)`, `follow_failure(unknown)`; host runs the steps |

Host, not ported: `tx` texts, `wire` objects, `limitBlocksPicked`, the deps objects, `createSessionIssue`,
`cleanWebPolicy`, `assertFolderChoice`, `readTags`, the step runner, `redact`, `joinCardLines`.

Copied unchanged (cited): `session_title_problem` with `space_at`, `space_before`, `has_control` from
`bench/l3/textguards/` (root.pruv lines 12-59, 507-576, 577-584; hand lines 18-54, 386-445, 447-450).

## Known differences (each row is pinned by spec.ts cases)

| # | Behaviour | Class | Port |
|---|---|---|---|
| KD-1 | `same` uses `trim().toLowerCase()` (every Unicode letter, `İ` -> 2 units) | accident (tag names are compared loosely; ASCII is the intent) | ASCII A-Z only; spec.ts lowers `[A-Z]` |
| KD-2 | `clip` cuts by UTF-16 units and can keep a lone high surrogate before `…` | accident (UTF-8 cannot hold it) | a cut inside a pair drops the pair; spec.ts strips a trailing high surrogate |

lair.ts and spec.ts differ on 203 of the 10,826 cases (P 19, C 41, Q 143).

## Contracts

Codes are pinned to their ranges (`pick_engine` USE_FALLBACK..len(owners) and an index only with a model and no
engine; `pick_account` -1..len(uses); `pick_tag` TAG_MISSING..len(ids); `account_use`, `precheck`, `value_problem`,
`place_work`, `follow_failure` to their code sets); limits exact; `clip` / `card_line` at most `len + 3` bytes;
`join_path` under MAX_TEXT; `account_plan` 1..3 entries; `follow_steps` at most 3. Results that a range contract cannot
pin are pinned by cases and mutants.

## Results

seed 1, `--random 3000`, 2026-12-05:
- structure: 36 fns in root.pruv and in the hand, same names in the same order.
- cases (Mac and PC Linux lane, same numbers): 10,826 (M 1, R 28, E 2,942, A 1,228, U 576, W 560, H 563, P 1,367,
  C 579, Q 1,254, L 288, F 1,440). 0 unexplained differences for hand and Pruv on rs/rust and rs/llvm.
- mutants (Mac and PC Linux lane) 32/32 killed: `text_max_off`, `tag_max_off` rejected by ensures; the other 30
  detected by cases (1 to 816 cases each).
- perf: smoke, loaded (Mac, 1-min load about 6-14, 5 rounds), Pruv / hand. rs/rust: pick_tag L (precheck + 100,000
  tags) 0.50x, pick_account M (1,000,000 calls, 8 accounts) 1.05x, card_line L (1 MiB) 1.00x. rs/llvm: 0.54x, 1.35x,
  1.00x. All under 1.5x: smoke only, owed to REMEAS-2.

## How to run

```
python3 bench/l3/crsession/run.py                    # structure + cases + mutants + perf smoke
python3 bench/l3/crsession/run.py --only cases       # Node judge vs hand vs Pruv on rs/rust and rs/llvm
python3 bench/l3/crsession/run.py --only mutants
python3 bench/l3/crsession/run.py --only perf        # smoke, loaded (cells fixed in harness.rs)
python3 bench/l3/crsession/run.py --lair-copy <dir>  # a directory holding the three src/backend files
python3 bench/l3/crsession/run.py --hand-only --only cases   # dev: judge the hand alone
bash work/gate/linuxrun.sh -C <worktree> -- 'python3 bench/l3/crsession/run.py --only cases --lair-copy <dir in tree>'
```
The PC lane has no Lair checkout: put an untracked copy of the three files inside the worktree and pass `--lair-copy`.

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
