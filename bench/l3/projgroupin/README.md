# LMAP-ABB · Project group and saved filter input

Lair commit `dc75b4738`. Pruv base `65b43126` (first ported by LMAP-LU).

| Lair source | Port |
| --- | --- |
| `src/backend/inputs/project-groups.ts:10–22` | `rule_ok`, `state_of -> Option<FilterState>`, `activity_of -> Option<Activity>`, `group_ref -> Option<GroupRef>`, `id_ok`. |
| `project-groups.ts:25–31` | `has_control`, `trim_lo`, `trim_hi` (`usize`), `name_ok(raw, trimmed) -> bool`. The host borrows the trimmed view and passes both. |
| `project-groups.ts:34–38` | `read_states(raw) -> Option<Vec<FilterState>>` (`None`: an item is not a state; `rule_ok` uses it too), `dedupe_ids(ids) -> Vec<usize>` (kept indexes). First-seen order; an empty result means the field is omitted. |
| `project-groups.ts:41–44` | `create_group(name: NameField, project: TextField) -> GroupVerdict` |
| `project-groups.ts:45–50` | `update_group(group_id: Option<String>, name: NameField, mv: MoveField) -> GroupVerdict` |
| `project-groups.ts:51–54` | `delete_group(group_id: Option<String>) -> bool` |
| `project-groups.ts:55–58` | `set_group(project_id: Option<String>, group: GroupField) -> bool` |
| `project-groups.ts:59–62` | `create_filter(name: NameField, rule: Option<bool>) -> GroupVerdict` |
| `project-groups.ts:63–68` | `update_filter(filter_id: Option<String>, name: NameField, rule: Option<bool>) -> GroupVerdict` |
| `project-groups.ts:69–72` | `delete_filter(filter_id: Option<String>) -> bool` |

The shared name cap, state/activity tables and `none` come from
`src/shared/requests/project-groups.ts:4,14,18,22`. The raw regex, `fits` and the ID
schema come from `src/backend/inputs/common.ts:26,89–91,94`, the identifier regex from
`src/backend/requests/common.ts:71`. `digit`, `lower_hex`, `id_byte`, `id_ok`, `width`
and `utf16_fits` started as copies of [`bench/l3/viewinput`](../viewinput/).

`GroupVerdict` is `Reject` (shape rejection), `Accept`, `NameError`, `GroupChangeError`
or `FilterChangeError`. The host reads unknown values and turns each slot into an enum:
`NameField::Read` carries `name_ok`'s result, and the `rule` argument of the two filter
verdicts carries `rule_ok`'s result (`None` when the slot is absent). A list is a
`ListShape` plus its own `Vec<String>`; a list with a non-string item is `Wrong`.
Numeric codes exist only in the harness protocol. Valibot internals, message texts,
the stored group/filter count limits and the nonempty-rule requirement are outside
these seven readers.

Language-forced shapes (hand Rust takes the same, structure difference 0):

- `ListShape` + `Vec<String>` instead of a `Vec<String>` enum payload (LMAPPLAN177-G1).
- Helpers take enums as the entries do, not through `ref` params (LMAPPLAN176-G1).

## Contract gaps and input domain

- `utf16_fits` and `name_ok` prove the ASCII cap and short-input cases. The non-ASCII
  UTF-16 boundary, the full control predicate and the trim offsets are checked against
  Node (LMAPLP-C1, LMAPKF-C1).
- `has_control` proves printable ASCII acceptance and the C0/DEL rejection
  implication. C1 and U+2028/U+2029 are checked against Node. `trim_lo` and `trim_hi`
  prove range and printable endpoint cases.
- `dedupe_ids` proves length bounds, the first item and strictly increasing indexes;
  `read_states` proves the length bound and that an empty list is `Some` (the e77
  first-item fact is not restated).
  First-seen selection, completeness and uniqueness are checked against Node
  (LMAPKF-C1, LMAPLO-C1, LMAPLU-C1). The entry length limit is 1,000,000 elements.
- The verdict postconditions name the field enums; ID validity appears only as
  presence and the 36-byte length.
- Lone UTF-16 surrogates have no representation in `str` (LMAPKJ-C1). The Node-only
  check in [`judge.mjs`](judge.mjs) runs the original reader at 40 and 41 of them.

## Run

```sh
python3 bench/l3/projgroupin/run.py --only structure
python3 bench/l3/projgroupin/run.py --only cases --hand-only
python3 bench/l3/projgroupin/run.py --only cases
python3 bench/l3/projgroupin/run.py --only mutants
python3 bench/l3/projgroupin/run.py --only perf --rounds 9
```

Lair source is read with `git -C $LAIR_REPO show` (default `~/Projects/lair`). The
judged lines are cut by number and sha256 (`RANGES` in `run.py`, 74 lines in 9
ranges). On a machine without that repository, build a copy with
`--make-lair-copy DIR` (or `work/gapfix14c7/prep_lair_copy.py`) and pass
`--lair-copy DIR`; the copy holds the four sources and `valibot/index.mjs`.

## Results (2026-12-11, main 2d2d4187 + LMAP-GF30C)

Cases on the Mac: 1,687 (1,332 generated + 355 fixed), 0 unexplained for hand and Pruv on
rs/rust and rs/llvm. Structure: 0 differences (29 fns, 10 types). Mutants 11/11 killed.

Smoke only, PC Linux, 9 alternating rounds, Pruv/hand time (previous smoke in brackets):

| Cell | rs/rust | rs/llvm | GAPS (rust, llvm) |
|---|---:|---:|---|
| name_ok L | 1.03x (1.08x) | 1.59x (1.39x) | LMAPGF30C-P8, P12 |
| dedupe_ids M (256) | 1.02x (0.94x) | 0.44x (0.43x) | P9, - |
| dedupe_ids L (8192) | 1.01x (1.00x) | 2.08x (2.03x) | P10, P13 |
| set_group tiny | 1.19x (1.05x) | 1.39x (1.30x) | P11, P14 |
| read_states M (256) | 0.92x (0.97x) | 1.40x (1.52x) | -, P15 |

Memory: rs/rust allocations and peak heap equal hand in every cell. rs/llvm peak heap
is 4.3x for `dedupe_ids M` and 4.2x for `L`, and `read_states M` allocates 21 times
where hand allocates 10 (36 vs 8 B peak). Max RSS equals hand.
