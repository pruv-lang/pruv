---
name: pruv-proofs
description: Use when writing, porting or fixing Pruv (.pruv) code in this repo, and whenever pruvc rejects a program or a proof fails (verify/ensures, invariant_preserved, call_requires, overflow, index_oob, verify_resource_limit, verify_timeout and other JSON errors). Gives real pruvc outputs with counterexamples and their fixes, recurring failure patterns seen in this repo, and pointers to the project rules for Pruv code shape.
---

# Writing and fixing Pruv proofs

The fix loop: run `pruvc-rs/target/release/pruvc f.pruv -o f.rs --emit rs`, read the
JSON error and its `counterexample`, decide whether an invariant is missing (unreachable values), the contract is
wrong (a real caller's values) or the code is wrong (a real wrong result), and fix the invariant or contract, not
the code shape. No counterexample (`verify_resource_limit`/`verify_timeout`/`verify_unknown`): simplify and pin facts.

- [diagnostics.md](diagnostics.md): commands and flags, error JSON fields, `pruv-trace-dump`, six real failing runs
  with the fix that made each pass.
- [patterns.md](patterns.md): recurring failures seen in this repo (symptom code, cause, fix, 3-10 line example),
  and closed gaps that must not be worked around anymore.
- [rules.md](rules.md): the project rules that bind Pruv code (Rust shape, no gap workarounds, glue does
  value conversion only).
- SPEC.md §8: the full diagnostic code table and solver advice; §7: what the compiler proves.
