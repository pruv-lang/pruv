# LMAP-DO — session folder order (Lair `session-folder-order.ts`)

Lair commit `2b94c19e`.

| Piece | Lair file:line | Here |
|---|---|---|
| `SessionFolderOrderDeps` | `src/backend/session-folder-order.ts:5` | per-field folder lists (Map iteration order); the host keeps the Map, `saveFolder`, `changed` |
| `sortedFolders` | `src/backend/session-folder-order.ts:12` | `pub fn sorted_folders(...) -> Vec<i64>` + `fn sorts_after`, `fn stable_order`, `fn cmp_text` |
| `reorderSessionFolders` (check + plan half) | `src/backend/session-folder-order.ts:23` | `fn check`, `fn plan` and the entries `reorder_check`, `reorder_bad_index`, `reorder_plan`, `reorder_changed` |

Not ported: `deps.saveFolder`, `deps.folders.set`, `deps.changed()`, the `try/finally`, the `WireError` texts and the
`{ ...folder, order }` record copies. The port returns the new order as folder indices and the list of folders the save
loop would write; the host writes them.

Files: `hand/folderorder.rs` (hand Rust, written first), `root.pruv` (the port, same structure), `harness.rs` (cases +
perf), `judge.mjs` (Node judge on the exact Lair lines), `run.py` (runner), `pruv.json`.

## Entries

Folders are per-field lists, one element per folder in `deps.folders` iteration order:

- `has_order: [i64]` — 1 when `order` is present; `order: [i64]` — its value (ignored when `has_order` is 0).
- `created_at`, `ids: Vec<String>` — `createdAt`, `id`.
- `folder_ids: Vec<String>` — the `folderIds` argument.

| Entry | Returns |
|---|---|
| `sorted_folders(has_order, order, created_at, ids)` | folder indices in `sortedFolders` order |
| `reorder_check(ids, folder_ids)` | 0 ok, 1 not found (`대화 폴더를 찾을 수 없어.`), 2 duplicate (`겹친 대화 폴더 번호가 있어.`) |
| `reorder_bad_index(ids, folder_ids)` | the first position of `folder_ids` that throws, -1 if none |
| `reorder_plan(..., folder_ids)` | folder indices in the new order (position = the new `order`), empty when the check fails |
| `reorder_changed(..., folder_ids)` | the folders `saveFolder` is called with, in call order, empty when the check fails |

The id → index table is a local `HashMap<String, i64>` (LG-MAP-L); `seen` is a `[bool]` per folder index. The
`requires` pin equal list lengths; the `ensures` pin codes to {0, 1, 2}, `at` in range exactly when the code is not 0,
result indices in range, at most `n + len(folder_ids)` results, empty results on a failed check, and an empty
`folder_ids` giving code 0 and every folder in the plan.

## Intent / bug / accident

| Row | TS | Port | Kind |
|---|---|---|---|
| KD-1 | `createdAt` / `id` ties broken by `localeCompare` (ICU collation) | UTF-8 byte compare (`cmp_text` calls `str_cmp`, LMAPDR-G1); spec judge `spec_order.ts` replaces both `localeCompare` calls with `Buffer.compare` | accident (ids are uuids, `createdAt` ISO times: byte order = collation order for real data) |
| KD-2 | `order` is a JS number: fractional, NaN, above 2^53 or `null` orders compare as numbers | i64 order | unreachable from Lair (it writes 0..n-1); not in the cases |

Every case where `order.ts` and the spec differ must meet KD-1 (run.py asserts it); the port is compared against the spec.

## How to run

```
python3 bench/l3/folderorder/run.py                    # cases, mutants, perf (needs /Users/spica4345/Projects/lair at 2b94c19e)
python3 bench/l3/folderorder/run.py --only cases       # or mutants / perf
python3 bench/l3/folderorder/run.py --random 3000      # random cases on top of the edge set (default)
python3 bench/l3/folderorder/run.py --lair-copy DIR    # DIR/src/backend/session-folder-order.ts as it is at 2b94c19e
```

On the PC Linux lane: `bash work/gate/linuxrun.sh -C <worktree> -- 'python3 bench/l3/folderorder/run.py --only cases
--lair-copy <copy>'` (exit 90–93 = no lane, run on the Mac). The compiler is `PRUVC_RS` or the worktree
`pruvc-rs/target/release/pruvc`. `run.py` asserts each TS block (the exact source lines) occurs exactly once in the
Lair file, writes them after a small preamble (the `SessionFolder` type, `wire`, `WireError` standing in for the two
imports) to `work/lair/order.ts` and the KD-edited `spec_order.ts`, builds both back ends, and compares every case line
(`sorted|code|at|plan|changed`) against the judge. The judge also checks that `changed()` runs once on success and never
on a throw, and that the Map keeps its keys.

