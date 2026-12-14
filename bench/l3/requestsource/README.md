# Request source shadow

Lair revision `83dad069e3e24d5f852730adfaa91eec2cee399d`, module `src/backend/request-source.ts`.
Three of its six entries and the provider redactor run on both Pruv backends.
Three entries have hand Rust and compiler repros only. No trusted functions
implement any part of the port.

## Run

Use Python 3, Node 26, rustc, clang 22 and a built Pruv compiler. From the Pruv checkout run

```sh
python3 bench/l3/requestsource/run.py --lair "$HOME/Projects/lair" --pruvc "$HOME/Projects/pruv/pruvc-rs/target/release/pruvc" --check-gaps --smoke
```

Set `CLANG` to override clang. The default run checks the shared source shapes,
archives three pinned TS files into a temporary directory inside ignored `work/`,
generates synthetic inputs, verifies the root with `--emit rs --also-llvm`,
links separate hand, Rust and LLVM drivers, and compares bytes and SHA-256 per row.
`--check-gaps` also compares each recorded JSON diagnostic with both compiler modes.
`--smoke` adds ten alternating pairs per backend, 20,000 calls per sample on a
registry hit, using the remote AI path for incoming. Parsing and encoding stay
outside the timer. Only ratios at or above 1.5x get flagged.

## Expected results

| Operation | Rows | Compared with archived TypeScript |
| --- | ---: | --- |
| redactProviderKeys | 154 | hand, Rust, LLVM |
| requestTitle | 114 | hand, Rust, LLVM |
| incomingRequestSource | 1,903 | hand, Rust, LLVM |
| reproducedRequestSource | 240 | hand |
| queuedDeliveriesForStart | 24 | hand |
| clearBranchSource | 14 | hand, Rust, LLVM |
| applyTurnDelivery | 650 | hand |

- All 3,099 output rows, SHA-256 `273447616b0494d29bb3f37e900be0a03c50520c52f24b35ec051628a3bb9e39`.
- The 2,185 shared output rows, SHA-256 `4149fd7d72030132222cbc0d5a3aaff4b0e51abbaa0437d14d1faf6d2a900ff9`.

## Boundary and shapes

The oracle strips TS types from the archived module, imports the pinned title
limit, and loads the original redaction functions and tables without account or
service initialization. The synthetic registry supplies the already registered
literal and JSON-escaped forms. The Rust and Pruv implementations search UTF-8
bytes with a forward KMP table built per matching form, then merge touching and
overlapping runs. The TS registry also caches reverse tables for other callers.
Inputs are Unicode scalar strings. The title limit counts UTF-16 units and drops
an emoji if only its high surrogate would fit. Isolated input surrogates are
outside the UTF-8 interface.

Records include the fields read, copied or changed by this module. The incoming
entry takes the optional parent session ID and returns the sole optional message.
The sender enum distinguishes unknown, local, AI and remote senders. Optional
fields preserve absent versus present-empty values. The oracle replaces the
`node:crypto` import with a deterministic `randomUUID` sequence supplied by
each reproduction case. The hand reference consumes the same IDs and uses the
fixture map for attachment ID lookups. The mutation checks include the whole
projected first record or both the session and turn plus the carried flag.
The wire codec lives exclusively in the judge. Generated drivers reject any
unported operation.

The ten shared types and 20 functions have zero reviewed shape differences.
The runner checks layouts, signatures, loop and allocation counts and the
implicit clone of a borrowed scheduled source. The clear entry borrows the optional first record
exclusively, clears the same fields and uses no loops or allocations. G1 and G3
are positive tests in `gaps/nested.pruv` and `gaps/inout.pruv`.
See `gaps/` for the three blocked
entries and minimal examples of the following compiler restrictions.

| ID | Restriction | Minimal example | Affected entries |
| --- | --- | --- | --- |
| SHADOW-REQSRC-G2 | Returning a vector of references to records borrowed from an input | borrowed.pruv | queue |
| SHADOW-REQSRC-G4 | Removing a borrowed text key from a set | remove.pruv | apply |
| SHADOW-REQSRC-G5 | Cloning an optional vector from a borrowed field | reproduce.pruv:20 | reproduce |

Each negative repro records the first emitted diagnostic. Additional restrictions may
surface after these are lifted. There are no Pruv measurements for the 914
hand-only cases.
