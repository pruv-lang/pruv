# Pruv Blueprint

> Pruv is a language in which the compiler proves that AI-written code always meets the conditions people set. So instead of reading all the code, a person checks only those few lines of conditions. Pruv calls these conditions promises; other languages and tools call them contracts. Both words appear in this document and mean the same thing.
> Checks that the proof makes unnecessary are removed, so the program runs as fast as Rust.


> **Name.** Pruv is pronounced /pruːv/ "proov": a phonetic spelling of prove, and also the Esperanto root `pruv-` = to prove. The compiler is `pruvc`, the extension is `.pruv`. Spoken, it sounds the same as "prove", so spell it out when you introduce it.

## 1. Why build this

- AI now writes a lot of code, but it is hard to trust code that AI wrote. Having humans read and review everything breaks down as scale grows.
- Dafny, SPARK, and Liquid Haskell have long supported contracts and proofs, but few developers use them. We think the reason is that writing contracts and proofs by hand is too tedious. AI can take over that work.
- People read only the promises, so a promise should say what the code does, not only that values stay in range.
- When the compiler proves that a run-time check (an array bounds check, for example) can never fail, it leaves that check out of the compiled program. So a proof costs compile time but nothing at run time. In our measurements, Pruv programs run as fast as hand-written Rust.

**Our goal is a language whose compiler proves that AI-written code always meets the conditions people set and whose programs run as fast as hand-written Rust and stay that fast as they grow.**

The final shape is a **general-purpose standalone language** like Rust. It has its own syntax and its own compiler (frontend), and borrows only machine-code generation from LLVM.
Pruv will first spread as a layer on top of existing languages (§5). That is a route to adoption, not a limit of the language.

**Scope goal: whole applications, not only a few core functions.** An application's own code (state, rules, files, processes, network, screen logic) should be writable in proven Pruv. Common libraries are written in Pruv while the language grows; an existing Rust library is borrowed, for now, only where a wrong implementation would open a security hole or the component is too large. Each library gets a "trusted contract": a contract that the compiler takes as true without proving it. Pruv implementations then replace these libraries, starting with the small pieces where a mistake is dangerous (parsers, path and permission checks, protocols, document conversion). Calls into the operating system itself (opening a file, starting a process, opening a socket) stay in Rust code that only converts values and makes the call. For a very large component, only the core may be proved. The rest is compiled in safe mode, which keeps the run-time checks.
- A Rust library is only trusted to meet its contract. We replace the library with Pruv code so that the compiler can prove the contract is met. Speed is not the reason for the replacement, but it is a requirement: Pruv run time divided by hand-written Rust run time for the same work must be at most 1.0. We aim below 1.0 only where a run-time check demonstrably blocks a loop optimization.

## 2. Design principles

1. **One way**: the language aims at one way to do each thing. This reduces what the AI has to choose.
2. **Locality**: effects (io, alloc) and the contract are all visible in the function header. No global state, implicit conversions, overloading, or macros.
3. **Fewer ways to go wrong**: use Option instead of null, Result instead of exceptions. Immutability is the default. Overflow and out-of-range access are proof targets.
4. **Built-in contracts**: `requires`, `ensures`, `invariant`, and `decreases` are part of the language. The compiler uses z3, an SMT solver, to find the proofs. When z3 proves that a run-time check, such as a bounds or overflow check, can never fail, the compiler omits that check. So the proof that makes the code safe also removes run-time work.
5. **Costs are visible**: allocation and copying show up in the syntax. A function can also state, in a `cost` clause, an upper bound on the work it does (first implementation, `docs/STAGE5_SPEC.md`).
6. **The compiler is the AI's conversation partner**: it reports errors as JSON, with counterexamples and suggested fixes.
7. **Learnable without training data**: the syntax is made similar to Rust, and `SPEC.md` states every rule. The spec has grown too long to read in one go, so an AI reads the sections it needs and learns the rest from the compiler's errors.

## 3. Current state (v0.1)

