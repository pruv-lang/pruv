# LMAP-GT · Checkpoint-turn decisions

Oracle commit **`7ef7449c`** in Lair. The runner checks line numbers and SHA-256 prefixes before copying the TypeScript slices. Node runs the copied functions with in-memory store and vault fixtures, an identity realpath, synthetic exclusion and hold answers, and POSIX paths.

| Piece | Role |
| --- | --- |
| `hand/ckptturn.rs` | Hand Rust decision kernels |
| `root.pruv`, `pruv.json` | Same kernels with Pruv contracts |
| `judge.mjs` | Observes verdicts from the copied Lair functions |
| `harness.rs`, `run.py` | Case protocol, backend comparison, mutations, and timing |

| Entries | Lair source lines in `checkpoint-turn.ts` |
| --- | --- |
| `merge_holds`, `merged_peers` | 25–34, 39–47 |
| `after_gate`, `before_gate`, `use_direct` | 195 and 209–210, 197 and 229, 198 |
| `changed_code` | 159–165 |
| `listing_gate`, `walk_needed`, `walk_step` | 212, 214, 218–223 |
| `change_kind`, `engine_merge` | 244–248, 268–272. Status table from `git-changes.ts:31` |
| `unrelated`, `beside`, `file_flags`, `listed_counts` | 283, 283, 278–296, 298 |

| Structure | Hand Rust | Generated Rust and LLVM bindings |
| --- | --- | --- |
| Scans | Index loops, borrowed `&str` elements, prefix equality scans | Same body loops. Rust lowers proven element reads to unchecked indexing and adds entry representation checks |
| Status | Empty check, then first byte | Borrowed byte view and the same ASCII comparisons |
| Allocation | Empty output vector, grown only at output pushes | Same body allocation sites. Rust emits a vector constructor helper. LLVM returns an owned descriptor and may marshal string descriptors at the boundary, borrowing their bytes |
| Scalar verdicts | Bool and i64 directly | Same verdict branches. LLVM wrappers encode bool as i64 at the ABI |

Structure difference between the generated Rust and the hand Rust: 0 (same loops, borrows, early returns and allocation sites; only the unchecked reads and entry checks are added).

Every kept hold index is proven to be the first occurrence of its ID in the incoming sequence. A prefix scan suffices because an earlier equal ID was either retained or was already known, and reaching the cap ends the scan. The TypeScript set and map allocation stays in the oracle.

Store and vault I/O, diff data, path math, exclusion and hold geometry, path sorting, file objects, and the rest of `checkpointTurn` remain host work. Two uncovered engine rows for the same path promote the first row to source `both` even with no observed row. The judge checks that behavior. A synthetic getter exposes the independent reported-path read for the observed-source flag cases. With ordinary turn data, an engine report of an observed path first promotes the source to `both`.

Run from the repo root with a built Rust Pruv compiler, Rust and LLVM build tools, and Node with native TypeScript stripping. Set `PRUVC_RS` to select a compiler binary. For a source checkout or export of the pinned Lair commit, add `--lair-copy DIR` where `DIR/src/backend` contains both files.

```sh
python3 bench/l3/ckptturn/run.py --only cases
python3 bench/l3/ckptturn/run.py --only mutants
python3 bench/l3/ckptturn/run.py --only perf --cells M,L --rounds 11
```

The default runs cases and mutants. Cases include fixed boundaries and 3,000 seeded random inputs. Both case backends verify by default. `--no-verify` skips this step. Mutants compile without verification so each kill requires an oracle difference. Cell M makes 1,000,000 calls each to `walk_step` and `change_kind`. Cell L makes 10,000 calls to `merge_holds` with 50 known and 50 incoming IDs that all match. The timing lanes alternate order by round and count allocation and reallocation calls. Generated outputs go under ignored `work/`.

## Perf (PC Linux, REMEAS-5, K=5)

Measured 2026-12-05/06, tree a7aae6ab, `bench/l3` perf mode of run.py, 15 rounds where the harness takes a round count; WSL 1-min load 1.0-1.2 at run start. Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These numbers replace the earlier ones above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | walk_step M | 1.007 (0.986-1.020) | noise band (over median) |
| rs/rust | change_kind M | 1.125 (1.096-1.174) | over hand in every run |
| rs/rust | merge_holds L | 1.047 (1.032-1.066) | over hand in every run |
| rs/llvm | walk_step M | 1.002 (0.981-1.030) | noise band (over median) |
| rs/llvm | change_kind M | 1.145 (1.133-1.164) | over hand in every run |
| rs/llvm | merge_holds L | 0.978 (0.968-0.984) | at or under hand |
