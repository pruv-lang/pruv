# Pruv

Korean version: [README.ko.md](README.ko.md)

A language where AI writes the code, humans read only the promises (contracts), and the compiler proves that the code keeps those promises.
Safeguards that have been proven (range checks, overflow checks) are erased so the program runs fast.

- Language specification: [SPEC.md](SPEC.md)
- Blueprint (goals and stage plan): [BLUEPRINT.md](BLUEPRINT.md)
- Experiment results: [RESULTS.md](RESULTS.md)

## Current status (prototype v0.1)
The canonical compiler is the Rust implementation `pruvc` (`pruvc-rs/`). It embeds Z3 and emits Rust source, Rust with
Node-API wrappers (`--emit napi`) or textual LLVM IR. The default build also links LLVM 22 for object and executable output.
The Python implementation `pruvc/` is FROZEN since bundle PF (decision 2026-11-25): it stays in the tree but gets no new features; new language features go into the Rust compiler `pruvc-rs/` only.
The test harness runs Rust only by default. The old py-vs-rs comparisons (`tests/diff_parse.py`, `diff_trace.py`, `diff_llvm.py`, `diff_rust.py`, `diff_compilers.py`, `m3_all.py`) became golden-file checks (`tests/golden.py`, files in `tests/golden/`); the old comparison is opt-in via `--vs-py` and not run by CI. `tests/run_all.py --compiler py` is also opt-in and not run by CI.
The default tests target the Rust implementation (the release build is on hold).

### Building pruvc

For Rust source output, install Rust via rustup (the version is pinned in
`pruvc-rs/rust-toolchain.toml`), CMake and a C++ compiler for vendored Z3.
Use Xcode Command Line Tools on macOS, GCC/G++ and Make on Linux, or MSVC
with the Windows SDK on Windows. Run the same commands on all three systems:

```sh
cd pruvc-rs
cargo build --release --locked --no-default-features -p pruvc --bin pruvc
target/release/pruvc ../examples/sum.pruv --emit rs -o sum.rs
cd ..
```

This build needs no LLVM installation or libzstd. It retains verification and
textual IR output. Native `--emit obj` and `--emit exe` return the JSON error
`codegen/llvm_disabled` (exit 1). The [artifact workflow](.github/workflows/pruvc-dist.yml)
builds this variant on manual dispatch or a `pruvc-v*` tag push.

For native output, install LLVM 22 with static libraries and its system dependencies
(including Homebrew zstd on macOS). Set `LLVM_SYS_221_PREFIX` to the LLVM installation
directory and keep the default `llvm` feature. For example, on Apple silicon:

```sh
cd pruvc-rs
LLVM_SYS_221_PREFIX=/opt/homebrew/opt/llvm@22 cargo build --release --locked
cd ..
pruvc-rs/target/release/pruvc examples/sum.pruv --emit exe -o sum     # executable
pruvc-rs/target/release/pruvc examples/sum.pruv --emit rs -o sum.rs   # Rust source
pruvc-rs/target/release/pruvc examples/sum.pruv --emit ll -o sum.ll --rust-bindings sum_bind.rs   # LLVM IR (+ Rust bindings sum_bind.rs)
```
If `--rust-bindings` is omitted, `--emit ll` writes the bindings to the `-o` name with its extension stripped and `.rs` appended (sum.ll → sum.rs), so give it a different name to avoid overwriting the sum.rs from the rs example above.
If `-o` is omitted, `--emit exe` uses the input name with its extension stripped (with `.exe` appended for a Windows target) and links with the system linker (the environment variable `PRUVC_LINKER` if set; otherwise macOS `xcrun --find cc` (or `cc` if that is missing), Linux `cc`). Linking an exe for a Windows target is not supported yet (only the `.exe` naming rule is in place). Other options:
`--no-verify`, `--trust-callers`, `--contract-budget N` (for testing), `--target TRIPLE`, `-mcpu=CPU`, `--backend rust|llvm`, `--rust-bindings PATH`, `--also-llvm LL RS` (together with `--emit rs`, for testing).
The test tools (`tests/run_all.py` etc.) use this binary by default (`--compiler py` for the Python implementation, `--compiler-path` for another location).

### Node-API output (`--emit napi`)

`pruvc bench/l0/stamp.pruv --emit napi -o stamp.rs` emits the Rust implementation
and a checked `#[napi]` export for Node and Electron. Compile it as a module in
a napi-rs v3 cdylib. See the [type mapping, restrictions and Windows build](bridge/node/README.md#generated-node-api-entries).

### Frozen Python implementation (no new features since bundle PF, 2026-11-25)
A Python 3.9 + z3 prototype: parser → type and effect checking → z3 proof → Rust code generation → rustc.

```
python3 -m venv .venv && .venv/bin/pip install z3-solver
.venv/bin/python pruvc/pruvc.py examples/sum.pruv -o sum.rs && rustc -O sum.rs
```

### Policy for new features
A new language feature goes into the Rust implementation `pruvc-rs/` only (the Python `pruvc/` is frozen) and is covered by the golden-file checks (`tests/m3_all.py`, `tests/golden.py`). The default tests target the Rust implementation (the release build is on hold).

## License
You may choose either MIT or Apache-2.0 ([LICENSE-MIT](LICENSE-MIT), [LICENSE-APACHE](LICENSE-APACHE)).
Unless stated otherwise, contributions submitted to this repository are made under the same two licenses.
The Rust implementation's executable statically includes z3 (MIT) and, with the default feature, LLVM (Apache-2.0 WITH LLVM-exception). When distributing the executable, include z3's MIT notice with it.
