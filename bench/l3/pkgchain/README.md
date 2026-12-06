# LMAP-HZ package chains

This bundle ports the file panel's package folding and read invalidation from
Lair commit `8bd72631`. Pruv base: `1d77144f` (descends from `b8655471`).

| Lair source | Port |
| --- | --- |
| `src/renderer/files-panel.ts:78,87` | `chain_max`, source-root suffix constants |
| `files-panel.ts:105–116` | `touches`, `changed_since`, `note_changed` |
| `files-panel.ts:474–488` | `is_source_root`, `under_source_root`, `listing` |
| `files-panel.ts:491–529` | `only_dir`, `chain_of`, `extended_chain`, `chain_end`, `chain_label` |
| `src/shared/project-files-types.ts:5` | Entry kinds and skip flags |

`hand/pkgchain.rs` is the Rust reference. `root.pruv` and `pruv.json` define
the proof-checked port. `judge.mjs` asserts each pinned TypeScript line
against the snapshot before executing the excerpts with local cache maps,
package mode, and sequence counters. `harness.rs` translates the fixture
wire format and calls both implementations. `run.py` builds and compares
them and checks the mutants.

## Host representation and structure

The host flattens listings and entries into parallel slices. Listing and
entry indexes use `-1` for absence. Entry kind codes are directory 0, file
1, and link 2. Child and prefetch indexes refer to the same listing table;
a child hit takes precedence even if the listing signals an error.
The host maps returned entry indexes back to paths and uses the original
`from` for an absent chain end.

For invalidation, the host interns bases in the changed-key table and
passes their slots alongside the paths. Generation zero represents an
absent key. Each invocation is passed the old counters and returns the new
read counter. The host advances the change counter once per invocation.
The Pruv contracts bound the counters within the JavaScript safe integer
range, accept up to one million paths and read keys per invalidation, and
bound labels to a chain of up to 20 entries with names of up to one million
UTF-8 bytes each.

Both ports walk the same borrowed tables. They create one reserved index
vector per chain operation and one growing string for a label. The
extended walk carries an entry index and borrows the current path for the
iteration. Text walks are allocation-free. Hand Rust uses `u8` byte
values and `usize` byte offsets; Pruv string indexing uses `i64` bytes and
offsets (LMAPEV-P1 family). LLVM exposes owned string results as
`PruvOwned<u8>`; the harness consumes that result as bytes.

## Known difference and gap rows

| Row | Impact |
| --- | --- |
| KD-1 | Lair applies Unicode lowercase; the ports fold only ASCII. The independent normalization and suffix spec judges Kelvin-sign cases and the judge asserts the direction of each divergence. |
| LMAPHM-G1 | The LLVM backend rejects the public `note_changed` entry with read `Vec<String>` and inout slices (`codegen/unsupported_type`). The runner gives it private visibility on LLVM, skips its Pruv comparisons, smoke cell, and prune mutant, and still compares hand Rust against Lair. |
| LMAPGI-G1 | Labels use a single owned builder over indexed borrowed names, as planned. |
| LMAPGH-P1 / LMAPHS-P1 | `chain_of` checks its entry `requires`, including two element `forall`s over the listing tables, at run time on every call; hand Rust has no such check. See the smoke section (related: LMAPEN-P1). |
| LMAPEK-P1 | The rs/rust string-element length-check family applies to borrowed vector reads. The smoke runs do not isolate that overhead. |

## Run

Requires Node with `stripTypeScriptTypes` (tested with Node 26), Python 3,
Rust, and Clang for LLVM. The runner builds the checkout's release
compiler with Cargo offline unless `PRUVC_RS` points to a built compiler.
Set `CLANG` to select a Clang executable or `LAIR_REPO` to locate the Lair
checkout. Temporary generated files are scoped to the benchmark folder.

```sh
python3 bench/l3/pkgchain/run.py
python3 bench/l3/pkgchain/run.py --lair-copy /path/to/snapshot --bench 3
```

For `--lair-copy`, the only required snapshot file is the complete
`src/renderer/files-panel.ts` at `8bd72631`, stored at that relative path
so the source line assertions keep their meaning. The runner can use
`--backend rust` or `--backend llvm` to select one backend. The default
seed is 1 with 600 random iterations. Boundaries cover 19/20/21 chain
entries, 200/201 live changed keys, the strict sequence cutoff, root path
normalization, leading slashes, and empty names.

## Verification on PC Linux

`run.py --lair-copy --bench 5` checked 4,556 hand cases per backend, of which
100 were KD-1 (non-ASCII lowercase, U+212A). rs/rust checked all 4,556 Pruv
cases, with zero unexplained differences and 5/5 mutants killed (two at proof
time: prefix separator and child precedence; three by the oracle). rs/llvm
checked 4,386 Pruv cases, with zero unexplained differences and 4/4 mutants
killed. The 170 unavailable Pruv cases all call `note_changed` (LMAPHM-G1).

## Smoke, PC Linux

Five rounds on a loaded host, Pruv/hand elapsed-time ratio. These are not
counted measurements and there is no performance gate; the target stays hand
Rust 1.0x.

