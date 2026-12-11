# Remote connection checklist

This cut ports `FAIL_STATES` and `statesOf` from
`src/renderer/remote-connect-progress.ts`, lines 37–50 at Lair `fc7754176`.
The decision takes the two connection flags and a six-way failure tag.
The failure-keyed match is the five-row lookup. Failure wins over both
flags, and connecting wins over connected.

The verdict has a presence bit followed by five individual state tags, in
invite, accept, device, service and reach order. The absent payload is
ignored. The tag mapping is wait=0, done=1, active=2, blocked=3 and fail=4.
The host handles causes, retry, labels, step ownership, DOM and styling.
Lookup and verdict construction take constant time with no heap allocation.

Run `python3 bench/l3/connectsteps/run.py` with the release Pruv compiler,
Node and Rust/LLVM tools available. Set `LAIR_REPO` to a Lair Git checkout or
pass `--lair-copy` pointing at the root of a copy of the pinned source tree.
The judge checks the complete source hash before extracting the oracle. It
checks all 24 input combinations before the 20,000 seeded cases. Each
present verdict decodes all five slots independently after checking presence.

Use `--perf` on a quiet machine to measure alternating hand and Pruv runs
for each backend. The harness converts failure literals outside the timed
region and measures the decision through the same typed by-value boundary
in both implementations. Oracle serialization and result decoding are
outside the timed region too.
