# LMAP-AKL: terminal history read windows

`history_window(offset: usize, lines: usize) -> usize` computes the exact
read count `offset + lines + 1` and proves its bound of 5,201. It takes
two additions, with no branches, buffers, copies, or allocations.
The host owns argument validation, session authorization, buffer reads,
blank trimming, wrap folding, page assembly, and clipping. The additional
logical line establishes that more history exists at the original strict
threshold and is removed before producing the response.

The judge extracts the pinned handler and its registration, scope and
result helpers, and real `recentOutput`. It drives the registered handler
against a synthetic app, attached terminals and an active-buffer double.
The judge compares the complete responses and read counts across the
arithmetic lanes, including fields that must be absent. It also checks
fixed boundary and clipped responses and runs three wrong host variants
with explicit witnesses.

```sh
python3 -B bench/l3/termreadwindow/run.py --lair <checkout>
python3 -B bench/l3/termreadwindow/run.py --lair-copy <pinned-tree>
python3 -B bench/l3/termreadwindow/run.py --lair-copy <pinned-tree> --bench 6
```

Seed `0xeb23d01a` supplies 20,000 valid pairs plus fixed counts. Default
runs compare checked entries. Linux smoke measures verified trusted
entries after confirming identical linked leaves, on a quiet CPU, with
prepared values only. Every result feeds the checksum. The harness
reports timed heap usage and whole-process max RSS independently.
