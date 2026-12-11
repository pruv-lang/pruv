# LMAP-AHV — bookmark popover placement

Lair `1f721b8cbb1aa173a92073f4153a8ff3426b502e` pins `src/renderer/browser-bookmark-edit.ts`.
Its full SHA-256 is `2f91c36242646dd3fcbcea3fe36bcc5018edc0492e8bbd50e5ea42de181358bb`.
The judge checks every byte before evaluating the nested `place` function at
lines 83–101. Lair calls it from close at line 109 and open at line 129. The
judge removes the parameter and return annotations and the `as const` assertion
before compiling just that function with the synthetic element and anchor.

## Boundary and structure

The host observes anchor presence, gets the rect snapshot and optional view,
writes styles, measures the panel after the width write, and serializes pixels.
The core decides reset versus measure, chooses the available dimensions,
calculates the requested width, branches between below and above, and clamps and
rounds the measured placement. The host owns the ordered style actions for
each mode. `prepare` returns the effective viewport for reuse after measurement.

| Function | Comparison with hand Rust |
| --- | --- |
| `begin` | Presence bit to a two-variant result. Both have a single branch and can decide reset before any geometry exists. |
| `prepare` | `Rect` and `Option<Viewport>` to `Layout`. Both match the option once, copy scalar fields into the fallback when absent, and cap and round one requested width. |
| `coordinates` | `Rect`, effective `Viewport`, and `PanelSize` to `Coordinates`. Both convert two observed integers to binary64, test the inclusive fit, and return two clamped rounded coordinates. |
| `round_js` | Hand Rust implements floor, fractional comparison, and the input sign for a zero result. Pruv calls `f64_round`, which R-6z1-14 lowers to the same operations. LMAPAHP-G2 compared that lowering with native Rust `f64::round`, which sends negative ties away from zero. AHV follows JS for negative width ties. |

The value records contain only scalars and one nested value record. The core
takes O(1) time and space and has no heap allocations, scans, retained borrows,
or bulk copies. The release verifier proved the exact mode for both anchor
states, the fallback and requested-width cap, and `top >= 8` and `left >= 8`.
`round_js` proves preservation of the two integer thresholds. Two erased
assertions establish the lower bounds of the clamped inputs independently of
the rounded outputs. The oracle judges the full arithmetic and the DOM order.
The finite input domain uses CSS-pixel rects and viewport dimensions and
nonnegative measured DOM `long` sizes.

## LLVM entry gap

The exact checked-in `prepare(rect: Rect, view: Option<Viewport>) -> Layout`
exports as-is on rs/rust. The LLVM emitter reports `codegen/unsupported_type`
at `root.pruv:50:5` with `f64 (P18a) needs the Rust backend`. The payload in
`Option<Viewport>` owns no storage and has two `f64` fields. R-6z1-7d admits
direct nested numeric records. R-6p-21 admits its native read option form for
owning record payloads and leaves `f64` payloads outside that host ABI.

The exact declaration and body remain in `root.pruv`. After reproducing the
diagnostic, `run.py` makes `prepare` private in a temporary copy and appends
`harness_entry.pruv`. The test-only entry reconstructs the original `Option`
from a presence bit and a typed `Viewport`, then calls the unchanged `prepare`
body. It allows verification and comparison of all LLVM computations.
The Rust binding retains `begin(bool) -> PlacementMode` and
`coordinates(Rect, Viewport, PanelSize) -> Coordinates`. The generated raw
LLVM `begin` takes the flag as `i64` and writes its enum through `%out`.
`coordinates` takes pointers to all three records and writes its result through
`%out`. Those are boundary layouts. The scalar arithmetic and core allocation
sites are the same. The missing exact LLVM entry blocked the structural gate
for measurement, so timing, allocation counts, peak heap and RSS were left
unmeasured.

## Judge

From the Pruv repository root, use a release `pruvc` for the generated lanes.
`PRUVC_RS` can override `pruvc-rs/target/release/pruvc`. The judge chooses the
shared LLVM link helper and cleans its printed `/tmp/ahv_*` directory on exit.
Without `--lair-copy`, it reads the pinned Git object from `LAIR_REPO` or
`~/Projects/lair`. The copy flag expects the same repository-relative path
under the specified directory.

```sh
python3 bench/l3/bookmarkplace/run.py --oracle-only
python3 bench/l3/bookmarkplace/run.py --lair-copy /path/to/lair-copy --show-entries
python3 bench/l3/bookmarkplace/run.py --lair-copy /path/to/lair-copy --show-entries --backend llvm --no-mutants
```

The default input set uses xorshift32 seed `47643086`, 21 fixed cases and 20,000
seeded cases. Each result compares the complete ordered geometry reads and style
writes, the final style including any retained prior declaration, and the exact
width rounding bits. The rounded value is observed through a forwarding
`Math.round` hook so `-0` is checked even though CSS receives `0px`. The stub
measures panel offsets either as functions of the last accepted width or as
independent integers. It records requested negative widths even when it models
CSS rejecting the declaration.

The reset fixture starts with five existing style fields, clears them in source
order and performs no geometry reads. A panel of height `68` fits below the
anchor in the `400 × 200` viewport and sets `top:124px` and `left:12px`.
Height `69` sets `top:27px`. Other fixed
witnesses cover missing views with fractional fallback dimensions, narrow and
zero viewports, negative half ties and signed zero, horizontal overflow, large
measured sizes, and rounding immediately to either side of a half tie.

| Mutant | Fixed witness |
| --- | --- |
| Read offsets before writing width | `dynamic-offsets`, first offset read moves before `set:width=137px` |
| Require strict inequality for below fit | `inclusive-fit`, top changes from `124px` to `28px` |
| Omit the lower clamp on left | `oversized`, left changes from `8px` to `-208px` |
| Use the requested width for left | `measured-not-requested`, left changes from `272px` to `72px` |

The mutant runner builds each changed hand Rust or synthetic host in isolation
and checks that the named trace differs from the pinned oracle.

The Git and copy oracle runs each produced 20,021 results. The release copy
run used the home PC's x86-64 Linux lane with Rust 1.99.1, Node 26.4.0, and
`pruvc` SHA-256 `59a55260f32769894297ede6a56d8e78996efef97f0e24550635c538acfc11a1`.
All four named mutants were killed in this run.

| Release lane | Compared | Differences | Exclusions |
| --- | ---: | ---: | ---: |
| Hand Rust | 20,021 | 0 | 0 |
| Verified rs/rust exact entry | 20,021 | 0 | 0 |
| Verified rs/llvm via test-only ABI entry | 20,021 | 0 | 0 |