| Item | Content |
|---|---|
| Spec | `SPEC.md`: types, contracts, effects, collections, modules, foreign functions, I/O |
| Compiler | `pruvc-rs/` (Rust, canonical): parser → type and effect check → z3 verification → Rust source or LLVM IR (array accesses proved in range carry no run-time bounds check). `pruvc/` (Python) is the frozen first implementation |
| Test rig | `bench/`: problems, reference implementations, random tests, performance measurement, mutation testing |
| Regression tests | `tests/run_all.py`: rejections (`tests/must_reject/`), examples, runtime tests (`tests/runtime/`) on both backends |
| Runtime safety | public functions check requires at runtime (turned off with `--trust-callers`), `--no-verify` is a safe mode with checks |

### Summary of experiment results
- An AI model that had never seen the language read only the spec and passed 9 of 10 problems in Pruv on the first attempt, and one JSON error brought it to 10/10. In Rust it was 10/10 on the first attempt.
- Mutation testing: we changed one operator or constant in a function body at a time, leaving the promises unchanged. Of 79 changes that made programs return wrong results in tests, the compiler rejected 73 (92%). The other 6 changes were in functions with no promise specifying the return value. After we added such promises using `sum` and `count` over ranges, the compiler rejected all 79.
- Speed: on nine small programs, the geometric mean of Pruv run time divided by hand-written Rust run time is 0.95 through Rust source and 0.93 through LLVM. Below 1.00 means Pruv is faster. Measured on one machine on 2026-12-24 (table and conditions in README.md).
- Limits: the problems are easy, only one model was tried, and mutation testing covered only the author's solutions.

## 4. Plan by stage

Each stage moves to the next only when the test numbers (first-attempt pass rate, fraction of mutants caught, speed) actually go up.

### Standalone execution (done)
A `pruvc` built with LLVM 22 turns `.pruv` into an executable by itself, with no Python and no rustc.
- The downloaded compiler is built without LLVM. It writes Rust source, Node-API modules, and LLVM IR text; object files and executables need a compiler built with LLVM 22 (`docs/BUILDING.md`).
- z3 is linked statically into the compiler, and so is LLVM in that build. Linking the final executable goes through the system C compiler driver (`cc`), as Rust does. Linking an executable for a Windows target is not supported yet; Windows executables go through Rust source.
- The gains are easier distribution and more room for speed: proof results go directly to LLVM (`nsw`, value ranges, `noalias`).
- The compiler was first written in Python and then rewritten in Rust. The Rust implementation is canonical; the Python implementation is frozen.
- The runtime support code is C (`pruvc/runtime.c`, precompiled and embedded). Out-of-range and requires violations use the same message and exit code 101 on both backends, and both follow the same two modes (proof/safe), the public-function requires check, and `--trust-callers`.
- Design: `docs/M3_C4_SPEC.md` (the compiler in Rust, C4 in the compiler path below) and `docs/M2_G1_SPEC.md` (structs and enums, G1 in the general-feature track below).

### Stage 0: verifier trust (done)
- A soundness bug is an error in the verifier that lets a wrong program pass. Each one we find gets a regression test: a program under `tests/must_reject/` that the compiler must reject. Two examples of what the verifier has to get right:
  - In `a && f(x)`, the call `f(x)` runs only when `a` is true; in `a || f(x)`, only when `a` is false. The verifier may assume the `ensures` of `f` only on the path where the call actually runs.
  - The verifier assumes that every array has a length from 0 to 2^40. `alloc(n, v)` creates an array of length `n`, so the compiler accepts it only if it can prove `0 <= n <= 2^40`. Otherwise a program could create an array that contradicts the assumption.
- Random-program fuzzing: over 16 thousand proof-passing programs with 0 promise violations (Rust and LLVM × proof and safe modes, independent oracle).
- `--no-verify` does checked indexing and arithmetic, and checks requires at execution on public-function boundaries.
- The verifier proves that contract expressions are defined wherever they run, including that indices are in bounds and divisors are nonzero. Otherwise it reports `verify/contract_domain`.
- Public functions check `requires` at run time because the compiler cannot see callers outside Pruv. A check that uses `forall` or an aggregate such as `sum` loops over a range, so all the checks for one call share a budget of 2^30 loop iterations by default (`--contract-budget N` changes it).
- A `requires` that says an array is sorted is written as a comparison of every pair of elements. The verifier uses that form; the run-time check compares only neighboring elements, in one O(n) pass.
- One limit is left: run-time contract arithmetic uses 128-bit integers (`i128`). If a value does not fit, the check stops and the call panics with `pruv: requires undefined`, as it does when the iteration budget runs out. Neither case lets a false `requires` pass.

