# Approval questions, answers and elicitation shapes

Shadow of Lair `078253dbb`, `src/backend/approval-shapes.ts` and its
`plain` and `ELICITATION_TEXT` dependencies in `src/logic/elicitation.ts`.
The five operations return booleans or the complete ordered list of fields.
They produce no wire messages. Content validation, URL opening and response
localization are outside this module.

## Reproduce

From the repository root with Python 3.9+, Node with stripTypeScriptTypes
(tested on 26.4), git, tar, rustc, LLVM 22 clang and a release pruvc, run

```sh
python3 bench/l3/approvalshape/run.py --smoke
```

Omit `--smoke` for the judge alone. Override `--lair` (default
`~/Projects/lair`), `--pruvc` (default `pruvc-rs/target/release/pruvc`)
or the CLANG environment variable as needed. The runner archives the two
pinned files into a temporary directory, runs the original functions with
imports and types removed, then builds the hand and both verified Pruv
lanes. The compiler invocation uses `--emit rs --also-llvm`. Inspect the
one-based rows in ignored `work/examples`, `work/inputs` and `work/oracle`
to reproduce individual discrepancies.

## Boundary and shape

The judge decodes synthetic JSON once into a typed document. Each Node has
a key and a Value (null, boolean, f64, string, array or object). A single
vector stores nodes in breadth-first order. Immediate children occupy a
contiguous half-open range, even for nested objects. Root and array elements
use empty keys. Object members follow Object.keys order with unique keys.
Both implementations borrow the same document and check child spans.
Typed questions include the full option list. Optional answer maps use
unique key/value pairs. Presence is preserved through the host boundary.

All lookups, key restrictions, UTF-16 limits, ECMAScript blank checks,
number tests, field defaults and choice labels live in root.pruv. The
stored-form path reads the fieldSchema projection directly, applying
last-key-wins before validating a field. The hand implementation has the
same 23 functions. The public read vectors correspond to borrowed slices
in hand Rust. The generated Rust wrapper accepts borrowed Vecs. No product
function calls trusted Rust. The test transport preserves f64 bits and
UTF-8 strings. Unpaired UTF-16 surrogates are outside this UTF-8 interface.

## Judge

The generator includes full records, older sparse forms and enums, missing
and extra members, invalid nested schemas, field and option limits, empty
strings, Korean, supplementary characters and long values. The schema
comparison includes every returned field, presence of optional values,
numeric bits, option and field order, and the default variant.

| Operation | Exact TS matches | Known differences |
| --- | ---: | ---: |
| plain | 21 | 0 |
| validQuestions | 153 | 0 |
| validAnswers | 96 | 0 |
| sameAnswers | 37 | 1 |
| parseElicitationSchema | 1,483 | 0 |
| validElicitation | 936 | 37 |
| Total | 2,726 | 38 |

The runner checks each exact row by SHA-256 and pins both sides of every
known difference. The full TS oracle digest is
`74ddd68a20a52d5a489de0060b70dbaf958afb6973d2c253ef258f7ada9934cb`.
All four lanes share the 2,726-row digest
`7f96b7dc607664ef329e64c9555afead1fa9ec47a5bdd812796515cf605c609d`.
Hand Rust, generated Rust and LLVM share the full 2,764-row digest
`40e2103cbf4d4d1d1ed839090c0481a578de73543f8554d7e878c8e8f6d0a842`.

Known differences from the TS oracle are intentional.

- 21 malformed stored fields pass after Object.fromEntries coerces an
  absent or non-string name. The port requires a string name.
- 16 malformed forms throw TypeError on null entries or invalid option
  lists. The port rejects them with false.
- One equal answer map with reversed composed and decomposed keys fails
  the stable localeCompare sort in TS. The port compares exact keys and
  values independent of insertion order.

The optional smoke measures five successful events after input decode.
It alternates ten hand/backend pairs, 2,000 calls per sample, with result
destruction inside the timer. It includes generated entry checks and
binding costs. These loaded-machine timings are diagnostic only.
