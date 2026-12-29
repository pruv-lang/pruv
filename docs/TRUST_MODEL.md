# Pruv trust model

This document states what a program compiled by Pruv relies on, what a successful verification guarantees, what it does
not guarantee, and the gaps known today. It describes `pruvc-rs`, the Pruv compiler written in Rust. The first compiler,
written in Python (`pruvc/`), is frozen: it is kept for reference and gets no new features (docs/BUILDING.md).

The README calls the conditions that people set promises. This document uses the specification's word, contracts: the
`requires` and `ensures` clauses of a function. Claims cite the specification, the code, a test or another document in
this repository. A rule number such as R-7-8 is a numbered rule in SPEC.md (here rule 8 of section 7). When this
document and SPEC.md disagree, SPEC.md is right and this document is out of date.

## 1. What Pruv trusts

Pruv relies on the following parts without proving that they are correct. The standard library is the one exception.

- **The Z3 solver.** An obligation is one thing the compiler has to prove, for example that an index is in range. The
  verifier asks Z3 whether any input can break it. The answer `unsat` means that no such input exists, and the
  obligation then counts as proved (docs/G4B_SPEC.md:326-327, SPEC.md §7 "Proof cache"). If Z3 answers `unsat` when it
  should not, a wrong program passes. BLUEPRINT.md records that Z3 "must still be trusted as is".
  - Version: Pruv is pinned to Z3 5.3.3 through three Rust crates. `z3 =0.22.0` and `z3-sys =0.14.1` are the bindings,
    and `z3-src =503.3.0` holds the Z3 5.3.3 source (`pruvc-rs/crates/pruv-proof/Cargo.toml:11-16`). The build fails if
    the linked Z3 is not version 5.3.3 (`build.rs:109-113`).
  - Origin of the library: public builds use a vendored build, which compiles Z3 from that source instead of using a Z3
    installed on the machine. Developers can compile the same source once and reuse the library. CI downloads a library
    that was compiled from the same source and published as a release asset of this repository, and checks its SHA-256
    against a pinned value (`tools/ci/z3_lib.sh`).
  - Checks on a prebuilt library: when the compiler is built with such a reused or downloaded library, the build checks
    the version in the library's header file. It also checks a stamp file, written when the library was built, which
    records the source version, the Z3 version and the library's SHA-256. Finally, it checks that the library's SHA-256
    matches the stamp (`pruvc-rs/crates/pruv-proof/build.rs:87-91`, `:130-159`).
  - Cross-check: a nightly CI step takes a seeded sample of the queries that Z3 proved and of those it refuted. It
    solves them again with a second solver, cvc5, and fails if the two solvers disagree (`tests/cvc5_check.py`). This
    checks a sample. It is not a second proof of every build.
- **The verifier itself** (`pruvc-rs/crates/pruv-proof`). The verifier turns a program and its contracts into statements
  for Z3 to prove. Each statement is called a verification condition (VC). If the verifier builds the wrong statement,
  Z3 can prove something that does not hold for the program. Pruv has no proof that the verifier is correct. The project
  tests it in two ways.
  - Fuzzing: the fuzzer generates programs at random and compiles them. It runs the programs that pass verification and
    compares their results with an independent implementation. In over 16 thousand programs that passed verification, it
    found no contract violations (BLUEPRINT.md, Stage 0).
  - Rejection tests: `tests/run_all.py` checks that the compiler rejects every program in `tests/must_reject/`. Each fix
    for a wrongly accepted program adds a test of this kind (CONTRIBUTING.md).
- **Code generation.** The proof runs on the Pruv program before code generation
  (`pruvc-rs/crates/pruvc/src/driver.rs:583`). Nothing checks the emitted Rust source, napi bindings or LLVM IR against
  the proof. Checks that the proof makes unnecessary are removed from that output (README.md), so a bug in code
  generation can produce wrong behavior that no run-time check catches.
