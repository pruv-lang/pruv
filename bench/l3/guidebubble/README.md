# LMAP-AFH Guide bubble placement

This benchmark pins Lair `fc7754176`, `src/renderer/guide-overlay.ts` lines
28–29, 91–104 and 144–146. It observes the unrounded placement and the two
rounded CSS pixel values written by the caller. The host supplies viewport,
target and bubble measurements and handles absent targets, DOM writes, the
cursor and the ring.

| Function | Hand Rust and Pruv |
| --- | --- |
| `bubble_spot` | Take viewport size, target edges and bubble size by value, then select below, above, right or left using inclusive fit checks. Fall back to below and clamp both axes before returning a spot. |
| `clamp_axis` | Apply the upper bound inside the lower bound so oversized bubbles sit at the margin. |
| `css_pixels` and `js_round` | Round each coordinate as JavaScript `Math.round` does. Pruv uses `f64_round` (SPEC R-6z1-14). |

Run with a release Pruv compiler, Rust, Clang and Node 26:

```sh
python3 bench/l3/guidebubble/run.py
```

Use `LAIR_REPO` to point at a Lair Git checkout, or pass `--lair-copy DIR`
with the original source at its repository-relative path. The runner verifies
the complete file before extracting ranges in either mode. `PRUVC_RS`
overrides the compiler path. `--oracle-only` checks the pinned JS and its
mutants without building the compiled lanes.

The 16 fixed cases test candidate order, fit boundaries, oversized bubbles,
offscreen targets, no-fit fallback and fractional CSS rounding. The 20,000
seeded cases use ordered edges and finite, nonnegative sizes. Coordinates
compare by binary64 bits and the CSS pixel values compare as strings.

Use `--perf` on a quiet machine after checking source structure. It measures
placement plus rounding for the four sides and fallback. It alternates hand
and compiled runs per backend, reporting median time, allocation calls,
added peak live heap and whole-process peak RSS.
