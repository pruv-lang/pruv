# Changes-list polling arithmetic (LMAP-ALR)

`poll_left` subtracts the sampled clock from the deadline. `poll_expired`
includes zero, and `poll_delay` caps the remainder at 100 while preserving
NaN. Each function uses constant scalar work and allocates nothing.
The renderer retains view and folder checks, readiness, reread state, clock
sampling, promises, and timer scheduling. Fresh data wins before a clock read.

Run `python3 bench/l3/changespolltick/run.py --lair <lair-checkout>` to verify
the full source blob and compare hand Rust plus verified Rust and LLVM with
the original. On a host without the oracle checkout, use `--lair-copy <dir>`
with the original source at `src/renderer/screen-ai-views.ts` under that
directory. The judge compares the three scalar outputs, replays the original
scheduler with those outputs, and checks timer delays before coercion.
It includes 20,000 seeded scalars and 20,000 seeded host traces with seed
`0xa1c10c28`, fixed IEEE boundaries, and five mutations. NaN payloads are
canonicalized for display while signed zero is preserved.

Use `--show-entries` to inspect generated entry shape. Use
`--smoke-after-shape` on Linux only after all three lanes have matching shape.
Each measured cell times a single scalar operation on prepared inputs.