- **rustc and LLVM.** Rust output is compiled by rustc (toolchain pinned to 1.99.1,
  `pruvc-rs/rust-toolchain.toml:2`); the LLVM backend links `llvm-sys =221.1.2` statically
  (`pruvc-rs/crates/pruvc/Cargo.toml:36`).
- **The C runtime** `pruvc/runtime.c` and the C compiler that compiles it, used by the LLVM backend for allocation and
  panics (for example `pruvc/runtime.c:17`, `:135`).
- **Trusted Rust contracts (axioms).** An axiom is a statement the verifier accepts without proof. A `trusted rust fn`
  declares a Rust function in Pruv with a signature, `requires` and `ensures`, but no body. At each call, the verifier
  proves that the caller meets the Rust function's `requires`. It then assumes the function's `ensures`. As the
  specification warns, "the Rust code itself is not proved. A wrong contract can make wrong code 'verify'" (SPEC.md
  §6d). The same section defines two kinds of trusted Rust types.
  - A host record (`trusted rust struct`) is a Rust struct whose fields Pruv code can read. Pruv trusts that the Rust
    struct has the declared fields.
  - A handle type (`trusted rust type`) represents a Rust value whose contents Pruv cannot inspect, such as an open
    SQLite database. Pruv code cannot copy or compare handles either. The verifier knows what a trusted function reads
    from a handle only through that function's `ensures`. In the SQLite example, "The proof does not assume database
    contents" (SPEC.md §6d "Opaque foreign resources").
  - A handle may declare `ghost { name: [u8] }` fields (SPEC.md R-6d-15), which exist only in proofs and name, for
    example, the bytes fed into a hash. No run computes or checks them, so three things are trusted on top of the
    `ensures` themselves: (A1) for every call, some byte string satisfies all `ensures` about the handle's ghost
    fields (a Rust update that silently drops a chunk breaks this and makes the facts unsound); (A2) what the fields
    stand for changes only through calls that take the handle as `inout` or `take` (two handles sharing state, for
    example through an `Arc`, break this and nothing detects it); (A3) a deterministic function named in those
    `ensures` means the same as the streaming code (`bridge/crypto` has a host test of `ed25519_valid` and
    `sha256_is` against the streaming calls), and its result depends only on the lengths and contents of its
    arguments, which the prover uses. `--foreign-checks all` cannot evaluate these clauses and lists them as
    `unchecked` in `<out>.foreign.json`.

  This repository declares trusted contracts for the Rust crates under `bridge/` and for adapters such as
  `pkgs/json/adapter`. A drop effect declares what Rust may do when it destroys a value of a given type, such as
  access the file system. `--trust-report FILE` writes a report listing, for each package, the trusted Rust functions
  the compiler loaded and the trusted Rust types that declare drop effects or ghost fields (docs/G4B_SPEC.md:267-268,
  `pruvc-rs/crates/pruvc/src/trust_report.rs:137`, `:170`).
- **Built-in catalog models.** The catalog is the compiler's list of built-in operations on collections and on the
  `File`, `Process`, `Net` and `Loop` types, where `Loop` is the event loop type of SPEC.md §6n and not the `loop`
  statement. Their contracts are models written in the compiler (docs/G4B_SPEC.md:34-35). They are "part of the
  compiler" and are trusted like the compiler (docs/G4B_SPEC.md:269-275). The `sha256` builtin is implemented by a
  linked Rust crate, `sha2`, which is trusted too; the verifier "assumes no digest contents" (SPEC.md §6b).
- **The standard library** (`stdlib/`) is the exception: Pruv trusts nothing in it without proof. It is ordinary Pruv
  source code, and the compiler parses, checks and proves that source together with each program that uses it (SPEC.md
  §6k).
