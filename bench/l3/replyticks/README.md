# Reply chart Y-axis ticks (LMAP-AGR)

This ports the ordered geometry of Lair `src/renderer/reply-chart.ts:70–83`
at `8dd71329923844de248a3b5fe9bb167ccb9ba07f`. The full source blob has SHA-256
`c354351ffdbd9c6604e77645f1820b09f3ddbe7f3c0974a0c827e15a599d5de8`. Git mode reads
that commit's blob. Copy mode reads its relative path in the snapshot.
Both modes check the complete bytes before running the pinned JavaScript.

The geometry entry accepts the scalars `lo`, `hi`, `step` and `ticks` and produces
an owned `Vec<Tick>`. The named record has `value: f64` and `y: f64` fields. The
vector contains every index from zero through `ticks` in drawing order. Each
iteration evaluates `lo + i * step` and then
`top + plot_height - ((value - lo) / (hi - lo)) * plot_height` in source order.
The height and margins come from lines 15–16, giving a plot height of 206.
Lair's host discovers the scale, supplies chart labels and creates the SVG.
The host also rounds the label argument with `Number(value.toPrecision(12))`
and applies locale formatting. Geometry uses the raw value.

## Correctness judge

Run on PC Linux with Python 3, Node.js, release `pruvc-rs`, Rust and Clang.

```sh
python3 bench/l3/replyticks/run.py --emit-dir /tmp/agr-git-emit
python3 bench/l3/replyticks/run.py --lair-copy /path/to/lair-snapshot --emit-dir /tmp/agr-copy-emit
```

Git mode uses `LAIR_REPO` or `~/Projects/lair`. Set `PRUVC_RS` to override
`pruvc-rs/target/release/pruvc`. The judge records the known type-check
blocker for each generated lane. Use `--require-generated` for a gate that
fails unless both requested generated lanes produce results. The isolated
judge can also run with `--backend hand`. The LLVM runner uses
`tests/llvm_lto.py:bench_link_args` when compilation succeeds.

The default seed is 20261211. The 12 fixed and 20,000 seeded inputs vary
interval count, sign, binary and decimal fractional steps, large origins and
small magnitudes. Five fixed inputs come from the original `scaleOf` on
positive, negative, mixed, constant and bar series. Those five cases also
exercise the full original chart against a DOM stand-in, including the passed
ARIA label, X-axis shortening, SVG tag order and locale text. The isolated
slice records the input to the actual formatter call and the SVG line's
`y1` and `y2` attributes. A separate observer records the tick value before
formatting. Rust compares the full vector in order, checking the count,
finiteness and both 64-bit field patterns for every record. Hexadecimal
fixtures exist only in the test harness.

| Deliberately incorrect hand build | Required fixed witness |
|---|---|
| `omitted-last` | `one-interval` |
| `inverted-axis` | `ten-intervals` |
| `early-rounding` | `rounding-witness` |

On PC Linux (WSL 6.6.87.2, Node 26.4.0, rustc 1.99.1, release compiler
build `0dce2291b731b188-6197cf06`), Git and copy modes each verified the pinned
blob and all five chart integration witnesses. Each compared 20,012 complete
hand Rust results with zero bitwise differences and killed all three mutants
on their named witnesses. The omitted-last and inverted-axis mutants each
changed all 12 fixed results. Early rounding changed three fixed results.

## Structural comparison and compiler status

The hand implementation computes one capacity, constructs one vector, and
walks a half-open range of `usize` positions. Each iteration pushes one
plain record and the function transfers the vector to its caller. That shape
uses one allocation for a legal scale, has no input buffer or output copy, and
runs in time linear in the count. The Pruv source retains those operations,
takes the same scalar types and declares the same result shape. Its
`ensures` specifies an exact result count for the supported range once the
function can reach proof checking. The reserve uses Pruv's `i64` capacity
operand (R-6e-19). The generated allocation and copy shape of the full entry
cannot be established while type checking stops on the cast.

| Probe | Rust release | LLVM release |
|---|---|---|
| Exact tick entry, `root.pruv` | R-6z1-4 type error | R-6z1-4 type error |
| Direct `usize` cast, `gaps/usize-to-f64.pruv` | R-6z1-4 type error | R-6z1-4 type error |
| Owned all-float record vector, `gaps/f64-record-vec.pruv` | Emits | Emits |
| Flat float record and scalar float vector, `gaps/f64-host-controls.pruv` | Emits | Emits |

R-6z1-4 allows `f64(i)` for `i64`. Both backends reject the direct cast
from `usize` even with the upper bound of 10 and report
`type/type_mismatch: f64 expects i64, found usize`. The hand cast stays
direct. The all-float record vector compiles on both emitters. The LLVM
binding exposes `Vec<Tick>` through the native record layout (GAPFIX-16).
Both generated lanes produced zero geometry results. The timing gate
remains closed.

Run the independent probes with the same release compiler:

```sh
compiler=pruvc-rs/target/release/pruvc
for probe in bench/l3/replyticks/gaps/*.pruv; do
  name=$(basename "$probe" .pruv)
  "$compiler" "$probe" --backend rust -o "/tmp/agr-$name.rs"
  "$compiler" "$probe" --backend llvm --rust-bindings "/tmp/agr-$name-binding.rs" -o "/tmp/agr-$name.ll"
done
```
