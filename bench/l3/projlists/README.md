# Project paths and sidebar lists

This benchmark ports Lair's `src/renderer/project-paths.ts` and `src/renderer/sidebar-list-model.ts` at commit `08544590`. The `group_code` implementation is copied unchanged from [projfilter/root.pruv](../projfilter/root.pruv). The reference judge executes the pinned `groupOfProject` from `src/logic/project-view.ts` and reads `PROJECT_GROUP_NONE` from `src/shared/requests/project-groups.ts`.

| File | Purpose |
| --- | --- |
| `hand/projlists.rs`, `root.pruv` | Matched Rust and Pruv kernels |
| `pruv.json` | Pruv root manifest |
| `judge.mjs` | Pinned TypeScript oracle and seeded fixtures |
| `harness.rs` | Case dispatch, result decoding, and paired smoke timing |
| `run.py` | rs/rust and rs/llvm builds, differential comparisons, and six mutants |

## Host representation

Path lookups return an original project index or `-1`. Equal-depth ties keep the first match. Byte lengths and JavaScript UTF-16 lengths give the same ordering because all qualifying folder paths are prefixes of the same path. A longer qualifying prefix therefore has both more UTF-8 bytes and more UTF-16 code units.

`fold_key` returns the whole key. `group_id_of_key` returns the UTF-8 byte offset `14` for a prefixed key, including the bare prefix, or `-1`. The host can recover the suffix from the input. `session_fold_groups` emits pairs `[kind, folder_index_or_-1]`, with kinds 0 for favorites, 1 for manual folders, and 2 for unfiled.

Both list functions return one flat `Vec<i64>`. The six-word header is followed by columns concatenated in header order. End offsets are cumulative and exclusive within the corresponding payload column. Empty rows repeat the previous end.

| Entry | Header |
| --- | --- |
| `session_list_model` | Lengths of favorites, shown folders, members, member ends, and unfiled, then the `unfiled_as_dates` flag (0 or 1) |
| `project_list_model` | Lengths of shown groups, members, member ends, shown, shown ends, and loose |

Index columns refer to original inputs. Each folder or project-group member slice has its own order, so duplicate folder or group IDs can repeat indices across slices. The compact Pruv entry bounds keep the flattened output within the catalog vector limit. Session counts and folder counts, and project counts and rendered group counts, must each be below 524,288. The known-group set and fold input have a separate 1,073,741,824 exclusive bound. The fold key input can be at most 1,099,511,627,762 bytes.

- **KD-1**. A mismatched set of parallel host columns yields `-1` or a six-zero header with no payload. The TypeScript takes structured objects. The judge supplies separate expectations for malformed columns.
- **KD-2**. An empty input string represents an absent optional value. An empty folder ID gets no members and never matches an entry in the unscoped session list. The oracle adapter represents empty session folder IDs as `undefined`, so the pinned TypeScript never receives an explicit empty session folder ID.

## Running

Node 26, the release Rust compiler for Pruv, Rust, and Clang are used by the shared bench driver. Each pinned line is checked with SHA-256 before imports are stripped and the TypeScript is executed with a minimal host platform and feature shim.

```sh
for f in src/renderer/project-paths.ts src/renderer/sidebar-list-model.ts src/logic/project-view.ts src/shared/requests/project-groups.ts; do
  mkdir -p "bench/l3/projlists/lair-copy/$(dirname "$f")"
  git -C /Users/spica4345/Projects/lair show "08544590:$f" > "bench/l3/projlists/lair-copy/$f"
done
bash /Users/spica4345/Projects/pruv/work/gate/linuxrun.sh -C "$PWD" -- 'python3 bench/l3/projlists/run.py --lair-copy bench/l3/projlists/lair-copy --rounds 7'
rm -rf bench/l3/projlists/lair-copy
```

For a local run use `python3 bench/l3/projlists/run.py`. `--only cases|mutants|perf` selects a phase. The default runner uses a nearby `lair-copy/` if present, otherwise it extracts the pinned files into temporary storage. Set `PRUVC_RS` to the existing release binary if the default lookup does not find it. `--seed` and `--random` control generated cases. The mutant phase checks the baseline first and counts only proof rejections or mismatches against the judge as kills.

Timing cells are home L (1,000 projects by 1,000 legacy session lookups), sessions L (200 folders by 10,000 sessions), and projects M (32 groups by 500 projects). Paired rounds alternate lane order and print median Pruv / hand ratios, smoke only, owed to REMEAS-n.

## Gap rows

- **LGRECOUT-L1 / LMAPAM-P1**. rs/rust accepted the initial owned record returns. rs/llvm rejected the session entry with `codegen/unsupported_type`: `host entry crate::session_list_model has owned collections in its signature, which have no C ABI` (compiler fix: `use the Rust backend`). Both ports use the same flat header and payload fallback.
- **LMAPFA-G1 / LMAPEZ-C1**. The string columns use borrowed element views, including both input-backed ID sets. The contracts have no full-column text-length precondition.
- **LMAPDT-G1/G2**. Contracts pin boundaries, header sizes, index ranges, and index order in the leading result columns. The member, shown, unfiled, and loose loops carry ordering invariants. The deepest-project contract proves prefix bytes for the returned project. An attempt to express the separator check at the selected `Vec<String>` index failed with `verify/contract_domain`. The separator check is proved in `inside_folder` and is covered by the judge for path lookups.

## Results (PC Linux)

- Cases: 9,548 fixtures (seed 1, 1,000 random iterations; inside 1,450, deepest 1,032, fold 1,010, offset 1,010, virtual 1,010, home 1,009, sessions 1,004, folds 1,016, projects 1,007; KD-1 5), hand and Pruv, rs/rust and rs/llvm, 0 unexplained differences.
- Mutants: 6/6 killed on both back ends (`no_separator_boundary`, `ignore_modern_host`, `date_rows_foldable` by proof; `replace_equal_depth`, `never_hide_scoped`, `keep_empty_active_group` by the judge).

Perf smoke, PC Linux, smoke only, owed to REMEAS-n (median ns over 7 rounds, ratio Pruv / hand):

| back end | cell | hand | Pruv | ratio |
| --- | --- | --- | --- | --- |
| rs/rust | `home_L` (1,000 x 1,000) | 2502350 | 2767810 | 1.106 |
| rs/rust | `sessions_L` (200 x 10,000) | 3484930 | 3233880 | 0.928 |
| rs/rust | `projects_M` (32 x 500) | 224519 | 226829 | 1.010 |
| rs/llvm | `home_L` | 2945990 | 2948340 | 1.001 |
| rs/llvm | `sessions_L` | 3429860 | 3223230 | 0.940 |
| rs/llvm | `projects_M` | 220362 | 119197 | 0.541 |

## Perf (PC Linux, REMEAS-5, K=5)

Measured 2026-12-05/06, tree a7aae6ab, `bench/l3` perf mode of run.py, 15 rounds where the harness takes a round count; WSL 1-min load 4.2-4.5 at run start. Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These numbers replace the earlier ones above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | home_L n=1000x1000 | 1.104 (1.080-1.179) | over hand in every run |
| rs/rust | sessions_L n=200x10000 | 0.927 (0.925-0.931) | at or under hand |
| rs/rust | projects_M n=32x500 | 1.018 (1.003-1.022) | over hand in every run |
| rs/llvm | home_L n=1000x1000 | 1.190 (1.175-1.208) | over hand in every run |
| rs/llvm | sessions_L n=200x10000 | 0.923 (0.898-0.939) | at or under hand |
| rs/llvm | projects_M n=32x500 | 0.536 (0.527-0.539) | at or under hand |
