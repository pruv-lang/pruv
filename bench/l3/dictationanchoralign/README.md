# LMAP-ALD · Dictation anchor alignment

The host reads field geometry and viewport size, derives a zero scrollbar for single-line inputs, and tests the microphone's existing multiline class before reading its resizable class. It measures the microphone rectangle after computing the expected edge. Anchor identity, class mutations, scheduling, miss counts and fallback positioning stay with the host. The port keeps the pinned source's inclusive horizontal tolerance and source-order arithmetic.

| Entry | Hand Rust and Pruv shape |
|---|---|
| `expected_right` | Two by-value f64 inputs and a bool, f64 output, one conditional deduction and three left-associative subtractions. No traversal, aggregate copies or allocation. The contract proves exact non-NaN binary64, including signed zero, and classifies NaNs as required by SPEC R-6z1-12. |
| `aligned` | Two by-value f64 inputs and a bool result, subtract then absolute value then inclusive comparison. No control-flow branches, traversal, aggregate copies or allocation. |

Run `python3 bench/l3/dictationanchoralign/run.py` with the release compiler at `pruvc-rs/target/release/pruvc` or set `PRUVC_RS`. Set `LAIR_REPO` for Git mode or use `--lair-copy /path/to/pinned/tree`. Both modes verify the full `src/renderer/dictation-anywhere.ts` blob at Lair `a72d4253d93aaa32c1b320870041bf4ed9f6e91c` against SHA-256 `8baeac8fefab3dd94bcc1a3435ca151e9cf43d691a3a4d5b08fe0e45a44ff019`. Add `--bench 5` for alternating scalar smoke after the structural check. Seed defaults to 30802. The scripted DOM runs pinned `watch`, `unwatch`, `schedule` and `apply`. Scripted room and recording collaborators only provide inputs to those functions.
