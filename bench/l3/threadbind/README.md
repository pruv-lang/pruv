# threadbind

Port of the engine thread binding and handoff summary plan decisions from Lair `85998d42`.
`hand/threadbind.rs` and `root.pruv` declare the same functions in the same order. The Node judge
checks the imports of the pinned sources, copies their lines into a temporary TypeScript module and
supplies test stand-ins for the external dependencies only.

| Pruv function | Lair file and lines |
| --- | --- |
| `external_forks_limit`, `bind_verdict`, `fork_keep` | `src/backend/engine-thread-binding.ts` 10-27 |
| `thread_input_flags`, `compact_gate` | same file 30-43 |
| `without_usage_total` | same file 56-59 |
| `cost_base`, `cost_write`, `usage_delta`, `write_back` | same file 61-77 |
| `handoff_reason` | `src/backend/summary-plan.ts` 22-29, 40-44 |
| `last_sent` | same file 30 |
| `summarizes_thread` | `src/logic/records.ts` 15-17. Hand Rust and Pruv (with its `CLAUDE` constant) are copied unchanged from [threadslot](../threadslot/). |
| `plan_choice` | `src/backend/summary-plan.ts` 32-44 |

## Running

Run from the repository root. Needs Node 22.6+, Python 3, rustc, Z3, the Pruv Rust compiler and
clang for the LLVM backend. `PRUVC_RS`, `RUSTC` and `PRUV_CLANG` point at installed tools.

```sh
python3 bench/l3/threadbind/run.py --lair-copy /path/to/lair-at-85998d42
python3 bench/l3/threadbind/run.py --smoke --rounds 5
```

Without `--lair-copy` the judge reads the sources from the local Lair repository with
`git show 85998d42:<path>`. The default run compares cases, runs the performance smoke and checks
mutants; `--only hand|cases|mutants|perf` picks one step and `--smoke` means `--only perf`.
`--seed` defaults to 1 and `--random` to 4,000 random inputs, each producing rows for several
functions.

## Host boundary

- Engine codes are indices into Lair `ENGINE_IDS` (Claude is 1, no engine is -1). The host resolves
  the thread slot, account, capability and imported flag. The order of capability calls, object
  spreads, model and account choice and localisation stay in the host.
- Binding and write-back test whether a string is present, including the empty string. Choosing the
  cost and usage base follows JavaScript truthiness, so the host treats an empty string as absent;
  `same_id` is the host's `===` result.
- `fork_keep` returns the indices of the old forks to keep (at most 19, none equal to the new id),
  **newest first**. The host collects those entries, reverses them and appends the new id. Copying
  the source object, passing `threadId` and `rewind` through and updating the binding are also host
  work.
- Money stays in the host: `total >= base` and the six-decimal rounding (LG20-L1).
- Usage is passed as `[input, cached, output, cacheWrite]`, with 0 for a missing optional field.
- `summaryPlanOf` reason codes carry no wire text; the host builds the text and engine names.

## Known differences (host duties)

- `usage_delta` takes four non-negative integers. Fractional, negative or unsafe-integer token
  counts, which JavaScript would accept, must be handled by the host.
- String comparison covers strings representable in UTF-8. Unpaired UTF-16 surrogates are the
  host's to handle.

## Results

PC Linux, 2026-12-05: hand/Node, rs/rust and rs/llvm each 44,235 rows with 0 differences; 6/6
mutants rejected by the verifier with counterexamples.

`fork_keep` walks the list once from the back and stops at 19 kept entries. A single walk keeps the
loop invariants inductive and the exact selection contract verifies.

## smoke, PC Linux

Medians of 5 alternating rounds (20 logical CPUs, 1-minute load about 4.5). The ratio is the median
of the per-round Pruv/hand ratios. Smoke only, not a gate.

| Cell | Work per round | Backend | hand Rust ns/call | Pruv ns/call | Ratio |
| --- | --- | --- | ---: | ---: | ---: |
| `usage_delta M` | 1,000,000 calls | rs/rust | 14.3 | 14.4 | 1.016x |
| `usage_delta M` | 1,000,000 calls | rs/llvm | 14.1 | 8.9 | 0.633x |
| `last_sent L` | 100,000 turns, 1,000 calls | rs/rust | 33,931.4 | 34,553.8 | 1.006x |
| `last_sent L` | 100,000 turns, 1,000 calls | rs/llvm | 34,918.1 | 33,213.1 | 0.945x |
| `fork_keep M` | 20 forks, 100,000 calls | rs/rust | 34.9 | 38.0 | 1.088x |
| `fork_keep M` | 20 forks, 100,000 calls | rs/llvm | 36.2 | 51.6 | 1.426x |

Cells over 1.0x are smoke only, owed to REMEAS-n. `fork_keep M` on rs/llvm had one round at
1.547x; its cause has not been split out.

## Perf (PC Linux, REMEAS-3, K=5)

Measured 2026-12-05 on tree b8655471, `run.py --only perf` with 15 rounds per run; WSL 1-min load 4.8-6.7 at run start. Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These counted numbers replace the earlier Mac and smoke numbers above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | usage_delta M | 1.003 (1.000-1.021) | noise band (over median) |
| rs/rust | last_sent L | 1.007 (0.992-1.008) | noise band (over median) |
| rs/rust | fork_keep M | 0.970 (0.967-0.971) | at or under hand |
| rs/llvm | usage_delta M | 0.618 (0.617-0.651) | at or under hand |
| rs/llvm | last_sent L | 1.037 (1.034-1.041) | over hand in every run |
| rs/llvm | fork_keep M | 1.186 (1.184-1.235) | over hand in every run |
