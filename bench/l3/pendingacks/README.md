# Release pending frame acknowledgements (LMAP-AIA)

The port covers the release path in Lair's `src/renderer/remote-screen.ts` at
`1f721b8cbb1aa173a92073f4153a8ff3426b502e`. The independent Rust function
borrows the existing queue and visits it once in order. Each frame
acknowledgement carries the original generation, byte count and timestamp.
The arrival time stays in the queue; the frame and drawn flags are true and
false respectively. The optional message port owns the side effect and ignores
individual send errors. The state always exits with an empty vector and zero
held acknowledgements. This takes O(n) time and O(1) auxiliary space in the
product, independent of what the test port records.

The input fixture producer covers exact integral generation, byte count and
timestamp values and finite arrival times. Fixed witnesses include an empty
queue with a nonzero held count, equal timestamps across generations, a failed
middle send followed by success, an absent port, and a second release. The
judge compares the full ordered attempt trace, send outcomes, and state after
both releases. It kills changes to either flag, reversal, omission of an
attempt, and omission of either reset.

```sh
python3 bench/l3/pendingacks/run.py --lair /path/to/lair
python3 bench/l3/pendingacks/run.py --lair-copy /path/to/pinned/source/tree
```

Both modes verify the full source SHA-256 before extracting the original
declarations. The harness uses Node's TypeScript stripping and feeds the
independent Rust program 5 fixed and 20,000 seeded fixtures (seed
`0x41494101`). The line encoding and the attempt log are test-only.

## Compiler gaps

Run a probe from the repository root with
`pruvc-rs/target/release/pruvc bench/l3/pendingacks/repro/<probe>.pruv --manifest bench/l3/pendingacks/repro/<probe>.json --trust-callers --backend <rust|llvm> -o <output>`.

| Probe | Release Rust | Release LLVM |
| --- | --- | --- |
| `mutable_port` | `type/foreign_signature` | `type/foreign_signature` |
| `state` | Verifies both reset postconditions | `codegen/unsupported_type` |

R-6g and R-6p-18 reject the mutable trusted Rust port argument, even with a
scalar proxy type. The test port stays behind the ordinary Rust adapter; the
probe uses the scalar only to isolate the rejected parameter mode. The
isolated state probe preserves the `Vec<Pending>` field and the reset
assignments. R-6f-2/R-6p-8/R-6p-15 expose a resident state on the Rust lane and
reject this record-vector state on LLVM. The state probe alone does not
implement release or exercise port effects. The full Rust and LLVM outputs
and performance remain pending.
