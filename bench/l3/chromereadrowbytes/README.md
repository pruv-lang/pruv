# LMAP-AKV — Chrome read row byte charge

`charged_bytes` adds a rendered row's UTF-8 byte count and one newline to
the running charge. The `usize` kernel takes constant time per attempted row
with no allocations or copies. The Chrome caller owns redaction, Unicode row
splitting, UTF-8 byte counting, the initial header charge and strict limit,
offsets, ordered assembly, localized notices, and the final UTF-8 cut.

`python3 bench/l3/chromereadrowbytes/run.py --lair /path/to/lair` compares
the pinned Chrome read path against hand Rust and verified release Rust and LLVM.
`--lair-copy` accepts an export of the same four pinned blobs. `--bench 6`
additionally measures prepared counts after checking the generated trusted
entry shape against hand Rust.
