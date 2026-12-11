# LaunchAgent plist element text

`transform` ports `xml` from Lair `fc7754176`, `src/desktop/host-keeper.ts:29`.
The caller supplies the original label or program argument and retains
responsibility for label derivation, plist assembly, file writes and launchd.

The input is a borrowed well-formed Unicode string and the result is an owned
string. Both implementations reserve the input byte length and decode the
original scalars in a single pass. Each ampersand, less-than or greater-than
appends its replacement directly. Every other scalar is copied as-is, including
quotes, line controls and NUL. Output characters never reenter the scan.
Time is linear in the input and output lengths. The buffer grows geometrically
when substitutions exhaust the reserved capacity. The Pruv contract bounds
growth within the catalog's 2^40-byte string limit.

## Correctness

```sh
PRUVC_RS=/path/to/release/pruvc python3 bench/l3/launchplisttext/run.py --lair /path/to/lair
PRUVC_RS=/path/to/release/pruvc python3 bench/l3/launchplisttext/run.py --lair-copy /path/to/pinned-tree --emit-dir /path/to/new-build
```

Both modes verify the entire oracle file before extracting the declaration.
Node strips its type annotations and executes the function in isolation.
The judge checks 15 fixed witnesses and 20,000 seeded strings (seed 294242),
requires all four mutants to be killed and excludes isolated UTF-16
surrogates at the text boundary. The hand Rust, proof-enabled Rust codegen
and proof-enabled LLVM codegen compare all UTF-8 result bytes against the
oracle. The LLVM binding adopts its owned string buffer without copying it.

## Performance

After confirming source shape and inspecting the checked artifacts, use the
same build on a quiet machine.

```sh
python3 bench/l3/launchplisttext/run.py --lair-copy /path/to/pinned-tree --use-build /path/to/new-build --bench 7
```

Each backend receives the same decoded inputs as its paired hand lane, with
hand-first and port-first pairs alternating. The clean cell has no delimiters.
The expansion cell has short and multi-KiB arguments with many substitutions.
Every output byte is consumed by the same sum and the aggregate is checked
against the oracle. The timer includes result creation, consumption and
destruction. Hex decoding and allocation of the input corpus are outside
the timed region. The harness reports nanoseconds per call, allocation and
reallocation events per run, peak additional live heap and whole-process max
RSS. LLVM and hand Rust use the same global allocator.
