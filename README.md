# Pruv

A programming language where AI writes the code, people read only the promises, and the compiler proves that the code
keeps them. Checks that the proof makes unnecessary are removed, so the program runs as fast as Rust.

**Status: prototype (v0.1).** The language still changes. It is already used in production by
**[Lair](https://github.com/elitekid/lair)**, a desktop app for AI coding agents, with
[about 64,000 lines of Pruv](https://github.com/elitekid/lair/tree/main/native).

[한국어](README.ko.md) · [Language specification](SPEC.md) · [What you have to trust](docs/TRUST_MODEL.md) ·
[Blueprint](BLUEPRINT.md) · [Discussions](https://github.com/pruv-lang/pruv/discussions)

## What it looks like

A person writes or reviews the four lines between the function name and the `{`. The body can come from an AI.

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

Loops need one more thing, the facts that stay true on every turn (`invariant`). The AI writes those too:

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

From these the compiler proves that `a[i]` is inside the array and that `s + a[i]` cannot overflow, so the loop runs
without either check. `requires` is checked once, when the function is called from outside.

## Try it

Download the archive for your system from the [v0.1.0 release](https://github.com/pruv-lang/pruv/releases/tag/v0.1.0):
macOS (Apple silicon), Linux (x64, glibc 2.39 or newer, such as Ubuntu 24.04) or Windows (x64, with the
[Visual C++ Redistributable](https://aka.ms/vs/17/release/vc_redist.x64.exe)). For example, on a Mac:

```sh
curl -LO https://github.com/pruv-lang/pruv/releases/download/v0.1.0/pruvc-aarch64-apple-darwin.tar.gz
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

The downloads write Rust source, Node-API modules and LLVM IR text. To get object files and executables directly, build
the compiler with LLVM 22: see [docs/BUILDING.md](docs/BUILDING.md).

## Benchmarks

Time of a Pruv program divided by the time of hand-written Rust that does the same job with the same algorithm. Below
1.00 means Pruv is faster. The range in brackets is the 95% confidence interval; when it includes 1.00, treat the two
as equal.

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
keeps. The first column is what the downloaded compiler gives you; the second needs a build with LLVM. Peak memory
is 0.71 of Rust on bedcov, 0.92 on primes, and within about 2% of Rust on the rest.

What the table does not show:

- **brainfuck**: the published Rust program it was ported from is faster than both columns: it takes 0.82 of the time of the
  hand-written Rust here. It uses arrays of enum values, which Pruv does not have yet, so the table compares with a
  version that does without them.
- **base64** through LLVM misses our own limit, which is to be no more than 5% slower with 95% confidence.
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
| Contracts, loop invariants, termination, overflow and bounds proofs, counterexamples | Works |
| Structs, enums, pattern matching, generics, traits, closures, modules, borrowed and in-place parameters | Works |
| Strings, bytes, `f64`, `Vec`, `HashMap`, sorting and searching | Works |
| Files, child processes, TCP, async loops, parallel calls (`par`) | Works |
| Calling Rust libraries; being called from Rust and Node/Electron | Works; the contract on a Rust function is trusted, not proved |
| Output: Rust source, LLVM IR, objects, executables | Works; executables for Windows go through Rust source |
| Finding loop invariants automatically (`--infer`) | Partial, off by default |
| Bounds on the amount of work (`cost`) | Partial |
| Falling back to generated tests when a proof fails | Not yet |
| Editor support, package registry, debugger integration | Not yet |
| Stable syntax | Not yet; the language can change before 1.0 |

A pull request that changes more than documentation runs the full test suite on Linux, and Windows jobs when the change
can affect processes, async, Node-API or the Windows build. macOS runtime tests run after each merge, and every job on
all three systems runs nightly. The plan behind the open rows is in [BLUEPRINT.md](BLUEPRINT.md).

## What a proof does and does not tell you

- **It covers what the promises say, nothing more.** A missing or wrong promise is not caught. That is why people read
  the promises.
- **You trust the compiler.** Pruv's checker, its code generation, the Z3 solver, and rustc or LLVM are tested, not
  proved. So are the contracts written for Rust libraries.
- **A correct program can be rejected** when the solver cannot find the proof. The error then says that the solver gave
  up and gives no counterexample.
- Running out of memory or stack is not ruled out.

[docs/TRUST_MODEL.md](docs/TRUST_MODEL.md) lists every trusted part and every known gap.

## How it differs from similar tools

| | You write | Proved by | Runs as |
|---|---|---|---|
| **Pruv** | A small Rust-like language with contracts | Z3, helped by loop invariants and asserts | Rust source or LLVM; also Node modules |
| [Verus](https://github.com/verus-lang/verus) | A subset of Rust with specifications and proofs | Z3, helped by proof code | Rust |
| [Dafny](https://github.com/dafny-lang/dafny) | Its own language with contracts | An SMT solver, helped by lemmas | C#, Go, Python, Java or JavaScript |
| [SPARK](https://docs.adacore.com/spark2014-docs/html/ug/) | A subset of Ada with contracts | SMT solvers, optionally Coq | Ada, native code |
| [Rattle](https://github.com/anthropics/rattle) | A Rust-like language; contracts and proofs in the AnTT proof assistant | Written proofs, checked down to the machine code | x86-64 Linux programs |

Pick Verus if the code has to stay Rust, SPARK if you need a tool with a long industrial record, and Rattle if the
compiler's output must be proved too (it is a research preview). Pruv aims at everyday application code: the solver does
most of the proof work, errors are made for coding agents, and the result drops into an existing Rust or Node project on
macOS, Linux and Windows.

A new language has no training data. The syntax therefore stays close to Rust, and agents learn the rest from
[SPEC.md](SPEC.md) and the compiler's errors. In an early, small experiment a model that had never seen Pruv solved 9 of
10 easy problems on the first try from the specification alone, and the tenth after one error message; it solved all 10
in Rust on the first try.

## More

- [Using Pruv from Node and Electron](bridge/node/README.md)
- [Reading and indexing documents](pkgs/documents/README.md): text, CSV, spreadsheets, Word, PDF, images
- [Ordering functions in a release library with `pruv-order`](docs/PRUV_ORDER.md)
- [Contributing](CONTRIBUTING.md) · [Reporting a security problem](SECURITY.md)

## License

MIT or Apache-2.0, at your option ([LICENSE-MIT](LICENSE-MIT), [LICENSE-APACHE](LICENSE-APACHE)). Code from other
projects is listed in [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md). A compiler you build includes Z3 (MIT) and, by
default, LLVM (Apache-2.0 WITH LLVM-exception); keep their notices when you pass it on.
