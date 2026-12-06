# Step 0: redesign list

- JSON discriminated unions become phase and kind enums with scalar fields.
- Undefined or zero extent counts have identical truthiness. Progress is absent when total is zero. OCR presence stays explicit because title notes observe it.
- String dispatch and the two-key Set become enum dispatch and exact string comparisons.
- Optional paired arrays become an optional borrowed slice in hand Rust. The core checks length and index. Null wire entries are represented by empty keys, which match neither blur key.
- Array lengths count entries. No decision uses UTF-16 units. Column names use ASCII bytes and usize positions.
- Array callbacks become indexed walks. Title concatenation becomes ordered facts and note choices. The host renders wire text and translation keys.
- Math.round uses half toward positive infinity for finite confidence in [0, 100].
- The selected functions contain no regex or exception control flow. DOM, promises and transport copies stay on the host.

Intent: preserve progress, blur, extent priority, title ordering and arguments.
Accidents retained: column zero displays A, and a present OCR object suppresses an image blur note even when the OCR line is hidden.
No source bugs were selected for correction. Known differences: localization uses deterministic keys and arguments. Non-finite confidence, negative counts, and non-integer column indices are outside the judged domain.

Pruv base: `937c303d`. Lair source: `5f14b25b`. Pins include the referenced constants at lines 27 and 109.

The oracle uses `t` keys plus named arguments (UTF-8 arguments are hex-encoded) and the `wireLocal` stub `L:${key ?? raw}`. It imports the real `wireTextList` body at `src/renderer/backend-text.ts:144–150`. The fixture models valid nonempty wire keys and null entries.

## Compiler gaps

| Proposed ID | Probe and diagnostic | Scope |
|---|---|---|
| LMAPQZ-G1 | `pub fn probe(keys: Option<ref [String]>) -> bool { return false; }` on rs/rust: `type/borrow_signature`, “borrowed type or from-list is not allowed here” (GAPFIX-6). | Hand keeps `Option<&[String]>`. The harness passes presence and a borrowed view of the owned vector to the generated binding. Pairing and index decisions remain in Pruv. |
| LMAPQZ-G2 | `pub enum NoteLine { Original, ShortBlur, Skip }` with `pub fn probe() -> Vec<NoteLine> ! alloc { return vec_new::<NoteLine>(); }`: `type/entry_signature`, “host entry crate::probe cannot have the type Vec<crate::NoteLine> in the result” (rs/llvm; the full entry was also rejected on rs/rust; GAPFIX-7). | Batched note results are unported in the 2,963 document cases. Each per-note enum decision is ported and included in the full title comparison on both backends. |
| LMAPQZ-G3 | Adding `ensures f64(result) - 0.5 <= confidence && confidence < f64(result) + 0.5` to `confidence_round` gave `verify/verify_unknown` on rs/rust. The diagnostic reports “a contract over f64 arithmetic of two variables was not proved by the P18b facts or the exact query (RUST_PARITY 18)”. | Both backends run the rounding code. The proof checks range, endpoints and selected ties. The Node oracle checks rounding in rendered titles. |

## Verification

- macOS, prebuilt Pruv compiler, Node 26.4.0, Rust 1.99.1. `--only cases` compared 6,017 cases per implementation on rs/rust and rs/llvm (2,963 document, 3,030 column, 16 failure, 8 kind label), with zero unexplained differences.
- `--stage-lair .lair` and `--only mutants --lair-copy .lair` exercised the staged source flow. The two baseline backends passed all 6,017 comparisons again. All 10 rs/rust mutants were killed by proof.
- Linux perf was not run. Smoke cells are column L (100,000 indexes), state text M and chip M (100,000 calls each), failure reason tiny and reusable kind label tiny (2,000,000 calls each, LMAPJE-P1 / LMAPJP-P1). The harness measures time, Rust allocation count and peak heap, and Linux maximum RSS. Separate LLVM allocations may evade the Rust allocator meter (LMAPJD-M1).

RUST_SHAPE_RESET §8: QZ docstate shares enums, scalar facts and the u8/usize column walk. G1 and G2 adapt the host signatures, with every selected decision compared on both backends.