| Cell | rs/rust | rs/llvm |
| --- | --- | --- |
| chain_of L | 1.379, smoke only, owed to REMEAS-n | 1.955 (rerun 2.01), smoke only, owed to REMEAS-n; off the gate |
| is_source_root L | 0.537, smoke only | 0.609, smoke only |
| note_changed L | 1.126, smoke only, owed to REMEAS-n | off (LMAPHM-G1) |
| chain_label M | 1.210, smoke only, owed to REMEAS-n | 1.295, smoke only, owed to REMEAS-n |

### chain_of cause

Both backends check the `chain_of` entry `requires` on every call, including
two element `forall`s over the 1,344-row tables; rs/llvm runs them as i128
quantifier loops. Hand Rust has no such check (LMAPGH-P1 / LMAPHS-P1). On
rs/llvm, one seven-round comparison redirected the two calls in the emitted
`.ll` from `chain_of__pruv_entry` to `chain_of__pruv_body`:

| rs/llvm | hand | Pruv | Pruv/hand |
| --- | ---: | ---: | ---: |
| entry checks included | 1045.0 ns | 2102.3 ns | 2.01x |
| entry checks skipped (diagnosis only) | 1023.0 ns | 316.8 ns | 0.31x |

rs/rust has the same run-time checks, but their cost was not measured by
removing them there. The `requires` stays because the index proofs need it.
Why the unchecked body is faster than hand Rust was not investigated.
`chain_label` also has an element `forall` on name lengths; its share of that
cell was not isolated (the smoke cell has four names).

## Perf (PC Linux, REMEAS-6, K=5) — superseded by REMEAS-10 below

Measured 2026-12-06, tree df12298f (main 901fe8c7 plus the lairimport harness line), `bench/l3` perf mode of run.py, 15 rounds where the harness takes a round count; WSL 1-min load 12.4-21.6 at run start (loaded: 5 of 5 runs started above 8). Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These numbers replace the earlier ones above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | chain_of L | 1.393 (1.381-1.412) | over hand in every run |
| rs/rust | is_source_root L | 0.533 (0.528-0.538) | at or under hand |
| rs/rust | note_changed L | 1.122 (1.063-1.135) | over hand in every run |
| rs/rust | chain_label M | 1.246 (1.229-1.294) | over hand in every run |
| rs/llvm | chain_of L | 2.000 (1.985-2.019) | over hand in every run |
| rs/llvm | is_source_root L | 0.615 (0.603-0.627) | at or under hand |
| rs/llvm | chain_label M | 1.338 (1.324-1.370) | over hand in every run |

## Perf (PC Linux, REMEAS-10, K=5)

Measured 2026-12-06 on main 2e90513a, perf mode of run.py with 15 rounds; WSL 1-min load 4.3-7.2 at run start. Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These numbers replace the earlier smoke figures above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | chain_of L | 1.447 (1.437-1.947) | over hand in every run |
| rs/rust | is_source_root L | 0.556 (0.467-0.564) | at or under hand |
| rs/rust | note_changed L | 1.009 (0.987-1.018) | noise band (over median) |
| rs/rust | chain_label M | 1.284 (1.258-1.291) | over hand in every run |
| rs/llvm | chain_of L | 2.072 (2.045-2.109) | over hand in every run |
| rs/llvm | is_source_root L | 0.632 (0.627-0.633) | at or under hand |
| rs/llvm | chain_label M | 1.376 (1.347-1.406) | over hand in every run |

## After GAP-SEAL-1 (sealed `Tree`)

The eight integer tables (`first`, `count`, `error`, `dropped`, `kind`, `skip`, `child`, `pre`) go into one sealed record `Tree` (R-6f-20), checked once by `tree_new`; `only_dir`, `chain_of`, `extended_chain` and `chain_end` take it by read next to the read `paths: Vec<String>` (only the O(1) `len(rows.kind) == len(paths)` stays at the entry). `note_changed` and `chain_label` are untouched. The hand side has the same `Tree` newtype built once.

PC Linux, `run.py --lair-copy --bench 11` (one run; a second and third run were cut by the 10-minute tool limit): rs/rust 4556 hand / 4556 Pruv cases, 0 unexplained, 5/5 mutants killed; rs/llvm 4556 / 4386 cases (170 `note_changed` cases off, LMAPHM-G1), 0 unexplained, 4/4 mutants killed.

| Cell | rs/rust | rs/llvm |
| --- | --- | --- |
| chain_of L | 0.293 (0.279-0.397) | 0.293 (0.280-0.309) |
| is_source_root L | 0.568 | 0.632 |
| note_changed L | 1.126 (1.075-1.268), unchanged | off (LMAPHM-G1) |
| chain_label M | 1.292 (1.242-1.403), unchanged | 1.374 (1.253-1.443), unchanged |

`chain_of` was 1.38x / 2.01x before sealing, so the entry checks were the cause. `Tree` construction cost (eight copies) is not measured by a separate cell; the timed loop builds it once. Memory is not measured by this harness.

