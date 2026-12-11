# Browser load error kind

This cut ports `loadErrorKind` from `src/renderer/browser-error.ts`, lines
18–25 at Lair `fc7754176`. It accepts the original binary64 error number
and returns a tag for dns=0, offline=1, refused=2, cert=3, timeout=4 or
generic=5. The ordered equality guards and closed certificate interval
classify in constant time without heap allocation. URL handling, error
descriptions, actions, DOM and translations stay on the host.

Run `python3 bench/l3/browserloadkind/run.py` with the release Pruv
compiler, Node and Rust/LLVM tools available. Set `LAIR_REPO` to a Lair Git
checkout or pass `--lair-copy` pointing at the root of a copy of the pinned
source tree. The judge checks the complete source hash before extraction.
Fixed cases cover every integer from −350 through 10, fractional witnesses
and explicit tags for both zeros, NaN and both infinities. The seed mixes
named codes, edges, fractional neighbors, unrelated values and special
numbers. Every result decodes to its original literal for comparison.

Use `--perf` on a quiet machine to measure alternating hand and Pruv runs
for each backend. The harness decodes inputs before timing classification.
