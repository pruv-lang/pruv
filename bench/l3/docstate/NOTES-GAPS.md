# Step 0: redesign list

- JSON discriminated unions become phase and kind enums with scalar fields.
- Undefined or zero extent counts have identical truthiness. Progress is absent when total is zero. OCR presence stays explicit because title notes observe it.
- String dispatch and the two-key Set become enum dispatch and exact string comparisons.
- Optional paired arrays become `Option<&[String]>` in hand Rust and `Option<Vec<String>>` in Pruv (a read parameter, so the binding borrows it). The core checks length and index. Null wire entries are represented by empty keys, which match neither blur key.
- The optional `reasonI18n.key` becomes `reason_key: Option<String>`; an absent object and an absent key are both `None`.
- Array lengths count entries. No decision uses UTF-16 units. Column names use ASCII bytes and usize positions.
- Array callbacks become indexed walks. Title concatenation becomes ordered facts and note choices. The host renders wire text and translation keys.
- Math.round uses half toward positive infinity for finite confidence in [0, 100].
- The selected functions contain no regex or exception control flow. DOM, promises and transport copies stay on the host.

Intent: preserve progress, blur, extent priority, title ordering and arguments.
Accidents retained: column zero displays A, and a present OCR object suppresses an image blur note even when the OCR line is hidden.
No source bugs were selected for correction. Known differences: localization uses deterministic keys and arguments. Non-finite confidence, negative counts, and non-integer column indices are outside the judged domain.

Pruv base: `47197f73`. Lair source: `fc7754176`. Pins include the referenced constants at lines 27 and 109.

The oracle uses `t` keys plus named arguments (UTF-8 arguments are hex-encoded) and the `wireLocal` stub `L:${key ?? raw}`. It imports the real `wireTextList` body at `src/renderer/backend-text.ts:144–150`. The fixture models valid nonempty wire keys and null entries.

## Compiler gaps

| Proposed ID | Probe and diagnostic | Scope |
|---|---|---|
| LMAPQZ-G1 | `Option<ref [String]>` parameter was `type/borrow_signature`. | Closed for this port (repro `work/lmapplan214/repro/r1_docstate.pruv`, both backends): `keys: Option<Vec<String>>` replaces the split presence flag and vector. The `Option<ref [String]>` spelling itself is not used. |
| LMAPQZ-G2 | `Vec<NoteLine>` entry result was `type/entry_signature`. | Closed (same repro r1): `title_notes` returns the batch and every document case compares it on both backends. |
| LMAPQZ-G3 | Adding `ensures f64(result) - 0.5 <= confidence && confidence < f64(result) + 0.5` to `confidence_round` gave `verify/verify_unknown` on rs/rust. The diagnostic reports “a contract over f64 arithmetic of two variables was not proved by the P18b facts or the exact query (RUST_PARITY 18)”. | Both backends run the rounding code. The proof checks range, endpoints and selected ties. The Node oracle checks rounding in rendered titles. |

## Verification

- Linux (WSL), 2026-12-11. `--only structure`: 0 differences in 13 types and 13 functions.
- `--only cases`: 6,185 cases per implementation on rs/rust and rs/llvm (3,131 document, 3,030 column, 16 failure, 8 kind label; 168 of the document cases are fixed reason-key, note-list and rounding cases), zero unexplained differences.
- `--only mutants`: all 12 rs/rust mutants killed by proof.
- `--only perf --rounds 9` (smoke): rs/rust time at most 1.196x with allocations, peak heap and max RSS equal. rs/llvm is slower where the binding converts `Option<Vec<String>>` per call: state text 3.27x, chip 3.16x, title notes 2.79x (3x allocations, 33x peak heap). Rows LMAPADX-P1..P8.

RUST_SHAPE_RESET §8: docstate shares enums, scalar facts, optional keys, the batched note result and the u8/usize column walk.