- **Hand-written host glue.** Glue, also called an adapter, is the Rust code that connects the host to compiled Pruv
  functions. Pruv proves none of the Rust code in the Node addon glue (`bridge/node/src/lib.rs`) or the adapter crates.
  The optional `raw_entries` setting in a program package's manifest controls who can call the generated entry
  functions. With `raw_entries = "crate"`, the compiler makes them `pub(crate)`, so only Rust code in the same crate can
  call them. As the specification puts it, "The crate is the trust boundary: code in the crate is the adapter and may
  call entries directly." In this mode the adapter keeps the program's state in a generated store, `PruvStore<T>`, and
  calls the entries inside the store's `with` method. It must follow two rules that "the types cannot enforce" (SPEC.md
  §7 "Raw entries").
  - Nothing outside the store may hold a reference or a shared handle to the state.
  - The closure passed to `with` must never catch a panic.
- **The proof cache, when enabled.** `--proof-cache DIR` is off by default (SPEC.md §7 "Proof cache"). A hit replaces a solver
  call with a stored `unsat` answer. The key is SHA-256 over the compiler version, a compiler code identity and the full
  Z3 version (`pruvc-rs/crates/pruv-proof/src/proof_cache.rs:224-226`, `:275-280`), followed by the key text: the
  `set-option` lines for timeout, rlimit and seed and one digest per solver assertion (docs/G4B_SPEC.md:318-323).
  The code identity is a SHA-256 of the running executable on Linux and the build hash `PRUV_BUILD_ID` elsewhere;
  without an identity the cache is disabled (`proof_cache.rs:308-345`; tests
  `proof_key_depends_on_compiler_identity` `:610`, `missing_identity_disables_proof_cache` `:621`).
  `PRUV_BUILD_ID` hashes the compiler crates, Cargo files (including `Cargo.lock`, which pins the vendored Z3), the
  toolchain file, `stdlib/`, `pruvc/runtime.c`, `rustc -vV` and target/profile/flag variables (`build.rs:1-84`),
  plus the prebuilt Z3 stamp when one is used (`build.rs:160-161`).

  Besides individual solver answers, the compiler can cache proof results for whole functions and modules. Each kind of
  record has its own key. All keys start with the compiler version, compiler code identity and Z3 version described
  above.

  - `--proof-cache` also stores a function record when a whole function verifies without error. On a hit, the verifier
    sends none of that function's queries to the solver. The key adds the mode flags (whether `--infer` is on, for
    example), the function itself, the types it uses, and the signatures and contracts of the functions it calls
    (`pruvc-rs/crates/pruv-proof/src/fn_key.rs:188-260`).
  - Module records require a second option, `--module-cache DIR`, also off by default. A module record means that every
    function in the module verified without error. On a hit, the verifier skips the whole module. The key adds the
    `--infer` setting and the recursion metadata of the items involved. The specification calls that metadata "the G9
    state": G9 is the feature that added recursion and recursive types (BLUEPRINT.md, general-feature track). The key
    also includes the contents of every module the proof can reach and which declaration each name in those modules
    refers to (SPEC.md §7 "Proof cache", module proof records).

  The compiler stores only successful proofs. It never stores a failed or undecided proof (SPEC.md §7 "Proof cache").
  The logs of solver answers and function records carry checksums (R-7-4). A checksum detects accidental damage but
  cannot identify who wrote a record, so the cache directory has to be trusted: "Anyone with write access can forge
  proof records" (docs/G4B_SPEC.md:420). Network filesystems are unsupported (docs/G4B_SPEC.md:334).
- **The operating system** for memory, stack, files, processes and sockets used by the runtime and the catalog.

## 2. What Pruv guarantees for a compiled program

If `pruvc-rs` verifies a program (verification on, no `--no-verify`) and the trusted base above is correct:

- No array access is out of range. Integer addition, subtraction, multiplication and negation never overflow: the
  verifier proves that each result fits its type, whether `i64` or another integer width (SPEC.md §7, items 1-2; §6p).
  No `/` or `%` has a zero divisor or divides the smallest value of its type by -1, the one case whose quotient does not
  fit. Every `alloc(n, v)` has `0 <= n <= 2^40` (SPEC.md §7, item 3).
- Every call meets the callee's `requires`, every return meets the function's `ensures`, and every `assert` holds
  (SPEC.md §7, item 4).
