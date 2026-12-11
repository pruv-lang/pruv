# Pairing QR paint phase (LMAP-AHW)

The cut starts at the first canvas scale after a 2D context has been acquired.
The caller handles QR encoding, module count, sizing, canvas creation and
failure paths. Host calls implement a single matrix read or canvas operation.
The paint function owns the two literal CSS colors, the scale and background
operations, row-major traversal, and the logical rectangle coordinates. Matrix
and canvas identities are opaque host-issued scalar tokens. The production
interfaces carry no serialized fixtures or effects.

The hand and Pruv sources use nested `usize` ranges and a single synchronous
read per iteration. The four-cell margin and loop index assertions are proof
obligations in the Pruv body. The public postcondition gives the final occupied
edge from the supplied geometry. The judge checks the actual effects of the
unit-returning painter independently of the geometric contracts. Time is
quadratic in module count and painter auxiliary storage is constant.

Run `python3 bench/l3/pairqrpaint/run.py --lair /path/to/lair` with a release
Pruv compiler, Rust, Node, and Clang. `--lair-copy /path/to/copy` accepts the
pinned original file bytes. The judge hashes the full blob and executes the
pinned function with deterministic QR and canvas doubles. It streams each
event and compares every field, including lookup coordinates and read answers,
with no stored full trace. Fixtures include the (42,30) witness, all-light,
all-dark, corners, asymmetric and maximal grids. The 8 fixed and 20,000 seeded
fixtures use seed `0x41485701`. Fixed fixture 0 kills the transposed coordinates,
missing quiet zone, doubled draw scaling and omitted background mutations.

The hand lane agrees with the pinned oracle on all 20,008 cases. Both release
backends reject the Pruv call shape with `effect/missing_effect` for `alloc`
when lending a literal directly to trusted `set_color(canvas, color: str)`.
The hand call borrows a static string. LMAPAHW-G1 tracks the trusted-call
literal gap. The exact Pruv call shape stays in `root.pruv`, so the generated
trace lanes and the structure-gated performance smoke remain pending.
