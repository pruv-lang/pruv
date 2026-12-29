# Working on Pruv (rules for people and coding agents)

This repository is the compiler of a programming language whose programs are checked by proofs. A review of memory
handling here is a compiler correctness review. CLAUDE.md loads this file; other agents read it as AGENTS.md.

## Basic concepts (the starting point for every decision)

The sources of truth are README.md, BLUEPRINT.md §1-§2 and SPEC.md. Before saying what the language can or cannot do,
read SPEC.md and check.

1. **Identity.** An AI writes the code, a person reads only the promises (`requires`/`ensures`), and the compiler proves
   those promises with z3. The goal: a language whose compiler proves that AI-written code always meets the conditions
   people set and whose programs run as fast as hand-written Rust and stay that fast as they grow.
2. **People read the promises; a proof costs no speed.** The weight is on promises that state behaviour (what the result
   is), not only that the code stays in range. Speed is the evidence that a proof costs nothing at run time: range and
   overflow checks are removed once proved (`get_unchecked`), and Pruv run time divided by hand-written Rust run time
   for the same work must be at most 1.0. Work on going below 1.0 is spent only on loops where a check is confirmed to
   block optimisation (for example with `bench/perf/remarks.py`).
3. **Add to Rust, do not just imitate it.** Proved correctness, one way to do things, effects visible in signatures, no
   null, exceptions, implicit conversions or globals, costs (allocation, copies) visible in the syntax, and a compiler that
   talks to the AI through JSON errors and counterexamples.
4. **Use what the language already has.** `[u8]` and UTF-8 `str` (§6b), structs and enums (§6a), generics (§6c),
   Vec/HashMap/String (§6d), recursive types and buffer fields (§6e), modules (§6f), inout (§6g). Do not copy the data
   representation of another language (for example strings as one `i64` per UTF-16 unit, or records as flat `[i64]`
   blobs).
   **Code shape comes from hand Rust.** Types, loops, borrowed slices, inout and ownership are written the same way as
   hand Rust that does the same job; Pruv adds only the proofs on top. A TypeScript/Node original is used only as an
   output oracle in tests (same input, same output, or an output with a fixed bug listed as a known difference), never as
   a model for code shape, data representation or boundaries. Packet encoding belongs only in test harnesses.
   When something can be written in Rust but not in Pruv, do not work around it: fix the language, the compiler or the
   library. Before merging, compare the structure (types, ownership, loops, allocation sites) with the hand Rust side by
   side.
5. **When it is slow, suspect the root cause first,** in this order: data representation choice, then a language gap,
   then compiler code generation. Fix the representation if that is the cause; otherwise fix the language or compiler.
   Add only the features a real port actually needs; do not pre-fill every hand-Rust feature. Features that conflict with
   proofs or with "one way" (`unsafe`, macros, implicit conversions) are not added.
6. **Write it in Pruv; glue code only converts values.** Pruv is a young language, so language gaps and common libraries
   are built together. Wrapping a third-party Rust library is not the default: write it in Pruv even when that takes
   longer. Borrow a library only, and only for now, where a wrong implementation would open a security hole or the thing
   is too large; fix the Pruv function names and contracts first so that the inside can be replaced later.
   Hand-written Rust between Pruv and a host (bridge/node N-API, bridge/*, pkgs/*/adapter) only converts types, ABI,
   ownership and error codes and calls libraries or the OS. Decisions, checks and computation (parsing, path rules,
   retry/cancel policy, format choice, loops that compute a result) live in .pruv code so they are proved. If new glue
   seems to need logic, that is a missing Pruv feature: fix the language or library instead.

## Fixing a failed proof

- When pruvc rejects a proof, read the JSON error (`code`, `line`, `fix`) and its `counterexample` before changing code (`pruvc f.pruv -o f.rs --emit rs`).
- Values no real run can reach (an accumulator at `i64::MAX` on the first iteration, a field the loop never writes changed) mean a missing loop invariant: add the fact the loop keeps.
- Values a real caller can pass mean a wrong contract: guard the call or add `requires` on the caller, or weaken the callee's `requires`; a real wrong result means the code is wrong.
- `verify_resource_limit` / `verify_timeout` / `verify_unknown` (no counterexample) mean the solver gave up: simplify invariants and pin the needed fact with `assert` near the step; find the obligation with `pruv-trace-dump`.
- Fix invariants and contracts, not the code shape; never `--no-verify` past a proof or reshape code away from hand Rust to please the solver.
- Detailed examples and failure patterns: .claude/skills/pruv-proofs/

