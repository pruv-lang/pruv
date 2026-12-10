# LMAP-FX / LMAP-YH: context cap verdicts

The pure verdicts of Lair `src/backend/context-cap.ts` and `src/shared/context-limits.ts`, ported from Lair commit `dc75b47387aa08588e86098859d61bbf3e1d59a4` (`dc75b4738`). `hand/ctxcapjudge.rs` and `root.pruv` use the same types, branches, scan directions and borrowed inputs.

Types: `Stored { Inherit, Off, Tokens(u64) }` (Lair `AutoCompactTokens | 0 | undefined`), `Layer { parent: Option<usize>, stored: Stored }`, `Percent { P50, P70 }`, `BodyKind { Tokens, Percent }`, `Level { Ok, Over, Cap }`.

| Entry | Result |
| --- | --- |
| `context_cap_tokens`, `auto_compact_default` | 250000, 150000 |
| `legacy_percent_0`, `legacy_tokens_0`, `legacy_percent_1`, `legacy_tokens_1` | 50↔150000, 70↔250000 (percent is the phone wire number, `i64`) |
| `session_layer` | the first explicit value on the conversation, then on each ancestor, else the project's value |
| `effective` | the layer, else the global value, else 150000; `None` means off |
| `to_phone`, `from_phone` | legacy percent conversion; `None` stays `None`, an unlisted value (200000 included) maps to the first row |
| `of_request` | a token request returns its tokens, a percent request is converted through the legacy table |
| `context_level` | `Ok`, `Over` (at or over the compaction threshold), `Cap` (at or over the cap); the cap wins |
| `last_exec` | last index with execution info |
| `last_max` | last index in the same slot with execution info and a numeric max |
| `compacted_already` | true if, in the same thread, the last non-summary record is after the given request or is a failed auto compaction |
| `at_cap` | eligibility for a restart at the cap |
| `after_compaction` | whether, after an auto compaction completed or failed, cap restart eligibility should be evaluated |
| `cap_fast_reject` | true when the cap is known not to be reached without a full re-measurement |
| `cap_full` | true when the host measurement exists and is at or over the cap |
| `drain_now` | true if the start succeeded and the run is already inactive |

## Structure against hand Rust

Same types and the same 20 functions in the same order, one for one; 0 structural differences.

## Host contract and differences

The host projects records into columns in the same order. JS numbers are assumed to be integer values that can be passed exactly; token counts are never negative. Strings are compared as raw UTF-8. The host passes valid string IDs (a lone surrogate has no UTF-8 form and stays host-side).

Layers: for a conversation target the host gives every session id one index, builds `chain` with each session's stored value and parent index (`None` for no parent or a parent id `sessionById` does not find; an index outside the chain is treated the same way), and passes the stored value of `policyProject(session, projects)` as `project`. The walk takes at most `len(chain)` steps, which visits every distinct node on the path, so it stops where Lair's repeated-id check stops, without a set or an allocation. For a project target the host passes the project's value straight to `effective` as the layer; with no target the layer is `Inherit`. There is no port function for either.

`of_request` takes the body kind and the two possible fields; the host fills the one the kind names.

For `contextReading`, the host calls `restartLengthOf` using the last execution index. If there are tokens, it takes the last max index from the columns filled for that execution's slot and reads the max itself. With no tokens or no max, the host returns null. When `cap_fast_reject` is false, the host judges the `restartLengthOf` measurement with `cap_full`. The restarting set, `begin`, `drain`, `live`, `isActive`, error handling, logging and dependency callbacks stay in the host. When `after_compaction` is true, the host goes on to evaluate `at_cap`. `restartLengthOf` and `policyProject` are not ported here.

**KD-1**. Lair's record input cannot have parallel columns of different lengths. The port's host contract defines that on a length mismatch `last_max` returns `None`, and `compacted_already` and `cap_fast_reject` return false. The judge checks this contract separately.

## Running

```sh
python3 bench/l3/ctxcapjudge/run.py            # reads the pinned files with `git -C $LAIR_REPO show`
```

On a machine without a usable Lair repository, extract the pinned files first and pass the directory (never commit it):

```sh
python3 work/gapfix14c7/prep_lair_copy.py bench/l3/ctxcapjudge
bash work/gate/linuxrun.sh -C "$PWD" -- 'python3 bench/l3/ctxcapjudge/run.py --lair-copy bench/l3/ctxcapjudge/gapfix14c7_lair'
rm -rf bench/l3/ctxcapjudge/gapfix14c7_lair
```

The judge (Node 26) checks each pinned file's line count and sha256 prefix, strips types and module declarations, and runs the Lair functions (the private `layerStored` too) with fake measurements and dependencies; `policyProject` is a stub that looks the project up by id. Boundary values, fixed cases and seeded random cases are fed identically to the hand-written Rust and to rs/rust and rs/llvm.

`--only cases|mutants|perf` limits the run. The mutant step verifies the original first, then catches each mutant by proof rejection or verdict mismatch. The perf smoke scans 100,000 compaction records and 10,000 cap records to the end, calls the context level verdict 1,000,000 times, and walks chains of 1 / 8 / 64 sessions 1,000,000 times each. Hand-written Rust and Pruv run in separate alternating processes; it prints median time, allocations, peak heap and max RSS. Performance is not a pass condition; formal measurement belongs to REMEAS-n.

## Results (LMAP-YH, PC Linux, 2026-12-10, tree a45541ec + this change)

- Cases: 14,879 (seed 1; 294 of them fixed: control characters, empty input, self / cyclic / missing parents) against the pinned Lair source. Hand-written Rust and Pruv pass all of them on rs/rust and rs/llvm, with 0 unexplained differences.
- Mutants: 12/12 killed on both back ends (8 by proof rejection, 4 by the cases).
- Perf smoke (5 alternating processes, 15 rounds each, Pruv / hand; smoke only, owed to REMEAS-n). Allocations and peak heap are 0 / 0 in every cell.

| Cell | rs/rust | rs/llvm |
| --- | --- | --- |
| `compacted_already`, 100,000 | 0.900 | 1.004 |
| `cap_fast_reject`, 10,000 | 0.893 | 1.096 |
| `context_level`, 1,000,000 calls | 0.908 | 1.034 |
| `session_layer` chain 1, 1,000,000 calls | 1.108 | 1.625 |
| `session_layer` chain 8 | 0.988 | 1.285 |
| `session_layer` chain 64 | 1.352 | 1.375 |
| max RSS | 1.000 | 1.012 |

Every cell over 1.0x has a gap row (LMAPYH-P1..P9). On rs/llvm the chain cells pay the per-element host view of `Vec<Layer>` and, for the one-node chain, the enum packing at the entry (read from the generated bindings, not profiled). On rs/rust the loop of `session_layer` compiles to the same instructions as the hand-written one on x86 and arm64.
## Gap rows applied

- LMAPAL-G2: constants are exposed as functions.
- LMAPAM-P1: records with string fields are projected into parallel columns.
- LMAPFA-G1: `Vec<String>` elements are passed directly to `string_eq`.
- LMAPEU-J1: the hand-written and Pruv implementations are each checked against the Lair verdicts.
- K14G2-S1: a `Vec<String>` parameter next to other `Vec` parameters is `&[String]` on rs/llvm; the same harness line serves both back ends.
