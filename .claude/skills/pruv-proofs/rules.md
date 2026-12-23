# Project rules that bind Pruv code

- **Read SPEC.md before saying the language cannot do something.** It is the authority on features and error codes.
  Built-in tools: byte/str (§6b), structs/enums (§6a), generics (§6c), Vec/HashMap/String (§6d), recursive types and
  buffer fields (§6e), modules (§6f), `inout` (§6g), borrowed views `subview`/`ref` (§6g2-6g3, §6g9), `for` loops (§6q),
  patterns (§6u), methods (§6x), closures (§6y), traits (§6z), opaque predicates + `reveal` (§6o), search/sort (§6z2).
- **Code shape comes from hand Rust.** Types, loops, borrowed slices, `inout` and ownership match the same hand-written
  Rust; Pruv only adds proofs. Do not copy Node/TS data shapes (no flat `[i64]` record packets, no per-UTF-16-unit
  `i64` strings, no global node stores, no per-field owned copies).
- **No workaround for a language gap.** If hand Rust can do it and Pruv cannot, the fix is in the language, compiler or
  library, not a detour in user code; record the gap and leave the function as is. A gap that is already closed must
  not be worked around anymore (see patterns.md "Closed gaps").
- **Only add features you are actually blocked on**, and never `unsafe`, macros or implicit conversions.
- **Glue does value conversion only.** Hand Rust in `bridge/` (napi) and `pkgs/*/adapter` may convert types, ABI,
  ownership and error codes and call libraries/OS; parsing, path rules, retry/cancel policy, format decisions and
  result-computing loops belong in `.pruv` so they get proved.
- **Fix the proof, not the code shape.** When a proof fails on correct code, strengthen invariants/contracts or pin
  facts with `assert`/lemmas; do not restructure the code away from the hand-Rust shape to please the solver.
  Asserts and invariants are erased, so they cost nothing at run time. See SPEC §8 (solver advice).
- **Proved checks are the speed.** Bounds and overflow checks the proof covers are removed; a missing invariant can
  leave a run-time check in place. Target is hand Rust 1.0x or faster.
- **Tests:** run only the groups you touched (`tests/run_all.py --only <group>`, `--backend both` when codegen
  changes); compiler output changes need golden updates (`--update-golden`).
