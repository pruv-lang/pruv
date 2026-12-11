# LMAP-AGF: account model names

The oracle is Lair `fc77541762ba81e87b48a98e6652b2d1523e753c`, lines
502–506 of `src/renderer/accounts-view.ts`. The judge hashes the complete
source before extracting those lines. Pass `--lair-copy` for an external
snapshot, or set `LAIR_REPO` for Git mode (default `~/Projects/lair`).

```sh
python3 bench/l3/accountmodelnames/run.py --compiler /path/to/release/pruvc
python3 bench/l3/accountmodelnames/run.py --hand-only --lair-copy /path/to/pinned-tree
```

The reference splits on LF, trims each line as a borrowed view and checks
earlier names in order before allocating a new owned name. The trim also
consumes the CR of CRLF. The judge compares each ordered name byte for byte
on scalar-valid Unicode inputs.

`root.pruv` keeps the hand shape for borrowed line iteration, borrowed
predicate trim and linear membership. The probes isolate these gaps and
check the supported borrowed result and owned vector result separately.
The runner compares JS and hand Rust and checks the Rust and LLVM diagnostics.
The blocked port cannot be timed.
