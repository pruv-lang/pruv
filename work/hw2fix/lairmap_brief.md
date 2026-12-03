Compiler correctness review of a proof-checked programming language (wrong results, missing tests, spec mismatch). No security work.

# LAIRMAP-1 research brief

Context: Pruv is a proof-checked language being used to port the Lair app (TypeScript, Electron) piece by piece into
Rust-shaped Pruv. A read-only copy of Lair's `src/` (only .ts/.tsx files) is at `work/hw2fix/lair_src/`.
Pruv ported pieces live in `bench/l3/<piece>/` (budget, claude, codex, entry, grok, hostfact, json, lib, mcp, opencode,
p31d, p31k, p31n, p31r, perf, pkgs, qwen, req, supervisor). Plans live in `docs/L3_RESTRUCTURE_SPEC.md` (big, use grep),
`docs/RUST_SHAPE_RESET.md` (§6 Order, §9), and `docs/BLUEPRINT*.md` if present. Language features and gaps are in
`docs/RUST_PARITY_SPEC.md` (rows like P11, P13-1, R-6d-4 ...).

For each Lair source directory listed in YOUR PART below (top level under lair_src, and the named subdirs), answer:
1. what it does (one line, from reading the main files),
2. Pruv status: `ported: bench/l3/<x>` (name the TS file(s) the piece corresponds to — look at bench/l3/<x>/*.md, README,
   or comments that name a Lair TS file), or `planned: <doc> <row/section>`, or `no plan`,
3. for `no plan` dirs: which part should be ported first, what it depends on (other Lair dirs/pieces), and which
   language features it would need, named by RUST_PARITY_SPEC row ids when a row matches (e.g. async/process spawn,
   HashMap of structs, closures, f64, file IO, JSON).

Return a markdown table (dir | purpose | status | first piece / deps / features), max 40 lines total, then 2-3 lines on
which no-plan piece is the easiest first port and why. Cite file paths for ported/planned claims. Do not modify files.
