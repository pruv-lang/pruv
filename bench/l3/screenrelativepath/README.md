# LMAP-AGD · screen relative path

Lair `fc7754176` pins `relativePath` at `src/renderer/screen-ai-image.ts:18–25`.
The input is a single raw Unicode scalar string. The result is either `null`
or a complete owned path. Filesystem lookup and the image and editor
operations belong to the callers.

```sh
python3 bench/l3/screenrelativepath/run.py
python3 bench/l3/screenrelativepath/run.py --lair-copy /path/to/pinned/source/tree
```

Use `PRUVC_RS` to name a release compiler at a different path. The runner
checks the whole tracked source SHA-256 before selecting the declaration in
both modes. Node evaluates the original body and asserts the output kind.
The wire represents `null` separately from a present UTF-8 string and
compares every result byte. The fixed rows exercise separators, exact and
padded dot segments, the drive check, NUL and ECMAScript whitespace. The
seeded corpus uses xorshift32 with seed `0x6e4d2005` and 5,000 cases in each of
the valid, early-invalid, late-invalid and arbitrary groups. Lone UTF-16
surrogates are outside the domain.

## Hand structure

The entry borrows the raw string, replaces ASCII backslashes with slashes
into an owned string and checks blank, leading slash, drive prefix and NUL
in that order. Each whitespace check borrows its original text and classifies
scalars inline. Splitting collects borrowed segments, including empty ones,
in a growable vector. The validation pass stops at the first blank or exact
parent segment. On success an in-place retention pass removes exact dot
segments and the final join copies the retained bytes into its own string.
The replacement capacity and vector growth follow Rust's standard-library
operations, and the join sizes its output from the retained views.

## AGD-G1

SPEC §6b defines borrowed UTF-8 operations and §6d defines standard catalog
calls. Neither supplies the borrowed `str.replace` used by the hand entry.
Both release backends report `type/unknown_method` on
`replace_gap.pruv:2:14` and `root.pruv:7:30`. The full draft preserves the
operation order. Its statements after the first operation have no compiled
structure to compare. The runner reports all full-entry cases as excluded
from both Pruv lanes and checks the hand entry's six source mutants against
the JavaScript verdicts. The short-name and deep-path performance cells are
blocked by the structural gate.
