# LMAP-AHY — microphone stream completion

This piece starts after the microphone request resolves. It retains the test,
stream and track identities and stops at the stream assignment. The pinned
JavaScript reads the live test through a fixture accessor, and stop callbacks
can replace that test before the second read.

## Boundaries and shape

| Function | Hand shape and intended Pruv shape |
|---|---|
| `finish` | Receives distinct test and stream handles. Reads the active test once and forwards the optional handle. A returned stream is the original stream. |
| `finish_observed` | A stale or absent test takes one track snapshot and stops it before returning. The current path compares the borrowed page to `speech`, and reads visibility only when that comparison succeeds. The stale case is guaranteed to return no continuation. |
| `finish_current` | The local visibility decision determines continuation. The hidden path takes one snapshot, stops it, then reads active identity again before clear, level zero and redraw. The success path attaches the same stream. |
| `stop_tracks` | Borrows the typed snapshot and advances one `usize` index, with a decreasing remainder and index bounds. Traverses each item once with no extra copy. |

Host operations supply live identity, page/visibility and a track snapshot.
The remaining host calls perform single effects. The host makes no branch
decision for the port. Cleanup is O(t) with one owned snapshot; success is
O(1) with no snapshot. The recorded branches are intended behavior. The track
snapshot and all IO are synthetic in the judge.

## Reproduction

Run `python3 bench/l3/micstreamgate/run.py --lair <lair-repo>` or replace
`--lair` with `--lair-copy <source-tree>`. The runner checks the entire source
blob before executing lines 250–257 from the commit identified in `run.py`.
Seed `0x41485901` generates 20,000 cases in addition to 10 fixed witnesses.
It compares continuation, current identity, attached stream, level, redraw
count and the ordered observations/effects.

Verified release Rust and LLVM currently reject the exact typed entry with
`type/public_interface`. SPEC §6f requires its handle types to be public while
R-6d-4 host records are private. Isolated checks also reproduce the optional
host test result, owned typed snapshot and borrowed nominal slice restrictions.
The LLVM lane separately rejects trusted Rust records. The root retains all
those types. Performance measurement is gated on both lanes and shape parity.
