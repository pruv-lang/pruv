# Row synchronization

This L3 benchmark ports the decisions in Lair `src/renderer/panel-kit.ts` at
commit `8bd72631`. It uses Pruv base `e764f539`.

| Piece | Role |
| --- | --- |
| `hand/rowsync.rs` | Hand Rust reference implementation |
| `root.pruv`, `pruv.json` | Verified Pruv implementation and manifest |
| `lair-lines.ts`, `judge.mjs` | Exact Lair excerpts and the differential fake DOM |
| `harness.rs`, `run.py` | Host adapter, fixtures, mutation checks, and performance smoke |

## Run

Use Python 3, Node with `node:module.stripTypeScriptTypes`, Rust, and the
repository's rs/LLVM toolchain. Prepare a folder containing
`src/renderer/panel-kit.ts` from the pinned commit. From the Pruv copy root,
for example:

```sh
python3 bench/l3/rowsync/run.py --lair-copy bench/l3/rowsync/work/lair
```

From the Mac, place the same file inside the exported tree and use the Linux
runner. Put the copy in `work-lair-copy/` at the repository root (untracked, exported)
and delete it afterwards.

```sh
bash /Users/spica4345/Projects/pruv/work/gate/linuxrun.sh -C "$PWD" -- \
  'python3 bench/l3/rowsync/run.py --lair-copy work-lair-copy'
```

`--only cases|mutants|perf` selects one step. The default seed is 1 with 1,000
random cases and seven performance rounds. Without `--lair-copy`, the driver
reads the pinned file from the local Mac Lair checkout into its scratch folder.

The judge asserts lines 251–258 and 261–320 against the supplied file, strips
their types, and runs `syncRows` and `makeSynced`. For each implementation it
runs menu and plan decisions, applies the plan to a separate instance of the
same fake DOM, and sends the resulting control facts back for focus
restoration. It compares child identity and order, build order, active
element, closed menu owners, and the ordered DOM and focus calls. Cases
include disabled and repeated controls, nested active elements, escaped
actions, missing keys and signatures, duplicate keys on either side, and both
directions of neighbour search. The fake DOM treats moving a node as detaching
and reinserting it, with focus falling to the body on detachment.

## Hand Rust and Pruv structure

| Part | Hand Rust | Pruv |
| --- | --- | --- |
| Menu | Linear scan of borrowed key and signature slices | Same loop and borrowed arrays with quantified contract |
| Plan map | One local `HashMap<i64, i64>` | Same map and operation order |
| Child list | Two `i64` link arrays and one Boolean attached array | Same arrays and inout mutations |
| List endpoints | Sentinel `n+m` stores head in next and tail in prev | Same layout and checked link reads |
| Plan output | Three reserved `Vec<i64>` fields in `Plan` | Same record, accepted by rs/rust and rs/llvm |
| Focus | Borrowed rows and flat controls with Boolean disabled flags | Same loops, bounds checks and scalar `Target` |
| Cases against Lair | 1,858 cases, 0 differences | rs/rust and rs/llvm each 1,858 cases, 0 differences |

The host interns defined strings to nonnegative IDs. Undefined strings and
absent DOM references use `-1`. Old nodes use their indices and builds use
`n+j`. The reserve bound is `n+3*m` for each plan vector. The host owns menu
closure, focus capture and application, DOM and connectivity checks, and
row construction and tagging. A focus index below `-1` is clamped to `-1`
outside the DOM-generated input range. Invalid control ranges are treated
as empty by both implementations.

- Intent. Keep same-key, same-signature nodes, replace changed rows, and
  close a stale menu before capturing focus because closing can move focus.
  When the focused key survives, try its first enabled matching control,
  then its first open control, then the host. When the key disappears, search
  backward from the clamped old index and then forward.
- Observable edge cases. The last old duplicate wins the lookup and earlier
  duplicates remain attached. The lookup keeps the old node after replacement.
  A later duplicate item can call `replaceWith` on a detached node, then place
  the fresh node through the cursor logic. A later item with the original
  signature can reinsert that old node. The open fallback can select a
  disabled control and still attempt focus.
