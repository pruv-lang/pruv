# LMAP-AHZ — submenu safe triangle

This piece preserves the pointer predicate's optional owner and submenu,
`data-open` test, and owner-before-submenu bounds reads. The original pinned
JavaScript is extracted at run time. The judge exercises it with deterministic
DOM doubles.

## Boundaries and shape

| Function | Hand and generated Rust |
|---|---|
| `in_safe_triangle` | Two by-value points, two optional typed handles and a Boolean result. The absent cases exit before any host read. The open bit is read once before passing it to the guarded predicate. |
| `triangle_when_open` | The closed path exits before geometry. The open path retrieves one owner bound and one submenu snapshot, chooses the near edge using `>=`, and calls `side` three times in the original order. |
| `side` | Native f64 subtractions and multiplications in source order, with a final subtraction. |
| `same_side` | Tests three strict negative and three strict positive comparisons and returns exactly the negation of mixed signs. An all-zero result is accepted. |

The host provides the attribute and geometry observations. The predicate
performs O(1) work and uses O(1) auxiliary space, including on degenerate
geometry. The emitted Rust cold unwind guards at trusted calls add a panic
reporting path. The successful calls keep the same arguments, reads, arithmetic
and allocation-free geometry.

## Reproduction

Run `python3 bench/l3/menutriangle/run.py --lair <lair-repo> --show-entries`
or pass `--lair-copy <source-tree>`. The runner pins the full file before
extracting `isOpen` and `inSafeTriangle`. Seed `0x41485a01` generates 20,000
cases in addition to 16 fixed witnesses.

Hand and verified release Rust agree with the oracle on both the result and the
ordered observations. The exact release LLVM entry is rejected by the
floating-point host ABI on the combination of native points and optional
handles. The handles remain optional and the points retain their native
fields. Performance measurement is gated on shape parity.
