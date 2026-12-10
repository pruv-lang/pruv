# LMAP-ACH (was LMAP-DO) — session folder order (Lair `session-folder-order.ts`)

Lair commit `dc75b4738`.

| Piece | Lair file:line | Here |
|---|---|---|
| `SessionFolderOrderDeps` | `src/backend/session-folder-order.ts:5` | `Vec<Folder>` in Map iteration order; the host keeps the Map, `saveFolder`, `changed` |
| `sortedFolders` | `src/backend/session-folder-order.ts:12` | `pub fn sorted_folders(folders) -> Vec<usize>` + `fn order_key`, `fn sorts_after`, `fn stable_order` |
| `reorderSessionFolders` (check + plan half) | `src/backend/session-folder-order.ts:23` | `fn check` and the entry `pub fn reorder_plan(folders, folder_ids) -> Reorder` |

Not ported: `deps.saveFolder`, `deps.folders.set`, `deps.changed()`, the `try/finally`, the `WireError` texts and the
`{ ...folder, order }` record copies. The port returns the new order as folder indices and the list of folders the save
loop would write; the host writes them.

Files: `hand/folderorder.rs` (hand Rust, written first), `root.pruv` (the port, same structure), `harness.rs` (cases +
perf), `judge.mjs` (Node judge on the Lair lines cut by number), `run.py` (runner), `pruv.json`.

## Entries

`Folder { id: String, created_at: String, order: Option<i64> }`, one per folder in `deps.folders` iteration order;
`folder_ids: Vec<String>` is the `folderIds` argument.

| Entry | Returns |
|---|---|
| `sorted_folders(folders)` | folder indices in `sortedFolders` order |
| `reorder_plan(folders, folder_ids)` | `Reorder::Planned(order, changed)`: folder indices in the new order (position = the new `order`) and the folders `saveFolder` is called with, in call order; or `NotFound(at)` / `Duplicate(at)`: the first position of `folder_ids` that throws, and why |

The id → index table is a local `HashMap<ref str, usize>` whose keys borrow from the folders; `seen` is a `[bool]` per
folder index. The `ensures` pin: result indices in range, `at` inside `folder_ids`, at most `n + len(folder_ids)`
results, `changed` no longer than the order, an empty `folder_ids` giving `Planned` with every folder, and all of them
changed when no folder has a stored order.

## Intent / bug / accident

| Row | TS | Port | Kind |
|---|---|---|---|
| KD-1 | `createdAt` / `id` ties broken by `localeCompare` (ICU collation) | UTF-8 byte compare (`str_cmp`); the spec judge runs the same Lair lines with `String.prototype.localeCompare` replaced by `Buffer.compare` for that run | accident (ids are uuids, `createdAt` ISO times: byte order = collation order for real data) |
| KD-2 | `order` is a JS number: fractional, NaN, above 2^53 or `null` orders compare as numbers | `Option<i64>` | unreachable from Lair (it writes 0..n-1); not in the cases |

Every case where Node and the spec differ must meet KD-1 (run.py asserts it); the port is compared against the spec.

## How to run

```
python3 bench/l3/folderorder/run.py                    # structure, cases, mutants, perf
python3 bench/l3/folderorder/run.py --only cases       # or mutants / structure / perf
python3 bench/l3/folderorder/run.py --random 3000      # random cases on top of the fixed ones (default)
python3 bench/l3/folderorder/run.py --lair-copy DIR    # DIR/src/backend/session-folder-order.ts as it is at dc75b4738
```

The Lair source is read with `git show` from `LAIR_REPO` (default `~/Projects/lair`) unless `--lair-copy` is given. The
compiler is `PRUVC_RS` or the worktree `pruvc-rs/target/release/pruvc`. `run.py` cuts the judged line ranges (5-9,
12-17, 23-41), checks each by sha256, writes them after two host stubs (`wire`, `WireError`) to `work/lair/order.ts`,
builds both back ends, and compares every case line (`sorted|code|at|plan|changed`; the harness maps `Reorder` to those
fields) against the judge. The judge also checks that `changed()` runs once on success and never on a throw, and that
the Map keeps its keys.

Results: 3029 cases (3017 older + 12 boundary; codes 0/1/2: 1870/652/507), 0 unexplained differences on rs/rust and
rs/llvm, 164 KD-1. 14 mutants: 12 killed by the cases, 2 rejected by the verifier (`at_shift`, `changed_no_flag`).

## Structure vs hand Rust

Same functions (`order_key`, `sorts_after`, `stable_order`, `sorted_folders`, `check`, `reorder_plan`) and types
(`Folder`, `Reject`, `Reorder`), same loops, reservations and pushes (`run.py --only structure`: 0 differences).
Spellings the language forces, in both lanes unless noted:

- the merge sort over indices is hand-written: `vec_sort_by` comparators cannot capture the folder list (GAPFIX5-C1);
- `check` fills an `inout picked` and returns `Result<(), Reject>`: `Result<Vec<usize>, Reject>` is refused
  (LMAPPLAN169-G1 / GAPSWEEP2-RP1-G1);
- `Reorder` is its own enum: `Result<record of two Vecs, Reject>` is refused (R-6e-31g), and an entry
  `Result<(), Reject>` with `usize` payloads is refused on rs/llvm (LMAPPLAN169-G1);
- Pruv only: `check` has a `f >= n` branch (treated as not found, never taken) because `map_get` gives no fact about
  stored values (LMAPDO-V1);
- Pruv only: `has_a` / `has_b` are set by `match` where the hand calls `is_some()` (LMAPAAS-L1), and texts compare with
  `str_cmp` (-1 / 0 / 1) where the hand uses `Ordering`.

The owned table keys of LMAPDO-G1 are gone.

## Perf history (superseded: measured on the LMAP-DO shape with per-field lists)

### Perf (smoke, loaded)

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

### Perf (PC Linux, REMEAS-3, K=5) — superseded by REMEAS-4 below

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

### Perf (PC Linux, REMEAS-4, K=5)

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
