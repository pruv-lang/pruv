# LMAP-QX · accessibility-tree line selection

Covers four things from Lair `5f14b25b:src/desktop/browser/read-tree.ts`: the protected-field verdict, ancestor marking, the protected-ancestor check for a selected root, line choice with name hiding, and four role sets. The Node judge compares original lines 17-22, 79, 135, 177-215, 225-235, 237, 259-268 and 278 one by one against the pinned copy before running. Lines 259-268 hold the editor/drag/focus budget and the StaticText duplicate exception.

## Parent-forest contract

The host resolves AX ids once per frame and assigns indexes so that a parent always comes before its children. For a node slice of length `n`, each position `i` has a parent that is `None` or `Some(p)`, and `Some(p)` always means `0 <= p < i < n`. `None` is a root or a parent id not found in the lookup scope. AX ids are unique within a frame, and the protected-flag slice has the same length and positions as the node slice. The selected root `from` satisfies `0 <= from < n`. The host rejects self-references and cycles.

Ancestor marking starts at the parent of each protected node and stops at an already marked ancestor. A protected node that also has protected descendants is marked as an ancestor too. `under_protected` starts at the parent, excluding the selected node itself. Full ancestor marking is O(n); the check for a single selected root is O(depth).

## Boundary and decisions

- The host passes, per `FieldFacts`, the scope-matching recorded flag, the AX `protected` boolean, the case-insensitive `autocomplete` token and the CDP inspection result. Whether a name source is active, JS value identity and the editor/frame/drag facts are also resolved on the host.
- The host replaces secret strings in the same order as `oneLine`, folds ECMAScript whitespace and trims. The port decides hiding and clipping of names and values. Line choice takes the hidden or clipped name as input; the earlier parent name uses the same rule.
- KD-1: when a surrogate pair is split at 120 UTF-16 units, the whole last scalar is dropped. Names and values use the same rule. Original and spec are both run and the differences counted.
- KD-2: a parent cycle is a host contract violation. The spec judge rejects self-references and multi-node cycles.
- Hand Rust walks strings with `u8` bytes and `usize` positions. Pruv walks with the same widths and returns the verdict as a `LineChoice` enum. Role strings are borrowed so AX extended roles can be shown, and the four sets are compared directly against constant-function values.

## Run

```sh
bash /Users/spica4345/Projects/pruv/work/gate/linuxrun.sh -C "$PWD" -- 'python3 bench/l3/treelines/run.py --only cases'
bash /Users/spica4345/Projects/pruv/work/gate/linuxrun.sh -C "$PWD" -- 'python3 bench/l3/treelines/run.py --only mutants'
bash /Users/spica4345/Projects/pruv/work/gate/linuxrun.sh -C "$PWD" -- 'python3 bench/l3/treelines/run.py --only perf'
```

`--lair-copy DIR` uses `DIR/src/desktop/browser/read-tree.ts`. The default is the pinned commit of the local Lair; on a lane without the Lair repository the bundled pinned copy under `pinned/` is used. `--seed`, `--random` and `--rounds` tune inputs and repeat counts. The rs/llvm link uses `llvm_lto.bench_link_args`.

`contains_field` and `under_protected` take `Vec<Topology { parent: Option<usize> }>` on both back ends, the same shape as hand Rust (LMAPQX-G1 re-port). Their parent walk is `while let Some(index) = parent` with a proof-only `below` bound, because a `while let` `decreases` cannot name the Option payload; the `index >= below` exit stands in for hand Rust's bounds check and never fires on a checked forest. Cycle rejection is harness-side on every lane. Only the struct ref-key comparison (LMAPQX-G2) is verified in the hand Rust lane only. CDP and frame decisions, frame wording, drag search, and ref registration and document lifetime are host scope.
