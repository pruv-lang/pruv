# LMAP-PV — code-field judgements

Source pin: Lair `330f069f`. The Node judge checks both blocks in
`lair-lines.ts` against the supplied Lair copy before executing the stripped
TypeScript in `node:vm`.

| Piece | Source |
| --- | --- |
| Signature limit | `src/desktop/browser/autofill.ts:220` |
| Metadata validation and signature probes | `autofill.ts:445–495` |
| Candidate selection | `autofill.ts:505–517` |
| Profile kinds | `autofill.ts:532–533` |
| Fields limit | `src/shared/browser-origins.ts:50` |

The original `browser-origins.ts` was unavailable in the copy. The bundled
file contains the one-line declaration supplied in the brief. With a full Lair
copy, the judge checks the declaration at line 50.

## Step 0

| TypeScript construct | Port boundary |
| --- | --- |
| `JSON.parse` and `unknown` probes (`typeof`, `Array.isArray`, `Number.isInteger`) | Host supplies typed values and has/is flags. |
| `try/catch` | Failed parses become false flags. |
| Early `return null` | Judgements use integer codes. |
| `field.sig.length` | Count UTF-16 units in one UTF-8 byte pass, stopping at 100001. |
| `filter(...length === digits)` and `fits.length === 1 ? fits[0] : null` | Count matches and save the first index in a single loop without allocating an array. |
| `Set` or string-array profile kind results | Encode the `needKinds` array as a mask. |
| `{count, single, groups}` | The host owns the returned metadata. |

hand Rust walks bytes as u8 / usize, never widened to i64 (LMAPHE-S1).
Pruv uses the same byte and index widths. The harness contains the host mirror,
not part of the port. It starts the running count at zero, reads the single
field before groups, and emits `null` or `count;single_e|-;group sizes`
with comma-separated group sizes. The case encoder supplies probes from the
same JSON texts that the Node judge passes to Lair.

## Entries and codes

All entries are public and return `i64`. Rust receives `str` as `&str` and
`[i64]` as `&[i64]`.

| Signature | Result |
| --- | --- |
| `signature_limit()` | 100000 |
| `fill_fields_limit()` | 30 |
| `sig_units(sig: str)` | UTF-16 length, capped at 100001 |
| `code_field_ok(is_object: bool, e_is_int: bool, e: i64, expect: i64, sig_is_string: bool, units: i64)` | 1 if the field has the expected index and a signature within the limit, 0 otherwise |
| `groups_len_ok(is_object: bool, is_array: bool, len: i64)` | 1 if the metadata is an object with a groups array of at most 30 entries, 0 otherwise |
| `group_shape_ok(is_array: bool, len: i64)` | 1 for an array of length 2–8, 0 otherwise |
| `meta_final_ok(count: i64, has_single: bool, group_count: i64)` | 1 if there are at most 30 fields and a single field or at least one group, 0 otherwise |
| `max_length_known(is_array: bool, is_number: bool, is_integer: bool)` | 1 if signature slot 5 supplies an integer number, 0 otherwise |
| `option_count(is_array: bool, options_is_array: bool, len: i64)` | Length of the options array in signature slot 6, or 0 |
| `pick_code_fields(has_single: bool, max_known: bool, single_max: i64, digits: i64, group_lens: [i64])` | 0 for no selection, 1 for the single field, 2 + zero-based group index for a unique matching group |
| `need_kinds_mask(conv: i64, kind: i64)` | 3072 for conversions 1 and 2, otherwise `1 << kind` |

| Conversion | Code |
| --- | --- |
| plain | 0 |
| street-lines | 1 |
| street-join | 2 |
| country-name | 3 |
| select | 4 |

| Kind | Bit |
| --- | --- |
| name | 0 |
| given-name | 1 |
| family-name | 2 |
| organization | 3 |
| email | 4 |
| tel | 5 |
| country | 6 |
| postal-code | 7 |
| address-level1 | 8 |
| address-level2 | 9 |
| address-line1 | 10 |
| address-line2 | 11 |

## Known differences

- KD-PV-1. JavaScript strings can contain lone UTF-16 surrogates. Rust and
  Pruv receive valid UTF-8 strings, so the judged signatures exclude lone
  surrogates.
- Kind codes outside 0–11 are outside the judged domain.

## How to run

From the repository root, with Node 22.13+ and `rustc` available:

```sh
python3 bench/l3/codemeta/run.py --lair-copy bench/l3/codemeta/_lair --hand-only
python3 bench/l3/codemeta/run.py --hand-only --only mutants
python3 bench/l3/codemeta/run.py --pruvc /path/to/pruvc --backend both
```

Select `--only cases`, `--only mutants`, or `--only perf` to run a subset.
LLVM mode also needs Clang and the repository's `pruvc/runtime.c`. Use
`--rounds` to set the number of alternating smoke rounds for
`pick_code_fields M` and `sig_units L`. The harness compares checksums each
round and reports median nanoseconds per call. The ratios are smoke results.

## Off-gate list

- No entry was disabled for a known language gap.
- The hand port matched the Node judge on all 28,244 cases and the judge
  killed all ten hand mutants. Pruv verification, rs/rust and rs/llvm
  comparisons, Pruv mutants, and comparative performance are pending because
  this copy has no `pruvc` executable.
