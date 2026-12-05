# GitHub quote benchmark

Ports the composer limit, one-line flattening, clipping, folder comparison, quote
formatting, composer fitting and review formatting from Lair commit `8bd72631`
(`src/renderer/github-issues.ts`). The host owns DOM rendering, caches, requests,
`recipientFor`, selection and translation. The review formatter takes parallel
columns, with exclusive comment end offsets and −1 representing a missing line.

- `hand/githubquote.rs` and `root.pruv` contain the same functions in the same order.
  `pruv.json` is the standalone manifest.
- `judge.mjs` checks source line anchors and SHA-256 prefixes before stripping
  TypeScript types, supplying translation parts and running the extracted code.
- `harness.rs` compares outputs and counts allocations and reallocations during
  performance runs. `run.py` generates cases, builds both Pruv backends, checks
  mutations and reports median timing and allocation counts.

Run from this directory with Node 22.13+ (or another Node version providing
`stripTypeScriptTypes`), Python 3, Rust and an existing `pruvc` binary. Set
`PRUVC_RS` to select the compiler and `RUSTC` to select Rust when needed.

```sh
python3 run.py
python3 run.py --only cases --hand-only
python3 run.py --only mutants --seed 1 --random 6000
python3 run.py --only perf --rounds 11 --cells M,L
```

`--lair-copy` overrides the default search for `work/lair-copy` first here and
then at the repository root. The final fallback reads the pinned Git object
from `LAIR_REPO` or `~/Projects/lair`. Case files and build artifacts are
temporary. To run the judge independently, pass the source tree and a case
file to `node judge.mjs`.

The length and UTF-8 boundary contracts cover the judged input range and
builder bounds. Review column lengths and offset ranges are checked at
runtime. The plain Rust and Pruv `space_at` tables are reused unchanged from
`bench/l3/ocmessagefold` (also used in `bench/l3/tailtext`). Trimming uses
that same JS whitespace table, with an optional control set for one-line
flattening. UTF-16 byte weights reuse `width` from `bench/l3/chunks`.

- **KD-1** drops a partial surrogate at either UTF-16 clipping boundary.
  Dropped counts are computed after the cut and optional newline removal.
- **KD-2** folds ASCII case only on Windows-style paths.
- Review cases use null or nonnegative line numbers. The flat API follows the
  brief's positive-line rule. The source's truthiness check also prints
  negative line numbers if supplied.

## Results

PC Linux lane (`rs/rust` and `rs/llvm`), seed 1 with 6,000 random cases:

- Node against hand Rust, `rs/rust` and `rs/llvm`: 6,400 cases, 0 differences.
- Mutants: 14 of 14 caught (6 rejected by the verifier, 8 by case differences).
- Function names and order match hand Rust (23 functions; bodies compared by
  reading).

Contracts pin boundary values without adding run-time branches: an input that
starts with a printable ASCII byte gives a non-empty `one_line` result starting
with that byte; `clip` then returns `…` for `max == 0` and a non-empty result
for `max >= 2 * len(text)`; two equal one-byte paths compare equal; and
`fit_to_composer` returns the whole length when the inputs are far below the
limit. Not proved, covered only by the Node judge: the full output content,
`clip` for `max == 0` when the first byte is not printable ASCII, path
comparison beyond one byte, and the quote and review layouts.

`review_text` and `review_block` keep run-time length guards that return an
empty string above 2^30 bytes (2^38 for the builder), mirrored in hand Rust,
because a checked entry `requires` over `Vec<String>` element lengths is not
available (LMAPEZ-C1).

Performance is smoke only, PC Linux, 11 rounds, medians; owed to REMEAS-n.
Allocation and reallocation counts match hand Rust in every cell.

| Cell | `rs/rust` / hand | `rs/llvm` / hand |
| --- | --- | --- |
| M `one_line` | 11,173 / 14,121 ns = 0.79x | 16,539 / 15,287 ns = 1.08x |
| L `quote_block` | 49,786 / 55,110 ns = 0.90x | 69,025 / 60,622 ns = 1.14x |
| L `fit_to_composer` | 48,246 / 55,926 ns = 0.86x | 55,328 / 57,212 ns = 0.97x |
