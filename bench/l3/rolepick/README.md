# bench/l3/rolepick (LMAP-AP, re-ported as LMAP-ACW)

Delegation preset fill: Lair picks a model tier from a model name, an effort word from a model's effort list, a
model for one preset slot (tier, effort, other engine, example), and fills the role table of a delegation preset; it
also merges the role slot layers and gives each role's app use and default worker mode. This piece ports Lair at
commit **dc75b4738**: `tierOf`, `pickEffort`, `fillSlot`, `fillPreset` (roles and the preset's own rules),
`mergeRoleSlots`, `appUse`, `roleDefaultMode` (`src/logic/role-policy-core.ts`), with the types and tables `RoleId`,
`ROLE_IDS`, `OPTIONAL_ROLES`, `PRESETS`, `AvailableModel`, `RoleTarget` (`src/shared/role-policy.ts`) and `ENGINE_IDS`
(`src/shared/contracts.ts:466`). Hand Rust first, then Pruv with the same types and functions.

Judged lines: `src/shared/role-policy.ts` 8-178, `src/logic/role-policy-core.ts` 11-145 and
`src/shared/contracts.ts` 466 (Lair moved the functions into the logic file without changing their bodies). One output
differs from the earlier pin: the `save` preset's `rules.frequency` is now `low` (it was `high`).

| file | what |
|---|---|
| `hand/rolepick.rs` | the hand Rust (the shape reference) |
| `root.pruv`, `pruv.json` | the Pruv port, the same fns and types in the same order |
| `judge.mjs` | Node judge: runs the Lair lines (`rolepick.ts`) and the spec copy (`spec.ts`, KD-2 below) |
| `harness.rs` | per-case runner and perf lanes, hand vs Pruv (case codes become enums and records here) |
| `run.py` | cases, mutants, structure check, perf smoke |

Not ported: `resolvePolicy` (records of records, `Record<RoleId, ...>` / `Partial<Record<EngineId, ...>>`), and the
`existing` rules copy inside `fillPreset` (`allowedTargets` / `delegationAccounts` records): **the host keeps that
copy**. The port is `fillPreset(id, models, null)`.

## Shapes and entries

Enums `RoleId`, `RoleUse`, `WorkerMode`, `EngineId`, `ModelTier`, `EffortLevel`, `PresetId`, `Frequency`; the
three-state layer fields are `Field { Inherit, Clear, Set(v) }` and `ListField { Inherit, Clear, Set(items) }`
(`undefined` / `null` / value).

| TS | entry | result |
|---|---|---|
| `ROLE_IDS`, `OPTIONAL_ROLES.has`, `ENGINE_IDS` | `role_at`, `role_id`, `is_optional_role`, `engine_id` | RoleId / String / bool / String |
| `appUse`, `roleDefaultMode` | `app_use`, `role_default_mode` | RoleUse / WorkerMode |
| `tierOf(model)` | `tier_of(model)` | ModelTier |
| `pickEffort(level, efforts)` | `pick_effort(Option<EffortLevel>, efforts)` | `Option<String>` |
| `fillSlot(slot, mode, models, avoid)` | `fill_slot(PresetSlot, Option<Example>, WorkerMode, models, Option<EngineId>)` | `Option<RoleTarget>` |
| `fillPreset(id, models, null)` | `fill_preset(PresetId, models)`, `preset_rules(PresetId)` | `Vec<RoleFill>` in `ROLE_IDS` order / `PresetRules` |
| `mergeRoleSlots(base, layers)` | `merge_role_slots(base, Vec<Layer>)` | ids |

- `AvailableModel.efforts?: string[]` is a `Vec<String>` with empty = absent, in hand and Pruv. This is exact:
  `pickEffort` first tests `!efforts?.length`. (`Option<Vec<String>>` inside a Vec element of an entry param is
  refused: LMAPQY-G3 / LMAPV-G1.)
- `PresetSlot.example` is a separate `Option<Example>` argument of `fill_slot` (no preset sets it; the S cases drive it).
- `merge_role_slots` clamps a layer's list length to 2^30 (a bound for the proof, in hand too; it never fires).

## Behaviour split

- Intent: everything the judge compares, incl. the `mid` fallback for `cheap` / `strong`, `otherEngine` avoiding the
  first slot's engine, `pickEffort` exact word first then low → first / high → last / medium → middle.
- KD-2 (bug, judged by spec): `.toLowerCase()` + substring tests are ASCII A..Z in the port. Non-ASCII case (Kelvin
  sign U+212A → `k`, Turkish `İ`, final sigma) differs from Node; those cases are judged by `spec.ts`.
- Accidents kept: an empty effort word is dropped from the target; `example` slots are ported though unused.

## Run

```
python3 run.py                     # structure, cases (rs/rust + rs/llvm), mutants, perf
python3 run.py --only cases        # also: mutants | perf; --seed N --random N --rounds N --sizes M,L
python3 run.py --lair-copy DIR     # lanes without the Lair repo: DIR holds src/shared/role-policy.ts,
                                   # src/logic/role-policy-core.ts and src/shared/contracts.ts at LAIR_COMMIT
```

run.py asserts the three line ranges by number and sha256 and writes `work/lair/{rolepick,spec}.ts`. Cases: tier
names, effort lists × levels, 8 fixed model lists × the slot grid, every preset × model list, fixed merge layers,
2000 random (seed 1), and 56 fixed boundary cases.

## Results

- Structure: 37 fns and 18 types, hand and root.pruv the same (loops, reservations and pushes per fn too).
- Cases: 4639 on rs/rust and rs/llvm, 0 unexplained differences; KD-2 judged by spec: 38.
- Mutants: 18 of 18 killed (15 by cases, 3 rejected by the verifier: `lower_off`, `effort_mid`, `app_use_verify`).
- Perf smoke (PC Linux, main 748db530 + this port, 9 alternating rounds, load about 6; ratio = Pruv / hand; M = 50 models, L = 5000):

| lane | rs/rust M | rs/rust L | rs/llvm M | rs/llvm L |
|---|---|---|---|---|
| tier | 0.66 | 0.71 | 0.68 | 0.77 |
| effort | 0.94 | 0.98 | 1.08 | 1.14 |
| slot | 1.14 | 9.64 | 6.09 | 14.86 |
| preset | 0.79 | 0.91 | 1.66 | 1.55 |
| merge | 1.12 | 1.30 | 0.82 | 0.60 |

Memory: allocations and peak heap equal hand everywhere except rs/llvm `effort` (+1 allocation) and rs/llvm
`slot` / `preset` (allocs 13x to 3400x, peak heap up to 350 KB vs 39 B on `slot` L). Max RSS within 1%.

Causes: rs/rust `slot` is the entry's length check over every string of every model before the body (removing that
line from the generated Rust: 15.3x -> 0.95x on the Mac). rs/llvm `slot` / `preset` is the host-view loader building
new `efforts` / `modes` view arrays on every element read. Gap rows LMAPACW-P1..P10.
