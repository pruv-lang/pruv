# Step 0 redesign

- Keep array/object validation and extraction on the host. Pass a count, extra-key and string-type facts, the borrowed target, a text-kind enum, and the host-computed UTF-16 length as `usize`.
- Replace the failure object with a verdict enum and a typed maximum for the invalid message. The host supplies i18n, formatting and the 120 UTF-16-unit target-name excerpt in the unknown-target message.
- Match the target against constant strings with a wildcard fallback. Keep record validation in its original order.
- Use a four-field binary64 rectangle and an `Option<Rect>` for the clip. Read DOM geometry on the host and keep the rectangle predicates in the core.
- Keep parsing, DOM walks, timers and run state on the host. The test harness owns packet decoding and dispatch.

## Behavior classification

- Intent. Counts 1 through 6 are valid. Extra keys and non-string targets produce Bad before membership is tested. Unknown targets are reported before text is checked. Membership is exact and includes only own table keys. Text may be absent or a string of at most 160 UTF-16 units. The clip includes its four edges. The standalone `in_window` preserves the strict overlap inequalities on line 97.
- Accident preserved. A supplied empty string passes validation and truthiness omits it from the resulting step.
- Known difference (comment/code discrepancy). The pinned `inView` uses strict window overlap and returns true immediately for an overlapping unclipped rectangle. Its preceding comment describes a center test. The requested specification checks the center against the closed window and, when present, the closed clip. The judge executes both predicates for every view case. They differ in 28 of 250 cases. The difference includes overlaps whose centers lie outside, and degenerate rectangles centered on an inclusive edge. `in_window` remains a separate predicate.
- Host representation. The host supplies the JavaScript text length in UTF-16 units and Rust compares a `usize`. The fixtures include supplementary characters and an unpaired surrogate in text. The synthetic DOMRect-like object computes right as `left + width` and bottom as `top + height` with the same operation order as the port. Signed extents exercise this arithmetic directly. Browser DOMRects from `getBoundingClientRect()` supply nonnegative extents, so native DOMRect normalization of arbitrary negative sizes is outside the fixture contract. NaN and infinity are excluded.

## Compiler gaps

| ID | Backend | Reproduction and exact diagnostic | Hand-only cases |
|---|---|---|---:|
| LG-26 | rs/llvm | Compile the full root with `--backend llvm --emit ll`. `codegen/unsupported_type` at root.pruv:64:5, `f64 (P18a) needs the Rust backend`. Fix field `use the Rust backend`. The scalar-only retry uses the same root source up to the geometry section. | 412 (162 window + 250 view) |
| String literal pattern | rs/rust, rs/llvm | Replace the first guarded wildcard with `"settings" => { return true; }`. `parse/syntax`, `match arm must be Some(x), None, Ok(x), Err(x) or Enum::Variant(...)`. Guarded wildcard arms with constant `string_eq` checks and a final unguarded wildcard compile on both backends. | 0 |

The Rust backend accepts the actual `Option<Rect>` entry. That shape belongs to the GAPFIX-7 / LMAPQL-G1/G2/G7 family discussed in agentdl. The entry compiled with its original shape. Pruv's `str` spelling emits Rust `&str`. Both backends accept the fieldless text and verdict enums.

## Results

Worktree base `937c303d`, Lair pin `5f14b25b`. Ran the Mac arm64 compiler directly with the agentdl build pattern. LLVM scalar linkage used ThinLTO with LLVM 23. PC Linux remains unchecked.

| Backend | Hand | Pruv | Hand-only | Unexplained |
|---|---:|---:|---:|---:|
| rs/rust | 1,314 | 1,314 | 0 | 0 |
| rs/llvm | 1,314 | 902 | 412 | 0 |

The corpus contains 1 invalid-limit check, 9 counts, 892 step verdicts, 162 window checks and 250 view checks. Both hand runs and rs/rust check the 28 known differences against the separate specification. The rs/rust source mutant run killed all 16 mutants. Two failed postcondition verification and 14 produced case mismatches.

Build, fixture and linker scratch stayed inside the benchmark directory. The probe directory and per-command scratch directories were removed. No copies were created in `/tmp`.

## Perf smoke · Mac arm64

Seven rounds of one million calls per cell. Ratios are Pruv/hand for the median-time sample and its counted Rust allocator calls. A displayed 1.000000x for 0/0 signifies equal zero allocation counts.

| Cell | Backend | Time | Allocations |
|---|---|---:|---:|
| step_verdict M | rs/rust | 0.993053x | 1.000000x (0/0) |
| in_view M | rs/rust | 1.012630x | 1.000000x (0/0) |
| steps_count_ok tiny | rs/rust | 1.041426x | 1.000000x (0/0) |
| step_verdict M | rs/llvm | 1.021327x | 1.000000x (0/0) |
| in_view M | rs/llvm | hand 2,003,459 ns, LG-26 blocks ratio | hand 0, LG-26 blocks ratio |
| steps_count_ok tiny | rs/llvm | 0.992941x | 1.000000x (0/0) |

The cells above 1.0x were rs/rust `in_view` (1.012630x), rs/rust `steps_count_ok` (1.041426x), and rs/llvm `step_verdict` (1.021327x). See LMAPJE-P1 and LMAPJP-P1 for tiny entries and cross-object entry-call overhead. The smoke measures the full entry call with runtime inputs and checksum accumulation.

## PC Linux recheck (2026-12-07, via linuxrun.sh, `--lair-copy`)

Cases: rs/rust 1314 / 1314, rs/llvm 1314 hand / 902 Pruv / 412 hand-only (f64, LG-26), 0 unexplained differences, 28 known inView differences. Mutants 16/16 killed. Smoke (time, allocs 0/0): rs/rust step_verdict 0.98x, in_view 0.999x, steps_count_ok 1.12x; rs/llvm step_verdict 0.95x, in_view not measured (LG-26), steps_count_ok 1.02x. Cells over 1.0x are GAPS rows LMAPRD-P1.
