# Guest-local channel predicate (LMAP-AHX)

The cut is the pure classification in Lair's `guestLocalChannel`. Transport,
request routing, and host authorization are outside the cut. The predicate
accepts the case-sensitive device prefix, followed on miss by the case-sensitive
whole-name equality. NUL, whitespace, and Unicode are preserved. No known
behavior differences are intended.

`hand.rs` uses `&str` and the Rust standard string operations. `root.pruv` uses
SPEC R-6b-4's static-borrow prefix comparison and R-6e-11's whole-string
equality, with the full predicate as its postcondition. There is no allocation
or copy. Each path inspects at most a fixed literal length. The generated
entries add the known 2^40 host-input guard (LMAPAHA-G1). The structure gate
therefore blocks smoke measurements.

Run `python3 bench/l3/guestlocalchannel/run.py --lair /path/to/lair` with a
release Pruv compiler, Rust, Node, and Clang. `--lair-copy /path/to/copy` accepts
a checkout of the pinned Lair tree with its original file bytes. The runner
checks the entire blob SHA-256 before extracting the declaration. The pinned
predicate is compared against hand Rust and verified Rust and LLVM case by
case. The 22 fixed and 20,000 seeded valid Unicode inputs use seed `0x41485801`.
The fixed cases kill all four mutations (missing dot, case folding, exact
device match, prefix matching for the exact name).
