# LMAP-LT delegation input readers

Pruv base `94b2048c` (above `2e90513a`). Lair oracle pinned to `8bd72631`.
The reader and schema lines below refer to `src/backend/inputs/delegation.ts`.

| Kind code | Reader | Lines | Port and verdict |
|---:|---|---|---|
| 1 | `stop-delegation` | 12, 46–49 | `stop_verdict`, two identifiers |
| 2 | `delegation-approval` | 13–18, 50–53 | `approval_verdict`, three identifiers and `decision_code` (1 accept, 2 decline) |
| 3 | `delegation-retry` | 12, 54–57 | `retry_verdict`, two identifiers |
| 4 | `delegation-release` | 12, 58–61 | `release_verdict`, two identifiers |
| 5 | `delegate-direct` | 20–29, 63–71 | `direct_verdict`, shape check, target outcome, and field retention |
| 6 | `delegation-view` | 30–36, 73–77 | `view_verdict`, apply only, with verdict 2 when retaining `skipConflicts` |
| 7 | `delegation-change` | 12, 37–42, 78–88 | `change_verdict`, apply 1/2, undo 3, discard 4, cancel-schedule 5, schedule-apply 6 |
| 8 | `delegation-steer-text` | 43, 90–93 | `steer_verdict`, three identifiers |

Rejection is 0 and an unqualified success is 1 in the ordinary readers.
Direct delegation uses 1 for shape rejection, 2 for a plain target error and
3 for a target wire error. Success is 10 plus the presence mask for role,
mode, folder, continue and timeout (bits 0–4), with bit 5 for the retained target.
Optional field states are absent, null, expected type and wrong type (0–3).
The view/apply skip states are absent, true, false and other (0–3).
The action lookup uses 1–5 in source order. Unknown actions and kinds use code 0.

The six byte and length helpers come from [viewinput](../viewinput/root.pruv).
The identifier regex is at `src/backend/requests/common.ts:71`. The ID schema
and `fits` are at `src/backend/inputs/common.ts:89–94`. Task, folder and version
are capped at 20,000, 4,096 and 200 UTF-16 units respectively. Only version
requires at least one unit. The folder cap and schema come from
`src/backend/inputs/common.ts:42,119`. Role codes are in the order of
`ROLE_IDS` at `src/shared/role-policy.ts:9` (LMAPLI-P1). Timing smoke covers
`task_ok` at 20,000 units, `role_code` and a tiny undo verdict (LMAPJE-P1 /
LMAPKR-P1 shape). Hand Rust walks bytes as `u8` with `usize` positions.

## Scope and contracts

The host handles unknown values, kind dispatch, building returned objects,
`parseDelegateTarget`, message text and timeout number classification. The
judge uses real Valibot with the pinned schemas and readers, with stubs for
the host calls. Scheduling and import item indexing belong to
[schedulein](../schedulein/README.md). None of these eight readers uses a
nullable schema. Cases exercise missing, null and wrong-type values.

No known verdict differences. The wire encodes isolated UTF-16 surrogates
as U+FFFD for the Rust/Pruv inputs. This preserves the judged unit counts
and identifier rejection. The Node oracle still receives the original string.

Contract gap (LGCF-E1, LMAPKF-C1) at [root.pruv:43](root.pruv#L43),
[120](root.pruv#L120), [128](root.pruv#L128), [136](root.pruv#L136),
[221](root.pruv#L221) and [247](root.pruv#L247). The length contracts fix the
ASCII boundaries and guarantee acceptance when the UTF-8 byte bound suffices.
They do not give the full exact unit count for multibyte text. The Node
cases judge the multibyte boundaries and their effects on reader verdicts.

## Running

Use Python 3, rustc, and Node with `node:module.stripTypeScriptTypes`. The
Pruv lanes also use a built `pruvc` (`PRUVC_RS` can select it) and LLVM tools.
On a machine with the pinned Lair Git object and installed Valibot, create
a portable copy as follows. The default cases lane creates an equivalent
temporary copy when `--lair-copy` is omitted.

```sh
python3 bench/l3/delegatein/run.py --make-lair-copy DIR
```

```text
DIR/
  src/backend/inputs/delegation.ts
  src/backend/inputs/common.ts
  src/backend/requests/common.ts
  src/shared/role-policy.ts
  valibot/index.mjs
```

The source files come from `git show 8bd72631:<path>`. The last file comes
from Lair's `node_modules/valibot/dist/index.mjs`. The judge asserts the
selected source ranges line by line before stripping types and loading
them. With this copy, the judge needs no Lair checkout or Lair node_modules.

```sh
python3 bench/l3/delegatein/run.py --only cases --hand-only
python3 bench/l3/delegatein/run.py --lair-copy DIR --only cases
python3 bench/l3/delegatein/run.py --lair-copy DIR --only mutants
python3 bench/l3/delegatein/run.py --only perf --rounds 3
```

`--seed` and `--random` control the generated random cases. The default
settings are seed 2026 and 250 random cases in addition to the fixed matrix.

## Results

Run on the PC Linux lane (`linuxrun.sh`), 3,452 cases per lane, seed default.

| Lane | Cases | Unexplained |
|---|---:|---:|
| rs/rust hand | 3,452 | 0 |
| rs/rust Pruv | 3,452 | 0 |
| rs/llvm hand | 3,452 | 0 |
| rs/llvm Pruv | 3,452 | 0 |

All six mutants were killed: the verifier rejected five, and the Node cases
caught the supplementary-character mutant (eight unexplained cases).

Timing is smoke only (5 rounds, smoke, PC Linux), Pruv/hand. Every cell is
at or below 1.0x, so nothing is owed to REMEAS-n beyond the usual full
re-measurement.

| Cell | rs/rust | rs/llvm |
|---|---:|---:|
| task_ok L | 0.92x | 0.93x |
| role_code | 0.98x | 0.84x |
| tiny change verdict (LMAPJE-P1) | 0.90x | 0.92x |
