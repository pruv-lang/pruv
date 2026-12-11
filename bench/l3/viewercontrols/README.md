# Image viewer controls (LMAP-AHL)

The pinned Lair `image-viewer.ts` supplies the original `sync` oracle.
This piece isolates the control decisions at lines 170–185. The host selects
the current item, supplies the two capabilities, owns the labels and
position formatting, writes to the controls and handles focus. An absent
navigation value leaves the two disabled flags and position text intact
when the gallery shrinks to a singleton.

The decision function takes two `usize` positions, a three-state enum and
three booleans. The `index < total` precondition also implies a nonempty
gallery. The result carries the shared visibility and disabled decisions
and an inline `Option<Navigation>`. Navigation is computed only when
multiple items exist. The function takes constant work and space; it has
no traversal, heap allocation, or owned buffers.

Run `python3 bench/l3/viewercontrols/run.py --lair /path/to/lair` to compare
the complete control projections against hand Rust and both release
backends. `--lair-copy` accepts a directory containing the complete pinned
source at its original path. The judge strips TypeScript annotations from
the original declaration, supplies synthetic DOM controls, and traces
navigation writes. Nine fixed states test stale values, selection and load
transitions, first/middle/last items and copy state changes. The seeded
sequence adds 20,000 states. The Rust harness models host writes and
consumes every projected field including the optional failure-download
button, four zoom buttons and retained singleton navigation.

The LLVM binding serializes the fieldless `Shown` enum into a tag word,
uses an out slot for the native result and converts the optional
navigation record back into the Rust value. The hand function takes and
returns its native Rust values directly. The source keeps the native
record and option so the binding difference is visible. Performance
measurement is gated on structural parity.
