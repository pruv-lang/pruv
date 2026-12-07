# LMAP-TR — write-delegation apply judging and undo planning (Lair `delegation-write.ts`)

Lair commit `6abd85a4d`, `src/backend/delegation-write.ts` (sha256 `e70ae152…cbba5`). The decision half only; the host keeps the
file and vault reads, sha256, the git merge, reason texts and every write. The host passes kinds plus sha digests (equal digest =
equal bytes; a link target is passed as the digest of its text), so hand Rust walks no bytes here (LMAPHE-S1: any byte walk is
`u8` / `usize`, none is needed in this item).

| Piece | Lair file:line | Here |
|---|---|---|
| `matches`, `hasSha` | `delegation-write.ts:511-524` | `fn matches_snap` / `matches_opt`, `fn has_sha` |
| `judgeAttempt` decision | `:550-576` | `pub fn judge_items(files, windows) -> Vec<Judged>` |
| `previewOf` | `:578-582` | `pub fn preview_counts(items) -> Preview` |
| `applyPlan` | `:734-753` | `pub fn apply_plan(items) -> Vec<PlanRow>` |
| `pathBounds` + `undoPlan` step pick | `:761-799` | `pub fn undo_bounds(ops) -> Vec<Bound>`, `pub fn undo_rows(rows) -> Vec<UndoOut>` |
| `reconcileInterrupted` | `:809-859` | `pub fn reconcile(kind, was_writing, files, windows) -> Vec<RecRow>` |
| `lineTotals` | `:479-484` | `pub fn line_totals(files) -> Totals` |

Not ported (host): `readCurrent`, vault reads, `sha256`, `safeParts`, the merge, wire texts, every record write.

Files: `hand/delapply.rs` (hand Rust, written first), `root.pruv` (the port, same structure), `harness.rs` (packets, metering
allocator, the three lanes hand / rs/rust / rs/llvm), `judge.mjs` (Node judge on the exact Lair lines), `run.py`, `pruv.json`.

## Shapes

Enums for kinds / verdicts, `Vec<Struct>` inputs and results, `Option` for absent snapshots / digests / `before_op`, `usize`
positions. Packets live only in the harness. In rs/llvm, `Option<i64>`-record Vecs are avoided (GAPFIX7B-A5): `line_totals`
takes `has_added` / `has_removed` flags, and `Bound.before_op` is `Option<usize>` (LMAPPLAN98-G1).

`undo_bounds` keeps the per-path last op in parallel column Vecs plus a `HashMap<String, i64>` slot map: an in-place edit of a
record Vec is MAIN-RI1, so the Pruv port does not use it (hand Rust keeps `HashMap<&str, usize>` + `Vec<Bound>`; the structure
diff covers the public entries and types, 0).

## Intent / bug / accident

| Row | TS | Port | Kind |
|---|---|---|---|
| KD-1 | `lineTotals` sums JS doubles | i64 `wrapping_add`; the judge compares with `BigInt.asIntN(64)` in the one overflow case (3 × 2^62) | accident (line counts never near 2^53) |
| KD-2 | `reconcileInterrupted` wraps every thrown error, including its own `WireError`s (applyMissing, resultMissing, beforeMissing), in `inspectFailed` | `RecReason` keeps the inner cause as a separate value; the judge reads it from the wrapped reason args | design (the cause is shown to the user) |

## How to run

```
PRUVC_RS=<pruvc> python3 bench/l3/delapply/run.py                       # structure, cases, mutants, smoke (needs the Lair repo at 6abd85a4d)
PRUVC_RS=<pruvc> python3 bench/l3/delapply/run.py --only cases          # or mutants / structure / perf
python3 bench/l3/delapply/run.py --lair-copy DIR                         # DIR holds src/backend/delegation-write.ts (untracked; PC runs)
```
