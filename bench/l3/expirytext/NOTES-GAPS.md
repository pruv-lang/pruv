# Step 0 redesign

- Model expiry choices, resolution outcomes, and display buckets as enums.
- Keep timestamps in epoch milliseconds, counts and positions in `usize`, and
  custom text bytes in `u8`. The Rust parser returns `Option<Fields>`.
- Keep `Option<i64>` for when the user picked a relative expiry and
  `Option<&str>` for the optional expiry text in hand Rust.
- Normalize the backend's strict expired flag and nullish expiry strings at the
  host boundary. Supply local midnight and Date round-trip facts to the core.
- Evaluate pinned Lair code in a UTC fixture and carry the host facts to both
  implementations through the harness.

## Behavior classification

- Intent. The backend's strict `expired === true` controls the ended bucket.
  A present expiry string, including an empty string, satisfies the presence
  test. Date validity is checked before the host asks for a bucket.
- Intent. Remaining minutes round up and clamp to one. One hour and three hours
  are bucket thresholds. After the hourly bucket, the next refresh is the
  earlier of the next local midnight and the transition to 179 minutes left.
- Intent. A time at or before registration gets the 30-second resync delay.
  Wake checks include equality. Resolution requires strictly future instants.
- Intent. Custom syntax accepts ASCII digits in fixed-width fields. Calendar
  validity and DST gaps are detected by the host round trip. Cases exercise
  valid and invalid leap dates in UTC.
- Preserved quirks. An active item can still show one minute at or past its
  timestamp until the backend updates its expired flag. The JS multi-argument
  Date constructor remaps years 0–99, so the round trip rejects those years.
  The week choice adds seven fixed 24-hour periods, even across DST.
- No bug fixes or intentional behavior differences. UTC exercises Date
  normalization and midnight boundaries. Non-UTC DST integration is outside
  this fixture.

## Compiler gaps

| ID | Backend | Exact compiler diagnostic | Coverage |
|---|---|---|---|
| G1 (GAPFIX-7, LMAPQL-G1/G2/G7 family) | rs/rust, rs/llvm | `type/small_int_unsupported: non-i64 integer enum payloads other than u64 require P11` for `Minutes(n: usize)`. The `u64` probe on rs/llvm also gave `codegen/small_int_unsupported: unsupported host integer or buffer position (including take/inout [u16] and buffer fields); narrow payloads await P11`. | Closed by GAPFIX-11 (R-6e-33a). `LeftBucket` now carries `Minutes(n: usize)` / `Hours(n: usize)` on both backends; the separate count entry is gone (REPORT-1). |
| G2 (LMAPQL-G1/G2/G7 family) | rs/rust, rs/llvm | `type/type_argument: str is not a valid type argument: only i64, bool, Option, Result, structs, enums and type parameters are` for `Option<str>`. | 25 hand-only optional-string cases per backend. Another 25 cases per backend cover the Pruv decision using the host's presence boolean. |
| G3 (GAPFIX-7, LMAPQL-G1/G2/G7 family) | rs/llvm | `codegen/small_int_unsupported: unsupported host integer or buffer position (including take/inout [u16] and buffer fields); narrow payloads await P11` for `Option<Fields>`, reproduced with all-`usize` fields and with a custom enum carrying `Fields`. | 140 LLVM hand-only cases. The temporary LLVM root keeps the implementation private to avoid emitting its unsupported host entry. The Rust backend checks the original public entry on all 140. |

`Option<i64>` for the picked timestamp and the `i64` payload of `Resolved::At`
compiled and passed on both backends. The compiler reserves `None`
(`parse/syntax: expected identifier, found 'None'`), so the corresponding
choice and verdict variants are named `Clear`.

## Results

Apple Silicon macOS, local rs compiler built with
`cargo build --release --offline --manifest-path pruvc-rs/Cargo.toml --bin pruvc`
using a benchmark-local Cargo target. Node v26.4.0, rustc 1.99.1.

| Backend | Hand cases | Pruv cases | Hand-only | Unexplained differences | Known differences |
|---|---:|---:|---:|---:|---:|
| rs/rust | 1275 | 1250 | 25 | 0 | 0 |
| rs/llvm | 1275 | 1110 | 165 | 0 | 0 |

The Rust mutant run killed all 17 variants, 5 by postcondition rejection and
12 by oracle mismatch. The PC Linux run is pending. The installed stable Rust
toolchain lacked rustfmt, so automated formatting verification was unavailable.
Build and run scratch directories were confined to this benchmark and removed.
No copies were written under `/tmp`.

## Perf smoke

Seven rounds on the same Mac. Time is the median per round. Memory is the
median Rust allocator alloc/realloc count in the measured loop. Zero allocations
in both lanes are shown as 1.000000x by convention. LLVM used ThinLTO.
Ratios are Pruv/hand.

| Backend | Cell | Hand ns | Pruv ns | Time ratio | Alloc ratio |
|---|---|---:|---:|---:|---:|
| rs/rust | left_bucket M | 1168333 | 1080167 | 0.924537x | 1.000000x |
| rs/rust | next_text_change M | 658625 | 1172625 | 1.780414x | 1.000000x |
| rs/rust | is_due tiny | 1799167 | 1805875 | 1.003728x | 1.000000x |
| rs/rust | resolve_expiry M | 842041 | 1336708 | 1.587462x | 1.000000x |
| rs/llvm | left_bucket M | 1153375 | 1091041 | 0.945955x | 1.000000x |
| rs/llvm | next_text_change M | 661250 | 1193583 | 1.805040x | 1.000000x |
| rs/llvm | is_due tiny | 1811541 | 1803542 | 0.995584x | 1.000000x |
| rs/llvm | resolve_expiry M | 830416 | 1713000 | 2.062822x | 1.000000x |

M cells perform one million calls per round. The tiny `is_due` entry is
repeated two million times per round. The table includes all ratios above 1x.
LMAPJE-P1 and LMAPJP-P1 provide comparison points for tiny entry timings and
cross-object entry calls. These smoke timings include the host call shape and
are not an attribution of the measured gap to one cause.

## PC Linux recheck (2026-12-07, via linuxrun.sh, `--lair-copy`)

Cases: rs/rust 1275 hand / 1250 Pruv / 25 hand-only, rs/llvm 1275 / 1110 / 165, 0 unexplained differences. Mutants all killed. Smoke (Pruv/hand time, allocs 0/0 everywhere): rs/rust left_bucket 0.85x, next_text_change 1.11x, is_due 0.50x, resolve_expiry 1.62x; rs/llvm left_bucket 2.19x, next_text_change 1.02x, is_due 4.13x (tiny, LMAPJE-P1), resolve_expiry 0.58x. Cells over 1.0x are GAPS rows LMAPRC-P1.
