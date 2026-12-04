# bench/l3/rolepick (LMAP-AP)

Delegation preset fill: Lair picks a model tier from a model name, an effort word from a model's effort list, a
model for one preset slot (tier, effort, other engine, example), and fills the role table of a delegation preset; it
also merges the role slot layers and gives each role's app use and default worker mode. This piece ports Lair
`src/shared/role-policy.ts` at commit **6b68cbdf**: `tierOf`, `pickEffort`, `fillSlot`, `fillPreset` (roles part),
`mergeRoleSlots`, `appUse`, `roleDefaultMode`, with `ROLE_IDS`, `OPTIONAL_ROLES`, `PRESETS` and `ENGINE_IDS`
(`src/shared/contracts.ts:470`) copied as fixed tables by code. Hand Rust first, then Pruv in the same structure.

| file | what |
|---|---|
| `hand/rolepick.rs` | the hand Rust (the shape reference; the code tables are in its header) |
| `root.pruv`, `pruv.json` | the Pruv port, the same 27 fns in the same order |
| `judge.mjs` | Node judge: runs the Lair lines (`rolepick.ts`) and the spec copy (`spec.ts`, KD-2 below) |
| `harness.rs` | per-case runner and perf lanes, hand vs Pruv |
| `run.py` | cases, LLVM wait check, mutants, structure check, perf |

Not ported: `resolvePolicy` and `accountsOnly` (records of records, `Record<RoleId, ...>` /
`Partial<Record<EngineId, ...>>`, LG-16 family, a later bundle), and the `existing` rules copy inside `fillPreset`
(`allowedTargets` / `delegationAccounts` records, LG-16): **the host keeps that copy**. The port fills the roles and
the preset's own rules (`frequency`, `reviewRounds`, `allowWrite`, `mainApplies`, `notes`), which is `fillPreset(id,
models, null)`.

## Entries and contract

Codes: role 0..8, use delegate 0 / main 1 / off 2, mode research 0 / generate 1 / write 2 / check 3 (a model's modes
are a bit set), engine 0..9 (the `ENGINE_IDS` order), tier cheap 0 / mid 1 / strong 2, effort level -1 none / low 0 /
medium 1 / high 2, preset save 0 / balanced 1 / best 2 / lair-dev 3, frequency low 0 / normal 1 / high 2, three-state
slot field undefined 0 / null 1 / value 2.

`AvailableModel[]` as an entry param would be a `Vec` of records with `String` fields (LMAPAM-P1), so it is per-field
params: `engines: Vec<i64>`, `models: Vec<String>`, `modes: Vec<i64>`, and the nested `efforts: string[]` flattened
into `words: Vec<String>` + cumulative `ends: Vec<i64>` (LMAPAI-G1 family).

| TS | Pruv entry | result |
|---|---|---|
| `ROLE_IDS[r]`, `OPTIONAL_ROLES.has`, `ENGINE_IDS[e]` | `role_id`, `is_optional_role`, `engine_id` | String / bool / String |
| `appUse(role)`, `roleDefaultMode(role)` | `app_use`, `role_default_mode` | code |
| `tierOf(model)` | `tier_of(model)` | tier code |
| `pickEffort(level, efforts)` | `pick_effort(level, efforts: Vec<String>)` | `Option<String>` |
| `fillSlot(slot, mode, models, avoid)` | `fill_slot_index(...)` / `fill_slot_effort(...)` | chosen index (-1: undefined) / effort |
| `fillPreset(id, models, null)` | `fill_preset_roles(...)` / `fill_preset_effort(id, role, k, ...)` / `preset_rules(id)` / `preset_notes(id)` | per role use, count, two indexes / the k-th target's effort / rule codes / notes |
| `mergeRoleSlots<T>(base, layers)` | `merge_role_slots(base, tstate, titems, tends, fstate, fvalue, sstate, svalue)` over generic `merge_slots<T>` at i64 | ids |

`RoleTarget | undefined` has an owned `String` (model) next to an optional effort: a struct with owned `String` fields
is refused as an entry result (LMAPAH-G1), so it is one entry per field (the host reads the model name and engine from
its own lists by the index). Entries require equal list lengths, `0 <= mode < 4`, `-1 <= effort <= 2`. The `ends`
list is checked only for the chosen model (`0 <= lo <= hi <= len(words)`, else no effort; hand the same): a
whole-list `forall` contract on the entry walked all n models on every call and made the L slot cell 1.8-3x of hand.

## Behaviour split

- Intent: everything the judge compares, incl. the `mid` fallback for `cheap` / `strong`, `otherEngine` avoiding the
  first slot's engine, `pickEffort` exact word first then low → first / high → last / medium → middle
  (`Math.floor(len / 2)` of non-negative ints is i64 division, exact).
- KD-2 (bug, judged by spec): `toLowerCase()` + substring tests in `tierOf` (and the `example.pattern` match) are
  ASCII A..Z in the port. Non-ASCII case (Kelvin sign U+212A → `k`, Turkish `İ`, final sigma) differs from Node; those
  cases are judged by `spec.ts`, the same lines with an ASCII lowercase (run.py asserts both sites are edited).
- Accidents kept: an empty effort word is dropped from the target (`effort ? { effort } : {}`); `example` slots are
  ported though no preset in `PRESETS` sets one (the S cases drive them directly).

## Run

```
python3 run.py                     # structure, cases (rs/rust + rs/llvm), mutants, perf
python3 run.py --only cases        # also: mutants | perf; --seed N --random N --rounds N --sizes M,L
python3 run.py --lair-copy DIR     # lanes without the Lair repo: DIR/src/shared/{role-policy.ts,contracts.ts} at 6b68cbdf
# PC Linux lane (the copy must sit inside the tree, untracked, and be removed after):
bash /Users/spica4345/Projects/pruv/work/gate/linuxrun.sh -C <worktree> -- \
  'cd bench/l3/rolepick && python3 run.py --lair-copy <copy inside the tree>'