Results (Mac): 3017 cases (codes 0/1/2: 1862/651/504), 0 unexplained differences on rs/rust and rs/llvm, 164 KD-1.
12 mutants: 10 killed by the cases, 2 rejected by the verifier (`at_shift`, `changed_no_flag`), 0 survived.

## Structure vs hand Rust

Same functions (`cmp_text`, `sorts_after`, `stable_order`, `sorted_folders`, `check` returning `Check { code, at,
picked }`, `plan`, the four reorder entries), same loops and branches in the same order. Two spots differ:

- the table key: hand Rust borrows (`HashMap<&str, i64>`), Pruv inserts an owned copy (`own(w)`, LMAPDO-G1): one
  allocation per folder id per call;
- the index read back from the table: Pruv has a `f < 0 || f >= n` branch (treated as not found, never taken) because
  `map_get` gives no fact about stored values (LMAPDO-V1); hand Rust has the implicit bounds check on `seen[f]`.

## Perf (smoke, loaded)

Mac, load average 21–26 during the runs; median of 15 rounds, hand and Pruv rounds interleaved (the lane run second
back to back was 2–3x slower whichever code it was). Two runs; ratio = Pruv / hand; allocs per round.

| Back end | Cell | n | ratio (run 1 / run 2) | allocs Pruv / hand |
|---|---|---|---|---|
| rs/rust | sorted_folders | 1,000 | 0.89 / 0.89 | 11 / 11 |
| rs/rust | sorted_folders | 100,000 | 0.72 / 1.08 | 18 / 18 |
| rs/rust | reorder_plan | 1,000 | 1.19 / 1.17 | 1023 / 23 |
| rs/rust | reorder_plan | 100,000 | 1.29 / 1.16 | 100036 / 36 |
| rs/llvm | sorted_folders | 1,000 | 0.95 / 0.94 | 11 / 11 |
| rs/llvm | sorted_folders | 100,000 | 0.84 / 0.88 | 18 / 18 |
| rs/llvm | reorder_plan | 1,000 | 1.71 / 1.63 | 2007 / 23 |
| rs/llvm | reorder_plan | 100,000 | 1.69 / 1.58 | 200022 / 36 |

`reorder_plan` on rs/llvm is ≥ 1.5x: the extra allocations are the owned table keys (LMAPDO-G1), two per folder id on
rs/llvm (one on rs/rust). Everything else is under 1.5x: smoke only, counted in REMEAS-n.

## Perf (PC Linux, REMEAS-3, K=5) — superseded by REMEAS-4 below

Measured 2026-12-05 on tree b8655471, `run.py --only perf` with 15 rounds per run; WSL 1-min load 31.4-36.8 at run start (loaded: 5 of 5 runs started above 8). Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These counted numbers replace the earlier Mac and smoke numbers above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | plan n=1000 | 0.911 (0.865-0.928) | at or under hand |
| rs/rust | sorted n=1000 | 0.792 (0.786-0.832) | at or under hand |
| rs/rust | plan n=100000 | 0.908 (0.823-1.408) | noise band (under median) |
| rs/rust | sorted n=100000 | 0.901 (0.828-0.954) | at or under hand |
| rs/llvm | plan n=1000 | 1.548 (1.428-1.677) | over hand in every run |
| rs/llvm | sorted n=1000 | 0.896 (0.872-1.328) | noise band (under median) |
| rs/llvm | plan n=100000 | 1.078 (0.954-1.093) | noise band (over median) |
| rs/llvm | sorted n=100000 | 0.985 (0.942-1.095) | noise band (under median) |

## Perf (PC Linux, REMEAS-4, K=5)

Measured 2026-12-05, tree 24f89df0, `run.py --only perf --rounds 15`; WSL 1-min load 0.9-0.9 at run start. Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These numbers replace the earlier ones above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | plan n=1000 | 0.794 (0.784-0.812) | at or under hand |
| rs/rust | sorted n=1000 | 0.586 (0.576-0.617) | at or under hand |
| rs/rust | plan n=100000 | 0.847 (0.841-0.850) | at or under hand |
| rs/rust | sorted n=100000 | 0.740 (0.731-0.748) | at or under hand |
| rs/llvm | plan n=1000 | 1.355 (1.329-1.385) | over hand in every run |
| rs/llvm | sorted n=1000 | 0.926 (0.902-0.969) | at or under hand |
| rs/llvm | plan n=100000 | 1.198 (1.177-1.246) | over hand in every run |
| rs/llvm | sorted n=100000 | 1.045 (1.042-1.054) | over hand in every run |
