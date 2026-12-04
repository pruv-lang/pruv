# bench/l3/fillframe (LMAP-AX)

Autofill frame guard: before Lair fills a saved login into a page frame, it checks that the frame it picked is still
the same document (frame id + loader id), still under the same top document, and that every frame from it up to the
top shares its origin (or, for a cross-origin login frame, that the top's origin is the expected one and the chain
reaches the top). This piece ports Lair `src/desktop/browser/fill-frame.ts` at commit **b90b6c53**: `FIELD_FOCUS`
(line 20, as a text fn, LMAPAL-G2), `sameOriginChain` (25), `reachesTop` (36) and `frameHolds` (48). Hand Rust first,
then Pruv in the same structure.

| file | what |
|---|---|
| `hand/fillframe.rs` | the hand Rust (the shape reference) |
| `root.pruv`, `pruv.json` | the Pruv port, the same 5 fns in the same order |
| `judge.mjs` | Node judge: runs the Lair lines 1..54 (`work/lair/fillframe.ts`) |
| `harness.rs` | per-case runner and perf lanes, hand vs Pruv |
| `run.py` | cases, mutants, structure check, perf |

Not ported: `ownersFocused` (line 60, async, calls the page through CDP) and its `OWNER_FOCUS` (22): **the host keeps
them**.

## Entries and contract

`FillFrameInfo[]` (`{id, loaderId, origin, parentId: string | null}`) would be a `Vec` of records with `String` fields
(LMAPAM-P1), so it is per-field params: `ids`, `loader_ids`, `origins`, `parent_ids: Vec<String>` + `has_parent:
Vec<bool>` (false: `parentId` null; the `parent_ids` slot is then ignored). `now: {top, all} | null` is `has_now` + the
top frame's `top_id`, `top_loader`, `top_origin` + the per-field lists; `crossTopOrigin?` is `(has_cross, cross)`
(LMAPAS-G1).

| TS | Pruv entry | result |
|---|---|---|
| `FIELD_FOCUS` | `field_focus()` | String |
| `sameOriginChain(tree, frameId, origin)` | `same_origin_chain(ids, origins, parent_ids, has_parent, frame_id, origin)` | bool |
| `reachesTop(tree, frameId)` | `reaches_top(ids, parent_ids, has_parent, frame_id)` | bool |
| `frameHolds(now, guard)` | `frame_holds(has_now, top_id, top_loader, top_origin, ids, loader_ids, origins, parent_ids, has_parent, frame_id, loader_id, top_frame_id, top_loader_id, origin, has_cross, cross)` | bool |

The private `find(ids, id)` is `tree.all.find(each => each.id === id)` as an index (first match, -1: none). The
`string | null` cursor of the TS loops is an index whose parent text it is (-1: the frame id param) + `live` (false:
null), in hand and Pruv alike: an element view of a `Vec<String>` is only a direct `str` argument, not a `let` (LG-14).

Contracts: entries require equal list lengths; `find` ensures `-1 <= result < len(ids)` and `-1` on an empty list;
`same_origin_chain` / `frame_holds` ensure false on an empty tree, `frame_holds` false without `now`, `reaches_top`
false on a tree of ≤ 1 frame (a frame that is its own top does not count). Loop invariants pin the cursor range and
`0 <= depth <= 16`. The positive string pins (a matching chain holds) would read `Vec<String>` elements in a contract
(LG-14) and are left to the cases.

## Behaviour split

- Intent: everything the judge compares. Compares are exact text (`===` is UTF-16 equality, the same as byte equality
  of the UTF-8 texts), so there is no spec column and no KD row.
- Accidents kept (judged by cases): `find` takes the **first** frame with a duplicate id; the depth cap is exactly
  **16** steps (chains of 14/15/16 frames hold, 17/18 do not; a cycle ends at the cap with false); an empty-string
  `parentId` is a parent id (not null), looked up like any other.

## Run

```
python3 run.py                     # structure, cases (rs/rust + rs/llvm), mutants, perf
python3 run.py --only cases        # also: mutants | perf; --seed N --random N --rounds N --sizes M,L
python3 run.py --lair-copy DIR     # lanes without the Lair repo: DIR/src/desktop/browser/fill-frame.ts at b90b6c53
# PC Linux lane (the copy must sit inside the tree, untracked, and be removed after):
bash /Users/spica4345/Projects/pruv/work/gate/linuxrun.sh -C <worktree> -- \
  'cd bench/l3/fillframe && python3 run.py --lair-copy <copy inside the tree>'
```

run.py asserts the file is the b90b6c53 one (79 split lines, `FIELD_FOCUS` at line 20, `sameOriginChain` at 25, the
end of `frameHolds` at 53..54, `ownersFocused` at 60) and writes `work/lair/fillframe.ts`. Cases: the empty tree,
same-origin chains of 1..18 frames (forward and reversed order), a foreign origin at each depth, cycles, `''` parents,
duplicate ids, near-miss origins, a fixed `frameHolds` grid (no `now`, each id / loader / origin off, cross or not),
plus 3000 random (seed 1).

## Results (2026-12-04, PC Linux lane; the Mac gave the same case and mutant results)

- Structure: 5 fns in root.pruv and hand, same names in the same order (diff 0).
- Cases: 3220 (F 1, C 577, R 603, H 2039; true C 212 / R 273 / H 353) on rs/rust and rs/llvm: **0 unexplained
  differences**. `Vec<String>` params next to `str` run on rs/llvm (LG-LLVM-4).
- Mutants: 14/14 — 10 detected by cases (`skip_origin` 171, `depth_cap_15` 29, `depth_cap_17` 14, `last_match` 120,
  `holds_target_loader` 82, `holds_top_loader` 32, `holds_cross_top` 49, `holds_top_origin` 63, `cross_uses_chain`
  110, `field_focus_text` 1), 4 rejected by the verifier (`depth_off_chain`, `depth_off_reach`: invariant; 
  `reach_top_self`, `chain_end_live`: ensures).
- Perf (PC Linux lane, load not recorded — **carried**; 15 rounds, median, Pruv / hand; n frames: n - 16 unrelated
  frames then a 16-frame same-origin chain listed deepest first, calls on the deepest frame; M 16 frames × 2000 calls,
  L 10,000 frames × 10 calls):

| lane | rs/rust M (16) | rs/rust L (10,000) | rs/llvm M | rs/llvm L |
|---|---|---|---|---|
| chain | 0.812 | 0.957 | 1.591 | 1.868 |
| reach | 1.081 | 1.120 | 1.485 | 1.824 |
| holds | 0.928 | 1.097 | 1.756 | 2.319 |

Allocations: 0 on both sides on rs/rust. The rs/rust entries do O(1) length checks only and inline the body (byte
compares as in hand); the 1.08-1.12 cells are on an unquiet lane and need a quiet remeasure. rs/llvm: every call
rebuilds the `Vec<String>` params as view arrays (**LMAPAU-P1**; L 30 / 40 / 20 allocs per round vs 0), O(n) work per
call on top of the O(16 n) walk; a binding cost, not the body — cited, not worked around here.
