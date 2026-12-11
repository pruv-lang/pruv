# LMAP-AFD: composer height bounds

The cut is Lair `fc7754176` in `src/renderer/composer-resize.ts`: `REPLY_MIN`
(line 15), `layoutBounds` (99–117), and `clampTo` (124). The command path
gets and clamps the current bounds at 198–202. The pointer drag clamps against
the drag's saved bounds at 297.

The host supplies the node presence flags, the measured one-line minimum,
the main rectangle height and bottom, the textarea offset height, the area
rectangle top and bottom, the parsed CSS margin (NaN on parse failure), and
the view rectangle top and client height. Measurements and requests are
finite, except for a failed margin parse. CSS heights obtained from
`offsetHeight` and `clientHeight` are integers. Style writes, event handling and
storage stay with the host.

`layout_bounds` returns `Option<Bounds>` in both kernels. Signed slack is kept
even when the input area extends below the main bottom. Only a view strictly
above the input area contributes its height minus the reserved 200 pixels.
`clamp_to` clips the request to the bounds and rounds. Rust's round agrees with
JavaScript at the nonnegative clamped heights produced here.

`judge_bounds` is a host entry for the test harness. It calls the optional
bounds kernel and serializes the presence and fields only after the call.
The drag fixtures also exercise `clamp_to` directly against preset bounds.

## Run

Run from the Pruv checkout using the release `pruvc` from that checkout, Rust,
Node with `stripTypeScriptTypes`, and the normal LLVM bench toolchain.

```sh
python3 bench/l3/composerbounds/run.py
python3 bench/l3/composerbounds/run.py --only cases --lair-copy /path/to/pinned/lair/tree
python3 bench/l3/composerbounds/run.py --only perf --rounds 5
```

The cases use deterministic DOM doubles with the original oracle functions.
The runner hashes the complete pinned blob before selecting the oracle
lines through either Git or `--lair-copy`. It compares every returned field
by IEEE 754 bits, checks the hand and Pruv source shapes, then verifies that
the five named Pruv mutants diverge from the oracle. The performance cases
alternate hand and Pruv in both orders. Each records elapsed time per call,
heap allocation count and peak heap during the kernel, and the process high
water mark for RSS.
