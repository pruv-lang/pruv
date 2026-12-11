# Board PNG header (LMAP-AHG)

The host owns path validation, open, stat, read, errors, close and the aliasing
view over the original buffer. The port owns the repeated check on the actual
bytes, exact PNG signature and unsigned big-endian dimensions. Zero dimensions,
arbitrary bytes 8–15 and header-only files are accepted by this decision.
It examines at most 16 bytes and allocates nothing. The stat and actual read
sizes are distinct inputs to the pinned file loader.

Run `python3 bench/l3/boardpnghead/run.py --lair <checkout>` or pass a directory
with the two original files via `--lair-copy`. Both modes check their complete
SHA-256 hashes before extracting the pinned declarations. The judge uses
synthetic nonzero-offset Node Buffer views, fake I/O, seed 0x41a90c21, 20,000
generated cases and 18 fixed cases. It verifies view aliasing and close
behavior and kills the three size, signature and endian mutations.

Timing is gated on exact structure. The public borrowed-slice length check is
LMAPAHA-G1. SPEC R-6e-33a also restricts narrow fields in this optional record
result at the LLVM host entry. The entry keeps both native u32 fields.
