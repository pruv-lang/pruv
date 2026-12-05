# importsum

`summary_rows_new` validates the input columns once and stores them in `SummaryRows`.
`confirmed_record` and `state_for` borrow the record. Each lane constructs it once inside each timed
round, including the cost of preparing owned inputs. The three state lookups share the summary and
confirmation columns while varying the thread slots. State cases supply a false-filled has_text
column, which state_for does not read. The sealed record entry uses the Rust backend. Earlier
measurements below describe the previous entry shape.

The imported-history summary verdicts of Lair commit `85998d42`, `src/logic/import-summary.ts`.

| Lair function | Rust and Pruv | Result |
| --- | --- | --- |
| `importedLeftFor` | `imported_left` | whether the imported history lies outside the target engine or account |
| `importSummaryRecord` | `summary_record` | index of the last summary that is not discarded |
| `importSummaryStateFor` | `state_for` | `[state, index]` |
| `confirmedImportSummary` | `confirmed_record` | index of the last completed summary confirmed for the target |

| File | Role |
| --- | --- |
| `hand/importsum.rs` | hand Rust baseline, written first |
| `root.pruv`, `pruv.json` | the port with the same control flow and allocation points, and its manifest |
| `judge.mjs` | asserts the pinned source lines, produces expected values and per-field inputs from the Lair functions |
| `harness.rs` | calls hand Rust and Pruv, prints cases, runs the alternating smoke timings |
| `run.py` | generates inputs, builds, compares, runs mutants and smoke |

## Run

From the repository root. Node must support `stripTypeScriptTypes`. The Pruv builds need a `pruvc` binary
(`PRUVC_RS` selects one) and `rustc`.

```sh
python3 bench/l3/importsum/run.py                        # cases, smoke and mutants
python3 bench/l3/importsum/run.py --only cases
python3 bench/l3/importsum/run.py --only mutants
python3 bench/l3/importsum/run.py --smoke --rounds 3
python3 bench/l3/importsum/run.py --only hand
```

`--seed` and `--random` change the random cases. Without a Lair checkout, pass `--lair-copy DIR` with a folder holding
`src/logic/import-summary.ts`, `src/logic/records.ts` and `src/shared/contracts.ts` of that commit.

## Port details

- An engine is its position in `ENGINE_IDS`. Index `-1` means no record. States `0-4` are `off`, `none`, `running`,
  `ready`, `confirmed`. Input record statuses `0-2` are `running`, `completed`, anything else.
- The source is compared in place, as UTF-8 bytes after the first colon (the whole string when there is none).
  `target_of` in both versions returns a borrow of the account or of the default `home` (a `ref` binding cannot be
  `let mut`, so the choice is a small function). An empty account compares with the empty string.
- `thread_slot` and `engine_id` are copied unchanged, bodies and contracts, from `bench/l3/threadslot`.
- `state_for` takes the truthy slot keys as `Vec<String>`: a set is refused in a `pub` entry signature (SPEC R-6e-27).
  Both versions walk it by index, borrow each element and return on the first match.
- Confirmations are flat parallel fields plus a per-record end offset. The account flag and text are compared together;
  an empty string is a present account. The host computes `has_text` as JS `Boolean(summary?.trim())`.
- `Vec<String>` params carry the element length bound as a `requires`.

## Checks

Hand Rust, rs/rust and rs/llvm each agree with the Node oracle on 6,550 boundary and random cases. All six mutants are
killed (four by the verifier on a postcondition, two by differing results). Contracts pin `summary_record` exactly and
the state codes of `state_for`; that `confirmed_record` returns the last match, and the slot-hit and same-engine
verdicts, rest on the cases.

## Performance smoke

| Cell | Size | Related rows |
| --- | --- | --- |
| `confirmed_record L` | 100,000 records, 3 confirmations each, account text compared for each | entry checks (LMAPI-N2 / CE-F1..F3, LMAPEN-P1), LMAPEK-P1 |
| `state_for M` | 10,000 records, 3 calls per round (slot hit, miss, same-length miss) | entry checks (LMAPI-N2 / CE-F1..F3, LMAPEN-P1) |
| `imported_left M` | 1,000,000 calls | UTF-8 suffix compare |

Each round alternates which of hand Rust and Pruv goes first; the output is the Pruv / hand ratio of the medians,
labelled `smoke`. There is no performance gate.

## Perf (PC Linux, REMEAS-2, K=5)

Measured 2026-12-05 on tree 9b1fc918, `run.py --only perf` 5 times with 15 rounds per run. Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These counted numbers replace the earlier Mac and smoke numbers above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | confirmed_record L records=100000 calls=1 | 1.009 (0.988-1.031) | noise band (over median) |
| rs/rust | state_for M records=10000 calls=3 | 1.869 (1.864-1.882) | over hand in every run |
| rs/rust | imported_left M records=0 calls=1000000 | 1.008 (1.005-1.013) | over hand in every run |
| rs/llvm | confirmed_record L records=100000 calls=1 | 1.016 (0.987-1.043) | noise band (over median) |
| rs/llvm | state_for M records=10000 calls=3 | 1.767 (1.763-1.796) | over hand in every run |
| rs/llvm | imported_left M records=0 calls=1000000 | 1.044 (1.040-1.045) | over hand in every run |
