# LMAP-EF: branch create, the decision half (Lair @ 654d6c67)

The decisions of Lair's `createBranchRequest` (`src/backend/branch-create.ts`), the branch-copy helpers it calls
(`src/backend/branch-copy.ts`: `branchStartRefusal`, `branchCopyEnd`, `branchFill`, and the decision halves of
`copiedTurnOf` and `copiedCompactions`) and `webRefusalKind` (`src/backend/web-refusal.ts`). Hand Rust came first
(`hand/brcreate.rs`), then Pruv in the same structure (`root.pruv`, plus `maps/root.pruv` for the String-map pieces).
Node runs the exact Lair lines as the judge. The store, git lookups, file copies, names, UUIDs and wire texts stay in
the host; the host passes them in as bools, counts and codes, and the port returns codes.

## Pieces (Lair commit 654d6c67)

| Lair source | lines | Port (hand and Pruv, same order) |
|---|---|---|
| `src/logic/engines.ts` `isAcpEngine` (+ `contracts.ts` 472-473 `ENGINE_IDS` / `ACP_ENGINE_IDS`) | 7-9 | `is_acp_engine(engine) -> bool`, the i64-code version engblock had at its 74dc1179 pin (engblock now takes threadslot's `Engine` enum, LMAP-AAO) |
| `src/logic/records.ts` `copiedTurn` | 4 | `copied_turn(has_copied_from, has_imported) -> bool`, copied unchanged from bench/l3/threadslot |
| `src/backend/requests/common.ts` `RUNNING` | 13 | `running(status) -> bool` (the Set as a status-code fn) |
| `src/backend/branch-copy.ts` `branchStartRefusal` | 11-89 | `branch_start_refusal(whole, status, copied) -> i64` 0 / 1 copied / 2 running |
| same, `branchCopyEnd` | | `branch_copy_end(whole, at) -> i64` |
| same, `branchFill` | | `branch_fill_code(...) -> i64` = text source (0 none, 1 input, 2 at-prompt) + 4 × attachments |
| same, `copiedTurnOf` (decision half) | | `copied_status(status, resolved) -> i64` (7 = unknown + stamp now); `remap_cites` (maps) for evidence sources / cited / web refs, `planOf`, `reviseOf`, `plan.executionTurnId` |
| same, `copiedCompactions` (decision half) | | `compaction_keep_code(ids, ...) -> i64` 0 drop / 1 keep / 2 keep with remapped `coversTurnId` (maps) |
| `src/backend/web-refusal.ts` `webRefusalKind` | 8-18 | `web_refusal_kind(engine, sites_cap, sites, off) -> i64` 0 / 1 acp / 2 engine |
| `src/backend/branch-create.ts` `createBranchRequest` | 52-212 | `engine_or_codex`, `pick_engine`, `same_engine`, `branch_refusal_code` (the refusal chain, codes 1-12), `keep_effort_code`, `attach_refused`, `stop_code`, `branch_input_gone`, `missing_kept`, `branch_title` (+ `suffix_byte`, `width`, `cut_end`), `draft_end`, `merge_session_ids` (+ `own`), `blank` |

`branch_refusal_code` codes in TS order: 1 branchFromCopied, 2 branchTurnRunning, 3 branchRestoreOpMissing (the host
reads the op and passes `op_bad`), 4 engineUnknown, 5 asked mode refused, 6 webSitesUnsupported.acp,
7 webSitesUnsupported, 8 repro mode refused, 9 compareRunUnavailable, 10 compareRunNotGit, 11 compareRunCommitGone,
12 no workspace chosen. Engines are codes: -1 none (codex default), 0..9 the `ENGINE_IDS` position, 10 an unknown
string, 11 the empty string. Status: running 0, waiting-approval 1, stopping 2, completed 3, failed 4, interrupted 5,
unknown 6. Constants are fns.

Module split: `root.pruv` has no String maps and runs on rs/rust and rs/llvm. `maps/root.pruv` (`remap_cites`,
`compaction_keep_code` and a private `blank`) takes `HashMap<String, String>`, which rs/llvm refuses (LG16-L1), so it
is built on rs/rust only; on rs/llvm the harness is built with `--cfg noans` and the C / K cases are skipped (counted
as "map cases not run").

## Run

From this folder, with a release `pruvc-rs`:

    PRUVC_RS=<repo>/pruvc-rs/target/release/pruvc python3 run.py [--only cases|mutants|structure|perf] [--random N] [--seed S] [--lair-copy DIR]

- `cases`: writes the Lair copy (`work/lair/branch.ts` = the 9 asserted blocks, sha256-pinned in `lines.sha256`, after
  a preamble of stubs; `spec.ts` = the same with KD-1 / KD-2 edited in), judges every case with `node judge.mjs`, builds
  `harness.rs` against hand and Pruv on both back ends and compares. `--lair-copy DIR` reads the Lair files from DIR
  instead of /Users/spica4345/Projects/lair (the lines must still hash to `lines.sha256`).
- `mutants`: 16 mutants of root.pruv / maps/root.pruv; a verifier rejection or a case difference kills one.
- `structure`: fn order and while / if / push counts per fn, hand vs Pruv.
- `perf`: smoke only, on a loaded host.

## Cases

One line per case in `work/cases.txt`; the harness prints `<hand>\t<pruv>` in the judge's output format.

- P (start / end / fill / web): the small fns, exhaustive.
- C: `copiedTurnOf` on one turn with an ids map and an attachment-ids map. Output `s=<status>[,stamp] src= cited=
  [web=] plan= revise= exec=`.
- K: `copiedCompactions` over a list (covered = the values of ids). Output `after>covers|-` per kept item, or `_`.
- B: `createBranchRequest` with fake deps (store, git, copies, draft, worktree record). Output `R:<wire key>`
  (`:names` for branchAttachCopyFailed), `R:missing:<n>`, `CHECK`, or
  `OK t=<title hex> k=<keepEffort arg> e=<effort> a=<account> m=<missing kept> w=<sessionIds> d=<draft hex> f=<first attachments> n=<turns>`.
  Boundary rows add random rows: titles at 120 UTF-16 units with 4-byte chars, drafts at 50 000, Unicode whitespace,
  missing at 20 / 21, every refusal step.

## Intent / bug / accident

| Row | Lair behaviour | Port | Class |
|---|---|---|---|
| KD-1 | `repro.text.trim()`, `fillText.trim()`, `summary?.trim()` treat Unicode spaces (NBSP, U+3000 ...) as blank | ASCII `blank()` (space, \t \n \v \f \r) | intent (spec): Unicode trim becomes ASCII trim |
| KD-2 | `` `${base} · 갈래`.slice(0, 120) `` and `fillText.slice(0, 50_000)` cut UTF-16 units and can keep half a surrogate pair | units counted from UTF-8 (a 4-byte char = 2), cut at a char boundary | intent (spec): a surrogate split is dropped |
| A-1 | `copiedCompactions` spreads the source item; when `coversTurnId` is not in the copy the source id is kept unchanged (the override only applies when covered) | kept as Lair: code 1 tells the host to keep the item as it is | accident, matched (no KD; the host spread decides the field) |

KD rows are counted where the port equals `spec.ts` but not `branch.ts`.

## Contracts

The `ensures` pin the boundaries, not only the shape: `branch_start_refusal` and `stop_code` exactly per branch,
`branch_fill_code`'s text source and attachment bit per input, `web_refusal_kind` per cap / sites / off / ACP,
`branch_refusal_code` 1 and 2 exactly, 3+ only for compare and only past the start checks, 9 only for an execute
repro outside the settings assistant with no compare start, 12 only past the git checks; `attach_refused` indexes
are refused copies at or after `held_back`, and the result is empty without a repro; `branch_title` keeps the length
for the settings assistant and adds at most 10 bytes otherwise; `cut_end` returns a char boundary and the whole text
when it fits; `draft_end` is -1 for an empty text and the whole length up to 25 000 bytes; `missing_kept` is
`min(n, 20)`; `remap_cites` keeps the length; `compaction_keep_code` drops without an after id or summary and
returns 2 only with a covers id. Set membership is not carried across a loop (LMAPDT-G2), so `merge_session_ids`
dedup is pinned by cases and the `merge_no_dedup` mutant.

## Cited gaps

LMAPDO-G1, LMAPDT-G2 (dedup by cases and mutants), LMAPDK-C1, LMAPEA-G1, LMAPDF-M1, the LMAP-DX notes, LMAPAR-G2,
LG16-L1 (String map values on rs/llvm: the maps cells are off the rs/llvm gate).

## Perf (PC Linux, REMEAS-5, K=5)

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
