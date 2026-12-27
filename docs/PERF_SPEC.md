# Pruv performance standard

Pruv's goal (`BLUEPRINT.md`) is to match hand-written Rust's speed on the same work, and to be faster only where a
proof lets the compiler drop a run-time check that demonstrably blocks a loop optimization. This standard defines
the programs, Rust baseline, inputs, timing method and pass rule. It applies to every pair of a compiler and a
backend, written `<compiler>/<backend>`. The current compiler (`rs`) and the frozen Python prototype (`py`) can
each emit Rust source for `rustc` (`rust`) or LLVM IR directly (`llvm`). The prototype still runs, so
`bench/perf/run.py` measures all four pairs by default. The README reports only `rs/rust` and `rs/llvm`.

## Programs

The goal is to port every program in the public benchmark suites used to compare languages: the Benchmarks Game (all
ten), plb2 (all four), kostya/benchmarks (all six) and Are We Fast Yet (AWFY, all fourteen). The JSON files of
nativejson-benchmark serve as inputs. For each program, the Rust implementation that the suite publishes is the
reference. Only AWFY has none; see the paragraph after the table.

Each Pruv port is timed against a matched Rust program (see "Baselines"). The two must use the same algorithm and data
layout and produce the same output. Normally the algorithm is the published one. If the published algorithm relies on a
feature that Pruv lacks, the port and the matched Rust program can both use the same adapted algorithm, and the
published one is timed as well. Today this applies only to brainfuck.

Other programs that need a missing feature stay in the table with that feature named, and are ported after it is built.
No program is dropped for being hard.

### Status

P1 to P3 in the last column are the porting order, P1 first. Nine programs are ported so far: the six P1 programs and,
from P2, nqueen, bedcov and base64. In the "Pruv needs first" column, `-` means that nothing is missing; a note in
parentheses after it names the Pruv features or the form that the port uses.

| Program | Suite | Pruv needs first | Status |
|---|---|---|---|
| fannkuch-redux | Benchmarks Game | - | P1 |
| binary-trees | Benchmarks Game | - | P1 |
| reverse-complement | Benchmarks Game | - | P1 |
| brainfuck | kostya | - (flat opcode array; the published `Box<[Op]>` tree needs arrays of enum values) | P1 |
| primes | kostya | - (trie as an arena with an i64 map) | P1 |
| sudoku | plb2 | - (wrapping u8 counters as `[u8]` with `band(.., 255)`, the shift by 16 as `ushr`) | P1 (passes the memory rule now that small local arrays live on the stack) |
| nqueen | plb2 | - (`band`, `bor`, `bxor`, `wrapping_shl`, `ushr`) | P2 |
| bedcov | plb2 | - (bit builtins, `wrapping_add`/`wrapping_mul` for the hash RNG) | P2 |
| k-nucleotide | Benchmarks Game | map keyed by byte strings (or packed i64 keys) | P2 |
| base64 | kostya | - (bit builtins, `load_be`/`store_be` word access, `return truncate(..)`, which shortens the buffer in place) | P2 |
| json | kostya, nativejson (twitter, citm_catalog) | - for parse+walk (JSON parser exists); f64 for number values and for the nativejson file canada.json | P2 |
| fasta | Benchmarks Game | f64 | P3 |
| n-body | Benchmarks Game | f64, sqrt | P3 |
| spectral-norm | Benchmarks Game | f64 | P3 |
| mandelbrot | Benchmarks Game | f64, bitwise operators | P3 |
| matmul | plb2, kostya | f64 | P3 |
| pidigits | Benchmarks Game | arbitrary-precision integers (GMP binding or Pruv bigint) | P3 |
| regex-redux | Benchmarks Game | regex engine (binding or Pruv) | P3 |
| havlak | kostya, AWFY | object graphs with sharing (arena form possible) | P3 |
| Bounce, List, Permute, Queens, Sieve, Storage, Towers | AWFY | integer only; shared mutable objects in List/Storage/Towers (arena form) | P2 |
| Richards, DeltaBlue, Json | AWFY | polymorphism / closures (enum dispatch form) | P3 |
| CD, Mandelbrot, NBody | AWFY | f64 | P3 |

AWFY has no Rust version of its own, so the Rust baseline for its programs is written here, in the same arena or enum
form as the Pruv port, and checked against the output of the suite's Java version.

### Details of the ported programs

