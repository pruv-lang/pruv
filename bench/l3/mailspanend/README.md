# LMAP-AKK: mail span ends

`span_end(start: usize, fragment_units: usize) -> usize` computes the
exclusive end of a flattened reply fragment and the next cursor. The
core uses one addition with no allocations, copies, or branches.
The host visits children and counts the joined strings in UTF-16. Element
spans keep their old start. All children advance the cursor, including text
nodes. The native range stops at both JavaScript's safe integer limit and
the target word limit. Outside that range the host retains JS addition.

The host owns DOM traversal, mail recognition, text and link checks, node
replacement and copy actions. The judge runs the pinned `replyExtras` and
`replyMails` with a DOM double, checks span coordinates and node identities
independently, and compares replacement, refusal and registered payloads.
It feeds the captured call pairs through every Rust lane.

```sh
python3 -B bench/l3/mailspanend/run.py --lair <checkout>
python3 -B bench/l3/mailspanend/run.py --lair-copy <pinned-tree>
python3 -B bench/l3/mailspanend/run.py --lair-copy <pinned-tree> --bench 6
```

Seed `0x9b442f13` supplies 20,000 scalar pairs plus fixed boundaries.
Default runs compare the checked release entries. Smoke measures the verified
trusted entries because the host already enforces their preconditions.
Linux smoke samples six alternating runs when requested with `--bench 6`
and gates timing on identical linked leaf instructions. The timed loop
consumes every result and reports allocations and peak heap separately
from whole-process max RSS.
