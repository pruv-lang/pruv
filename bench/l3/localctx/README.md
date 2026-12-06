# LMAP-IH: local context

The baseline is Pruv `2a3dc0d6` and the oracle is Lair `8bd72631`.

- Bounded integer formulas replace floating-point budgets.
- Presence flags and sentinels represent optional numbers. Integer codes represent engine and warning strings.
- Direct comparisons replace tool tables. UTF-8 byte walks replace the suffix lookup and multiline regex.
- Borrowed parallel vectors represent running model rows. The host normalizes JSON and validates the value of the first matching info key.
- The host owns links, networking, timestamps and caching.

## Scope and interface

The source slices are `src/backend/local-context.ts` lines 8–17, 23–70, 78–79,
89–94, 142–145, 223–226, 229–233 and 239–241, and
`src/shared/engine-model.ts` lines 42–46. The judge checks the original lines
individually and imports a standalone TypeScript slice. Its sole link stub
returns the context supplied by the test host.

The context domain is 0 through 2^48 inclusive. Engine codes are -1 for a missing
or empty engine, 0 for Claude, 1 for Codex and 2 for other engines. Warning codes
0, 1, 2 and 3 mean none, unknown, tight and small. The host supplies the actual
context and a local-and-known flag for `local_compact_tokens` and
`local_light_run`. Context zero uses the user's compact limit and still counts
as known for the light-run check. `has_declared_context` indicates whether
`claude_declared_context` returns a value.

`context_length_key` tests a literal suffix. The host chooses the first matching
key and validates its value. `num_ctx_of` and `running_context` return -1 for an
absent or invalid value. A syntactic `num_ctx` match or matching running row
wins even if its value is invalid. The running-row host supplies empty strings
for missing fields, -1 for nonintegers and a nonempty query. Unequal vector
lengths return -1. The port allocates no heap storage. The LLVM host binding
takes a `PruvOwned<i64>` for the borrowed context vector, which the harness
constructs before entering the port.

The binary64 approximation of 0.65 is slightly high. On the required domain,
its bias plus the multiplication rounding error is below 1/20, so flooring
agrees with integer `context * 13 / 20`. For light contexts the rounded
percentage is `floor((200 * compact + context) / (2 * context))`.
SPEC R-6p-5 requires a nonnegative numerator for signed division. For negative
`n` both implementations use `-1 - (-1 - n) / d` to compute the floor.

## Known differences and compiler gaps

- KD-1. Lair returns negative infinity for `compactPercentOf(0)`. The judge
  checks that Lair behavior and omits that call from the integer entry, whose
  domain starts at 1.
- KD-2. The reader accepts ASCII regex whitespace. JavaScript additionally
  accepts Unicode whitespace and U+2028/U+2029 line breaks. Five cases check the
  port's ASCII specification and assert that the pinned Lair result differs.
- LMAPHS-G1. The language lacks a substring search builtin. Both ports use the
  same byte comparison loop, with `u8` bytes and `usize` byte offsets. Pruv's
  indexing expression yields an integer value, so byte reads passed to the
  character classifiers use an explicit checked `u8` conversion. Pruv uses
  integer indices for vector access, proof contracts and loop invariants.
- No open compiler gap blocked an entry in the tested back ends.

## Run

Use Node 26, Rust, Clang and the Pruv proof tools. Run from the repository root.

```sh
python3 bench/l3/localctx/run.py
PRUVC_RS=/path/to/pruvc python3 bench/l3/localctx/run.py --lair-copy /path/to/pinned-copy --bench 3
```

By default the runner reads both originals with `git show` from
`~/Projects/lair` (override with `LAIR_REPO`). For a machine without Lair, place
the two full pinned files under their original `src/` paths in the supplied
copy. The judge writes its slice to a separate temporary directory. Use
`--backend rust` or `--backend llvm` to select a lane, and `--seed` and
`--random` to vary the generated cases.

The judge exercises all derivations for every context from 1 through 45000
with all engine codes, includes context zero and threshold neighborhoods, and
samples larger contexts through 2^48. Each backend checks both implementations
and compiles three source mutants. The smoke entries batch 50,000 contexts,
512 long parameter strings and 8,192 tool names. The runner compares checksums
and prints the median paired Pruv/hand time ratio for each cell.

## Verification

On PC Linux, with `pruvc` built from this tree,
`run.py --lair-copy <pinned copy> --bench 5` completed for rs/rust and rs/llvm.
Each backend checked 46,602 cases per implementation (including 5 separate
spec expectations for KD-2) with zero unexplained differences, and killed all
three mutants (ratio by proof, parser and browser filter by the oracle).

| Smoke cell | rs/rust Pruv/hand | rs/llvm Pruv/hand |
| --- | ---: | ---: |
| Derived table L | 1.006 | 0.991 |
| Parameters M | 1.017 | 0.907 |
| Tools M | 0.889 | 0.908 |

Smoke only (PC Linux, 5 rounds), owed to REMEAS-n.

## Perf (PC Linux, REMEAS-7, K=5)

Measured 2026-12-06 on main 24a2956d, perf mode of run.py with 15 rounds; WSL 1-min load 4.6-5.0 at run start. Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These numbers replace the earlier smoke figures above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | table-L | 0.991 (0.980-1.001) | noise band (under median) |
| rs/rust | parameters-M | 0.978 (0.965-0.993) | at or under hand |
| rs/rust | tools-M | 0.940 (0.917-0.950) | at or under hand |
| rs/llvm | table-L | 1.009 (1.003-1.041) | over hand in every run |
| rs/llvm | parameters-M | 0.896 (0.880-0.897) | at or under hand |
| rs/llvm | tools-M | 0.766 (0.755-0.769) | at or under hand |