- Loop invariants hold, and no loop or recursion in verified code runs forever.
  - A loop invariant is a condition written on a loop. The verifier proves that it holds when the loop is entered and
    again each time the loop goes around, that is, at the end of the body and at each `continue` (SPEC.md §7, item 5).
  - A `decreases` clause gives an integer expression, called the measure. For a loop, the verifier proves that the
    measure is at least 0 at the start of each iteration and strictly smaller each time the loop goes around. A value
    that never goes below 0 cannot get smaller forever, so the loop ends. For a recursive call, the verifier proves that
    the callee's measure is at least 0 and strictly smaller than the caller's measure was at entry (SPEC.md §7, item 5).
  - Every loop has exactly one `decreases`. The programmer writes it for a `while` loop (SPEC.md §4) and for a `loop`
    (R-6r-4, SPEC.md §6r). The compiler generates it for a `for` loop (SPEC.md §6q). In a recursive cycle, every
    function needs exactly one `decreases` of its own (SPEC.md §6e).
  - This does not mean that every run finishes normally. Stack overflow or memory exhaustion can still stop the program
    (section 3). A call that waits for the outside world can wait forever, for example `ev_wait` with no timeout
    (SPEC.md §6n).
- To prove one iteration of a `while` loop, the verifier shows that the body preserves the invariants, makes the
  `decreases` measure smaller and passes every check inside the body. To keep the solver fast, the verifier temporarily
  sets aside some facts it collected before the loop. It sets aside only facts that contain a quantifier such as
  `forall` and mention nothing the loop reads or writes. One example is a bound on each element of an array the loop no
  longer touches. This is safe because fewer assumptions can only make a proof harder. In the specification's words,
  "Leaving out an assumption cannot make a wrong program pass" (SPEC.md §7, R-7-8). The verifier can use those facts
  again after the loop.
- A public function checks its `requires` at run time when the host calls it. The compiler cannot see the callers in the
  host, so it cannot prove that they meet the `requires`. If a `requires` clause is false, the call panics with
  `pruv: requires violated`. `--trust-callers` turns this check off (section 3). The check itself has two limits. It
  does its arithmetic in 128-bit integers (`i128`), and all the `requires` checks for one call share a budget of 2^30
  loop iterations for `forall` and for aggregates such as `sum`. If a value does not fit in `i128` or the budget runs
  out, the check cannot be completed and the call panics with `pruv: requires undefined`. The specification adds: "These
  limits never make a false `requires` pass" (SPEC.md §7 "Run-time `requires` and modes").
- When the host passes a buffer (an array or a `str`) into Pruv code, the entry function checks that its length is at
  most 2^40. This check does not depend on the proof: the compiled program keeps it with `--trust-callers` and with
  `--no-verify` too (SPEC.md §7 "Length bound at host boundaries"). Section 3 lists the cases that have no such check.
- Struct invariants hold whenever a struct value passes from one function to another. A struct can declare an invariant,
  which is a condition on its fields. The verifier proves it for every call argument of the struct type, for every
  returned value, and for every `inout` parameter (one that the function may modify in place) when the function exits.
  On the receiving side the verifier assumes the invariant: for each parameter when a function is entered, and after a
  call for the result and the `inout` arguments. Inside a function, a value may break its invariant temporarily, between
  field writes. Invariants exist only in the proof. Even safe mode (`--no-verify`, which compiles without a proof and
  keeps run-time checks) does not test them: "generated code is unchanged and safe mode does not check them" (SPEC.md
  §6a "Struct invariants").
- A declared cost bound is proved for every execution, in abstract work units (SPEC.md §6j).
- Foreign functions are Rust functions that Pruv code calls. Catalog operations are built-in operations on collections,
  files, processes and sockets (section 1). Pruv trusts their contracts without proving them against the Rust code. The
  `--foreign-checks` option controls which parts of those contracts the compiled program checks at run time.
  - `--foreign-checks requires` (the default) checks preconditions, the conditions that must hold at the call.
  - `--foreign-checks all` also checks postconditions, the conditions that must hold on return. This is slower.
  - `--foreign-checks off` skips both checks (section 3).

  Under the conditions in rule R-6d-2, the compiler omits the bounds check for a vector read (`vec_get`) when the
  verifier has proved that the index is in range. If a run-time contract check fails, the program stops with exit code
  101 and a message such as `pruv: foreign requires violated:` (SPEC.md §6d "Run-time boundary checks", R-6d-2).