### Stage 1: refinement types and automatic invariant inference (from Liquid Haskell)
- Attach conditions to types, as in `a: [i64 | -1_000_000_000..=1_000_000_000; <=1_000_000]`: the part before `;` is a closed range (`..=`) for each element, and the part after it bounds the length (`<=N`). The `1e9` notation is not accepted.
- Generate common invariant candidates and keep only those z3 finds true (the Houdini method). The plan continues with interval analysis and, if that still fails, giving the AI a counterexample and taking its suggestions.
- Effect: the AI writes less, and "correct but proof failed" decreases.
- Design: `docs/STAGE1_SPEC.md` and `docs/STAGE1_B_INFER.md`.
- **Done:** refinement types, expanded into ordinary contracts; and `--infer`, template Houdini with a final re-verification, an explicit opt-in. With the loop invariants deleted from the ten bench solutions, `--infer` proves 7 of them. Across 298 mutants it makes no wrong program pass: the one mutant it newly accepts returns the same results as the original (`bench/inference/mutate_infer_32.json`).
- **Open:** the remaining failures need relational invariants (interval relations, accumulator–array relations, partial-sum quantification). Interval analysis is not implemented and `--infer` is off by default.

### Stage 2: aggregate functions for contracts (first part done)
- Write `sum/count/max/min(k in lo..hi: e)` in contracts. The compiler automatically inserts a one-step unfolding lemma.
- Result: with aggregate contracts added, the compiler rejected all 79 changes that made programs return wrong results in tests (section 3), with 1 false positive unchanged.
- Remaining:
  - re-measure whether an independent AI writes aggregate contracts from the spec alone
  - `sorted` and `permutation` as contract functions
  - more lemmas, such as ones for middle-of-interval elements and partitioning
  - automatic inference of aggregate invariants (bundled with Stage 1)

### Stage 3: automatic testing on proof failure (from QuickCheck)
- A contract that could not be proved is tested with random inputs satisfying requires, and marked "proved / test passed / failed".
- A contract marked "test passed" keeps its run-time checks.

### Stage 4: separate algorithm from optimization (from Halide)
- Write the algorithm simply, and write SIMD, parallel blocks, tiling, and data layout separately in a `schedule` block.
- Permitted transformations are proved in advance not to change the result. The AI searches combinations and picks by measurement.
- Effect: correctness is preserved no matter how aggressively it is optimized.

### Stage 5: structural performance (so it does not collapse as it scales)
As code grows, each piece can be fine while the combination is slow. Examples: the same call happening many times, expensive calls during drawing, accumulating watchers and timers. This happens especially often during refactoring. Stage 5 aims to prevent it.
1. Automatic caching of pure functions and dependency tracking (incremental computation: Salsa, Adapton, signals)
2. Contracts for the state a function reads and for doing no io. The current language already gives both: effects are declared in the function header, a function without them is pure, and there is no global state (`docs/STAGE5_SPEC.md`).
3. Resource-lifetime types: watchers, timers, and subscriptions are cleaned up automatically when the owner disappears
4. Computation-bound contracts: `cost O(n)` (resource-bound analysis, RAML)
- Effect: when refactoring moves a loop or a call into a hotter place, the code fails to verify where a declared bound no longer holds, instead of slowing down silently.
- Limit: real usage patterns still need continued profiling.

### Stage 6: output in several languages (gradual adoption, as with TypeScript)
- `--target rust | ts | java | cpp` emits human-readable code together with contract comments and tests.
- Teams do not change languages, and only put the core logic in as a "proven module".
- Caution: language-specific differences such as JS integer range (BigInt) and Java Optional must be reconciled.

### Stage 7: extension
(The memory model (Hylo) and reference permissions (Pony) were moved to the general-feature tracks G5 and G7.)
| What to bring | Source | Effect |
|---|---|---|
| Automatic GPU parallelization | Futhark | tens of times faster on large data |
| Content-hash code | Unison | does not break when edited, and caches proof results |
| Compile-time execution | Zig comptime | reduced runtime cost |

