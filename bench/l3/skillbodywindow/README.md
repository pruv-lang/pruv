# LMAP-AKU — Skill body read window

The Lair caller uses `read_left` once per read attempt and `visible` once per
successful read loop. Both take and return `usize`, run in constant time, and
allocate and copy nothing. The caller owns the extra-byte buffer, absolute file
position, accumulated bytes read, EOF and error handling, file validation,
truncation flag, and UTF-8 decoding. The byte beyond the body limit is evidence
of truncation and never enters the decoder.

`python3 bench/l3/skillbodywindow/run.py --lair /path/to/lair` runs the pinned
judge against hand Rust and verified release Rust and LLVM. An exported full
source blob may be supplied with `--lair-copy`; the same SHA-256 is required.
`--bench 6` additionally measures prepared counts after checking the generated
trusted entry shapes against hand Rust.
