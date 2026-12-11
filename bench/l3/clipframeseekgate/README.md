# LMAP-ALC · Clip frame seek gate

The two constant-time, allocation-free decisions are the millisecond conversion and the strict proximity test. The host computes the target once, reads the video's position, and checks readiness only for a near position. When seeking, the host attaches listeners before assigning that same target and waits for completion before drawing. Metadata, event promises, video and canvas access, JPEG encoding, and URL cleanup remain host operations. The port keeps the pinned source behavior.

| Entry | Hand Rust and Pruv shape |
|---|---|
| `target_seconds` | One by-value f64 input and result, one division, no branches, traversal, aggregate copies or allocation. The contract proves exact non-NaN binary64, including signed zero. SPEC R-6z1-12 models NaNs by classification. |
| `is_near` | Two by-value f64 inputs and a bool result, subtract then absolute value then strict comparison, no control-flow branches, traversal, aggregate copies or allocation. |

Run `python3 bench/l3/clipframeseekgate/run.py` with the release compiler at `pruvc-rs/target/release/pruvc` or set `PRUVC_RS`. Set `LAIR_REPO` for Git mode or use `--lair-copy /path/to/pinned/tree`. Both modes verify the full `src/desktop/clip-frames.ts` blob at Lair `a72d4253d93aaa32c1b320870041bf4ed9f6e91c` against SHA-256 `96dcd83c1ad2af59c8ae8dc54ca45785de4ea46625dcb9503366ae2bdeec5f6d`. Add `--bench 5` for alternating scalar smoke after the structural check. Seed defaults to 30801. Host event traces and complete outputs are checked before the scalar differential.
