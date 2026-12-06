# LMAP-LV session-run input readers

This benchmark ports the input-shape checks from Lair commit `8bd72631`,
`src/backend/inputs/session-run.ts` lines 17, 19–89 and 91–195. The Rust and
Pruv implementations share function order, control flow, key borrows, and
allocation sites. The `digit`, `lower_hex`, `id_byte`, `id_ok`, `width`,
and `utf16_fits` implementations are copied from [viewinput](../viewinput).
The JavaScript whitespace byte patterns come from [acctname](../acctname).

- `hand/sessrunin.rs` and `root.pruv` take primitive presence and type
  codes, strings, and vectors. Verdict 0 rejects, 1 accepts, and 2 represents
  the restart document limit error, including its precedence over invalid IDs.
  Discard and dismiss return first-occurrence indices on success.
- `lair-lines.ts` contains verbatim extracts. `judge.mjs` checks every
  extracted line against the supplied source and pins SHA-256 for each source
  file and the Valibot module. Node executes those lines as the oracle.
- `run.py` builds and compares the hand runner and the `rs/rust` and
  `rs/llvm` runners. It also checks four targeted Rust mutants.
  `harness.rs` measures time and allocations on identical inputs while
  alternating hand and compiled runs.

## Run

From the repository root:

```sh
python3 bench/l3/sessrunin/run.py --only structure
python3 bench/l3/sessrunin/run.py --lair-copy bench/l3/sessrunin/lair-copy
```

The second command is for the PC Linux lane and runs cases, mutants, and
performance smoke tests for both backends. Select an individual phase with
`--only cases`, `--only mutants`, or `--only perf`. The random corpus defaults
to `--seed 1 --random 1000`. Set `SESSRUNIN_NODE` to select a Node executable
with `stripTypeScriptTypes`.

Without `--lair-copy`, the runner snapshots the pinned sources and local
Valibot into this benchmark's `work/lair`. To stage that same snapshot under
the benchmark for the PC lane:

```sh
python3 -c 'import runpy; from pathlib import Path; b = Path("bench/l3/sessrunin"); runpy.run_path(str(b / "run.py"))["lair_checkout_copy"](b / "lair-copy")'
```

The snapshot needs the paths in `run.py`'s `SOURCES` and Valibot's
`node_modules/valibot/dist/index.mjs` at `valibot/index.mjs`. Remove the
temporary snapshot after the run. To run only the Node checks with a staged
snapshot, pass `--oracle-only` in place of the Rust runner path to `judge.mjs`.

## Host responsibilities and known differences

The host handles reader kind strings, object construction, retry-save and
list-prepared-all, POSIX path absoluteness, safe integer detection, and
lengths of answer keys, answer values, and serialized content. The runner
models the input-shape API over request records and ordinary wire data.
The host keeps the original strings and arrays when constructing output.

Sparse array holes are encoded by the host. UUID arrays use one absent
UUID as a common stand-in for holes, so only one hole can pass attachment
uniqueness and the first hole survives request ID deduplication as
`undefined`. Document holes use an absolute stand-in and keep their slots
in the original array. An explicitly present `undefined` still fails the
element check. JavaScript lone surrogates are encoded as the replacement
character for the pure checks. This preserves UTF-16 unit count and these
predicates' treatment of the character. The host retains the original
code units in output.

JSON serialization of content can throw for non-wire values. The pure
length-based API has no exception channel for those inputs. The judge
checks four oracle cases covering cycles, BigInt, and custom
`toJSON` returns or throws, including the earlier invalid-session check.

## Contract coverage

The copied `digit`, `lower_hex`, and `id_byte` have no explicit ensures
(LMAPKF-C1). The copied `utf16_fits` pins the ASCII boundary and a byte-length
sufficient condition. Exact non-ASCII UTF-16 counting and the full JS trim
predicate are covered by the judge. Contracts on attachment IDs pin empty
acceptance and the maximum count, with item validity and exact uniqueness
covered by the judge. Request ID contracts specify acceptance and a
nonempty bounded result. First-occurrence ordering and index selection
are checked against the oracle.

To avoid calls to loop functions in contracts (LGCF-E1), composite
verdicts use byte predicates and explicit acceptance cases. Send,
prepare-send, respond-approval, restart-session, and settings-topic-start
have partial verdict contracts. Document path contents, optional field
combinations, and the remaining schema boundaries are covered by the judge.

## Verification

Run on the PC Linux lane (2026-12-06, base 2e90513a): structure 41 matching
functions, 0 differences; cases 1,631 per back end (hand, rs/rust, rs/llvm), 0
unexplained differences, 4 known (non-wire content serialization throws);
4 of 4 mutants killed; perf is smoke only (see work notes), not counted.
