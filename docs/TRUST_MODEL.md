# Pruv trust model

This document states what a program compiled by Pruv relies on, what a successful verification guarantees, what it
does not guarantee, and the holes known today. It describes the Rust compiler `pruvc-rs` (the Python `pruvc/` is
frozen, docs/BUILDING.md). Every claim points at the specification, the code or a test; when this document and SPEC.md
disagree, SPEC.md is the rule and this document is out of date.

## 1. What Pruv trusts

A verified build is only as sound as the following parts. None of them is proved by Pruv.

- **The Z3 solver.** An obligation counts as proved when Z3 answers `unsat` (docs/G4B_SPEC.md:326-327,
  SPEC.md §7 "Proof cache"). BLUEPRINT.md records that Z3 "must still be trusted as is". The version is pinned: `z3 =0.22.0`,
  `z3-src =503.3.0`, `z3-sys =0.14.1` (`pruvc-rs/crates/pruv-proof/Cargo.toml:11-16`). Public builds use the
  vendored build; a developer machine may use the same source prebuilt, and CI links a library that a vendored build of
  it made, published as a release asset of this repository and pinned by SHA-256 (`tools/ci/z3_lib.sh`). The header, stamp and archive hash of such a library are checked (`pruvc-rs/crates/pruv-proof/build.rs:87-91`, `:130-159`). Any linked Z3 other than 5.3.3 fails the build
  (`build.rs:109-113`). A nightly CI step re-solves a seeded sample of the proved and refuted queries with cvc5 and fails on a disagreement (`tests/cvc5_check.py`); it is sampling, not a second proof of every build.
- **The verifier itself** (VC generation in `pruvc-rs/crates/pruv-proof`). Its evidence is testing, not proof:
  random-program fuzzing found 0 contract violations in 12,000 proof-passing programs,
  plus the reject regressions run by `tests/run_all.py` (CONTRIBUTING.md).
- **Code generation.** Proof runs on the Pruv program before code generation
  (`pruvc-rs/crates/pruvc/src/driver.rs:583`); nothing checks the emitted Rust source, napi bindings or LLVM IR
  against the proof. Proved checks are erased from that output (README.md), so a codegen bug can produce unchecked
  wrong behavior.
- **rustc and LLVM.** Rust output is compiled by rustc (toolchain pinned to 1.99.1,
  `pruvc-rs/rust-toolchain.toml:2`); the LLVM backend links `llvm-sys =221.1.2` statically
  (`pruvc-rs/crates/pruvc/Cargo.toml:36`).
- **The C runtime** `pruvc/runtime.c` and the clang that compiles it, used by the LLVM backend for
  allocation and panics (for example `pruvc/runtime.c:17`, `:135`).
