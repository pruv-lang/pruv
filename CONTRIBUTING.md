# Contributing to Pruv

Thanks for your interest. Pruv is a small project with a narrow review budget, so contributions follow a few rules.

## What we welcome

- **Bug reports with a reproduction.** The best report is a short `.pruv` file, the exact command
  (`pruvc f.pruv -o f.rs --emit rs` or the backend you used), the compiler version (`git rev-parse HEAD`), your OS, and
  the output you got versus the output you expected. Use the issue templates.
- **Soundness bugs** (a wrong program that verifies, or verified code that behaves differently from its contract) are the
  most valuable reports. If the bug could be abused, report it privately instead: see [SECURITY.md](SECURITY.md).
- **Small fixes for a reported bug**, with a regression test (a `tests/must_reject/` case for a program that must be
  rejected, or a `tests/runtime/` / `tests/spec/` case for a program that must run).
- **Documentation fixes** (typos, wrong statements, broken links).

## Features start in Discussions

Pull requests that add a feature, a new language construct, a new backend, a new package or a large refactor are closed
unless they were agreed in a GitHub Discussion first. Open a Discussion in the Ideas category, describe the problem
(not only the solution), and wait for a maintainer to say yes before writing code. This keeps the language "one way to do
things" and keeps review time for bug fixes.

## Before you open a pull request

1. Build the compiler: `cd pruvc-rs && cargo build --release` (see docs/BUILDING.md for LLVM 22 and z3).
2. Run the tests for what you changed:
   - `python3 tests/run_all.py --only <group> --backend both` and `python3 tests/run_all.py --only must_reject`
   - Rust compiler changes: `cd pruvc-rs && cargo test --release`
   - Compiler output or tests/ changes: `python3 tests/m3_all.py --quick`
   - If you changed files under tests/, regenerate the row list:
     `python3 tests/run_all.py --backend both --list-rows /tmp/rows.txt` and update tests/run_all_rows.txt.
3. `cd pruvc-rs && cargo fmt --all --check` and `python3 tools/quality/check.py` must pass.
4. `tools/check_clean.sh` must report 0 findings. To run it on every commit: `git config core.hooksPath .githooks`.
5. On a pull request CI runs the full suite on Linux and, for some changes, Windows jobs; a red check blocks the merge.
   macOS and the rest of Windows run after the merge and nightly (tools/ci/plan.py).

## Style

- Commit messages, comments and documents are in English.
- Code shape follows hand-written Rust; Pruv adds proofs on top. Read [AGENTS.md](AGENTS.md) (rules for people and
  coding agents) and [SPEC.md](SPEC.md) before changing the language.
- The Python compiler under `pruvc/` is frozen; compiler changes go to `pruvc-rs/`.
- Do not work around a failed proof with `--no-verify`; fix the invariant or contract.

## AI-assisted contributions

AI-written code is welcome (that is what Pruv is for), but you are responsible for it: read the diff, run the tests, and
explain the change in your own words in the pull request.

## License

By contributing you agree that your contribution is licensed under the terms in LICENSE-APACHE and LICENSE-MIT, like the
rest of the project.