### General-feature track (G, interleaved with the proof stages)
| Order | Feature | What to do in proofs | State |
|---|---|---|---|
| G1 | Structs and enums (sum types), `match` extensions | fields and tags as z3 datatypes, field use in contracts | done (`docs/M2_G1_SPEC.md`) |
| G2 | Strings, byte arrays (`[u8]`), and bool arrays (`[bool]`) | length and range proofs the same way as arrays, UTF-8 boundaries | done (`docs/G2_SPEC.md`) |
| G3 | Generics (type parameters) | prove once instead of separately per type (parameter contracts) | done (`docs/G3_SPEC.md`) |
| G4 | Modules, visibility, packages | a call into another module is proved from the callee's contract; a function simple enough for the verifier to expand also contributes its body (SPEC.md, R-6-1) | done (`docs/G4_SPEC.md`, `docs/G4B_LIB_SPEC.md`, `docs/G4B_SPEC.md`) |
| G5 | Memory model: mutable value semantics (Hylo) | no-aliasing guarantee → array non-overlap as optimization information | done (`docs/G5_SPEC.md`) |
| G6 | Calling Rust functions (foreign functions) | the boundary is marked as a "trusted contract" with optional runtime checks. Rust standard collections (`Vec`, `HashMap`, `String`) are used through this path | done (`docs/G6_SPEC.md`, `docs/G6B_SPEC.md`) |
| G7 | Concurrency (reference permissions, Pony) | no data races: a `par` group runs calls in parallel and waits for all of them, and no branch may read or write a binding that another branch receives as `inout` | `par` groups done (`docs/G7_SPEC.md`); channels, actors, and Pony-style reference permissions are not implemented |
| G8 | Standard library | contracts are attached and the compiler proves them. Humans review only the contracts | first part done (`docs/G8_SPEC.md`) |
| G9 | Recursive functions and recursive types, array and string fields inside structs (trees, JSON) | termination by `decreases`, inductive proof | done (`docs/G9_SPEC.md`) |
| G10 | I/O and async (files, processes, network, async) | io is declared as an effect in the function header; an open resource is an owned handle that cannot be used after it is closed or moved | done (`docs/G10_SPEC.md`, `docs/G10_PROC_SPEC.md`, `docs/G10_NET_SPEC.md`, `docs/G10_ASYNC_SPEC.md`) |

**Soundness gates each feature goes through** (must pass before the next feature):
1. Summarize briefly in SPEC (keep "one way")
2. Add wrong programs that use the feature, including ones with deliberately wrong contracts, to `tests/must_reject/`
3. Existing numbers do not drop in mutation testing and bench re-grading
4. An independent soundness review
5. Measure whether an AI that has not seen the feature solves problems using it from the spec alone

Cost bounds (Stage 5 item 4) have a first implementation: per-function `cost` clauses, proved at every return, erased in verified output and checked by a counter in safe mode (`docs/STAGE5_SPEC.md`).

Next: Stage 3 (automatic testing on proof failure), then Stage 4 (optimization separation) and Stage 6 (multi-language output).

### Real-world use
- `bridge/node/` (napi-rs) calls Pruv functions from Node and Electron. It exposes the small functions in `bench/l0/`: text cleaning and decoding, page text splitting, sheet rows and ranges, HTML parsing, search tokenizing, image shrinking, SHA-256 keys and other small text functions.
- `bench/l3/` holds larger programs and libraries. Its `lib/` and `pkgs/` folders hold shared modules, including a JSON parser with JSON Lines iteration (`docs/JSON_SPEC.md`). The top-level `pkgs/` holds packaged libraries.
- Shape rule: code ported to Pruv is written the way hand-written Rust for the same job would be (types, ownership, borrowed slices, loops). An existing implementation in another language is used only to check that outputs match, never as a model for the code's structure. Missing language features are added rather than worked around.

