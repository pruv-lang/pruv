# LMAP-KD · Port owner parsing

This benchmark ports `parseLsof` (lines 30–43) and the output parsing loop of
`lookupWindows` (lines 56–62) from Lair's `src/remote/port-owner.ts` at
`8bd72631`. The Windows identity formatter implements the loop's inline
`user` expression. Process execution, the PowerShell script, platform and
environment reads, identity lookup, pending requests and errors stay in Lair.

| File | Role |
| --- | --- |
| `hand/portowner.rs` | Hand Rust implementation with byte slices and `usize` cursors |
| `root.pruv`, `pruv.json` | Same implementation shape and the Pruv project manifest |
| `judge.mjs` | Source pin, known-difference specs, exact offsets and deterministic case generation |
| `harness.rs` | Calls each entry and prints its result or measures timing and allocations |
| `run.py` | Structure check, verified builds, output comparison, five mutants and timing |

`parse_lsof` returns groups of five integers with the PID, two name offsets and
two user offsets. `parse_windows` returns groups of seven with the PID and
pairs of name, domain and user offsets. Offsets are half-open UTF-8 byte
ranges into the input. Empty and missing values use `0,0`. The Windows name
span excludes one trailing ASCII case-insensitive `.exe`. A domain span is
retained when a domain exists and the user is empty. `windows_user` emits an
empty string for an empty user. Otherwise it builds the folded identity with
one reserved string and copies runs between uppercase ASCII bytes.

## Run

Use a TypeScript-capable Node (22.18+), Python 3, Rust, Clang and the existing
Pruv compiler. From the repository root:

```sh
export PRUVC_RS=/Users/spica4345/Projects/pruv/pruvc-rs/target/release/pruvc
python3 bench/l3/portowner/run.py --only cases
python3 bench/l3/portowner/run.py --only mutants
python3 bench/l3/portowner/run.py --only perf --rounds 4
```

`--only judge` runs the Node oracle and structure check. `--random N` generates
N cases per entry in addition to fixed boundaries. The defaults are
`--random 100 --seed 1`. On another machine, supply
`--lair-copy DIR` with the pinned file at `DIR/src/remote/port-owner.ts`.
The judge checks the copied lines individually and writes temporary
`lair.ts`, `spec.ts` and one spec per rule with that rule reverted.
`RUSTC`, `CLANG`, `PRUV_RUNTIME` and `RUST_LINKER` can select local tool paths.
The LLVM harness borrows slices directly from the generated owned results.

## Known differences

| Rule | Difference from the pinned source | Affected default cases |
| --- | --- | ---: |
| KD-1 | lsof retains an empty PID as zero and accepts 1–15 ASCII digits. Other PID text flushes the active record and opens no record. Lair uses JavaScript `Number` and opens a record even for NaN. | 67 |
| KD-2 | Windows skips PID fields longer than 15 digits. Lair accepts any nonempty ASCII digit sequence. | 47 |
| KD-3 | Windows identities fold ASCII A–Z only (LMAPCF-G1 family). Lair uses Unicode `toLowerCase()`. | 94 |

Counts compare the full edited spec with each one-rule reversion, so one
case can count toward multiple rules. For parser results the judge
independently locates exact byte ranges, then checks their projected
fields against the edited source before using them as expectations.

## Contracts and verification

Both compiler back ends proved the parser group sizes, nonnegative PIDs,
and ordered, in-range span endpoints. Both parsers pin an empty input
and all output values for a minimal record (`p` on lsof and `0` on
Windows). The formatter proves both length cases. The entry length
preconditions bound vector and string growth to the language's collection
limits. There are no per-element input preconditions. The contracts cover
these properties. The oracle checks complete outputs, including exact ranges
and identity text.

Default cases had zero unexplained differences across hand, rs/rust and
rs/llvm (335 cases each). Five mutants were killed in each lane. The
uppercase mutant was rejected by proof in both Pruv lanes. Structure
comparison reported zero differences after removing proof-only syntax
and mapping Pruv's byte views and builders to the equivalent Rust forms.
An additional run through `--lair-copy --random 800 --seed 42` found
zero unexplained differences on 2,435 cases in each lane.

## Smoke performance (smoke, PC Linux)

Five-round medians in ns/call and allocation or reallocation events per
call, base `24a2956d`, hand and Pruv on the same PC Linux (WSL) lane.
Checksums agreed for every cell. These are smoke timings only; counted
numbers are owed to a quiet REMEAS run.

| Backend | Cell | Hand ns | Pruv ns | Pruv / hand | Allocs (both) |
| --- | --- | ---: | ---: | ---: | ---: |
| rs/rust | lsof M · 5 processes | 96.6 | 103.5 | 1.07 | 4 |
| rs/rust | lsof L · 500 processes | 5586.0 | 6300.1 | 1.13 | 11 |
| rs/rust | Windows M · 5 processes | 161.5 | 161.7 | 1.00 | 5 |
| rs/llvm | lsof M · 5 processes | 101.7 | 107.8 | 1.06 | 4 |
| rs/llvm | lsof L · 500 processes | 6551.2 | 6383.9 | 0.97 | 11 |
| rs/llvm | Windows M · 5 processes | 165.2 | 147.8 | 0.89 | 5 |

No cell reached 1.5x. The three cells above 1.0x have no isolated cause.

## Perf (PC Linux, REMEAS-10, K=5)

Measured 2026-12-06 on main 2e90513a, perf mode of run.py with 15 rounds; WSL 1-min load 8.2-11.1 at run start (loaded: 5 of 5 runs started above 8). Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These numbers replace the earlier smoke figures above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | lsof-M | 0.987 (0.984-0.996) | at or under hand |
| rs/rust | lsof-L | 0.950 (0.944-0.952) | at or under hand |
| rs/rust | windows-M | 0.958 (0.949-0.966) | at or under hand |
| rs/llvm | lsof-M | 1.032 (1.024-1.036) | over hand in every run |
| rs/llvm | lsof-L | 1.104 (1.065-1.114) | over hand in every run |
| rs/llvm | windows-M | 0.974 (0.966-0.978) | at or under hand |