## 3. What Pruv does not guarantee

- **Stack overflow.** Native stack depth is not checked; deep recursion, copying or freeing can overflow the stack,
  "a resource failure, never a successful result" (SPEC.md §6e).
- **Memory exhaustion.** The proof bounds sizes (SPEC.md §7, item 3), not available memory. On the LLVM backend an
  allocation failure panics with `pruv_panic_arith("allocation failed")` (`pruvc/runtime.c:17`, `:57`, `:234`).
- **Correctness of trusted contracts.** A wrong contract on a `trusted rust fn` can make wrong code verify
  (SPEC.md §6d). Rust code behind a contract is not proved; `--foreign-checks all` only adds run-time checks of
  postconditions (SPEC.md §6d "Run-time boundary checks").
- **Correctness of the contracts in your program.** A proof shows only that the code keeps its contracts. The compiler
  cannot tell whether a contract says what its author meant, and it does not notice a contract that is missing. People
  have to read the contracts (BLUEPRINT.md §6).
- **Vacuous contracts.** Contradictory `requires` or unreachable code verify silently; "normal builds make no extra
  satisfiability query" (`tests/vacuity/run.py:12-14`). A clause that is always true states nothing. It gets a warning
  only in a few syntactic shapes (`requires true`, `ensures 0 <= result` with an unsigned result, SPEC.md R-8-4); a
  clause that is always true for any other reason verifies silently.
- **Termination without verification.** With `--no-verify`, `decreases` is neither proved nor checked at run time, so
  the compiled program can loop or recurse forever (SPEC.md §6e, docs/G9_SPEC.md).
- **Timing.** Cost bounds are stated in abstract work units (SPEC.md §6j); no wall-clock bound is proved.
- **Obligations moved to the caller.** Each case below leaves a condition unchecked in the compiled program. The
  condition still has to hold: if it does not, the guarantees in section 2 no longer apply. Each item says who has to
  make sure that it holds.
  - **`--trust-callers`.** A public function no longer checks its `requires` at run time, so the caller must meet them
    (SPEC.md §7 "Run-time `requires` and modes").
  - **`--foreign-checks off`.** The compiled program skips the run-time contract checks on foreign Rust functions and on
    built-in catalog operations, so nothing at run time catches a trusted contract that is wrong. Whoever builds with
    this option relies on those contracts as written (SPEC.md §6d "Run-time boundary checks").
  - **Unchecked buffer lengths.** Proved code assumes that every array has at most 2^40 elements and every `str` has at
    most 2^40 bytes. Normally each entry function checks the buffers the host passes in, but two cases skip this
    per-call check (SPEC.md §7 "Length bound at host boundaries").
    - With `raw_entries = "crate"` in the manifest (see "Hand-written host glue" in section 1), the entry does not check
      arrays and `str` values passed directly as arguments. The adapter in the crate must pass only buffers within the
      bound. "Breaking this obligation is undefined behavior, not a panic".
    - The entry does not check collection fields inside ordinary record parameters, except the Rust-owned collections
      and state covered by rule R-6p-8. The host must not let such a field grow past 2^40 elements.
  - **`raw_entries = "unsafe"`.** The compiler also generates one `pub unsafe fn` per entry that forwards the call to
    it. Its documentation lists what the caller must guarantee: the caller upholds the `requires`, passes only state
    that this program produced and that has not changed since, and never reuses state after a panic interrupted work on
    it (SPEC.md §7 "Raw entries").
