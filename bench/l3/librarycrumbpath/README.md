# LMAP-AGE: library breadcrumb paths

The oracle is Lair `fc77541762ba81e87b48a98e6652b2d1523e753c`, lines
113–132 of `src/renderer/file-library-tabs.ts`. The judge hashes the complete
source before extracting those lines. Pass `--lair-copy` for an external
snapshot, or set `LAIR_REPO` for Git mode (default `~/Projects/lair`).

```sh
python3 bench/l3/librarycrumbpath/run.py --compiler /path/to/release/pruvc
python3 bench/l3/librarycrumbpath/run.py --hand-only --lair-copy /path/to/pinned-tree
```

The hand reference takes raw UTF-8 and returns a separator, owned components
and the absolute flag. The judge then calls the borrowed prefix operation with
a separately drawn signed count and calls the folder operation on the original
text. Each comparison includes all three complete outputs. Inputs are Unicode
scalar text and counts are JavaScript safe integers.

`root.pruv` records the full hand shape, including operations the pinned
compiler cannot express. The probes isolate delimiter iteration, character
search, borrowed string-vector prefixes, joining and the host record boundary.
The runner compares JS and hand Rust and checks the Rust and LLVM diagnostics.
The blocked port cannot be timed.
