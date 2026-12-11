# LMAP-ALE · Command stall gate

| Entry | Hand Rust and Pruv shape |
|---|---|
| `probe_due` | Three by-value binary64 inputs and a bool result. Subtract before the strict comparison. |
| `is_stalled` | Seven by-value binary64 inputs and a bool result. Three short-circuit comparisons, each after its own subtraction. Both elapsed limits are inclusive and the CPU comparison is strict. A negative CPU delta can pass. |

Neither entry traverses, copies aggregates, or allocates. The host checks title eligibility first and reads the table only when needed. It keeps process membership, sample history, PID-set resets, baseline selection, watch removal, termination and notices. The due check uses the pre-read clock. The stall check uses the later clock after the PID-set reset and missing-baseline exits.

Run `python3 bench/l3/commandstallgate/run.py --inspect` with the release compiler or set `PRUVC_RS`. The judge uses Node's built-in TypeScript stripping and synthetic clocks and process adapters. It checks the full `src/backend/stalled-commands.ts` SHA-256 at Lair `a72d4253d93aaa32c1b320870041bf4ed9f6e91c` in either Git mode (`LAIR_REPO`) or `--lair-copy` mode. The default seed is 30901. It checks predicates independently and replays each lane's predicate answers against the complete watcher traces. After the structural comparison, `--bench 5` enables alternating smoke runs on prepared predicate cases.