- Cursor detail. Moving the cursor to the end reads the next sibling of the
  selected element after the move. Calls that preserve child order remain in
  the trace because they can change focus. No compiler wrong-result bug was
  observed in the tested cases.

## Contracts

Both backends verified the following public ensures with verification
enabled.

| Public functions | Proven postconditions |
| --- | --- |
| `remove_op`, `build_op`, `replace_op`, `append_op`, `insert_before_op` | Exactly 0, 1, 2, 3, 4 respectively |
| `none_code`, `host_code`, `act_code`, `open_code`, `open_act` | Exactly 0, 1, 2, 3, 0 respectively |
| `menu_should_close` | True exactly when every wanted pair differs from the owner's pair, hence false exactly when a pair matches |
| `sync_plan` | Three equal vector lengths. Empty old emits exactly BUILD(j, -1), INSERT_BEFORE(j, -1) for each item, in order. Empty wanted emits exactly REMOVE(i, -1) in old order. Both empty gives zero operations. |
| `restore_target` | NONE iff key is missing or focus stayed. Only the four defined codes. NONE and HOST have row -1; ACT and OPEN have an in-bounds row; ACT has a nonnegative wanted action and a matching row key. Active restoration with zero rows or controls is HOST. With one row and one control, ACT is exact for a matching row and enabled matching action, otherwise OPEN iff the control is open, otherwise HOST. |

Entry preconditions only pair slice lengths and cap them at 1,000,000.
The contract for the single-control case assumes that the row's end is 1
as part of the implication. There are no per-element entry requirements.

| Gap row | Effect in rowsync |
| --- | --- |
| LMAPFU-V1 | The verifier lacks an empty-map lookup fact. The shared `m > 0` guard lets the empty-wanted removal contract prove. |
| LMAPDO-V1 | The verifier lacks stored-value facts. Both implementations check the map result against the old-node range. The general map/list correspondence, duplicate behavior, and mixed-input trace are covered by the oracle rather than a proof of full plan equivalence. |
| LMAPLA-G1 | Positions in the link arrays are `i64` in both implementations. |
| Focus selection contract coverage | Exact first-row and neighbour priority on multi-row inputs and general control eligibility are checked by the oracle. The public proof covers target shape and the boundary cases above. |

All stated public postconditions proved. A general equivalence contract for
the DOM trace or full focus search is outside the proved coverage.

## Verification and performance

Run on the PC Linux lane (`work/gate/linuxrun.sh`, which builds pruvc-rs
there) from the repository root:

```sh
python3 bench/l3/rowsync/run.py --lair-copy work-lair-copy --rounds 9
python3 bench/l3/rowsync/run.py --only perf --rounds 15
```

Cases: hand Rust, rs/rust and rs/llvm each 1,858 cases, 0 unexplained
differences against the Lair lines. rs/rust mutants: 3/3 killed (inverted
signature test differs on 1,568 cases, allowing disabled actions on 17,
skipping the backward search on 295).

No known differences from the Lair behavior in the judged range. The host
mapping (interned IDs, clamped focus index, empty control ranges) is described
above.

Performance, smoke, PC Linux, loaded. Pruv / hand, run 1 (9 rounds) and
run 2 (15 rounds):

| Cell | rs/rust | rs/llvm |
| --- | --- | --- |
| sync_plan M, 512 rows, mostly kept | 0.97x, 1.02x | 1.48x, 1.47x |
| sync_plan L, 16,384 rows, reversed | 1.03x, 0.93x | 1.32x, 1.23x |
| restore_target M, 512 rows, late match | 1.03x, 1.01x | 0.96x, 1.04x |

Smoke only, owed to REMEAS-n. Run 1's rs/llvm L hand time was 4.4 times run
2's, so run 1 was under load on that cell.

Candidate cause for rs/llvm `sync_plan` (not a confirmed gap row, no cell is
at 1.5x on PC Linux): the generated map calls go through the runtime map shims
(LMAPHW-P3 / LGBK-L1 family). A diagnostic on the Mac found that the insert
shim's capacity guard calls `contains_key` before testing the length, so each
insertion looks up twice; swapping the two disjuncts in scratch bindings moved
M from 1.38x to 1.14x and L from 1.30x to 1.09x. An earlier Mac run measured
M at 1.68x. The compiler is unchanged.
