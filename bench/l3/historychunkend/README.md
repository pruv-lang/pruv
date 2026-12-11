# History URL chunk end (LMAP-AJQ)

The renderer keeps the native UTF-16 length and validates the requested offset.
It still owns slicing, cut marks, the id and continuation fields, UTF-8 JSON
byte accounting, and the floor-halving retry loop. Pass the current tentative
size on each attempt. The scalar counts are native `usize`; the host must
guarantee `offset <= length <= 536870888` and `size <= 2000`. The judge checks
the V8 string ceiling with Node's buffer constants. The largest possible sum,
536872888, fits a 32-bit `usize`. The leaf takes constant time and allocates
nothing.

Run `python3 run.py --lair <Lair checkout> --show-shape` with Node 26 and the
release Rust compiler. `--lair-copy <directory>` accepts a tree containing the
same pinned blobs. The runner verifies their full hashes. The judge runs the
pinned id paths of both handlers with synthetic sources and compares the full
results, per-attempt end, size and serialized byte count. The host supplies
validated values before calling the proof-checked `--trust-callers` entries.
Once the judge passes and shape matches, run `--bench 6` on a quiet PC Linux
lane with the same source pin. The benchmark only times the prepared scalar
calls. Its allocator counts cover the timed interval and max RSS covers the
whole benchmark process.
