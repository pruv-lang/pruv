# LMAP-AHD memory divider

`is_boundary` ports `BOUNDARY_CHARS` and `isBoundary` from Lair
`bdec96293d22c7dbe69f647d5186e995d2643cc8`, `src/backend/migrate/memory-split.ts`
lines 37 and 89–94. The complete source blob has SHA-256
`6ab95ef12d62474ef3ac8c086031b13c2151cf4539a601382af2860f27e40d0c`.

The predicate accepts a run of at least three equal UTF-16 units. The unit must
be hyphen-minus, en dash, em dash, asterisk, equals or underscore. A caller
retains ownership of its input. The caller handles trimming and flushing the
current imported memory. If a caller starts with a JavaScript string, acquiring
a borrowable UTF-16 representation is a boundary cost wherever the caller
cannot borrow the original units directly. A conversion through Unicode scalar
values would lose isolated surrogates.

Both bodies borrow a native `u16` slice, return `bool`, guard the first access
with the length check, then test the first unit against the same six literals
in order. They both use a short-circuit `all` scan from index zero. The original
JavaScript starts its equality scan at index one, so starting from index zero
adds one comparison that must succeed. The bodies use O(n) worst-case time,
O(1) auxiliary space and zero heap allocation.

## Differential judge

Build or provide the release `pruvc` first. `run.py` uses `PRUVC_RS` when set.
The full run also uses Node with `stripTypeScriptTypes`, `rustc` and the repo's
LLVM host linker helper. `LAIR_REPO` selects the Git checkout and `--lair-copy`
selects a filesystem tree containing the exact pinned source. Both modes verify
the complete blob before extracting and evaluating the two declarations.

```sh
python3 bench/l3/memorydivider/run.py --pin-only
python3 bench/l3/memorydivider/run.py --lair-copy /path/to/pinned/lair
```

The fixture format preserves every code unit, including isolated surrogates.
The default run compares entire boolean verdicts on 44 fixed cases and 20,000
inputs seeded with `0x41ad9e17`. Fixed witnesses cover lengths zero through four
for all six markers, mixed markers, fullwidth minus, whitespace, embedded line
break and NUL, surrogate pairs and isolated halves. Three mutants run in each
backend. They accept length two, accept mixed markers or omit em dash. The
length-two mutant also exercises the short-input contract checker.

On PC Linux at Pruv `670203835e6ba8f998a18c99d14fbd1080579b47`, each native lane
matched all 20,044 JavaScript verdicts. All three mutants were killed on each
backend. Git source mode and the PC's `--lair-copy` mode both confirmed the
full SHA-256.

## Proof and host entries

The public contracts prove rejection below length three and that every positive
result starts with an allowed marker. The three-hyphen witness is a positive
fixed case in all four judge lanes. `repro_positive_proof.pruv` isolates the
current `verify/ensures` rejection when that positive case is required as a
proof. Under SPEC R-6q-4 the runtime `all` uses the predicate per unit. The
verifier currently abstracts its result for nonempty slices when the callback
body is nonconstant.

The generated Rust host entry and the LLVM raw and typed entries guard the
slice length before the body (SPEC host length bound and R-6p-9). The LLVM
binding borrows the data across pointer and length arguments and decodes the
ABI word as `bool`. The emitted first-unit access shows the narrow read round
trip from SPEC R-6p-4 and R-6t-4c, which disappears in both optimized backends.
Optimized hand and generated Rust advance a pointer to the slice end. Optimized
generated LLVM advances an index, checks it against the length and forms the
element address by index. Both scan shapes read one `u16` at a time and stop
at the first mismatch. The entry and LLVM loop differences block timing. The
planned smoke cells are a long uniform marker run and mismatches at the
beginning, middle and end.
