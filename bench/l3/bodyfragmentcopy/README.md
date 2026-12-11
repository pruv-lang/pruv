# Body fragment copy

This piece transfers the next contiguous body fragment from a borrowed chunk
into the existing receive buffer. Both cursors are native positions. The port
returns the count; the frame reader owns cursor updates, header decoding,
allocation, socket state, and dispatch. An incomplete body waits, and a completed
body dispatches once before the reader resumes at the first unread byte.

The transfer costs O(copied bytes + 1) time and O(1) extra space, with no core
heap allocation. The contract covers the minimum count, unchanged destination
length, copied bytes, and preservation outside the written range.

`python3 bench/l3/bodyfragmentcopy/run.py --lair /path/to/lair --show-entries`
compares full buffers and both cursors with the pinned Lair source in Git.
Use `--lair-copy /path/to/pinned/tree` to verify and judge a file copy.
The synthetic framing test drives the original reader and each port's adapter.

The proof-checked Rust and typed LLVM entries preserve the borrowed slice
parameters and native count. Both add the public representation and cursor
precondition guards. Rust lowers the copy through signed intrinsic indices and
unchecked subranges, while LLVM emits one memcpy from the two cursor offsets.
The hand function uses checked native ranges and one slice copy. Timing and
memory comparison are gated on structural parity.
