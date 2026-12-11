# LMAP-AJG — Chrome text chunk boundary

`chunk_end(&[u16], usize) -> usize` implements the next exclusive chunk
boundary from Lair's `sendText`. The caller gives it an active cursor in
a string within the 64-bit V8 length bound. The result advances the cursor by 1–4000 UTF-16
units and stays within the slice. A tentative nonfinal boundary retreats
by one if its last unit is a high surrogate, even if the following unit
is ordinary. A final high surrogate stays in the final chunk.

The kernel takes one borrowed slice and one native position. It performs
constant work, reads one unit, and allocates and copies nothing. The host
owns ID admission, slicing and message delivery. The host emits one string
slice per chunk. The total emitted text is exactly the input length in code
units, so materializing all emitted strings copies that many units. The
kernel cost excludes slicing, string copying and bridge calls.

Run from the Pruv root with the release compiler, Rust and LLVM tools:

```sh
python3 bench/l3/chrometextend/run.py --lair /path/to/lair --show-entries
python3 bench/l3/chrometextend/run.py --lair-copy /path/to/pinned/tree --show-entries
```

Both modes verify the full view and shared constants files before extracting
the original closure. The judge checks the bridge envelope and compares
every chunk using unmodified UTF-16LE bytes. Segment separators encode the
boundary sequence and preserve unpaired surrogates. It checks 14 fixed
witnesses, 20,000 seeded cases by default, and three targeted source mutants.

The runner prints verified public entries and bodies for hand-shape
comparison. Timing requires structural parity, including the entry path.
