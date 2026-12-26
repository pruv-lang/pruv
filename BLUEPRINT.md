# Pruv Blueprint

> AI writes the code, humans read only the promises (contracts), and the compiler proves that the code keeps those promises.
> Proven safeguards are erased so the code runs fast.


> **Name.** Pruv is pronounced /pruːv/ "proov": a phonetic spelling of prove, and also the Esperanto root `pruv-` = to prove. The compiler is `pruvc`, the extension is `.pruv`. Spoken, it sounds the same as prove, so say the spelling along with it when introducing it.

## 1. Why build this

- AI now writes a lot of code, but it is hard to trust code that AI wrote. Having humans read and review everything breaks down as scale grows.
- Contracts and proofs (Dafny, SPARK, Liquid Haskell) have existed for a long time. They did not spread only because they were too tedious for humans to write. If AI does this tedious work instead, the obstacle disappears.
- People read only the promises, so the promises should say what the code does, not only that it stays in range. Speed is the evidence that proof carries no tax: a check that is proved is erased.

Target sentence: **"A language where code written by AI has almost no bugs, is as fast as Rust, and whose performance does not collapse as the code grows."**

The final shape is a **general-purpose standalone language** like Rust. It has its own syntax and its own compiler (frontend), and borrows only machine-code generation from LLVM.
Sitting on top of an existing language (§5) is the first way to spread, not a limit of the language.

**Scope goal: whole applications, not only a few core functions.** An application's own code (state, rules, files, processes, network, screen logic) should be writable in proven Pruv. Borrowed components start as Rust libraries with a "trusted contract" attached and are replaced with Pruv implementations starting from the small pieces that are dangerous if wrong (parsers, path and permission checks, protocols, document conversion). The OS entry points stay outside. For huge components only the core may be proven, with the rest left in safe mode (checks during execution).
- The reason for replacing is not speed but "a guarantee of not being wrong". The speed target is "the same as Rust" (1.0x hand-written Rust is the floor); going below it is worth work only where a check is confirmed to block optimization in a loop.

## 2. Design principles

1. **One way**: loops, error handling, and formatting each have exactly one form. This reduces what the AI has to choose.
2. **Locality**: effects (io, alloc) and the contract are all visible in the function header. No global state, implicit conversions, overloading, or macros.
3. **Remove places to slip**: use Option instead of null, Result instead of exceptions. Immutability is the default. Overflow and out-of-range access are proof targets.
4. **Built-in contracts**: use requires, ensures, invariant, decreases. If SMT (z3) proves it, the runtime check is erased. A safeguard is also a speed device.
5. **Costs are visible**: allocation and copying show up in the syntax. In the future, even call cost and the state being read will show.
6. **The compiler is the AI's conversation partner**: it emits errors as JSON, with counterexamples and ways to fix.
7. **Learnable without training data**: the syntax is made similar to Rust, and `SPEC.md` states every rule. The spec has grown too long to read in one go, so an AI reads the sections it needs and learns the rest from the compiler's errors.

## 3. Current state (v0.1)

| Item | Content |
|---|---|
| Spec | `SPEC.md`: types, contracts, effects, collections, modules, foreign functions, I/O |
| Compiler | `pruvc-rs/` (Rust, canonical): parser → type and effect check → z3 verification → Rust source or LLVM IR (proven accesses are unchecked). `pruvc/` (Python) is the frozen first implementation |
| Test rig | `bench/`: problems, reference implementations, random tests, performance measurement, mutation testing |
| Regression tests | `tests/run_all.py`: rejections (`tests/must_reject/`), examples, runtime tests (`tests/runtime/`) on both backends |
| Runtime safety | public functions check requires at runtime (turned off with `--trust-callers`), `--no-verify` is a safe mode with checks |

### Summary of experiment results
- An AI model that had never seen the language read only the spec and passed 9 of 10 problems in Pruv on the first attempt, and one JSON error brought it to 10/10. In Rust it was 10/10 on the first attempt.
- Mutation testing: of 79 bugs that tests got wrong, 73 (92%) were caught at the compile stage. The 6 missed were all value bugs in functions with no behavior contract; with aggregate contracts all 79 were rejected.
- Speed: comparable to hand-written Rust within measurement error.
- Limits: the problems are easy, only one model was tried, and mutation testing covered only the author's solutions.

