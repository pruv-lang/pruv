# LMAP-AGV: import file identity comparisons

The judge executes the original `matchesFile` and local `sameEntry` from Lair
`9a79dbfbcfb9570de932c12e48ba00f3c54ee009:src/desktop/browser/import/file-identity.ts:15–18,23–25`.
It verifies the full source SHA-256 before extraction in both Git and `--lair-copy`
mode. Observations are synthetic `Stats` objects. The host obtains the file
metadata and kind flags and owns all filesystem operations and handle lifetime.
The port owns only the two decisions.

## Representation and proof

The expected target and directory entry remain separate named metadata records.
The functions borrow the expected identity and observed metadata. All four
numeric fields are IEEE binary64, matching Node Number equality, including
fractional milliseconds, signed zero and NaN. The Booleans independently
describe regular-file and symbolic-link status. Harness bytes are decoded to
records before the functions run.

Each contract proves that a true result entails the correct kind predicate and
device, inode, size and timestamp equality against the appropriate record. It also
proves the converse. Neither function requires a numeric subset or allocates memory.
Each decision has constant time and space and performs the kind test first, then
up to four short-circuit numeric comparisons.

## Generated shape

- `matches_file`: hand and generated Rust take borrowed records, test regular-file
  status and compare target fields in device, inode, size and timestamp order.
- `same_entry`: hand and generated Rust take borrowed records, compare symbolic-link
  status and compare entry fields in the same order. It does not test regular-file
  status.
- The LLVM Rust bindings also take references, using the C layout for the nested
  floating-point records described by R-6z1-7c/7d. Under R-6g9-21, each LLVM adapter
  checks all three stored Boolean fields before the predicate, loads both complete
  records, and calls its comparison body with the aggregates by value. The hand
  functions load the consulted fields through their borrowed records. This adds
  entry work to both LLVM decisions even on inputs rejected by the first predicate.

The LLVM difference holds the structural gate. No timing, allocations, peak heap
or RSS measurements were made.

## Run

```sh
node bench/l3/importfilematch/judge.mjs --pin-only
python3 bench/l3/importfilematch/run.py --lair-copy /path/to/pinned/lair
```

PC Linux release: JS, hand Rust, verified generated Rust and verified LLVM
agree on 20,023 complete result pairs, including 20,000 generated inputs from
seed `0xb79f19bd`. Fixed inputs distinguish target from entry, one-field errors,
adjacent fractional milliseconds, symlink-flag errors and nonregular targets.
Both predicates' missing-inode, wrong-reference and rounded-mtime hand mutants
were killed. The comparison harness uses the repository's LLVM host linker.
