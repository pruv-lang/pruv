# LMAP-IH: local context

The local context budget decisions of Lair `dc75b4738`, in
`src/backend/local-context.ts` and `src/shared/engine-model.ts`, in hand Rust
(`hand/localctx.rs`) and Pruv (`root.pruv`) with the same types and functions.

- Bounded integer formulas replace floating-point budgets.
- `Option` carries absent values; `LocalEngine` and `LocalModelWarn` are enums.
- Direct comparisons replace tool tables. UTF-8 byte walks replace the suffix lookup and multiline regex.
- `Vec<RunningModel>` carries the running model rows. The host normalizes JSON and validates the value of the first matching info key.
- The host owns links, networking, timestamps and caching.

## Scope and interface

The judged lines are `src/backend/local-context.ts` 8–17, 23–70, 78–79, 89–94,
142–145, 223–226, 229–233 and 239–241, and `src/shared/engine-model.ts` 49–53.
`run.py` asserts each range by line number and sha256; `judge.mjs` cuts the same
lines and imports them as a standalone TypeScript slice. Its sole link stub
returns the context supplied by the test host. No Lair text is committed here.

A context size is a `usize` from 0 through 2^48. Budgets that Lair lets go below
zero, and the user's compact limit, are `i64`. `local_limits` returns Lair's
`LocalLimits` record. The engine is `Option<LocalEngine>`: `None` for a missing
or empty engine string, `Claude`, `Codex`, and `Other` for every other id (the
host maps the string). `context_warn` returns `None` for no warning.
`local_compact_tokens` and `local_light_run` take `None` when the link is not
local or its context is unknown. `Some(0)` uses the user's compact limit and
still counts as known for the light-run check.

`context_length_key` tests a literal suffix. The host chooses the first matching
key and validates its value. `num_ctx_of` and `running_context` return `None`
for an absent or invalid value. A syntactic `num_ctx` match or matching running
row wins even if its value is invalid. A `RunningModel` field is `None` when the
row has no string there, and `context` is `None` when it is not an integer.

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
  character classifiers use an explicit checked `u8` conversion. The two vector
  walks in contracts and loop invariants use `i64` indices.
- No open compiler gap blocked an entry in the tested back ends.

## Run

Use Node 26, Rust, Clang and the Pruv proof tools. Run from the repository root.

```sh
python3 bench/l3/localctx/run.py                      # structure, cases, mutants
python3 bench/l3/localctx/run.py --only cases
python3 bench/l3/localctx/run.py --only mutants
python3 bench/l3/localctx/run.py --only structure
python3 bench/l3/localctx/run.py --only perf --bench 9
```

By default the runner reads both originals with `git show` from
`~/Projects/lair` (override with `LAIR_REPO`). On a machine without Lair pass
`--lair-copy DIR`, holding the two full files at `dc75b4738` under their `src/`
paths (`python3 work/gapfix14c7/prep_lair_copy.py bench/l3/localctx` makes one).
Set `PRUVC_RS` to select a compiler. Use `--backend rust` or `--backend llvm` to
select a lane, and `--seed` and `--random` to vary the generated cases.

The judge exercises all derivations for every context from 1 through 45000 with
no engine and all three engine kinds, includes context zero and threshold
neighborhoods, and samples larger contexts through 2^48. A fixed list adds every
control character U+0000–U+001F in parameter texts and in running model names and
queries, `num_ctx` line positions and the 2^53 boundary, boundary contexts, and
running rows with absent fields and duplicate matches. A mutant is killed by a
verifier rejection or a difference against Node. The structure check compares
types (with member names) and functions, and per function the number of loops,
ifs, matches and equality tests. The smoke cells batch 50,000 contexts, 512 long
parameter strings, 8,192 tool names, and 256 lookups in 64 running rows.

## Verification

### 2026-12-10, pin dc75b4738 in Rust shape (LMAP-AAY)

Main a1c5587f plus LMAP-AAX plus this change.

- Cases (macOS): 46,882 per implementation per back end (282 of them fixed,
  5 spec expectations for KD-2), 0 unexplained differences.
- Mutants (macOS): 9 of 9 killed on each back end (6 by the verifier, 3 by Node).
- Structure against the hand: 0 differences (53 functions, 5 types).
- Perf smoke (PC Linux WSL, one run of 9 alternating rounds, 32 calls per
  sample). Ratios are Pruv / hand.

| cell | rs/rust time | rs/llvm time | rs/llvm allocs | rs/llvm peak heap B |
| --- | ---: | ---: | ---: | ---: |
| table-L | 1.022x | 0.995x | 0 / 0 | 0 / 0 |
| parameters-M | 0.848x | 0.931x | 1 / 0 | 3 / 0 |
| tools-M | 1.046x | 0.928x | 1 / 0 | 3 / 0 |
| running-M | 0.912x | 1.200x | 33 / 0 | 5123 / 0 |

rs/rust allocates nothing, and max RSS equals the hand code in every cell. On
rs/llvm the single 3-byte allocation is a one-time probe of the `String` layout;
`running-M` also builds a host view of the record `Vec` on every call. The cells
over 1.0x are GAPS LMAPAAY-P1 to P5.

### Before the re-shape (pin 8bd72631)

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
