# LMAP-AGC · WSL drop path

This bench ports `wslPath` from Lair `fc7754176`,
`src/renderer/terminal.ts:982–985`. It takes a raw Unicode scalar string
and returns `Option<String>`. The caller owns file selection, all-or-nothing
list handling, shell quoting, terminal paste, and mount discovery.

Require an ASCII drive letter, a colon, and either slash. Reject any LF, CR,
U+2028, or U+2029 in the tail, including as its last character. Lowercase the
drive and prepend `/mnt/<drive>/`. Change each tail backslash to a slash. Empty
tails, interior colons, NUL, other controls, case, repeated separators, dot
segments, and supplementary scalars pass through.

## Oracle and correctness

The judge hashes the complete pinned blob before selecting the four lines. It
removes only the TypeScript signature annotations, then evaluates the unaltered
body with Node. A failure is the JS `undefined` sentinel. A successful answer
compares every UTF-8 byte of the owned string.

The default seed is 294243 with 299 fixed and 20,000 seeded cases. Seeded cases
allocate equal counts to valid, early-invalid, late-invalid, and
terminator-at-the-start tail classes. The fixed cases include every ASCII byte
in a tail and both separators for every ASCII drive letter. Two deliberate
isolated-surrogate inputs probe the scalar-text boundary and are excluded before
the oracle and Rust lanes. The Pruv input precondition gives the verifier room
for the four-byte result growth and the catalog's worst-case scalar push
(R-6g8-2b). Its near-one-TiB input limit exceeds the pinned Node runtime's
representable JS strings.

The release Rust mutant checks cover omitted drive folding, digit drives,
accepted line terminators, collapsed repeats, and changing just the first
backslash. Compiler or comparison kills are printed with supporting diagnostics
or the first failing row.

At base `4edac2a0`, Node 26.4.0 and release Rust 1.99.1 on
`DESKTOP-J3E30KM` (WSL2, Linux x86-64) compared 20,299 cases per lane
using the verified copy. The hand, Pruv Rust, and Pruv LLVM lanes agreed with
the JS oracle throughout. Git mode on macOS also matched hand Rust on all
20,299 rows.

| Mutant | Kill | Differing cases |
|---|---|---:|
| Omit drive folding | Row 6 | 2,633 |
| Accept a digit drive | Row 10 | 508 |
| Accept line terminators | Row 40 | 10,026 |
| Collapse separators | `verify/invariant_preserved` | — |
| Change only the first backslash | Row 27 | 3,251 |

## Function shape

| Function | Branches and traversal | Access, capacity, and ownership |
|---|---|---|
| `wsl_path` | Reject too-short input, reject an invalid drive or punctuation, scan the borrowed tail for the four terminators, then traverse it once for output. Fold the drive at output construction. | Borrow the raw bytes and the tail. Valid paths make one string with capacity `path.len() + 4` and move it into `Some`. Invalid paths allocate nothing. Neither pass copies the input into a separate buffer. |

The hand implementation is in `hand/wsldroppath.rs`. The Pruv entry uses
R-6b-5 for the borrowed UTF-8 tail, R-6q-6/6b for the scalar walks and
length invariant, R-6g9-14 for the output reservation, and R-6f-8 for the
owned result in both host bindings. Review emitted code against the hand
function before collecting performance.

## Run

```sh
cargo build --release --manifest-path pruvc-rs/Cargo.toml --bin pruvc
python3 bench/l3/wsldroppath/run.py
python3 bench/l3/wsldroppath/run.py --only mutants
python3 bench/l3/wsldroppath/run.py --only perf --rounds 6
```

Use `PRUVC_RS` to select a release compiler. Git mode reads from
`$LAIR_REPO` or `~/Projects/lair`. With `--lair-copy DIR`, the runner
reads only the exact pinned file under `DIR/src/renderer/terminal.ts`.
Use `--artifacts DIR` to keep generated files in an empty directory for inspection.

Performance has separate short prefix failure, long valid tail, and late
invalid tail cells. Both lanes decode the same inputs before measurement and
hash the tag and complete bytes of every owned result. The runner alternates
pair order and reports raw time samples, median time, allocation calls,
incremental peak heap, and maximum process RSS. Timed binaries use the standard
allocator. Separate builds count allocation and reallocation calls.
