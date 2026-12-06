# Step 0: redesign

- UTF-16 positions and regex captures become an ASCII grammar over borrowed UTF-8 bytes, with u8 values and usize positions.
- JS trim and regex whitespace become ASCII space skips, including vertical tab and form feed.
- Number captures become a decimal byte state machine with an integer mantissa and an exact power of ten.
- Undefined alpha defaults to 1. An optional image range becomes Option<GrayRange> and defaults to [0, 255].
- Object spreads become small value records. Target scope is host metadata.
- Math.min with map/spread becomes a single pass over owned surfaces, preserving empty-list infinity and NaN propagation.
- Hex lookup, named colors, canvas normalization and DOM state remain on the host. The selected logic has no i18n or exception handling.

Intent: parse normalized text, bracket image colors, find a conservative contrast lower bound, and round it.
Accidents retained: matched malformed decimals produce NaN, and rgb and rgba both allow an optional alpha.
No source bug is intentionally changed. The judge independently specifies ASCII-only whitespace (LMAPCF-G1 family) and NaN for tokens exceeding 15 significant digits or 22 fractional places.

Pruv base: 937c303d0eaf18e9a2dc6e20ad220db64ef8d978.

## Known differences and numerical comparison

The source uses Unicode whitespace in `trim()` and the regexes. The spec cases apply the source regex grammar with an explicit ASCII whitespace class and ASCII trim. Over-budget captures are checked independently by counting significant and fractional digits. The rest of each color is still compared. The parser contract covers up to 1 MiB of UTF-8.
The oracle compares binary64 bit patterns, including signed zero, and accepts any NaN payload for a NaN result. Hand contrast alone allows up to 8 ULP for platform `powf` versus V8 exponentiation. The default run used that allowance zero times. Hand `worst_of` keeps the source behavior for empty and NaN-containing lists. Rounding uses the half-toward-positive-infinity rule and preserves negative zero (R-6z1-14).

## Gaps

| ID | Diagnostic and affected coverage |
|---|---|
| LMAPRA-G1 | No `f64_pow`. `type/unknown_fn` reports “unknown function f64_pow”. `luminance`, `worst_ratio`, and `worst_of` are unported on both backends. The hand implementation covers 1,030 direct ratio and 1,027 worst-of cases, all exercising luminance except the empty-list case. No Pruv `Vec<Surface>` entry was needed or probed. |
| LMAPRA-G2 | LG-26. rs/llvm rejects an `Option<Rgba>` host result with `codegen/unsupported_type`, “f64 (P18a) needs the Rust backend”. The 1,046 sRGB and 1,043 canvas cases are off-gate for rs/llvm and run on rs/rust. |
| LMAPRA-G3 | LG-26 / LMAPQL-G1 family. rs/llvm rejects the optional range field at the host entry with `codegen/unsupported_type`, “f64 (P18a) needs the Rust backend”. rs/rust accepts it. A scalar-field LLVM adapter transmits range presence and values, reconstructs the option, and calls the shared image functions. Nested scalar `Surface` is accepted. |

Minimal probes for G1, G2 and G3, respectively.

```pruv
pub fn power(x: f64) -> f64 { return f64_pow(x, 2.4); }
```

```pruv
pub struct Rgba { r: f64, g: f64, b: f64, a: f64 }
pub fn parse(text: str) -> Option<Rgba> { return None::<Rgba>; }
```

```pruv
pub struct GrayRange { min: f64, max: f64 }
pub struct ImageLayer { opacity: f64, range: Option<GrayRange>, partial: bool }
pub fn image(layer: ImageLayer) -> f64 { return layer.opacity; }
```

## Verification

- The verified builds use the specified prebuilt rs compiler on macOS with Node 26.4.0.
- `--only cases` used both the pinned checkout and `--lair-copy .lair`. `--stage-lair .lair` and `--only mutants --lair-copy .lair` exercised the staged source path.
- 8,284 hand cases per build, 6,227 rs/rust port comparisons, 4,138 rs/llvm port comparisons, six ASCII/decimal spec cases, zero unexplained differences. The parse contracts pin shortest zero/one channel forms, the image contracts pin opaque alpha and a fully applied default range boundary, and the rounding contract pins the numeric result. Signed-zero output is compared by the judge.

- Mutants: 9/9 killed in rs/rust. Eight failed verification and the wrong canvas separator was caught by Node cases. Both commands exited 0.

## Linux perf smoke

- `parse_css_color_text` M, 10,000 colors on rs/rust. rs/llvm is off-gate (LMAPRA-G2).
- `over_image` M, 10,000 images on both backends.
- `round2` tiny, on both backends (LMAPJE-P1 / LMAPJP-P1).
- `worst_ratio` L, 100,000 surfaces, is excluded from the smoke because Pruv power is missing (LMAPRA-G1).
- Perf was not run. The runner reports time and heap medians, maximum RSS, and ratios. The Rust allocator counter may miss LLVM-side allocations (LMAPJD-M1).

RUST_SHAPE_RESET §8 line: RA themeratio keeps the borrowed byte walks, optional RGBA, nested surfaces and optional range in the core. LLVM image adaptation is confined to the entry boundary. Power-dependent contrast stays hand-only.