## Performance baseline

1. The baseline is hand Rust doing the same job. For both time and memory, 1.0x hand Rust is the floor; 1.1x is not an
   allowance. Go after less than 1.0x only where a check is confirmed to block optimisation in a loop.
2. If a cell is slower than hand Rust, fix the source, library, host or compiler. Noise is not a fixed band: measure both
   sides alternately on the same machine several times and call it noise only when the two distributions overlap. To
   record something as unfixable, show the line-by-line difference between the hand Rust and the generated Rust and why
   Pruv cannot emit that code.
3. Do not trade a large loss on one axis for a small gain on the other, and do not give back gains already made. When a
   memory cell is above hand Rust, split it into a fixed share (code pages, start buffers) and a proportional share
   (grows with entries or data size) and fix the proportional share first. Exception: when every cell stays below 1.0x
   hand Rust, giving up a few percent of time for a large (double-digit percent) gain in code size or compile time is
   accepted; the few percent are recorded as a debt row.
4. Debt rows are grouped by root cause (data representation / language gap / code generation) and fixed once in shared
   code, then everything is measured again. Gating cells are the size-proportional costs at representative sizes (M, L);
   fixed shares and very small sizes (under 1 ms in total) above 1.0x are recorded as debt.

## Code quality

- Before writing a new helper, search for a similar existing function and reuse it. When the Rust and LLVM backends need
  the same decision, put it in one shared function used by both.
- Reviews also check whether a change re-implements a decision that already exists elsewhere in the code.
- CI only blocks regressions: `cargo fmt --check`, a clippy warning-count baseline, a duplication baseline, new files over
  3,000 lines, and large existing files or functions over 300 lines growing (tools/quality/check.py).
- The Python compiler (pruvc/) is frozen. Compiler changes go to pruvc-rs/ only.

## Tests

The full suite (both run_all backends, m3_all --quick, cargo test) runs in CI; while iterating run only what you touched.

- Build: `cd pruvc-rs && cargo build --release` (iterate with `--profile fast-release`; a one-crate change can use
  `cargo test --profile fast-release -p <crate>`). Final checks and recorded numbers use `--release`.
- Groups you changed: `python3 tests/run_all.py --only <group> --backend both`, plus `--only must_reject`.
- Rust compiler changes: `cargo test --release` and
  `python3 tests/diff_rust.py --rs-path pruvc-rs/target/release/pruv-rust-dump --fuzz-count 20`.
- Code generation output changes: `--only g8_frontend` on both backends; when the change is intended, update the goldens
  with `--update-golden`, run `python3 bridge/node/regen.py` and `python3 tests/abi/winci/prepare.py --skip-run`, and put
  the regenerated files in the same commit.
- Compiler output (reject codes, trace, IR) or tests/ changes: `python3 tests/m3_all.py --quick`.
- Files under tests/ changed: `python3 tests/run_all.py --backend both --list-rows /tmp/rows.txt` and diff it with
  tests/run_all_rows.txt; commit the list if it changed.
- Before committing: `tools/check_clean.sh` must report 0 findings (no personal paths, private addresses, e-mail
  addresses or internal links). Enable the hook once with `git config core.hooksPath .githooks`.

## Versions and releases

- The compiler, the language documents and the standard library share one version, `0.MINOR.PATCH`. Raise MINOR when
  code that worked before is now rejected or behaves differently, PATCH when existing code is unaffected (fixes and
  additions only). 1.0.0 is the point where compatibility is promised.
- Each package under `pkgs/` has its own version under the same rule; raise only the packages whose contents changed.
- Release once a week while changes are frequent (once a month when they slow down), and at once for an important fix
  such as a proof soundness hole.
- Between releases `pruvc --version` built from main names the next version and the commit, e.g. `0.2.0-dev+<commit>`.
- The change log is the GitHub release description; there is no change log file. Each breaking change gets one "how to
  fix" line. A commit that breaks code which worked carries `!` in its title (e.g. `lang!:`) so releases can list it.
- Before 1.0 a proof soundness hole is closed at once, without a warning period, and the top of the release description
  says up to which version the hole existed.

## Commits and documents

- Commit messages, documents, CI and comments are in English.
- The repository keeps only documents that are true now. Work logs, research notes and audit reports stay outside the
  repository.
