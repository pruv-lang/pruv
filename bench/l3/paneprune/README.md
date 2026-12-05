# Pane set pruning

This benchmark ports the decision logic of Lair's
`src/logic/pane-set-prune.ts` at commit `85998d42`. The original TypeScript
runs under Node 26 as the output oracle. It is extracted into a temporary
directory for each case run.

## Pieces

- `hand/paneprune.rs` and `root.pruv` implement the same three functions in
  the same order. `pruv.json` declares the Pruv package.
- `judge.mjs` flattens layouts, runs the Lair oracle and emits fixed and seeded
  randomized cases. Split markers preserve node identity across rewrites.
- `harness.rs` runs both solutions, serializes the reachable tree and pane
  edits, and times the performance cells.
- `run.py` builds the hand Rust and the rs/rust and rs/llvm outputs, compares
  them against the judge, and exercises five Pruv source mutants.

## Run

From the repository root:

```sh
python3 bench/l3/paneprune/run.py --only hand
python3 bench/l3/paneprune/run.py --only cases --seed 1 --random 4000
python3 bench/l3/paneprune/run.py --only mutants
python3 bench/l3/paneprune/run.py --smoke --rounds 3
```

A full run omits the mode. `--only perf` is equivalent to `--smoke`.
Set `PRUVC_RS` to an existing release compiler and `RUSTC` if rustc is
outside PATH. The LLVM lane also needs clang and the repository runtime.
Use `--lair-copy DIR` to read the pinned source from
`DIR/src/logic/pane-set-prune.ts` on a machine without the Lair checkout.

## Interface and host duties

- `pane_session_code` returns 0 for no session, 1 for a string
  `terminal.sessionId`, or 2 for a string `sessionId` on the pane itself.
  A truthy terminal selects the terminal branch even when its ID is absent
  or has a different type. Empty strings count as string IDs.
- `layout_sessions` takes four equal-length flag slices in
  `Object.values(panes)` order. Its result is the ordered list of qualifying
  indices. The host returns an empty list for unreadable panes and resolves
  the selected fields to their original strings. It determines object
  eligibility, truthiness and string types using JavaScript semantics.
- `prune` takes a valid full binary tree in preorder. The root is index 0,
  kinds are 0 for a leaf and 1 for a split, and every other node has exactly
  one parent. Every leaf names an index in the pane table. Repeated pane
  IDs map to the same index. The host adds an index with `present = false`
  for a missing pane entry. Node slices share length `n` and pane slices
  share length `m`. Each is bounded by one million elements.
- For unreadable layouts, the host returns null before flattening. It
  resolves unknown values, computes `has_session` from the session code,
  evaluates the `gone` decisions and passes the resulting flags. The
  decision comparison assumes a stable `gone` predicate. The host keeps
  the original focus value when it cannot map it to a pane and passes -1.
- The returned owned vector is
  `[changed, new_root, focus, emptied_pane_or_-1] ++ left(n) ++ right(n) ++ removed(m)`.
  The removed flags are 0 or 1. With `changed = 0`, the host returns null.
  Otherwise it rebuilds from the new root and retains each surviving
  split's metadata. It deletes removed entries, clears an emptied pane by
  setting `sessionId` to null and deleting `terminal`, and maps focus back
  to its original ID or value. Unreachable link slots can retain stale links.

## Known difference

In a damaged tree with a duplicate pane ID, Lair deletes the pane on its
first eligible visit and searches for a leaf to remove by checking each
split's immediate children before descending. The port removes the visited
leaf, the first in leaf order, and skips later occurrences of the removed
pane. This can also change the resulting focus. The judge pins the Lair
and port outputs independently on both sides of a split. Missing pane
entries follow Lair's behavior.

## Proof status and gaps

The Pruv source checks session branch selection, the layout result's range,
ordering, eligibility and exact count, and prune's exact vector length,
change flag, root range, unchanged output, exact single-node behavior and
eligibility of removed or emptied panes. The current-link invariant proves
that the focus walk terminates by following increasing node indices. These
contracts leave
exact changed-tree topology, exact focus updates, and the guarantee that
every qualifying leaf pane is either removed or emptied to differential
cases. Full preorder numbering and unique node parentage are host
obligations.

## Performance smoke

Each round alternates implementation order. Results are nanoseconds per
call with no timing gate. Pruv timings include its default checks at the
Rust host boundary. M makes 100,000 calls on a balanced 16-pane tree.
L makes 100 calls on a 4,096-pane chain. Both mark half the pane sessions
as gone.

| Backend | Cell | Hand (ns/call) | Pruv (ns/call) |
| --- | --- | ---: | ---: |
| rs/rust | prune M | 345 | 423 |
| rs/rust | prune L | 33,444 | 46,191 |
| rs/llvm | prune M | 342 | 294 |
| rs/llvm | prune L | 35,989 | 42,443 |

Smoke, PC Linux, median of 5 rounds, load not controlled. Ratios over 1.0x (rs/rust M 1.22, L 1.38;
rs/llvm L 1.18) are owed to REMEAS-n; cause not measured.

## Perf (PC Linux, REMEAS-3, K=5)

Measured 2026-12-05 on tree b8655471, `run.py --only perf` with 15 rounds per run; WSL 1-min load 1.1-1.5 at run start. Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These counted numbers replace the earlier Mac and smoke numbers above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | prune M | 1.207 (1.199-1.218) | over hand in every run |
| rs/rust | prune L | 1.375 (1.367-1.388) | over hand in every run |
| rs/llvm | prune M | 0.878 (0.875-0.882) | at or under hand |
| rs/llvm | prune L | 1.239 (1.222-1.245) | over hand in every run |