| # | Program | Suite | What it stresses | Timed input | Dev input | Rust reference |
|---|---|---|---|---|---|---|
| 1 | fannkuch-redux | Benchmarks Game | small arrays, permutations, branches | n=12 | n=10 | [fannkuchredux-rust-4](https://benchmarksgame-team.pages.debian.net/benchmarksgame/program/fannkuchredux-rust-4.html) (rayon loop made sequential) |
| 2 | binary-trees | Benchmarks Game | allocation, recursion | depth 21 | 18 | [binarytrees-rust-1](https://benchmarksgame-team.pages.debian.net/benchmarksgame/program/binarytrees-rust-1.html) (the Rust side may use the same Vec arena as Pruv) |
| 3 | reverse-complement | Benchmarks Game | byte scans, table lookup, large buffers | FASTA n=25,000,000 | 250,000 | [revcomp-rust-3](https://benchmarksgame-team.pages.debian.net/benchmarksgame/program/revcomp-rust-3.html) (sequential) |
| 4 | nqueen | plb2 | bit operations, backtracking | n=15 | 12 | [plb2 nqueen.rs](https://github.com/attractivechaos/plb2/blob/master/src/rust/nqueen.rs) |
| 5 | sudoku | plb2 | small fixed arrays, search | hard20 x 200 = 4000 puzzles | hard20 x 2 | [plb2 sudoku.rs](https://github.com/attractivechaos/plb2/blob/master/src/rust/sudoku.rs) |
| 6 | bedcov | plb2 | sorting, interval index, i64 arithmetic | n=1,000,000, seed 11 | 10,000 | [plb2 bedcov.rs](https://github.com/attractivechaos/plb2/blob/master/src/rust/bedcov.rs) |
| 7 | brainfuck | kostya/benchmarks | interpreter loop, byte dispatch | bench.b | a short nested-loop program that `gen.py` writes | [kostya bf.rs](https://github.com/kostya/benchmarks/blob/master/brainfuck/bf.rs/src/main.rs) (QUIET=1) |
| 8 | primes | kostya/benchmarks | sieve, trie of digit strings, collections | limit 5,000,000, prefix 32338 | 50,000 | [kostya primes.rs](https://github.com/kostya/benchmarks/blob/master/primes/primes.rs/src/main.rs) |
| 9 | base64 | kostya/benchmarks | 64-bit word loads/stores, table lookup, large buffers | 131,072 bytes, 8192 tries | 64 tries | [kostya base64.rs](https://github.com/kostya/benchmarks/blob/master/base64/base64.rs/src/main.rs) (it calls the base64 0.22.1 crate; matched.rs is a self-contained copy of that crate's engine, taken from the excerpts in `upstream/`) |

Plus the project workload already measured (a conversation import against hand-written Rust).

The reverse-complement input is the output of the fasta program. A Python script (`bench/perf/revcomp/gen.py`) writes
it before the timed run, so reverse-complement did not have to wait for the fasta port, which needs f64.

## Baselines

- Primary: the matched Rust program (`matched.rs`). Pruv is timed against this one, and the pass rule applies to Pruv
  time divided by matched Rust time. `matched.rs` starts from the reference and is changed only as far as needed to
  match the Pruv port: same algorithm, same data layout, same integer widths. It is single-threaded and has no `unsafe`
  that the reference does not already have.
- Secondary: the published algorithm, made single-threaded (`secondary.rs`). It exists only where `matched.rs` had to
  change that algorithm, today only for brainfuck. `run.py` reports its time as a ratio to matched Rust, for information
  only. The published program itself, unchanged, is `reference.rs`; it is kept for reading and never timed.
- Rust flags: `rustc -C opt-level=3 -C codegen-units=1 -C target-cpu=native`, edition 2021, rustc version recorded.
  The rust backend's generated code is built with the same flags; the llvm backend's objects are built at O3 for the
  same CPU.

## Method

The Pruv port exposes one pure function; a small Rust `main` reads the input (I/O is outside the timed region),
calls the function once, prints the result and the call's wall time. Before any time is recorded, run.py checks that
every variant's output is identical to the matched Rust program's on the input in use.

- Machine quiet, single-threaded, same binary per variant for the whole session.
- 3 warm-up process runs per variant, then 30 timed rounds; every round runs each variant once, in a fresh order
  (interleaved, so drift hits all variants alike).
- Statistic: for each variant, the mean time. For each Pruv pair, every round gives one ratio: the pair's time divided
  by matched Rust's time in that round. The reported ratio is the geometric mean of those per-round ratios, and its 95%
  confidence interval is a t-interval on their logarithms, converted back to a ratio. This follows Georges et al.
  (OOPSLA 2007) and Kalibera & Jones (ISMM 2013) on rigorous timing: repeated independent runs and an interval, not a
  single number.
- Summary: for each pair, the geometric mean of its ratios over the programs measured, with the number of those
  programs next to it.
- Memory: every timed process is reaped with `wait4`, and its peak resident set size (max RSS of the whole process,
  harness included) is recorded. For each variant the median over the rounds is taken; a Pruv pair's memory ratio is
  its median divided by matched Rust's median.
- Compile time is recorded per program and variant, split into the Pruv compiler (verify and code generation)
  and rustc/clang. It is watched for large regressions between commits; there is no parity goal against rustc, since Pruv
  verifies at compile time and rustc does not.

## Pass rule

- Pass (run.py prints `equal`): the upper end of the 95% interval of the ratio is at most 1.05, so we can say with 95%
  confidence that Pruv is no more than 5% slower.
- Faster (`faster`): the upper end is below 1.00.
- Memory: the max RSS ratio Pruv/Rust is at most 1.05 on every program and pair.
- A pair that misses on a program (run.py prints `SLOWER`) is a defect of the compiler or of the port, not an accepted
  result. Each miss is fixed, or recorded with the measured numbers and the cause.

## Layout

`bench/perf/<program>/` holds these files:

- `<program>.pruv`: the Pruv port.
- `matched.rs`: the matched Rust program.
- `reference.rs`: the published Rust program, kept for reading. `run.py` never builds or times it.
- `secondary.rs`: the published algorithm, only where `matched.rs` had to change it (today only brainfuck). `run.py` times
  it and reports it without a verdict.
- `unchecked.rs`: `matched.rs` with the run-time checks in its hot loops removed by hand.
- `gen.py`: the input generator, only for programs that read input data.

The Pruv port and the Rust files that `run.py` times all export the same function, `bench(data, n)`, where `data` is the
input bytes and `n` is a size parameter. `bench/perf/run.py` builds them, checks that their outputs equal the output of
matched Rust and runs the timing above. `bench/perf/run.py --dev` uses the small dev inputs and 5 rounds for a quick
check.

`--variants bounds,checks,noverify,unchecked` adds builds that show what run-time checks cost. You can name any of the
four; none is on by default, and none gets a pass/fail verdict:

- `bounds`: the verified Rust output with its bounds checks and element-range checks put back (rust backend only).
- `checks`: the same as `bounds`, plus Rust's integer overflow checks.
- `noverify`: the program compiled with `pruvc --no-verify`. This build differs in more than its checks: without proofs,
  array elements stay i64 instead of a narrower type, and `requires` lines are checked on every call.
- `unchecked`: the file `unchecked.rs`.

The top of `run.py` describes what each variant does and does not isolate.

## Optimization remarks

`bench/perf/remarks.py` compiles a program to LLVM IR, runs the same clang `-O3` as run.py with an optimization record,
and prints the remarks one per line as `KIND pass function: message`, deduplicated, with a count per kind and pass.
Usage: `python3 bench/perf/remarks.py [--compiler py|rs] [--pass REGEX] [--kind missed,passed,analysis] [--function SUBSTR] <program-or-.pruv> ...`
(defaults: `rs`, passes `loop-vectorize|slp-vectorizer|licm|inline|loop-unroll`, kinds `missed,analysis`).
Example: `python3 bench/perf/remarks.py sudoku --pass loop-vectorize`. Output goes to `bench/perf/work/remarks/<name>/`.
The remarks are read from the optimization record (`.opt.yaml`) because the IR has no debug locations: clang's printed
-Rpass lines show `<unknown>:0:0` without a function name, while the record carries `Function:`.

## Next

- Linux x86-64: the same suite on a Linux x86-64 machine (the CI runner is too noisy for timing; a quiet machine
  is needed). Until then all numbers are Apple silicon (aarch64, macOS).
- Real workloads: the suites above are kernels. More programs that look like real use (parsers, a JSON
  round-trip, compression, a small interpreter with a heap) are added the same way, each with a matched Rust program.
- Published-reference gaps: close the gap with the published algorithm. On brainfuck, `matched.rs` changes the
  algorithm, so we also time the published one in `secondary.rs`. It takes 0.82 times as long as matched Rust.
  Against that same baseline, Pruv takes 1.01 times as long through Rust source and 0.92 times as long through LLVM
  (README, measured on 2026-12-24 at commit `1402dca0e`). Both Pruv versions are slower than the published
  algorithm. The pass rule does not count this gap, because it compares Pruv only with matched Rust.
