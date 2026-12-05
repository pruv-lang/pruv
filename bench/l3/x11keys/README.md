# X11 key handling (LMAP-KA)

This port follows Lair commit `8bd72631`, `src/desktop/x11-text.ts`. The eight
entries cover padding, code-point conversion, Unicode scalar iteration, cookie
selection by byte span, setup/reply framing and sequence filtering, in-place
remap encoding, first-column lookup, and the descending free-row scan.
File access, sockets, timers, promises, and row-cache management stay in Lair.

From the repository root:

```sh
node bench/l3/x11keys/judge.mjs --lair-copy bench/l3/x11keys/lair-copy
python3 bench/l3/x11keys/run.py --lair-copy bench/l3/x11keys/lair-copy --smoke
```

The driver checks the normalized Rust/Pruv structure, compares both backends
with the pinned Node oracle, and tests six mutants. Use `--only hand` without
a Pruv compiler, or set `PRUVC_RS` to a prebuilt compiler. LLVM also needs
Clang. `--seed` and `--random` control generated cases. `--smoke` times three
cells (`free_rows M`, `keysyms L`, `find_cookie M`) on each backend, hand and
Pruv in the same binary and alternated per round, and prints median ns/call,
allocations/call and an output checksum. `--rounds` sets the number of timing
rounds. These are smoke numbers, not counted measurements.

`--lair-copy` takes a folder holding the pinned source at
`src/desktop/x11-text.ts`. Such a copy (`lair-copy/` above) is local to a
checkout and is not committed; it is needed on a machine without the Lair
repository. If `--lair-copy` is omitted, the judge reads the pinned commit from
`LAIR_REPO` or `~/Projects/lair`.

- Cookie matching compares UTF-8 bytes. Lair decodes the fields as Latin-1.
  Four spec cases cover both directions of divergence for non-ASCII host and
  display values.
- First-column lookup requires a positive row width and a complete map for
  a nonempty key range. With width zero, Node can throw or read trailing data
  as the first word. The free-row scan accepts width zero and returns every
  code in descending order.
- The text entry accepts UTF-8 scalar values. JavaScript strings can also
  contain unpaired UTF-16 surrogates. The numeric keysym entry accepts those
  code points directly.
- The map loops use invariants and the length precondition to prove that reads
  fit.
- The `remap_request` contract proves all 16 output bytes.
- The `find_cookie` contract bounds a found range but does not force a match to
  be found; the Node judge covers that.
