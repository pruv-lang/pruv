# Board clip pointer seek (LMAP-AIV)

The numeric entry takes four binary64 scalars: the pointer's client X, the
track's left edge and nonnegative width in CSS pixels, and a positive duration
in milliseconds. It returns seconds. Positive widths use the relative pointer
position clamped to [0, 1], starting at positive zero. Collapsed widths yield
positive zero. The function multiplies before dividing by 1000, with O(1)
time and space and no allocation.

Video presence, the positive duration guard, DOM rectangle reading, media
assignment and repaint stay with the host. The judge extracts the pinned
callback after checking the full source hash and drives it with a fake video
and rectangle. It checks both early exits and the active read/write/paint
sequence. It compares all result bits, including endpoint neighbors and signed
zero, against the independent hand implementation and both verified backends.

Run `python3 bench/l3/cliptrackseek/run.py --lair /path/to/lair`, or use
`--lair-copy /path/to/tree` with the pinned source in its original location.
Add `--show-entries` for the linked native disassembly (requires
`llvm-objdump`). The host supplies judged-domain inputs to the verified
`--trust-callers` build. The LLVM lane uses the repository's ThinLTO host
link path when available.
