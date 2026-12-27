# Building pruvc from source

## Without LLVM: Rust source and LLVM IR text

For Rust source output, install Rust via rustup (the version is pinned in
`pruvc-rs/rust-toolchain.toml`), CMake and a C++ compiler for vendored Z3.
Use Xcode Command Line Tools on macOS, GCC/G++ and Make on Linux, or MSVC
with the Windows SDK on Windows. Run the same commands on all three systems:

```sh
cd pruvc-rs
cargo build --release --locked --no-default-features -p pruvc --bin pruvc --bin pruv-order
target/release/pruvc ../examples/sum.pruv --emit rs -o sum.rs
cd ..
```

This build needs no LLVM installation and no libzstd, a library that LLVM builds
need. It still verifies programs. It can also write LLVM IR as text, because the
compiler produces that text without the LLVM library:
`pruvc-rs/target/release/pruvc examples/sum.pruv --emit ll -o sum.ll`.
`--emit obj`, `--emit staticlib` and `--emit exe` do need LLVM, so here they return
the JSON error `codegen/llvm_disabled` (exit 1). The
[release workflow](../.github/workflows/pruvc-dist.yml) publishes this build for
every `v*` tag.

The `cargo build` command above also builds `pruv-order`, a separate tool that writes
a symbol order file for the linker. You do not need it to compile Pruv programs; see
[docs/PRUV_ORDER.md](PRUV_ORDER.md).

## With LLVM 22: object files and executables

For native output, install LLVM 22 with static libraries and its system dependencies
(including Homebrew zstd on macOS). Set `LLVM_SYS_221_PREFIX` to the LLVM installation
directory and keep the default `llvm` feature. The `221` in that name is the major version of
the `llvm-sys` crate that the build uses, the one for LLVM 22. For example, on Apple silicon:

```sh
cd pruvc-rs
LLVM_SYS_221_PREFIX=/opt/homebrew/opt/llvm@22 cargo build --release --locked
cd ..
pruvc-rs/target/release/pruvc examples/sum.pruv --emit exe -o sum     # executable
pruvc-rs/target/release/pruvc examples/sum.pruv --emit rs -o sum.rs   # Rust source
pruvc-rs/target/release/pruvc examples/sum.pruv --emit ll -o sum.ll --rust-bindings sum_bind.rs   # LLVM IR (+ Rust bindings sum_bind.rs)
```
`--emit ll` writes two files: the LLVM IR text (the `-o` file) and the Rust bindings, a generated Rust file that lets a Rust program call the functions in the IR. `--rust-bindings PATH` names the bindings file. Without it, the compiler takes the `-o` name and replaces the extension with `.rs`, so `-o sum.ll` gives `sum.rs`. The example above passes `--rust-bindings sum_bind.rs` because the line before it has already written a `sum.rs`.

For `--emit exe`:

- **Windows:** not supported yet. For a Windows target the command ends with an error, because linking for Windows is not implemented.
- **Output name:** if you omit `-o`, the compiler uses the input name without its extension (`examples/sum.pruv` gives `examples/sum`). For a Windows target it adds `.exe`.
- **Linker:** with or without `-o`, the compiler runs the program named by the environment variable `PRUVC_LINKER`. If that is not set, it uses `cc` on Linux. On macOS it uses what `xcrun --find cc` prints, or `cc` if that fails.

Other options (SPEC.md describes every option):

- `--no-verify`: skip the proof. The program then checks indexing and arithmetic while it runs and panics when a check fails.
- `--trust-callers`: leave out the run-time check of `requires` that public functions normally do when they are called. This is for benchmarking; you must then trust every caller to meet the `requires` lines.
- `--contract-budget N` (for testing): the largest number of loop steps that those `requires` checks may take in one call (default 2^30).
- `--target TRIPLE`: the platform to generate code for (default: this machine).
- `-mcpu=CPU`: the CPU to optimize for (default `generic`; `native` means this machine).
- `--backend rust|llvm`: the older spelling of `--emit rs` / `--emit ll`, kept for compatibility.
- `--also-llvm LL RS` (for testing): together with `--emit rs`, also write the LLVM IR to the file LL and its Rust bindings to the file RS.

The test tools (`tests/run_all.py` and others) use `pruvc-rs/target/release/pruvc` by default. With `--compiler py` they use the frozen Python implementation instead, and with `--compiler-path PATH` a compiler in another location.

## Frozen Python implementation
The Python 3.9 prototype in `pruvc/` parses Pruv, checks types and effects, runs proofs with Z3 and writes
Rust source. You compile that source with `rustc`:

```
python3 -m venv .venv && .venv/bin/pip install z3-solver
.venv/bin/python pruvc/pruvc.py examples/sum.pruv -o sum.rs && rustc -O sum.rs
```

We keep the prototype for reference. It gets no new features. Language changes go only into `pruvc-rs/`.

`tests/golden.py` compares output from `pruvc` in `pruvc-rs/` with saved expected output (golden files in
`tests/golden/*.txt`). Two optional switches make the tests use the prototype as well. CI uses neither:

- On `tests/run_all.py`, `--compiler py` runs tests with the prototype instead of `pruvc`.
- On `tests/m3_all.py`, `--vs-py` runs both compilers and compares their outputs.