```

run.py asserts the file is the 6b68cbdf one (308 split lines, the first and the last judged lines, `ENGINE_IDS` at
contracts.ts:470), writes `work/lair/{rolepick,spec}.ts` and compares every lane with the spec column. Cases: tier
names (every pattern, case mixes, near misses, KD-2 text), effort lists × levels, 8 fixed model lists × the slot grid
(tier, effort, other, example, mode, avoid), every preset × model list, fixed merge layers, plus 2000 random (seed 1).

## Results (2026-12-04, PC Linux lane)

- Structure: 27 fns in root.pruv and hand, same names in the same order (diff 0).
- Cases: 4583 on rs/rust and rs/llvm: **0 unexplained differences**. KD-2 judged by spec: 38 on rs/rust (T 2, P 31,
  S 5), 2 on rs/llvm (T).
- rs/llvm: the fillSlot / fillPreset entries take `Vec<String>` params next to `Vec<i64>` / `str`; the backend refuses
  them (**LMAPAJ-G1**, LG-LLVM-4 item 1). run.py builds the full root and requires exactly
  `codegen/unsupported_type: host entry crate::fill_slot_index has owned collections in its signature, which have no C ABI`,
  then builds the same root with the four entries private and runs the rest (0 unexplained); 3413 S / P cases print
  `wait`. If the backend starts accepting the full root, run.py fails and says so.
- Mutants (rs/rust): 15/15 — 12 detected by cases, 3 rejected by the verifier (`lower_off`, `app_use_verify`:
  ensures; `effort_mid`: call requires). `use != delegate → no targets` is dead for the four presets (main / off roles
  have no slots), so its mutant was equivalent and was replaced by `second_avoid`.
- Perf (PC Linux lane, load not recorded — **carried**; 15 rounds, median, Pruv / hand; n models with names that miss
  every tier pattern but the last three, effort lists of 0..8 (M) / 0..64 (L) words):

| lane | rs/rust M (50) | rs/rust L (5000) | rs/llvm M | rs/llvm L |
|---|---|---|---|---|
| tier | 0.898 | 0.908 | 0.542 | 0.600 |
| effort (one call per model list) | 1.115 | 0.988 | 3.356 | 13.129 |
| slot | 0.780 | 0.689 | wait | wait |
| preset | 0.796 | 0.936 | wait | wait |

Allocations equal on rs/rust. The rs/rust effort M cell is ~550 ns per round (0.99-1.12 across runs, 0.885 on the
Mac), noise level. rs/llvm effort: the `Vec<String>` param is rebuilt as a view array on every call (stack for ≤ 32
words, heap above: 7400 vs 4923 allocs at L), O(list) work for an O(1)-ish pick; a binding cost, not the body —
noted for the LLVM binding owners (NOTES), not worked around here.
