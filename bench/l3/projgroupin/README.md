# LMAP-LU · Project group and saved filter input

Lair commit `8bd72631`. Pruv base `94b2048c`.

| Lair source | Port |
| --- | --- |
| `src/backend/inputs/project-groups.ts:10–22` | Identifier, state, activity, and group-ID checks, plus field-fact verdicts. |
| `project-groups.ts:25–31` | `has_control`, `trim_lo`, `trim_hi`, `name_code`. The host borrows the UTF-8 interval before calling `name_code` with both views. The raw view supplies the control check. |
| `project-groups.ts:34–38` | `rule_verdict`, `dedupe_states`, `dedupe_ids`. State codes and kept ID indexes follow first-seen order. An empty result signals field omission. |
| `project-groups.ts:41–44` | `create_group_verdict` |
| `project-groups.ts:45–50` | `update_group_verdict` |
| `project-groups.ts:51–54` | `delete_group_verdict` |
| `project-groups.ts:55–58` | `set_group_verdict` |
| `project-groups.ts:59–62` | `create_filter_verdict` |
| `project-groups.ts:63–68` | `update_filter_verdict` |
| `project-groups.ts:69–72` | `delete_filter_verdict` |

The shared name cap, state/activity tables and `none` come from
`src/shared/requests/project-groups.ts:4,14,18,22`. The raw regex, schema predicate,
and ID schema come from `src/backend/inputs/common.ts:26,89–91,94`. The identifier
regex comes from `src/backend/requests/common.ts:71`. The Pruv implementations of
`digit`, `lower_hex`, `id_byte`, `id_ok`, `width`, and `utf16_fits` come from
[`bench/l3/viewinput`](../viewinput/), with additional contracts on the scalar predicates.

The host reads unknown values, decodes kind strings and field presence, borrows the
trimmed view, and assembles response objects. Valibot internals, message texts, scheduling
readers and import-item error indexing sit outside these seven readers. Limits on the
stored group/filter counts and the requirement for a nonempty saved rule belong to the
handling layer. Reader codes are 0 for shape rejection, 1 for success, 2 for name rejection,
3 for a missing group change and 4 for a missing filter change. Set-group field facts
distinguish a missing key, null, and a valid ID.

## Contract gaps and input domain

- [`utf16_fits`](root.pruv#L41) and [`name_code`](root.pruv#L142) pin the ASCII cap and
  short-input success cases. The exact non-ASCII UTF-16 boundary, full control predicate
  and portable trim offsets are checked against Node (LMAPLP-C1, LMAPKF-C1).
- [`has_control`](root.pruv#L66) proves printable ASCII acceptance and the C0/DEL
  rejection implication. The C1 and U+2028/U+2029 branches are checked against Node.
  [`trim_lo`](root.pruv#L105) and [`trim_hi`](root.pruv#L123) prove range and
  printable endpoint cases. The judge checks the complete ECMAScript whitespace set.
- [`dedupe_states`](root.pruv#L188) and [`dedupe_ids`](root.pruv#L215) prove length
  bounds and first-item cases. ID indexes also prove strictly increasing order.
  First-seen selection, completeness and uniqueness of values are checked against
  Node (LMAPKF-C1, LMAPLO-C1). The judged entry length limit is 1,000,000 elements.
- Lone UTF-16 surrogates have no representation in Rust or Pruv `str` (LMAPKJ-C1).
  The Node-only check in [`judge.mjs`](judge.mjs) exercises the original reader at 40
  and 41 lone high and low surrogate units. The regular comparison uses UTF-8 strings
  and asserts lossless wire encoding.

## Run

From the Pruv checkout root, with Python 3, Node, and rustc:

```sh
python3 bench/l3/projgroupin/run.py --only cases --hand-only
python3 bench/l3/projgroupin/run.py --make-lair-copy DIR
python3 bench/l3/projgroupin/run.py --lair-copy DIR --only cases
python3 bench/l3/projgroupin/run.py --lair-copy DIR --only mutants
python3 bench/l3/projgroupin/run.py --only perf --rounds 1
```

`--make-lair-copy` reads pinned source via `git show` and copies the installed Valibot
distribution from the local Lair checkout. With `--lair-copy DIR`, the judge needs
only this layout and the Pruv checkout:

```text
DIR/
  src/backend/inputs/project-groups.ts
  src/backend/inputs/common.ts
  src/backend/requests/common.ts
  src/shared/requests/project-groups.ts
  valibot/index.mjs
```

Without `--lair-copy`, case and mutant runs build a temporary copy automatically.
The judge loads the pinned readers and schema expressions, removes their TypeScript
annotations, and supplies real Valibot and a stub for WireError keys.
`--seed` and `--random` configure generated cases. The compiled lanes use the
existing pruvc-rs binary (`PRUVC_RS` can override its path) and Clang for LLVM.

The smoke cells are a long `name_code` pipeline, medium and large `dedupe_ids`,
and a tiny set-group verdict. See LMAPIZ-P1 / LMAPGC-P1 for vector entry cost,
LMAPLH-P1 / LGBK-L1 for LLVM borrowed-key set cost, and LMAPJE-P1 for tiny
cross-object calls. Hand Rust uses `u8` bytes and `usize` offsets (LMAPHE-S1,
LMAPKO-G1). Smoke measurements are owed to REMEAS-n.

## Results

Run on the PC Linux lane (`linuxrun.sh`), 1,332 cases per lane.

| Lane | Cases | Unexplained |
| --- | ---: | ---: |
| rs/rust hand | 1,332 | 0 |
| rs/rust Pruv | 1,332 | 0 |
| rs/llvm hand | 1,332 | 0 |
| rs/llvm Pruv | 1,332 | 0 |

All six mutants were killed: three by the verifier (identifier hyphen, name
cap, nullable group) and three by the Node cases (raw C1 control, BOM trim,
duplicate IDs).

Timing is smoke only (5 rounds, smoke, PC Linux), Pruv/hand, repeated twice
with the same result to two digits:

| Cell | rs/rust | rs/llvm |
|---|---:|---:|
| name_code L | 0.99-1.01x | 1.76-1.79x |
| dedupe_ids M | 0.98-0.99x | 0.41x |
| dedupe_ids L | 0.99-1.00x | 2.43-2.45x |
| set_group tiny (LMAPJE-P1) | 1.00x | 0.83x |

rs/llvm dedupe_ids L is the borrowed-key set cost (LMAPLH-P1 / LGBK-L1). The
rs/llvm name_code L 1.77x has rs/rust at 1.0x, so it is specific to the LLVM
lane; the cause is not isolated. Cells over 1.0x are smoke only, owed to
REMEAS-n.
