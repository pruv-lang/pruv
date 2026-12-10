# LMAP-EF: branch create, the decision half (Lair @ dc75b4738)

The decisions of Lair's `createBranchRequest` (`src/backend/branch-create.ts`), the branch-copy helpers it calls
(`src/backend/branch-copy.ts`: `branchStartRefusal`, `branchCopyEnd`, `branchFill`, and the decision halves of
`copiedTurnOf` and `copiedCompactions`) and `webRefusalKind` / `createWebOf` (`src/backend/web-refusal.ts`). Hand Rust
came first (`hand/brcreate.rs`), then Pruv in the same structure (`root.pruv`, one module for both back ends). Node runs
the exact Lair lines as the judge. The store, git lookups, file copies, names, UUIDs and wire texts stay in the host,
which maps Lair's strings to enums; case-line codes exist only in `harness.rs`. Re-pinned from 654d6c67 and re-shaped
by LMAP-AAR (2026-12-10).

## Pieces (Lair commit dc75b4738)

| Lair source | lines | Port (hand and Pruv, same order) |
|---|---|---|
| `src/shared/contracts.ts` `ENGINE_IDS` / `ACP_ENGINE_IDS`, `BRANCH_MISSING_PREFIX` | 466-467, 673 | `enum Engine` (as bench/l3/threadslot); the prefix stays in the host |
| `src/logic/engines.ts` `isAcpEngine` | 7-9 | `is_acp_engine(Engine) -> bool`, as bench/l3/dqpreds |
| `src/logic/records.ts` `copiedTurn` | 4 | `copied_turn(has_copied_from, has_imported) -> bool` |
| `src/backend/requests/common.ts` `RUNNING` | 11-13 | `running(TurnStatus) -> bool` |
| `src/backend/file-targets.ts` `noWorkspaceError` | 11 | host (wire key) |
| `src/backend/web-refusal.ts` `WebRefusalKind`, `webRefusalKind`, `webRefusalError` | 8-18 | `web_refusal_kind(Engine, sites_cap, WebPolicy) -> Option<WebRefusal>`, `engine_for_web` (an unknown or empty engine is not ACP) |
| same, `createWebOf` | 20-27 | `create_web(Option<WebPolicy>, Option<EngineName>, sites_cap) -> CreateWeb` (`Absent` / `Keep` / `Refused(kind)`) |
| `src/backend/branch-copy.ts` `branchStartRefusal` | 11-91 | `branch_start_refusal(whole, TurnStatus, copied) -> Option<StartRefusal>` |
| same, `branchCopyEnd` | | `branch_copy_end(whole, at: usize) -> usize` |
| same, `branchFill` | | `branch_fill(..) -> Fill { source: FillSource, attachments }` |
| same, `copiedTurnOf` (decision half) | | `copied_status(TurnStatus, resolved) -> CopiedStatus`; `remap_cites` for evidence sources / cited / web refs, `planOf`, `reviseOf`, `plan.executionTurnId` |
| same, `copiedCompactions` (decision half) | | `compaction_keep(ids, ..) -> CompactionKeep` |
| `src/backend/branch-create.ts` `createBranchRequest` (`BranchCreateDeps` is the host) | 52-212 | `engine_or_codex`, `pick_engine`, `same_engine`, `branch_refusal(BranchAsk, CompareRun) -> Option<BranchRefusal>`, `keep_effort -> KeepEffort`, `attach_refused -> Vec<usize>`, `stop -> Option<Stop>`, `branch_input_gone`, `missing_kept`, `branch_title` (+ `suffix_byte`, `width`, `cut_end`), `draft_end -> Option<usize>`, `merge_session_ids` (+ `own`), `blank` |

`BranchRefusal` variants are in the TS order. An engine text is `Option<EngineName>` (`Known(Engine)` / `Unknown` /
`Empty`); two `Unknown` texts count as the same engine (Lair compares the strings: a host-side approximation, no case
differs). Lair 654d6c67 -> dc75b4738: `createWebOf` is new (the one output change), `copiedTurnOf` also drops
`autoCompactions` (a host-side field), and two lines of `createBranchRequest` changed a message and a dep name.

