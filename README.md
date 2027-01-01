# Pruv

Pruv is a language in which the compiler proves that AI-written code always meets the conditions people set. So
instead of reading all the code, a person checks only those few lines of conditions. Pruv calls these conditions
promises; other languages and tools call them contracts.

The guarantee has two levels:

- **Even without promises**, the compiler accepts code only if it can prove that array reads and writes stay in
  bounds, integer arithmetic never overflows, division by zero never occurs, and all loops and recursive calls
  terminate.
- **With promises**, the code also does what the promises say.

Checks that the proof makes unnecessary are removed, so the program runs as fast as Rust.

**Status: prototype, before 1.0.** The language is still changing. It is already used in production by
**[Lair](https://github.com/elitekid/lair)**, a desktop app for AI coding agents, with
[about 83,000 lines of Pruv](https://github.com/elitekid/lair/tree/main/native).

[한국어](README.ko.md) · [Language specification](SPEC.md) · [What you have to trust](docs/TRUST_MODEL.md) ·
[Blueprint](BLUEPRINT.md) · [Discussions](https://github.com/pruv-lang/pruv/discussions)

## What it looks like

A person writes or reviews the function header: the signature line and the three promise lines below it (two
`requires`, one `ensures`). An AI can write the body between `{` and `}`.

```rust
pub fn discount(price: i64, percent: i64) -> i64
  requires 0 <= price && price <= 1_000_000_000
  requires 0 <= percent && percent <= 100
  ensures 0 <= result && result <= price
{
  return price - price * percent / 10;
}
```

This body is wrong: it divides by 10 instead of 100. The compiler does not produce a program. It answers with the broken
promise and an input that breaks it, as JSON that a coding agent can act on (some fields left out):

```json
{"stage": "verify", "line": 6, "code": "ensures",
 "message": "cannot prove postcondition (line 4) in crate::discount",
 "counterexample": {"price": 1000000000, "percent": 100}}
```

With `/ 100` it is accepted. No test had to guess the right input.

The AI writes two kinds of loop annotations. An `invariant` holds when the loop starts and after every iteration. A
`decreases` value gets smaller on each iteration and never goes below zero, proving that the loop ends. The compiler
proves both or rejects the code, so you don't have to review them.

```rust
fn sum(a: [i64]) -> i64
  requires len(a) <= 1_000_000
  requires forall k in 0..len(a): a[k] >= -1_000_000_000 && a[k] <= 1_000_000_000
{
  let mut s: i64 = 0;
  let mut i: i64 = 0;
  while i < len(a)
    invariant 0 <= i && i <= len(a)
    invariant s >= -1_000_000_000 * i && s <= 1_000_000_000 * i
    decreases len(a) - i
  {
    s = s + a[i];
    i = i + 1;
  }
  return s;
}
```

From `requires` and `invariant`, the compiler proves that `a[i]` is in bounds and `s + a[i]` cannot overflow. The loop
needs neither check at run time.

For Pruv callers, the compiler proves `requires` at compile time. It can't see callers outside Pruv, such as Rust or
Node, so `sum` checks `requires` once per external call before running the body. If the check fails, the body never
runs: the call panics in Rust and throws an exception in Node.

## Try it

Download the archive for your system from the [v0.4.0 release](https://github.com/pruv-lang/pruv/releases/tag/v0.4.0):
macOS (Apple silicon), Linux (x64, glibc 2.39 or newer, such as Ubuntu 24.04) or Windows (x64, with the
[Visual C++ Redistributable](https://aka.ms/vs/17/release/vc_redist.x64.exe)). For example, on a Mac:

```sh
curl -LO https://github.com/pruv-lang/pruv/releases/download/v0.4.0/pruvc-aarch64-apple-darwin.tar.gz
tar xzf pruvc-aarch64-apple-darwin.tar.gz
cd pruvc-aarch64-apple-darwin
./pruvc bad_index.pruv --emit rs -o bad.rs   # rejected, with a counterexample
./pruvc sum.pruv --emit rs -o sum.rs         # proved, written as Rust source
```

`sum.rs` is an ordinary Rust module. With [Rust](https://rustup.rs) installed:

```sh
echo 'mod sum; fn main() { println!("{}", sum::sum(&[1, 2, 3])); }' > main.rs
rustc -O main.rs && ./main                   # 6
```

The downloaded compiler writes Rust source, Node-API modules and LLVM IR text. To get object files and executables
directly, build the compiler with LLVM 22: see [docs/BUILDING.md](docs/BUILDING.md).

## How many bugs the compiler catches

We took one Pruv solution each for ten easy problems, including a sum, a maximum and a binary search. We changed one
operator or constant at a time in a function body and left the promises untouched. We counted only the 79 changes that
produced a wrong result in tests.

The compiler rejected 73 of the 79 (92%) before the program could run. In all six cases that it accepted, a function
returned a wrong value and had no promise specifying what it should return. Once we added those promises, the compiler
rejected all 79.

These results cover ten easy problems with one solution each. We don't know whether the rate would be the same for real
applications.

To ask the same question of your own program, plant the bugs with the compiler:

```sh
pruvc mutants sum.pruv -o report.json        # with package dependencies: add --manifest pruv.json
```

Each planted bug is one operator or constant changed in the code of a function body, closure bodies included;
contracts, invariants, asserts, strings and comments are never edited, and functions that a contract calls are left
alone. The modules of your program (`mod`, `--lib`) are planted; dependency packages are not, and the report names the
ones it skipped. The report lists every bug that still passes, with its function, line, changed text and the `ensures`
that did not notice it, and counts the rest as rejected (a proof failed), undecided (the solver gave up) or invalid (the
edit is not a program). A bug that passes is a weak promise or an edit that changes no result; the report cannot tell
which. Functions without `ensures` are counted apart (`--include-unpromised` runs them too). `--function NAME`,
`--jobs N` and `--timeout SECONDS` limit a large run, and so does `--sample N`, which takes N bugs from the functions
with `ensures` and N from the others. The run writes only the report, and it fails if a source file changes while it
runs.

## Benchmarks

"Hand-written Rust" shows run time in milliseconds for a Rust program that does the same job with the same algorithm.
Each "Pruv →" column shows the Pruv run time divided by that Rust run time. Below 1.00 means Pruv is faster.

The range in parentheses is the ratio's 95% confidence interval. If it includes 1.00, the measurement can't tell which
program is faster.

| Program | Hand-written Rust | Pruv → Rust source | Pruv → LLVM |
|---|---:|---:|---:|
| primes | 18 ms | 0.94 (0.90–0.99) | 0.88 (0.84–0.91) |
| revcomp | 170 ms | 0.90 (0.86–0.93) | 0.89 (0.85–0.93) |
| sudoku | 1,499 ms | 0.94 (0.89–0.99) | 0.91 (0.85–0.96) |
| nqueen | 2,617 ms | 0.92 (0.88–0.96) | 0.92 (0.85–0.98) |
| bedcov | 830 ms | 0.95 (0.91–0.99) | 0.94 (0.91–0.98) |
| binarytrees | 718 ms | 1.01 (0.99–1.02) | 0.95 (0.94–0.95) |
| fannkuch | 16,916 ms | 0.96 (0.94–0.98) | 0.96 (0.93–0.98) |
| brainfuck | 1,112 ms | 1.01 (0.98–1.03) | 0.92 (0.84–1.02) |
| base64 | 533 ms | 0.99 (0.95–1.02) | 1.01 (0.96–1.06) |
| **Geometric mean** | | **0.95** | **0.93** |

Proofs are one source of the gain: once an index is proved to be in range, the compiler drops the bounds check that Rust
keeps. The "Pruv → Rust source" column is what the downloaded compiler gives you; the "Pruv → LLVM" column needs a
compiler built with LLVM. Peak memory is 0.71 of Rust on bedcov, 0.92 on primes, and within about 2% of Rust on the
rest.

What the table does not show:

- **brainfuck** was ported from a published Rust program that uses arrays of enum values. Pruv supports enums but
  can't yet store them in arrays. So "Hand-written Rust" uses a rewrite without those arrays, with the same algorithm
  as the Pruv version. The published program takes 0.82 times as long as the rewrite, making it faster than both Pruv
  versions (1.01 and 0.92).
- **base64** through LLVM misses our own limit. We want to be able to say with 95% confidence that Pruv is no more than
  5% slower, so the upper end of the confidence interval must be at most 1.05. Here the ratio is 1.01, but the upper
  end is 1.06.
- **Compile time** is the price. Checking proofs takes from 0.1 to 3 seconds for most of these programs, 7 for sudoku and 13 for
  bedcov, where `rustc` needs under a second.
- These are nine small programs on one machine, not a claim about large applications.

Measured on 2026-12-24 at commit `1402dca0e`: Apple M4, 16 GB, macOS 26.5, rustc 1.99.1 with `opt-level=3`,
`codegen-units=1` and `target-cpu=native`, 30 rounds in random order, outputs checked to be identical. The machine was
running other desktop programs. The rules are in [docs/PERF_SPEC.md](docs/PERF_SPEC.md) and the programs in
[bench/perf](bench/perf). To run it yourself, build the
compiler with LLVM, then: `python3 bench/perf/run.py --pairs rs/rust,rs/llvm`.

## What works today

| Area | State |
|---|---|
| Promises (`requires`, `ensures`), loop invariants, termination, overflow and bounds proofs, counterexamples | Works |
| Structs, enums, pattern matching, generics, traits, closures, modules, borrowed and in-place parameters | Works |
| Strings, bytes, `f64`, `Vec`, `HashMap`, sorting and searching | Works |
| Files, child processes, TCP, async loops, parallel calls (`par`) | Works |
| Calling Rust libraries; being called from Rust and Node/Electron | Works; the promise on a Rust function is trusted, not proved |
| Output: Rust source, LLVM IR, objects, executables | Works; executables for Windows go through Rust source |
| Finding loop invariants automatically (`--infer`) | Partial, off by default |
| Bounds on the amount of work (`cost`) | Partial |
| Falling back to generated tests when a proof fails | Not yet |
| Editor support, package registry, debugger integration | Not yet |
| Stable syntax | Not yet; the language can change before 1.0 |

The plan for the features marked "Partial" or "Not yet" is in [BLUEPRINT.md](BLUEPRINT.md).

We run the full Linux test suite on every pull request that changes anything besides documentation. We also run the
Windows jobs if the change could affect processes, async, Node-API or the Windows build. The macOS runtime tests run
after each merge into main. Every job on all three systems runs nightly.

## What a proof does and does not tell you

- **Beyond the four built-in guarantees, a proof covers only what the promises say.** People review the promises
  because the compiler doesn't catch missing or wrong ones.
- **You trust the compiler and the promises on Rust libraries.** Pruv's checker and code generator, Z3 (the solver that
  searches for proofs), and rustc or LLVM have been tested, not proved correct. The compiler does not prove promises on
  Rust library functions; it takes them as true, so a wrong one can let incorrect code through.
- **A correct program can be rejected** when the solver cannot find the proof. The error then says that the solver gave
  up and gives no counterexample.
- Running out of memory or stack is not ruled out.

[docs/TRUST_MODEL.md](docs/TRUST_MODEL.md) lists every trusted part and every known gap.

## How it differs from similar tools

| | You write | Proved by | Runs as |
|---|---|---|---|
| **Pruv** | A small Rust-like language with promises (contracts) | Z3, helped by loop invariants and asserts | Rust source or LLVM; also Node modules |
| [Verus](https://github.com/verus-lang/verus) | A subset of Rust with specifications and proofs | Z3, helped by proof code | Rust |
| [Dafny](https://github.com/dafny-lang/dafny) | Its own language with contracts | An SMT solver, helped by lemmas | C#, Go, Python, Java or JavaScript |
| [SPARK](https://docs.adacore.com/spark2014-docs/html/ug/) | A subset of Ada with contracts | SMT solvers, optionally Coq | Ada, native code |
| [Rattle](https://github.com/anthropics/rattle) | A Rust-like language; contracts and proofs in the AnTT proof assistant | Written proofs, checked down to the machine code | x86-64 Linux programs |

Pick Verus if the code has to stay Rust, SPARK if you need a tool with a long industrial record, and Rattle if the
compiler's output must be proved too (it is a research preview). Pruv targets everyday application code: the solver
does most of the proof work, and the output fits into an existing Rust or Node project on macOS, Linux and Windows. The
compiler gives coding agents JSON error messages that identify the broken promise and an input that breaks it.

A new language has no training data. The syntax therefore stays close to Rust, and agents learn the rest from
[SPEC.md](SPEC.md) and the compiler's errors. In an early, small experiment a model that had never seen Pruv solved 9 of
10 easy problems on the first try from the specification alone, and the tenth after one error message; it solved all 10
in Rust on the first try.

## More

- [Using Pruv from Node and Electron](bridge/node/README.md)
- [Reading and indexing documents](pkgs/documents/README.md): text, CSV, spreadsheets, Word, PDF, images
- [Hashes and key derivation](pkgs/digest/README.md): SHA-1, SHA-2 (256, 384, 512), HMAC, HKDF and PBKDF2, written in Pruv
- [Decryption of saved data](pkgs/cipher/README.md): AES-CBC, AES-GCM and 3DES-CBC decrypt, written in Pruv
- [Constant-time compare](pkgs/ct/README.md) of secrets such as tags and tokens
- [HTTP and HTTPS client](pkgs/fetch/fetch.pruv), written in Pruv: a whole reply, or a body read piece by piece, on a new connection or one the caller keeps
  (server-sent events), with a deadline, a cancel flag, gzip, deflate and br decoding that a request can turn off, and a CONNECT proxy
- [Facts about the running process](pkgs/sys/README.md): process ids and user, resident memory, command line, environment, standard input and output, exit, UUID v4
- [Ordering functions in a release library with `pruv-order`](docs/PRUV_ORDER.md): the tool places the functions a
  call uses next to each other, so the call loads fewer pages of code
- [Contributing](CONTRIBUTING.md) · [Reporting a security problem](SECURITY.md)

## License

MIT or Apache-2.0, at your option ([LICENSE-MIT](LICENSE-MIT), [LICENSE-APACHE](LICENSE-APACHE)). Code from other
projects is listed in [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md). A compiler you build includes Z3 (MIT) and, by
default, LLVM (Apache-2.0 WITH LLVM-exception); keep their notices when you pass it on.