## 4. Plan by stage

Each stage moves to the next only when the test numbers (first-attempt pass rate, fraction of mutants caught, speed) actually go up.

### Standalone execution (done)
One `pruvc` executable turns `.pruv` into an executable. Users need to install neither Python nor rustc.
- z3 and LLVM are linked statically into the executable. The system linker (macOS `ld`, Windows `link.exe`) is borrowed, as Rust does.
- The value is distribution and the speed ceiling: proof results go directly to LLVM (`nsw`, value ranges, `noalias`).
- The compiler was first written in Python and then rewritten in Rust. The Rust implementation is canonical; the Python implementation is frozen.
- The runtime support code is C (`pruvc/runtime.c`, precompiled and embedded). Out-of-range and requires violations use the same message and exit code 101 on both backends, and both follow the same two modes (proof/safe), the public-function requires check, and `--trust-callers`.
- Design: `docs/M2_G1_SPEC.md` (structs and enums), `docs/M3_C4_SPEC.md` (the Rust compiler).

### Stage 0: verifier trust (done)
- Every soundness bug found becomes a reject regression test. Examples: the ensures of a call on the right of `&&`/`||` holds only on paths where the call runs, and an alloc must prove `0 <= n <= 2^40` so its size cannot contradict the assumptions.
- Random-program fuzzing: over 16 thousand proof-passing programs with 0 promise violations (Rust and LLVM × proof and safe modes, independent oracle).
- `--no-verify` does checked indexing and arithmetic, and checks requires at execution on public-function boundaries.
- Contract domains are proved (`contract_domain`), runtime requires loops have a budget of 2^30, and the sortedness precondition has an O(n) runtime check.
- Left over: runtime-check i128 overflow (resource limit).

### Stage 1: refinement types and automatic invariant inference (from Liquid Haskell)
- Attach conditions to types as in `a: [i64 | -1e9..1e9; ..1e6]`.
- Generate common invariant candidates and keep only those z3 finds true (the Houdini method). Use interval analysis, and if that still fails, give the AI a counterexample and take its suggestions.
- Effect: the AI writes less, and "correct but proof failed" decreases.
- Design: `docs/STAGE1_SPEC.md` and `docs/STAGE1_B_INFER.md`. The syntax is `a: [i64 | -1_000_000_000..=1_000_000_000; <=1_000_000]` (closed `..=`, length `<=N`, the `1e9` notation is not accepted).
- **Done:** refinement types, expanded into ordinary contracts; and `--infer`, template Houdini with a final re-verification, an explicit opt-in. With the invariants removed it proves 7 of the 10 bench problems. Over 298 mutants it adds no pass of a wrong program.
- **Open:** the remaining failures need relational invariants (interval relations, accumulator–array relations, partial-sum quantification). Interval analysis is not implemented and `--infer` is off by default.

### Stage 2: aggregate functions for contracts (first part done)
- Write `sum/count/max/min(k in lo..hi: e)` in contracts. The compiler automatically inserts a one-step unfolding lemma.
- Result: with the aggregate-contract version, all (100%) of the 79 mutants that tests got wrong were rejected at compile time, with 1 false positive unchanged.
- Remaining: re-measure whether an independent AI writes aggregate contracts by itself from the spec alone, `sorted` and `permutation`, additional lemmas such as middle-of-interval elements and partitioning, automatic inference of aggregate invariants (bundled with Stage 1).

### Stage 3: automatic testing on proof failure (from QuickCheck)
- A contract that could not be proved is tested with random inputs satisfying requires, and marked "proved / test passed / failed".
- The parts at test grade keep their runtime checks.

### Stage 4: separate algorithm from optimization (from Halide)
- Write the algorithm simply, and write SIMD, parallel blocks, tiling, and data layout separately in a `schedule` block.
- Permitted transformations are proved in advance not to change the result. The AI searches combinations and picks by measurement.
- Effect: correctness is preserved no matter how aggressively it is optimized.

