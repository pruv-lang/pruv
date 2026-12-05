# LMAP-GB action settings

This benchmark ports the task action validation and per-field merge choice from
Lair commit `2572645e`. The Pruv base commit is `b0b4b95e`. The handwritten Rust
and Pruv implementations share the byte walks, branch order, and allocation
sites. The handwritten byte helpers take `u8`, where Pruv reads a `str` byte as
an `i64` value. `width` is `pub` in Pruv only because a public contract cannot
name a private function; it is private in the handwritten Rust. The Node judge checks the pinned TypeScript excerpts line by line before
running them. The Rust harness compares both implementations with that oracle.

The host encodes numbers as a `Number.isSafeInteger` flag and an `i64` value.
It encodes non-string commands and session IDs as empty strings. Delivery and
chain presence mean the raw property is other than `undefined`. A null deliver
has an empty session ID, and a null chain has false integer flags. Prefix presence
means the prefix is other than `undefined`. The host passes its type flag and
the whole string, including whitespace. Empty prefixes are omitted on rebuild.

Lengths are UTF-16 units counted over valid UTF-8. Lone surrogates are outside
the host contract. Trim returns a pair of UTF-8 byte offsets for the host to
slice and rebuild. KD-1 limits trimming to ASCII bytes 9 through 13 and 32.
The judge compares the original Unicode trim with the ASCII specification and
reports differences and examples. Validation codes are 0 for success, 1 for
command length, 2 for command line controls, and 3 for invalid settings.
The full check runs command, numbers, delivery, and chain in that order.

The host supplies patch state 0 for an absent key, 1 for an explicit value
(including `undefined`), and 2 for null deletion on delivery and chain only.
Stored values never hold null. Merge sources 0 through 3 mean default or absent,
stored, patch, and removed, respectively. The host performs the actual merge
and string rebuild.

Run from this directory with Node, Rust, and a prebuilt Rust Pruv compiler.
Set `PRUVC_RS` to the compiler path as needed. The LLVM lane also needs Clang.
The default oracle source comes from `git show 2572645e:<path>` in the Lair checkout.
Use `--lair-copy` to supply another tree with the pinned sources.

```sh
python3 run.py
python3 run.py --only cases --seed 77 --random 4000
python3 run.py --only cases --hand-only
python3 run.py --only mutants
python3 run.py --only perf --rounds 7
```

The performance smoke test alternates Rust and Pruv each round and reports
median time ratios for each backend.

Status: the Node judge reports 0 failures for the handwritten Rust and Pruv on
rs/rust and rs/llvm (2468 cases at seed 1, 4468 at seed 77), and 5 of 5 mutants
are killed by proof. Perf is a smoke run only; counted numbers are owed to a
quiet remeasure.