- **Completeness.** A correct program can still be rejected. Proving every property automatically is impossible
  (BLUEPRINT.md §6), and the solver can give up on correct code, for example when it runs out of time (README.md, "What
  a proof does and does not tell you").

## 4. Known gaps (all open)

- **The LLVM backend does not write the foreign contract list.** The Rust backend writes `<out>.foreign.json`; "the
  LLVM backend does not write this file yet" (SPEC.md §6d). `--trust-report` is available for every backend
  (docs/G4B_SPEC.md:277-279).
- **Near solver limits, the cache and parallelism can affect whether a build passes.** The solver gives up when it
  reaches a cap on work, a time limit or a 2 GiB cap on the Z3 heap (SPEC.md §7). Near any of these, one build can
  accept a correct program and another can reject it. Two factors affect how much work the solver needs.
  - With `--jobs N`, the verifier proves up to N functions at once. "Near the resource limit, a parallel proof may
    succeed where a serial run gives up" (SPEC.md §7 "Native output (`--emit`)").
  - When the cache supplies an answer, the solver skips that check. Skipping it can change how much work the solver
    needs for later checks. A cached function record lets the verifier skip an entire function that an earlier build
    proved. "A prior success may hide a fresh timeout" (docs/G4B_SPEC.md:484). If a function fails to verify after
    reusing a cached answer, `pruvc-rs` retries that function once from scratch without the cache and reports the second
    result (SPEC.md §7 "Proof cache").

  Neither factor can make a wrong program pass. The cache stores only `unsat` answers, which mean the solver proved the
  obligations (docs/G4B_SPEC.md:326-327).
- **The build identity does not cover the LLVM library or the C compiler.** `PRUV_BUILD_ID` is a hash computed when the
  compiler is built. Outside Linux, the proof cache uses it to distinguish compiler builds (section 1). The hash
  excludes the LLVM library linked into the compiler and the C compiler used to compile `runtime.c`
  (`pruvc-rs/crates/pruv-proof/build.rs:1-84`). Two compiler builds that differ only in the linked LLVM library
  therefore share a cache identity outside Linux. On Linux, the cache hashes the running executable instead, so this gap
  does not apply.

  Cached proofs remain valid across these builds, because no proof result depends on the LLVM library or the C compiler.
  The verifier runs before code generation and uses neither LLVM nor the C runtime. The options the compiler passes to
  the verifier do not say which backend will generate the code (`pruvc-rs/crates/pruvc/src/driver.rs:475-480`). The
  cache holds only proof results for solver queries, functions and modules (SPEC.md §7 "Proof cache").
- **Host glue is unproved.** `bridge/node/src/lib.rs` and adapter crates such as `pkgs/json/adapter` are
  hand-written Rust; the `raw_entries` adapter rules are not enforced by types (SPEC.md §7 "Raw entries").
- **The fuzzer does not cover all syntax.** It generates small programs: arrays are short and recursion depth is bounded
  by small constants, so large inputs, deep recursion and the resource limits are never reached. It also puts no
  function calls inside contracts (`bench/fuzz/README.md`).
- **No general vacuity check.** A normal build makes no extra solver query to find contradictory `requires` or
  unreachable code (`tests/vacuity/run.py:12-14`), and the warnings for clauses that state nothing cover only a few
  syntactic shapes (section 3, "Vacuous contracts").

## 5. How to report a wrongly accepted program

A wrongly accepted program is one that verifies but then, run with inputs that meet its public `requires`, breaks a
guarantee of section 2, and the cause is not one of the cases that section 3 lists. Open an issue at
<https://github.com/pruv-lang/pruv/issues> with:

1. The smallest `.pruv` source that shows it, and the input that breaks it.
2. The exact command line, the compiler commit and the platform.
3. The `--trust-report FILE` output, which names the compiler, the solver, the flags and the trusted items
   (docs/G4B_SPEC.md:269-275).
4. Whether it reproduces without `--proof-cache` and `--module-cache`, and with `--jobs 1`.

When a report is confirmed, the fix comes with a regression test: a program that the compiler must reject, under
`tests/must_reject/` or `tests/spec/`.