### Compiler path (C)
| Stage | Output | Reason |
|---|---|---|
| C1 | Rust code → rustc (LLVM inside) | cheapest while adding features, and speed is already the same as Rust |
| C2 (done) | **Direct LLVM IR output** | removes the rustc dependency and passes proven facts (no overflow `nsw`, value ranges, array non-overlap `noalias`) directly to LLVM |
| C3 (optional) | Cranelift for fast development builds | compile speed. Optimization is weak, so LLVM for distribution |
| C4 (done) | The compiler itself in Rust instead of Python | distribution as one file, compile speed on large code |
- We will not build the machine-code generation and optimization (LLVM-class backend) ourselves. LLVM is the result of millions of lines of code and more than 20 years of measurement and tuning. We cannot catch up with it, and a weaker backend would conflict with the goal ("as fast as Rust"). Self-built backends (Go, Cranelift) gained compile speed and independence and gave up execution speed.
- Pruv and rustc use the same LLVM to generate machine code. The difference is what the proof adds: Pruv can prove that an index is in bounds and omit a check that rustc would otherwise keep. The speed goal is still to match hand-written Rust (section 3 has the measurements).
- If a reason to build our own backend arises, it would be not speed but "proving the translation process itself" (the CompCert approach). We keep it only as a distant, low-priority option.
- Self-hosting (writing the Pruv compiler in Pruv) is kept only as a low-priority test bed. It does not raise verifier trust (z3 must still be trusted as is).

## 5. Distribution strategy

- Trying to replace JS, Java, Rust, and C++ all at once leads down Haxe's path: good technology that stays in a niche.
- Start as **a layer that sits on top of existing languages and guarantees the safety of AI-written code** (the path of TypeScript and Kotlin).
- The selling point is numbers: show "when the same AI writes it, X% fewer bugs than Rust at the same speed" with a public benchmark.
- Fields to aim at first: core logic where being wrong is disastrous and speed also matters (financial computation, data processing, cryptography, embedded).
- **Ecosystem strategy: write common libraries in Pruv, borrow from Rust for now.** Pruv is translated to Rust and LLVM, so the cost of calling a Rust library is only the checks and copies at the boundary (no copy if the memory shape matches, the `str` UTF-8 check is about 0.33ns per byte), with a trusted contract for each borrowed function. Borrowing is not the default: language gaps and common libraries are built together, and a library is borrowed only where a wrong implementation would open a security hole or the thing is too large, behind Pruv names and contracts so that it can be replaced later.
- Lair, a desktop app, is Pruv's first large real-world user. Beyond Lair, the plan is still to spread first as the layer on top of existing languages.
- Positioning: Pruv does not claim to be better than Rust at everything. It aims to be the better choice for code that must not be wrong. The price is that the compiler produces a program only after it has proved the code. If the solver runs out of time, the compiler rejects the code even if the code is correct. The author then has to help the proof along, for example by simplifying an `invariant` or adding an `assert`.

## 6. Honest limits

- A proof covers only what the contracts say. If a contract is wrong or missing, the compiler does not catch that. People must read the contracts.
- Automatically proving every property is impossible in principle. Stage 3 (automatic testing when a proof fails) is planned to cover part of that gap.
- The strengths conflict with each other (proof strength vs compile speed, number of features vs simplicity). Features are added only when they raise the test numbers.
- The ecosystem (libraries, tools, editor support) is a multi-year job. AI speeds up writing code. It does not shorten the work of checking that the verifier is sound, or the time it takes to gain real users.
- Competitors: research attaching AI to Dafny and Verus, Lean and AI provers, Mojo. There are also new languages with the same idea ("for AI, contracts first, verification") (November 2026 survey): Vow (vow-lang, contract verification with ESBMC, JSON diagnostics for agents), Verum (verum-lang.org, contracts, SMT, LLVM), Prove (prove-lang.org, intent-first, started 2026-04). All are still small. Rattle (Anthropic, December 2026, research preview) shares the goal but asks for written proofs in its own proof assistant and proves the compiler's output too; Pruv leaves most proof work to z3 and trusts its own code generation.

## 7. Working rules

- When fixing the verifier or code generation, run all of `tests/run_all.py`, re-grade the `bench` solutions (default and `--trust-callers`), and run mutation testing together.
- Do not inflate results. If something could not be measured, say so.

## 8. File map

```
pruv/
  BLUEPRINT.md        this document
  SPEC.md             language spec
  docs/               design documents (stage and feature specs, build guide, trust model)
  pruvc-rs/           compiler (Rust, canonical)
  pruvc/              frozen Python compiler; runtime.c = LLVM runtime support
  examples/           examples
  tests/run_all.py    regression test runner
  tests/must_reject/  reject regression tests
  tests/runtime/      execution tests (bounds checks, safe mode)
  bench/              problems, reference implementations, test rig (harness/run.py), mutation testing (mutate.py)
  bridge/             Node bridge and adapters for Rust and C libraries
  pkgs/               packaged Pruv libraries
```