### Stage 5: structural performance (so it does not collapse as it scales)
This prevents the problem, which arises as code grows, of "each piece is fine but the combination is slow". Examples: the same call happening many times, expensive calls during drawing, accumulating watchers and timers. It occurs especially often during refactoring.
1. Automatic caching of pure functions and dependency tracking (incremental computation: Salsa, Adapton, signals)
2. State reads and a ban on io as contracts: `reads state.x`, `io none`
3. Resource-lifetime types: watchers, timers, and subscriptions are cleaned up automatically when the owner disappears
4. Computation-bound contracts: `cost O(n)` (resource-bound analysis, RAML)
- Effect: even when refactoring moves call sites, structural performance bugs are blocked at compile time.
- Limit: real usage patterns still need continued profiling.

### Stage 6: output in several languages (the way TypeScript won)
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
| G2 | Strings and byte arrays, arrays of several element types | length and range proofs the same way as arrays, UTF-8 boundaries | done (`docs/G2_SPEC.md`) |
| G3 | Generics (type parameters) | prove once instead of separately per type (parameter contracts) | done (`docs/G3_SPEC.md`) |
| G4 | Modules, visibility, packages | prove from contracts only at module boundaries | done (`docs/G4_SPEC.md`, `docs/G4B_LIB_SPEC.md`, `docs/G4B_SPEC.md`) |
| G5 | Memory model: mutable value semantics (Hylo) | no-aliasing guarantee → array non-overlap as optimization information | done (`docs/G5_SPEC.md`) |
| G6 | Calling Rust functions (foreign functions) | the boundary is marked as a "trusted contract" with optional runtime checks. Rust standard collections (`Vec`, `HashMap`, `String`) are used through this path | done (`docs/G6_SPEC.md`, `docs/G6B_SPEC.md`) |
| G7 | Concurrency (reference permissions, Pony) | data races blocked at the root | `par` groups done (`docs/G7_SPEC.md`) |
| G8 | Standard library | contracts are attached and the compiler proves them. Humans review only the contracts | first part done (`docs/G8_SPEC.md`) |
| G9 | Recursive functions and recursive types, array and string fields inside structs (trees, JSON) | termination by `decreases`, inductive proof | done (`docs/G9_SPEC.md`) |
| G10 | I/O and async (files, processes, network, async) | effects bundled with resource lifetimes | done (`docs/G10_SPEC.md`, `docs/G10_PROC_SPEC.md`, `docs/G10_NET_SPEC.md`, `docs/G10_ASYNC_SPEC.md`) |

**Soundness gates each feature goes through** (must pass before the next feature):
1. Summarize briefly in SPEC (keep "one way")
2. Add that feature's wrong programs to `tests/must_reject/`, deliberately wrong contract tests
3. Existing numbers do not drop in mutation testing and bench re-grading
4. An independent soundness review
5. Measure whether an AI that has not seen the feature solves problems using it from the spec alone

Cost bounds (Stage 5 item 4) have a first implementation: per-function `cost` clauses, proved at every return, erased in verified output and checked by a counter in safe mode (`docs/STAGE5_SPEC.md`).

Next: Stage 3 (automatic testing on proof failure), then Stage 4 (optimization separation) and Stage 6 (multi-language output).

### Real-world use
- `bridge/node/` (napi-rs) calls Pruv functions from Node and Electron. The computations in `bench/l0/` are exposed through it: text cleaning and decoding, page text splitting, sheet rows and ranges, HTML parsing, search tokenizing, image shrinking, SHA-256 keys and other small text functions.
- `bench/l3/lib/` and `bench/l3/pkgs/` hold shared modules, including a JSON parser with JSON Lines iteration (`docs/JSON_SPEC.md`). `pkgs/` holds packaged libraries.
- Shape rule: ported code is shaped like hand Rust for the same job (types, ownership, borrowed slices, loops). An existing implementation in another language is only an output oracle, never the shape. Missing language features are added rather than worked around.

