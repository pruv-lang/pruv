# LMAP-AIC: live line-row reconciliation

`hand.rs` implements the final reconciliation in `paintLineRows` after the
renderer has updated its signature cache and built the desired row slice.
The renderer owns that slice and the live list. `Children` supplies element
lookup, indexed insert or move, length, tail removal, menu closing and the hidden
property. An indexed insertion uses the child currently at that index as its
anchor, appending when absent. Element identity is referential. The host decides
the actual DOM insertion cost and handles focus effects.

For distinct desired elements, the prefix of length `i) matches the desired
prefix before processing index `i`. The desired element at `i` cannot occur in
that prefix, so moving or inserting it at `i` preserves the prefix and extends
it by one. The borrowed slice iterator visits each element once, with
`0 <= i < desired.len()` at each lookup. After the traversal, the live length
is at least the desired length and every tail deletion decreases the surplus by
one without touching the prefix. The menu closes once if the surplus is
positive. Visibility is assigned on every completion. The core uses
O(desired + surplus + 1) host operations and O(1) auxiliary space, with no
allocations or element copies.

Run the judge with a release Pruv compiler and Node/Rust on PATH.

```sh
python3 bench/l3/linechildren/run.py --lair /path/to/lair
python3 bench/l3/linechildren/run.py --lair-copy /path/to/pinned-source-tree
```

The judge checks the full pinned Git blob or source copy before executing lines
335–338. Its synthetic DOM stores unique objects and observes focus,
visibility, final order, and the order and arguments of each mutation.
The Rust fixture checks one live lookup per desired index. Nine fixed cases,
20,000 generated cases, and five targeted mutants use default seed
`0x41494301`. Fixture labels and serialized traces belong to the judge.

The exact port needs a slice of native identities, borrowed identity lookup and
a mutable renderer list. The probes under `repro/` isolate those capabilities.
They exercise both verified backends and preserve the independent hand shape
for a later port. The Pruv runtime comparison and performance measurements
are pending those host and language capabilities.
