# LMAP-CP: extractor version: `PARTS`, `EXTRACTOR_REVISION`, `EXTRACTOR_VERSION`, the `extractVersionOf` text and `VERSION_PATTERN` (Lair @ f5eacd9d)

Lair's `src/documents/versions.ts` (33 lines) except `sha256`: the version texts of the document extractors, the text
that is hashed into a document's extract version, and the check that a saved version looks like a sha256 hex digest.

Hand Rust came first (`hand/extractver.rs`). Pruv follows with the same 11 fns in the same order (`root.pruv`). The
judge is Node running the Lair lines themselves.

## Pieces (Lair commit f5eacd9d, `src/documents/versions.ts`)

| Lair lines | what | Port (hand and root.pruv, same order) |
|---|---|---|
| 6-13 | `export const PARTS = { pdfjs, tesseract, langData, mammoth, readExcelFile, papaparse } as const` | six fns `parts_pdfjs`, `parts_tesseract`, `parts_lang_data`, `parts_mammoth`, `parts_read_excel_file`, `parts_papaparse` `-> String` (`pub const` is not exported, LMAPAL-G2) |
| 16 | `export const EXTRACTOR_REVISION = 2` | `extractor_revision() -> i64` |
| 18-22 | `export const EXTRACTOR_VERSION = [`rev${..}`, ..., `chunk${DOC_LIMITS.chunkChars}`, `scan${DOC_LIMITS.ocrPages}`].join(';')` | `extractor_version(chunk_chars, ocr_pages) -> String`: one builder through a private `push_extractor_version(take out, ..)`; no array, no join |
| 30-31 | `extractVersionOf(sourceVersion, kind, variant = '')` = `sha256(`${sourceVersion}\n${kind}\n${variant}\n${EXTRACTOR_VERSION}`)` | `extract_version_input(source_version, kind, variant, chunk_chars, ocr_pages) -> String`: the hashed text, one builder (the version text is pushed into the same `String`) |
| 33 | `export const VERSION_PATTERN = /^[0-9a-f]{64}$/` | `extract_version_ok(s: str) -> bool`: length 64 and one byte loop (`0-9`, `a-f`) |

The host keeps:
- `sha256` (line 24, `node:crypto`): it hashes the text `extract_version_input` returns;
- the `DOC_LIMITS` values (`types.ts`, not ported): `chunkChars` and `ocrPages` are params, non-negative safe JS integers
  (`0 <= n <= 2^53-1`, required). JS `String(n)` of such a number is its decimal text, the same as the `i64` text;
- the `variant = ''` default: the host passes `''`.

Port notes:
- Signature: the brief named `extract_version_input` with three params; it has five here because the version text in it
  depends on `DOC_LIMITS`, a host param, not a baked constant.
- `VERSION_PATTERN`: JS `$` without the `m` flag matches only at the end of the input, so a trailing `\n` fails, the same
  as the length check. Non-ASCII never matches either way, so UTF-16 vs UTF-8 makes no difference. No KD rows.
- The verifier does not model the digit values of `string_push_int` (it bounds each at 1 to 20 bytes), so the contracts
  state the length bounds, the copied texts, the `\n` separators and the `rev` prefix; the digits are checked by the
  judge and the mutants (`ver_order`, `chunk_ocr` are detected by cases).

## Run

```
python3 bench/l3/extractver/run.py --only cases     # judge (Node 26) vs hand and Pruv, rs/rust and rs/llvm
python3 bench/l3/extractver/run.py --only mutants   # root.pruv mutants on rs/rust
python3 bench/l3/extractver/run.py --only perf      # M and L cells vs hand
```

`cases` needs Node 26 and the Lair checkout (`git show f5eacd9d:src/documents/versions.ts`), or `--lair-copy DIR`
holding that file at that commit (so the PC Linux lane, which has no Lair checkout, cannot run it as is). The compiler is
`PRUVC_RS` or `pruvc-rs/target/release/pruvc`. Outputs go to `work/`, which is ignored. Every run also checks the
structure: the fn names in `root.pruv` and in hand, in order.

