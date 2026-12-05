# ledgergate

Port of the decision half of `TemporaryLedger` (temporary-chat drafts and send
receipts) in `src/backend/temp-ledger.ts` at Lair commit `16373fdf`.

## Pieces

- `hand/ledgergate.rs` and `root.pruv`: the same functions in the same order, with
  the same branches, byte loops and borrows. The decision code does not allocate.
- Constants and byte gates: `max_safe`, `count_ok`, `hex_byte`, `id_byte`,
  `identifier_ok`, `hash_ok`.
- Drafts: `next_revision`, `save_draft_code`, `clear_if_sent`.
- Receipts: `prepare_code`, `list_args_ok`, `list_all_args_ok`, `read_args_ok`,
  `prepared_row_ok`, `prepared_all_row_ok`, `discard_ok`, `withdraw_ok`,
  `dismiss_ok`, `dispatch_args_ok`, `dispatch_step`, `dispatch_all`,
  `accept_code`, `complete_code`.
- `judge.mjs` seeds the maps of the real pinned class and derives the expected
  verdict from return values, thrown errors and map changes. `run.py` checks the
  source by line count and SHA-256 and redirects only the `wire` import to a stub.
- `harness.rs` compares hand Rust, rs/rust and rs/llvm against those verdicts.

The host keeps the maps and their keys, timestamp parsing and creation, sorting,
record copies, WireError texts and `forget`. It passes UTF-16 lengths and the
presence of optional fields to the decision functions. A dispatch plan is applied
only when `dispatch_all` returns -1; an empty id list is refused by
`dispatch_args_ok`.

## Run

From the repository root:

```sh
python3 bench/l3/ledgergate/run.py
python3 bench/l3/ledgergate/run.py --only cases --random 3000 --seed 1
python3 bench/l3/ledgergate/run.py --only mutants
python3 bench/l3/ledgergate/run.py --only perf --cells M --rounds 11
python3 bench/l3/ledgergate/run.py --lair-copy DIR
```

The source is read with `git show` by default. `--lair-copy DIR` reads
`DIR/src/backend/temp-ledger.ts` instead (for machines without the Lair
repository). `--oracle-only` stops after the Node oracle. A full run needs Node
with TypeScript type stripping, pruvc-rs, rustc and clang (`PRUVC_RS`, `RUSTC`
and `PRUV_CLANG` override the paths).

A mutant counts as killed when the verifier rejects it or its results differ from
the oracle. Perf mode calls `accept_code` and `identifier_ok` 1,000,000 times per
lane and round, alternating hand and Pruv, and prints median time, ratio and
allocation counts.

## Perf (PC Linux, REMEAS-5, K=5)

Measured 2026-12-05/06, tree a7aae6ab, `bench/l3` perf mode of run.py, 15 rounds where the harness takes a round count; WSL 1-min load 2.0-2.1 at run start. Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These numbers replace the earlier ones above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | accept_code M | 1.036 (1.030-1.040) | over hand in every run |
| rs/rust | identifier_ok M | 1.019 (1.007-1.023) | over hand in every run |
| rs/llvm | accept_code M | 1.079 (1.064-1.091) | over hand in every run |
| rs/llvm | identifier_ok M | 1.162 (1.155-1.183) | over hand in every run |