- **Trusted Rust contracts (axioms).** A `trusted rust fn` has no body; the prover checks its callers' `requires` and
  then assumes its `ensures`; "the Rust code itself is not proved. A wrong contract can make wrong code 'verify'"
  (SPEC.md §6d). Trusted Rust host records and handle types are part of the same section ("The proof does not
  assume database contents", SPEC.md §6d "Opaque foreign resources"). In this repository such contracts front the
  Rust crates under `bridge/` and adapters such as `pkgs/engineimport/adapter`. `--trust-report FILE` lists the
  loaded trusted Rust functions and the trusted Rust types with drop effects, per package (docs/G4B_SPEC.md:267-268,
  `pruvc-rs/crates/pruvc/src/trust_report.rs:137`, `:166`).
- **Built-in catalog models.** Collections, `File`, `Process`, `Net` and `Loop` operations carry contracts that are
  "part of the compiler" and are trusted like the compiler (docs/G4B_SPEC.md:269-275). The `sha256` builtin is
  implemented by a linked crate (SPEC.md §6b).
- **The standard library** `stdlib/` is source that is proved together with each program (SPEC.md §6k),
  so it is not an axiom.
- **Hand-written host glue.** `bridge/node/src/lib.rs` (Node addon glue) and adapter crates are ordinary Rust, not
  Pruv. Under manifest `raw_entries` "the crate is the trust boundary" and the adapter keeps two rules "the types
  cannot enforce" (SPEC.md §7 "Raw entries").
- **The proof cache, when enabled.** `--proof-cache DIR` is off by default (SPEC.md §7 "Proof cache"). A hit replaces a solver
  call by a stored `unsat` answer. The key is SHA-256 over the compiler version, a compiler code identity and the full
  Z3 version (`pruvc-rs/crates/pruv-proof/src/proof_cache.rs:224-226`, `:275-280`), followed by the key text: the
  `set-option` lines for timeout, rlimit and seed and one digest per solver assertion (docs/G4B_SPEC.md:318-323).
  The code identity is a SHA-256 of the running executable on Linux and the build hash `PRUV_BUILD_ID` elsewhere;
  without an identity the cache is disabled (`proof_cache.rs:308-345`; tests
  `proof_key_depends_on_compiler_identity` `:610`, `missing_identity_disables_proof_cache` `:621`).
  `PRUV_BUILD_ID` hashes the compiler crates, Cargo files (including `Cargo.lock`, which pins the vendored Z3), the
  toolchain file, `stdlib/`, `pruvc/runtime.c`, `rustc -vV` and target/profile/flag variables (`build.rs:1-84`),
  plus the prebuilt Z3 stamp when one is used (`build.rs:160-161`). Function records add mode flags and the reachable
  interfaces (`pruvc-rs/crates/pruv-proof/src/fn_key.rs:188-260`); module records add `--infer`, the G9 state and the
  content and name resolution of every reachable module (SPEC.md §7 "Proof cache", module proof records). Only proved answers are stored
  (SPEC.md §7 "Proof cache"). The cache directory is checksummed (R-7-4) but not authenticated, so it is trusted not to be
  edited by hand; network filesystems are unsupported (docs/G4B_SPEC.md:334).
- **The operating system** for memory, stack, files, processes and sockets used by the runtime and the catalog.

## 2. What Pruv guarantees for a compiled program

If `pruvc-rs` verifies a program (verification on, no `--no-verify`) and the trusted base above is correct:

- No out-of-range array access, no i64 overflow of `+ - * unary-`, no division by zero or unrepresentable quotient,
  and every `alloc(n, v)` has `0 <= n <= 2^40` (SPEC.md §7, items 1-3).
- Every call meets the callee's `requires`, every return meets the function's `ensures`, and every `assert` holds
  (SPEC.md §7, item 4).
- Loop invariants hold on entry and on every back edge; `decreases` measures are non-negative and strictly decrease,
  for loops and for recursive calls (SPEC.md §7, item 5). A `while` loop needs exactly one `decreases` (SPEC.md §4),
  as does a measured `loop` (R-6r-4, SPEC.md §6r) and a recursive cycle (SPEC.md §6e), so proved code terminates
  apart from the cases in section 3.
- Leaving out pre-loop path facts in `while` iteration conditions (R-7-8) does not make a wrong program pass
  (SPEC.md §7, R-7-8).
- At host boundaries, a public function's `requires` are checked at run time; a violation panics with
  `pruv: requires violated`; two run-time resource limits (i128 contract arithmetic, a 2^30 iteration budget) panic
  with `pruv: requires undefined` and "never make a false `requires` pass" (SPEC.md §7 "Run-time `requires` and modes").
- Every place where a host buffer enters proved code checks the `0..=2^40` length bound, in every mode including
  `--trust-callers` and `--no-verify` (SPEC.md §7 "Length bound at host boundaries"), except the cases listed in section 3.
- Struct invariants are proved at their handoffs and assumed at the listed places; they are proof-only and leave the
  generated code unchanged (SPEC.md §6a "Struct invariants").
- A declared cost bound is proved for every execution, in abstract work units (SPEC.md §6j).
- Under `--foreign-checks requires` (the default) foreign and catalog preconditions are checked at run time, except
  proved catalog checks that R-6d-2 removes; `all` also checks postconditions; failures exit 101
  (SPEC.md §6d "Run-time boundary checks", R-6d-2).

## 3. What Pruv does not guarantee

- **Stack overflow.** Native stack depth is not checked; deep recursion, copying or freeing can overflow the stack,
  "a resource failure, never a successful result" (SPEC.md §6e).
- **Memory exhaustion.** The proof bounds sizes (SPEC.md §7, item 3), not available memory. On the LLVM backend an
  allocation failure panics with `pruv_panic_arith("allocation failed")` (`pruvc/runtime.c:17`, `:57`, `:234`).
- **Correctness of trusted contracts.** A wrong contract on a `trusted rust fn` can make wrong code verify
  (SPEC.md §6d). Rust code behind a contract is not proved; `--foreign-checks all` only adds run-time checks of
  postconditions (SPEC.md §6d "Run-time boundary checks").
- **Correctness of the specification itself.** A proof shows only that "the code keeps the contract"; a wrong or
  missing contract cannot be caught, so humans must read the contracts (BLUEPRINT.md §6).
- **Vacuous contracts.** Contradictory `requires` or unreachable code verify silently; "normal builds make no extra
  satisfiability query" (`tests/vacuity/run.py:12-14`). The opposite case, a clause that states nothing, gets a
  warning only in a few syntactic shapes (`requires true`, `ensures 0 <= result` with an unsigned result, SPEC.md
  R-8-4); a clause that is always true for any other reason verifies silently.
- **Termination without verification.** `--no-verify` does not check `decreases` and may recurse forever
  (SPEC.md §6e).
- **Timing.** Cost bounds are stated in abstract work units (SPEC.md §6j); no wall-clock bound is proved.
- **Obligations moved to the caller.** `--trust-callers` turns off the run-time `requires` check (BLUEPRINT.md);
  `--foreign-checks off` skips foreign run-time checks (SPEC.md §6d "Run-time boundary checks"); under `raw_entries = "crate"` direct
  arrays and `str`, and collection fields of ordinary record parameters outside R-6p-8, are not length-checked per
  call and the caller keeps them at most 2^40 (SPEC.md §7 "Length bound at host boundaries"); `raw_entries = "unsafe"` forwarders state their
  safety conditions as caller duties (SPEC.md §7 "Raw entries").
- **Completeness.** A correct program can still be rejected: proving every property automatically is impossible,
  and even correct code can be blocked by a proof timeout.

## 4. Known gaps (all open)

- **The LLVM backend does not write the foreign contract list.** The Rust backend writes `<out>.foreign.json`; "the
  LLVM backend does not write this file yet" (SPEC.md §6d). `--trust-report` is available for every backend
  (docs/G4B_SPEC.md:277-279).
- **Acceptance near resource limits can depend on cache and parallelism.** "Near the resource limit, a parallel proof
  may succeed where a serial run gives up" (SPEC.md §7 "Native output (`--emit`)"). With function records, "A prior success may hide a fresh
  timeout" (docs/G4B_SPEC.md:484). Skipping cached checks can change the cost of later checks; Rust retries only a
  function that reported an error, once, without lookups (SPEC.md §7 "Proof cache"). This changes whether a build is
  accepted, not what a reused answer means: only `unsat` answers are stored (docs/G4B_SPEC.md:326-327).
- **The build identity does not cover the LLVM library or the C toolchain.** The inputs hashed into `PRUV_BUILD_ID`
  (`pruvc-rs/crates/pruv-proof/build.rs:1-84`) do not include the linked LLVM library or the clang used for
  `runtime.c`. The verifier options carry no backend (`pruvc-rs/crates/pruvc/src/driver.rs:467-472`) and only solver
  queries, functions and modules are cached (SPEC.md §7 "Proof cache"), so a proof verdict does not depend on them;
  outside Linux, two compilers that differ only in the linked LLVM share one cache identity.
- **Host glue is unproved.** `bridge/node/src/lib.rs` and adapter crates such as `pkgs/engineimport/adapter` are
  hand-written Rust; the `raw_entries` adapter rules are not enforced by types (SPEC.md §7 "Raw entries").
- **The fuzzer does not cover all syntax.** Recursion and deeply nested loops are outside the fuzzer generator.
- **No vacuity check by default** (`tests/vacuity/run.py:12-14`), as in section 3.

## 5. How to report a wrongly accepted program

A wrongly accepted program is one that verifies but, at run time with inputs that meet its public `requires`, breaks
an item of section 2 without involving an item of section 3. Open an issue at
<https://github.com/pruv-lang/pruv/issues> with:

1. The smallest `.pruv` source that shows it, and the input that breaks it.
2. The exact command line, the compiler commit and the platform.
3. The `--trust-report FILE` output, which names the compiler, the solver, the flags and the trusted items
   (docs/G4B_SPEC.md:269-275).
4. Whether it reproduces without `--proof-cache` and `--module-cache`, and with `--jobs 1`.

A confirmed report is fixed together with a regression that must be rejected, under `tests/must_reject/` or
`tests/spec/`.
