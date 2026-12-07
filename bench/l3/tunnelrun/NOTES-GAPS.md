# Step 0 redesign

- Kinds are enums on both sides: `Code` (35 screen codes), `TunnelCode` (those plus the 7 ssh codes `auth hostkey refused timeout forward negotiate other` and `spawn not-ready exited`), `RunState`, `PublicCheck`, `TunnelStateName`, `Mode`, `Stage`, `Via`, `WantKind`. `Ok` and `None` are reserved words, so the check variant is `Good` and "absent" is `Option::None`.
- `Option<enum>` works as an entry param, a struct field and a result (`to_run_code`, `Info.code`, `WantFacts.mode`/`via`), so no `Absent` variants were needed.
- Struct params and results (`Info`, `Event`, `WantFacts`, `Want`, `Effects`); the host maps them to its calls. The decision of what the event does (which calls, which info) lives in `root.pruv`.
- The kebab-case names and the packets exist only in the harness.
- Not ported (host): the account and snapshot reads, the timer and probes, the manager, `id`/`disposed` guard, async connection read, `log`, tunnel id and hostname strings.

# Known differences

| ID | Detail | Cases |
|---|---|---:|
| LMAPRN-C1 | `connections` and `port` are `u32` in hand and `i64` in Pruv (copied and compared, no arithmetic, no `requires`). The corpus feeds `0..=4294967295`; negative values are not judged. Node exit codes can be negative signals, so a host that passes one validates it first. | 0 |
| LMAPRN-C2 | `event_effects.start_poll` says "start the poll timer if absent"; the judge pre-sets the timer in half of the `onTunnelState` cases, and the harness reports `start_poll && !timer` for both lanes. | 0 |

# Compiler gaps

| ID | Detail |
|---|---|
| LMAPRN-G1 | `u32`/`usize` entry fields are not taken on rs/llvm (R-6p-21 family): `i64` with host conversion. |
| LMAPRN-G2 | rs/llvm marshals every enum, `Option` and struct entry through an `i64` array in the Rust binding (`pruv_abi_*__typed`): per-field `match` on the way in and out. This is the cause of the LMAPRN-P1 cells (see GAPS). |
| LMAPRN-G3 | An entry `requires` on a struct field becomes a run-time check in the rs/rust wrapper (4 `i128` compares + panic strings in `same_info`); it cost `same_info` 1.49x on rs/rust, so entries that only copy or compare an integer carry no `requires`. |
