# L3 sent-pin content end

The pinned Lair declaration is `contentEnd` in
`351386e5da2f1772219758259002f02ea099e1b4:src/renderer/sent-pin.ts`,
lines 28–34. The full blob SHA-256 is
`4cc6a2608619ebd3374f4461ef9ebbc39f1a81ae624c8969788a221d14cd265d`.

The host queries the room once. An absent room reads only `scrollHeight`
and `sentRoom`. A present room reads `scrollTop`, the element top, the
scroller top, then the sibling heights in DOM order and the parsed bottom
padding. The judge runs the original declaration and the measurement
adapter on independent fake DOM trees and checks the exact read sequences.

The fallback core is a scalar binary64 subtraction. The measured core
starts with `(scroll_top + element_top) - scroller_top`, adds each borrowed
height in order, and adds padding last. The core allocates and copies no
inputs. The judge compares the complete IEEE binary64 representation,
including signed zero, against both verified release backends and hand
Rust. Seed `0x41474e01` produces 20,000 inputs in addition to 12 fixed
witnesses. The fixed set kills omission of the final sibling, the wrong
sign for the scroller top, and early padding with a tie at 2^53.

Run `python3 bench/l3/sentcontentend/run.py`. Set `LAIR_REPO` or pass
`--lair-copy PATH` to point at the pinned source. Set
`GROK_TS_TRANSPILER` if TypeScript is outside Node's module path. Use
`--emit-dir PATH` to inspect both generated host bindings and LLVM IR.

Both arithmetic bodies keep their input and result types, operations and
traversal. The stock public entries emit runtime precondition guards on
both paths, plus slice length guards on the measured path. These control
flow differences block timing. No timings or memory metrics are reported.