The judge (`judge.mjs`) runs 19 lines in 7 ranges (1, 6-13, 16, 18-22, 24, 30-31, 33). Each range is asserted against
the file at f5eacd9d by line number, first line and sha256 prefix. Lines 18-22 and 30-31 sit inside
`export function build(DOC_LIMITS, sha256)` with the leading `export ` of their first line removed, so the limits are
case params and `sha256` is either the identity (the judge reads the hashed text) or line 24 (the Lair digest). run.py
hashes the hand and Pruv texts with `hashlib.sha256` and compares them with the Lair digest too. Line 2 (the `DOC_LIMITS`
import) is not copied.

Case kinds: C (the six `PARTS` texts and `EXTRACTOR_REVISION`), V (chunk, ocr → `EXTRACTOR_VERSION`: 13 × 13 values
from 0 to 2^53-1 with digit-count edges), E (sourceVersion, kind, variant, chunk, ocr → the hashed text and its digest;
the cross of source versions × kinds × variants, absent variant included, plus random ones), K (text → `VERSION_PATTERN`:
63 / 64 / 65 lengths, each ASCII byte 0-127 at a random place of a 64-hex text, upper case, `g`, `\n` at either end,
non-ASCII, random).
A text is `~` when absent (variant only), `-` for `''`, else the hex of its UTF-8 bytes.

Perf cells: `extract_version_ok` over saved versions (64 lower hex mostly, 63 / 65 chars, an upper-case or `g` byte) and
`extract_version_input` over (version, kind, variant) calls with chunk 1500, ocr 100. M is 100 items × 1000, L is
100,000 items × 1.

## Results (2026-12-05)

- Structure: 11 fns, same names in the same order.
- Cases: 5753 (C 1, V 169, E 2430, K 3153). rs/rust 0 and rs/llvm 0 unexplained differences. Judge K: true 1266,
  false 1887.
- Mutants (rs/rust): 15/15 killed (13 rejected by the contracts, `ver_order` and `chunk_ocr` detected by cases).
- Perf: smoke, loaded (Mac only, load average 60-80). Median ns, ratio = Pruv / hand, allocations equal in every cell
  (input 1 per call, ok 0).

| back end | cell | run 1 (5 rounds) | run 2 (15 rounds) |
|---|---|---|---|
| rs/rust | ok M | 0.728 | 1.006 |
| rs/rust | ok L | 1.930 | 1.002 |
| rs/rust | input M | 0.539 | 1.353 |
| rs/rust | input L | 1.556 | 1.549 (LMAPCP-P1) |
| rs/llvm | ok M | 0.928 | — |
| rs/llvm | ok L | 0.705 | — |
| rs/llvm | input M | 0.756 | — |
| rs/llvm | input L | 0.820 | — |

LMAPCP-P1: rs/rust `extract_version_input` L stayed at 1.55 in both loaded runs. The generated body makes the same calls
as hand (one `with_capacity`, the same `push_str`s, three `write!`s through `string_push_int`, one allocation per call);
the extra work is the entry `requires` checks (in `i128`), the `string_push_int` length guard ×3 and the
`with_capacity` range guard, a few compares per call. The same code gave M 0.54 and 1.35 and rs/llvm L 0.82, so the cause
is not isolated under this load. Smoke only; remeasure in the next REMEAS round.

## Perf (PC Linux, REMEAS-2, K=5)

Measured 2026-12-05 on tree 9b1fc918, `run.py --only perf` 5 times with 15 rounds per run. Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These counted numbers replace the earlier Mac and smoke numbers above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | input cell=L | 0.728 (0.720-0.755) | at or under hand |
| rs/rust | ok cell=L | 0.925 (0.922-0.930) | at or under hand |
| rs/rust | input cell=M | 0.703 (0.700-0.720) | at or under hand |
| rs/rust | ok cell=M | 1.005 (0.996-1.011) | noise band (over median) |
| rs/llvm | input cell=L | 0.508 (0.501-0.513) | at or under hand |
| rs/llvm | ok cell=L | 1.092 (1.091-1.100) | over hand in every run |
| rs/llvm | input cell=M | 0.372 (0.369-0.378) | at or under hand |
| rs/llvm | ok cell=M | 0.994 (0.990-1.007) | noise band (under median) |