### Compiler path (C)
| Stage | Output | Reason |
|---|---|---|
| C1 | Rust code → rustc (LLVM inside) | cheapest while adding features, and speed is already the same as Rust |
| C2 (done) | **Direct LLVM IR output** | drops the rustc dependency and passes proof results (no overflow `nsw`, value ranges, array non-overlap `noalias`) directly to LLVM optimization. Room to be faster than Rust |
| C3 (optional) | Cranelift for fast development builds | compile speed. Optimization is weak, so LLVM for distribution |
| C4 (done) | The compiler itself in Rust instead of Python | distribution as one file, compile speed on large code |
- We will not build the machine-code generation and optimization (LLVM-class backend) ourselves. It is the result of millions of lines and more than 20 years of measurement, so it cannot be caught up with, and it also conflicts with the goal ("as fast as Rust"). Self-built backends (Go, Cranelift) gained compile speed and independence and gave up execution speed.
- Speed is raised by passing the same LLVM more facts than Rust does (proven ranges, non-overlap, erased checks). This is where Pruv can partly surpass Rust.
- If a reason to build our own backend arises, it would be not speed but "proving the translation process itself" (the CompCert approach). We keep it only as a distant, low-priority option.
- Self-hosting (writing the Pruv compiler in Pruv) is kept only as a low-priority test bed. It does not raise verifier trust (z3 must still be trusted as is).

## 5. Distribution strategy

- Going with "replace JS, Java, Rust, and C++ all" becomes Haxe's path (good technology that stays in a niche).
- Start as **a layer that sits on top of existing languages and guarantees the safety of AI-written code** (the path of TypeScript and Kotlin).
- The selling point is numbers: show "when the same AI writes it, X% fewer bugs than Rust at the same speed" with a public benchmark.
- Fields to aim at first: core logic where being wrong is disastrous and speed also matters (financial computation, data processing, cryptography, embedded).
- **Ecosystem strategy: ride on the Rust ecosystem** (the path of Kotlin→Java and TypeScript→JS). Since Pruv is translated to Rust and LLVM, the cost of calling Rust libraries is only the checks and copies at the boundary (no copy if the memory shape matches, the `str` UTF-8 check is about 0.33ns per byte). What is needed is G3 and G6 plus a list of trusted contracts attached to commonly used Rust libraries. The guarantee is only as good as those contracts are correct. As the number of users grows, Pruv libraries appear, and only those with high proof value are replaced with Pruv implementations. There is no need to replace them all.
- Lair, a desktop app, is Pruv's first large real-world user. The path of spreading outward is still "the layer that sits on top", first.
- Positioning: not "a language better than Rust at everything" but "a language better than Rust for code that must not be wrong". The price is the fussiness that the proof must pass before it compiles (even correct code can be blocked by a proof timeout).

## 6. Honest limits

- A proof guarantees only up to "the code keeps the contract". If the contract is wrong or missing, it cannot be caught. Humans must read the contracts.
- Automatically proving every property is impossible in principle. Stage 3 fills the gap practically.
- The strengths conflict with each other (proof strength vs compile speed, number of features vs simplicity). Features are added only when they raise the test numbers.
- The ecosystem (libraries, tools, editor support) is a multi-year job. AI speeds up writing code, but verifying the verifier's soundness and the time for real users to accumulate do not shrink.
- Competitors: research attaching AI to Dafny and Verus, Lean and AI provers, Mojo. There are also new languages with the same idea ("for AI, contracts first, verification") (November 2026 survey): Vow (vow-lang, contract verification with ESBMC, JSON diagnostics for agents), Verum (verum-lang.org, contracts, SMT, LLVM), Prove (prove-lang.org, intent-first, started 2026-04). All are still small. Rattle (Anthropic, December 2026, research preview) shares the goal but asks for written proofs in its own proof assistant and proves the compiler's output too; Pruv leaves most proof work to z3 and trusts its code generation.

## 7. Working rules

- When fixing the verifier or code generation, run all of `tests/run_all.py`, re-grade the `bench` solutions (default and `--trust-callers`), and run mutation testing together.
- Do not inflate results. Write what could not be measured as it is.

## 8. File map

```
pruv/
  BLUEPRINT.md        this document
  SPEC.md             language spec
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
