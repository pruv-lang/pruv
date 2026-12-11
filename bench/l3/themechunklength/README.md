# Theme chunk expected length (LMAP-AIM)

Lair oracle: `a72d4253d93aaa32c1b320870041bf4ed9f6e91c`,
`src/desktop/theme/remote-assets.ts:61`. The full file must hash to
`fb28573f9178c2d742dd31fc86e7f47fd6e6b7749ffaac1972ef251014566f4b`.

The port takes the original received text as a borrowed UTF-8 string and
returns the expected decoded byte count as `usize`. Count UTF-16 units,
round up to groups of four, multiply by three, and subtract up to two
terminal padding bytes. Empty text has zero groups and zero padding.
Nonempty text has at least one group and returns at least one, including
malformed base64. For a Rust slice, the UTF-16 count is at most its byte
length, which is at most `isize::MAX`. Adding three and multiplying the
resulting group count by three fit in `usize`. A lone UTF-16 surrogate in
JavaScript has no corresponding Rust `&str` and is outside this port.

The surrounding host owns the buffer write, room and written checks,
transport, offset, and progress. The hand function scans once for the
count and tests at most two suffixes without allocating. The direct
Pruv candidate preserves the same operations. R-6q-6c exposes UTF-16
iteration in loops but the release compiler rejects the iterator
expression. It also rejects the direct suffix method. The borrowed-range
suffix control emits on both backends with an additional character-boundary
test and the mandatory public representation length check. The control is
separate so it does not change the baseline or its production shape.

Run `python3 bench/l3/themechunklength/run.py --lair-copy /path/to/pinned/tree --show-entries`
with the release compiler available. Omit `--lair-copy` to use the Git blob
(`LAIR_REPO` or `~/Projects/lair`). The driver judges 26 fixed and 20,000
seeded cases by default, checks exact/short room with the original
`Buffer.write` guard, and kills three hand mutants. Shape gaps gate timing.