## Run

From this folder, with a release `pruvc-rs`:

    PRUVC_RS=<repo>/pruvc-rs/target/release/pruvc python3 run.py [--only cases|mutants|structure|perf] [--random N] [--seed S] [--rounds N] [--lair-copy DIR]

- The Lair repo is `$LAIR_REPO` (default `~/Projects/lair`). `--lair-copy DIR` reads the files from DIR instead
  (`work/gapfix14c7/prep_lair_copy.py bench/l3/brcreate` makes one for the PC).
- `cases`: writes the Lair copy (`work/lair/branch.ts` = the 9 blocks of `RANGES`, asserted by line number and sha256,
  after a preamble of stubs; `spec.ts` = the same with KD-1 / KD-2 edited in), judges every case with `node judge.mjs`,
  builds `harness.rs` against hand and Pruv on both back ends and compares.
- `mutants`: 18 mutants of root.pruv; a verifier rejection or a case difference kills one.
- `structure`: types (members) and fn order, and loop / if / match / push counts per fn, hand vs Pruv.
- `perf`: smoke only: median time, allocations, peak heap, max RSS.

## Cases

One line per case in `work/cases.txt`; the harness prints `<hand>\t<pruv>` in the judge's output format. Control
characters print as `<hex>`.

- P (start / end / fill / web / cweb): the small fns; `cweb` (`createWebOf`) prints `-` / `K` / `R:acp` / `R:engine`.
- C: `copiedTurnOf` on one turn with an ids map and an attachment-ids map. Output `s=<status>[,stamp] src= cited=
  [web=] plan= revise= exec=`.
- K: `copiedCompactions` over a list (covered = the values of ids). Output `after>covers|-` per kept item, or `_`.
- B: `createBranchRequest` with fake deps (store, git, copies, draft, worktree record). Output `R:<wire key>`
  (`:names` for branchAttachCopyFailed), `R:missing:<n>`, `CHECK`, or
  `OK t=<title hex> k=<keepEffort arg> e=<effort> a=<account> m=<missing kept> w=<sessionIds> d=<draft hex> f=<first attachments> n=<turns>`.
- Fixed cases (286): every text field with each of U+0000-U+001F, empty texts / lists / maps, one-element maps, no
  attachments, every wanted index before `held_back`, missing 0 / 20 / 21, one case per `BranchRefusal`, `cweb` with an
  unknown and an empty engine.

## Intent / bug / accident

| Row | Lair behaviour (lines at dc75b4738) | Port | Class |
|---|---|---|---|
| KD-1 | the blank checks on the repro text, the fill text and a summary (`branch-create.ts` 158, 193; `branch-copy.ts` 84) use JS trim, so Unicode spaces (NBSP, U+3000 ...) are blank | ASCII `blank()` (space, \t \n \v \f \r) | intent (spec): Unicode trim becomes ASCII trim |
| KD-2 | the title cut at 120 and the draft cut at 50000 (`branch-create.ts` 170, 194) count UTF-16 units and can keep half a surrogate pair | units counted from UTF-8 (a 4-byte char = 2), cut at a char boundary | intent (spec): a surrogate split is dropped |
| A-1 | `copiedCompactions` keeps the source covers id unchanged when the copy does not hold it | kept as Lair: `CompactionKeep::Keep` tells the host to keep the item as it is | accident, matched (no KD; the host decides the field) |

KD rows are counted where the port equals `spec.ts` but not `branch.ts`.

## Contracts

