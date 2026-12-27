# Contributing to Pruv

Thanks for your interest. Pruv is a small project with little time for review, so contributions follow a few rules.

## What we welcome

- **Bug reports with a reproduction.** Use the "Bug report" template. Include a short `.pruv` file, the exact
  command you ran with all its options (for example, `pruvc f.pruv -o f.rs --emit rs`), your OS, and the actual
  and expected output. To identify the compiler build, run `git rev-parse HEAD` in the checkout you built it from.
- **Soundness bugs** are the most valuable reports. The compiler accepts a program as proved, but the program can
  break a built-in guarantee or a contract (a promise expressed in `requires` and `ensures`). If someone could
  abuse the bug, report it privately through [SECURITY.md](SECURITY.md). Otherwise use the "Soundness bug" template.
- **Small fixes for a reported bug**, with a regression test. To test one numbered rule in `SPEC.md`, use
  `tests/spec/`. The first line of such a test names the rule and says whether the compiler must accept or reject
  the program, for example `// spec: R-6e-13a reject`. Otherwise use `tests/must_reject/` for programs the compiler
  must reject or `tests/runtime/` to check how a compiled program behaves.
- **Documentation fixes** (typos, wrong statements, broken links).

## Features start in Discussions

Pull requests that add a feature, a new language construct, a new backend, a new package or a large refactor are closed
unless they were agreed in a GitHub Discussion first. Open a Discussion in the Ideas category, describe the problem
(not only the solution), and wait for a maintainer to say yes before writing code. This keeps the language to one way
of doing each thing, a design rule in [BLUEPRINT.md](BLUEPRINT.md), and leaves review time for bug fixes.

## Before you open a pull request

1. Install LLVM 22, CMake and a C++ compiler (see [docs/BUILDING.md](docs/BUILDING.md)). Run
   `cd pruvc-rs && cargo build --release`. Cargo builds Z3 from bundled source.
2. Run the tests for what you changed. Start each command at the repository root:
   - Choose the `<group>` for your change (e.g. `runtime`) from the list at the top of `tests/run_all.py`.
     Run `python3 tests/run_all.py --only <group> --backend both` for both code generators (Rust and LLVM).
     Also run `python3 tests/run_all.py --only must_reject` for programs rejected before code generation.
   - For `pruvc-rs/` changes, run unit tests with `cd pruvc-rs && cargo test --release`.
   - If compiler output or `tests/` changed, run `python3 tests/m3_all.py --quick`. It tests compiler stages
     on small inputs and compares output with `tests/golden/*.txt`.
   - For `tests/` changes, run `python3 tests/run_all.py --backend both --list-rows /tmp/rows.txt`.
     Compare `/tmp/rows.txt` with `tests/run_all_rows.txt` (one job per line). CI fails when the jobs it runs
     differ from that file, so if the difference is intended, replace `tests/run_all_rows.txt` with the new
     list and commit it.
3. Both `cd pruvc-rs && cargo fmt --all --check` and `python3 tools/quality/check.py` must pass.
4. `tools/check_clean.sh` must find no personal paths, private addresses, email addresses or private links.
   Enable pre-commit checks with `git config core.hooksPath .githooks`.
5. CI follows `tools/ci/plan.py`. On pull requests, a red check blocks the merge.
   - CI runs the full Linux suite except for documentation-only changes. Changes affecting Windows
     also trigger the Windows build and unit, process and Node-API tests.
   - Merges to `main` trigger Linux tests, macOS runtime tests and two additional Windows jobs (`engineimport`, `host`).
   - CI runs everything nightly on all three systems.

## Style

- Commit messages, comments and documents are in English.
- Write Pruv programs (`.pruv` files: examples, benchmarks, packages, tests) the way you would write the same program by
  hand in Rust, with the same types, loops, borrowed slices and ownership. Add only what the proof needs, such as
  `requires` and `ensures` lines. Before you change the language, read [AGENTS.md](AGENTS.md) (rules for people and
  coding agents) and [SPEC.md](SPEC.md) (the language specification).
- The Python compiler under `pruvc/` is frozen; compiler changes go to `pruvc-rs/`.
- `--no-verify` skips the proof and leaves only run-time checks on indexing and arithmetic, so do not use it to get
  around a failed proof. Fix the cause: wrong code, a missing or weak loop invariant, or a contract that says the wrong
  thing. (A loop invariant is a condition that you write on a loop and that the compiler proves for every pass.) Do not
  change a contract just to make the proof pass.

## AI-assisted contributions

AI-written code is welcome (that is what Pruv is for), but you are responsible for it: read the diff, run the tests, and
explain the change in your own words in the pull request.

## License

By contributing you agree that your contribution is licensed under the terms in LICENSE-APACHE and LICENSE-MIT, like the
rest of the project.
