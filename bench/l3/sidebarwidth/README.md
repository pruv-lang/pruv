# Sidebar width (LMAP-AHF)

This piece ports the two pure width calculations from
`src/renderer/sidebar.ts` in Lair
`f6ea7f964f9a016a39715027a4406d667bcb9eba`. The judge pins the complete
blob by SHA-256 before executing lines 72–75 and 88–104. The caller reads
`window.innerWidth` first, calls `sidebarDocks()` only above 640 px, and
reads the panel class only when docked. A missing app element supplies a
closed panel. CSS writes, persistence and drag handling stay with the caller.

Both implementations take scalar flags and binary64 CSS pixels. Maximum
width starts with the narrow branch, otherwise takes the half-width floor,
then makes the docked center and panel reservations. The clamp calls that
same calculation and places the JS-rounded width in the promised interval.
Each body takes constant time and space with no loops, allocations or copies
of owned data. The host supplies a finite request and a nonnegative finite
integral viewport as applicable. Tests compare both outputs bit for bit.

Run `python3 bench/l3/sidebarwidth/run.py` with a release Pruv compiler, Node
and Rust/LLVM tools available. Set `LAIR_REPO` for a different Git checkout
or use `--lair-copy` with a directory containing the pinned file. The default
count is 20,000 seeded cases plus the fixed boundary grid. The judge checks
the conditional host read order and reports a concrete witness for each
mutant. Use `--show-structure` to inspect the release code.

The verified public entries check the numeric domain before the body.
The unconstrained hand entries go straight into sizing. This structural
difference at the public entry blocks timing under the parity rule.