The `ensures` pin the boundaries, not only the shape: `branch_start_refusal`, `stop` and `keep_effort` per branch,
`branch_fill`'s source and attachments per input, `copied_status` per status, `web_refusal_kind` per cap / sites / off /
ACP, `create_web` absent without a policy, `branch_refusal` `Copied` / `Running` exact, `EngineUnknown` / `WebAcp` only
in a compare past the restore-op check, `CompareRunUnavailable` only for a repro outside the settings assistant with no
compare start, `NoWorkspace` only past the git checks; `attach_refused` indexes are refused copies at or after
`held_back`, and the result is empty without a repro; `branch_title` keeps the length for the settings assistant and adds
at most 10 bytes otherwise; `cut_end` returns a char boundary and the whole text when it fits; `draft_end` is None for an
empty text; `missing_kept` is `min(n, 20)`; `remap_cites` keeps the length; `compaction_keep` drops without an after id
or summary and keeps the covers id only when there is one. Set membership is not carried across a loop (LMAPDT-G2), so
`merge_session_ids` dedup is pinned by cases and the `merge_no_dedup` mutant.

## Cited gaps

LMAPDO-G1, LMAPDT-G2 (dedup by cases and mutants), LMAPDK-C1, LMAPEA-G1, LMAPDF-M1, the LMAP-DX notes, LMAPAR-G2.
LG16-L1 no longer applies here: `HashMap<String, String>` params and the `Vec<String>` results run on rs/llvm.

## Results (LMAP-AAR, 2026-12-10)

Start commit f07ff331 (local main). `structure`: 18 types and 29 fns in the same order, 0 differ. `cases`: 9799
generated + 286 fixed = 10085 cases (P 2274, C 1534, K 1537, B 4740), 0 unexplained differences on rs/rust and
rs/llvm; the Lair text differs from the spec in 233 cases and the ports equal the spec there (K 110, B 123). `mutants`:
18 of 18 killed (10 rejected by the verifier, 8 by cases).

Perf smoke (PC Linux WSL, main f07ff331 + this change, 9 alternating rounds; ratio = Pruv / hand):

| cell | rs/rust time | rs/llvm time | memory over 1.0x | GAPS |
|---|---|---|---|---|
| branch_refusal L | 0.914 | 1.590 | | LMAPAAR-P4 |
| create_web L | 0.915 | 1.625 | | LMAPAAR-P5 |
| branch_title M | 1.022 | 0.862 | rs/llvm max RSS 1.005x | LMAPAAR-P1, P9 |
| branch_title L | 0.898 | 1.307 | rs/llvm max RSS 1.005x | LMAPAAR-P6 |
| merge_session_ids L | 0.839 | 0.511 | rs/llvm peak heap 2.49x; rs/rust max RSS 1.003x | LMAPAAR-P3, P8 |
| remap_cites L | 1.048 | 1.059 | rs/llvm peak heap 7.33x, allocs 1.14x, max RSS 1.005x | LMAPAAR-P2, P7 |

## Perf history (PC Linux, REMEAS-5, K=5; the 654d6c67 shape, rs/llvm without the map cells)

Measured 2026-12-05/06, tree a7aae6ab, `bench/l3` perf mode of run.py, 15 rounds where the harness takes a round count; WSL 1-min load 1.4-1.7 at run start. Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These numbers replace the earlier ones above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | branch_refusal_code_L n=100000 | 0.720 (0.680-0.730) | at or under hand |
| rs/rust | branch_title_M n=1000 | 0.780 (0.760-0.780) | at or under hand |
| rs/rust | branch_title_L n=100000 | 0.970 (0.950-0.980) | at or under hand |
| rs/rust | merge_session_ids_L n=10000 | 1.000 (0.990-1.010) | noise band (under median) |
| rs/rust | remap_cites_L n=10000 | 1.040 (1.000-1.050) | noise band (over median) |
| rs/llvm | branch_refusal_code_L n=100000 | 0.830 (0.780-0.900) | at or under hand |
| rs/llvm | branch_title_M n=1000 | 0.800 (0.780-0.820) | at or under hand |
| rs/llvm | branch_title_L n=100000 | 0.970 (0.960-0.990) | at or under hand |
| rs/llvm | merge_session_ids_L n=10000 | 0.710 (0.680-0.730) | at or under hand |
