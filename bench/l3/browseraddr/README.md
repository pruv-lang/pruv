# Browser address benchmark (LMAP-TB)

The Pruv and hand Rust ports implement local hostname classification, address
planning and finalization, file-open verdicts, and refusal text from Lair's
`src/desktop/browser/address.ts` at `6fc47362c`. The WHATWG URL parser and serializer,
`fileAddressOf`, and `fileInside` stay on the host (LMAPBE-G1). The judge runs exact
Lair source cuts with case-driven file stubs and supplies URL facts to the harness.

KD-1 occurs when the 200-unit refusal limit cuts an astral character in half.
Lair's UTF-16 slice retains the leading surrogate, and the UTF-8 port drops
the pair. The judge preserves the surrogate in its JSON-escaped Lair result.

From this directory, with Node 22.13 or later:

```sh
node judge.mjs
python3 run.py --only structure
python3 run.py --only cases --seed 1 --random 4000
python3 run.py --only mutants
python3 run.py --only perf --rounds 9
```

The default run checks structure, both backends, and mutants. Structure compares
public parameters and shared function order and reports private helper differences.
Use the Linux lane for Pruv builds and per-lane peak RSS. Set `LAIR_REPO` for the
pinned Git source or pass `--lair-copy DIR` with the pinned address file at its
original relative path. Build output and case packets go under `work/`.

- Total cases: 4526 (host 876, refuse 836, plan 979, normalize 1005, open 830; seed 1, 4000 random)
- KD-1 rows: 63
- Unexplained differences on x
- Unexplained differences on rs/llvm: 0
- Mutants killed: 32/32 (2 by the compiler, 30 by cases)
