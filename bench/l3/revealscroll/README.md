# Reply reveal scroll decision (LMAP-AHJ)

A finite scalar geometry snapshot yields `Release`, `Snap(f64)` or
`Ease(f64)`. The entry makes the release comparison first, then computes the
gap in the same evaluation order as the pinned renderer. Work and storage are
constant. The entry allocates no heap memory.

The host owns connectivity, activeness, the scroll write and read-back, the
callbacks, the pending query and map membership. The clamp in the synthetic
scroller exposes accidental substitution of the requested top for the observed
top. Snap calls `setTop` before saving `last`, and ease saves `last` before
calling `setTop`.

`python3 bench/l3/revealscroll/run.py --lair /path/to/lair` checks the full pinned
blob before extracting the original tick. Use `--lair-copy` for a directory
containing the same pinned source path. The runner replays each native verdict
through the fake host and compares the complete trace, including successive
frames and exact floating-point payload bits. It reports unavailable generated
lanes with exit 2.

On PC Linux the pinned tick and hand Rust agreed on 20,014 full traces, with
20,016 active decisions. All four release and gap branch mutants were killed.
Both release back ends returned `verify/verify_unknown` on the exact ease
postcondition. The entry retains the scalar snapshot, arithmetic and payload
enum. Timing requires generated lanes and a zero-difference shape comparison.
