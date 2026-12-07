# Step 0: redesign list

- UTF-16 slicing and last-index searches become UTF-8 byte walks with UTF-16 counts and borrowed slices.
- Regex predicates become byte walks over explicit scalar ranges.
- The novelty Set becomes fixed name comparisons.
- Locale normalization becomes ASCII prefix comparisons. The first underscore cannot affect a match against either two-letter prefix.
- Filtered arrays and repeated finds become one borrowed scan with first/default/non-novelty Options.
- Undefined becomes Option and speech API records become typed Voice records.
- Slice and trim copies become borrowed views. Only returned parts are owned.
- Settings, localized text, DOM and segmentation stay on the host. The selected decisions have no exception control flow.

Intent: prefer explicit voice choice, then language and voice priorities; split at readable separators; skip pieces without letters or numbers.
Bug (KD1): a hard UTF-16 cut can produce lone surrogates. Cut before the scalar, taking the whole scalar if it is first and the budget is one.
Accident: initially short sentences retain whitespace, and whitespace-only split parts may be empty. Both behaviors are retained.
KD2: split trimming uses ASCII ECMAScript whitespace (U+0009–U+000D and space); NBSP and ideographic space are retained.
Off-gate: non-ASCII language tags (ECMAScript lowercases Kelvin sign to k), and Unicode categories outside the documented keep-piece repertoire.

Pruv base: `937c303d`.

## Gap rows

| ID | Scope | Evidence and disposition |
|---|---|---|
| LMAPRB-G1 | Voice selection index type, both backends (GAPFIX-7, RESULTS s17) | `parse/small_int_unsupported`: “usize: non-i64 integer and [u16] type arguments require P11”. Hand uses `Option<usize>`; the Pruv entry and its Option accumulators use `Option<i64>`. Scan positions stay `usize`. The harness converts the returned index. All 1,052 voice cases are ported. |
| LMAPRB-G2 | Split result element access in a contract, both backends | `type/foreign_owned_type`: “Vec<String> elements of a result cannot be read”. The entry pins empty and single-piece boundaries via lengths; the owned-slice helper proves byte-for-byte copy and the judge compares every piece. All 1,045 split cases are ported. |
| LMAPCF-G1 | Full Unicode Letter and Number predicates | Off-gate beyond ASCII, U+00C0–U+00FF excluding U+00D7/U+00F7, U+3131–U+318E, U+AC00–U+D7A3, U+4E00–U+9FFF, and the fullwidth ASCII letter/digit equivalents. Punctuation, whitespace and emoji used in the cases are negatives. Example off-gate input: `Ω`, which the pinned JS accepts. Zero off-gate cases run. |

Minimal repro for LMAPRB-G1:

```pruv
pub fn probe() -> Option<usize> { return None; }
```

Minimal repro for LMAPRB-G2:

```pruv
pub fn probe() -> Vec<String> ! alloc
  ensures len(result) == 0 || len(result[0]) >= 0
{
    return vec_new::<String>();
}
```

The compiler accepted `Vec<Voice>` with owned String fields on both backends; the rs/llvm binding uses a borrowed owned-ABI buffer. The harness prepares that buffer before timing.

## Verification

- Local macOS, prebuilt `PRUVC_RS`, Node 26.4.0. `--only cases` and `--only cases --lair-copy .lair` each passed 3,183 cases per implementation on rs/rust and rs/llvm, with zero unexplained differences. Counts: 1,052 voice, 1,045 split (1 KD1, 2 KD2), 1,086 filter. Hangul-only splits match the pinned JS.
- `--only mutants --lair-copy .lair` repeated the baseline on both backends and killed 9/9 rs/rust mutants by case differences. `--stage-lair .lair` verified staging and all pins. Both minimal repros were checked on both backends.
- Node comparisons use the pinned max of 200. Alternate split limits and the Linux smoke were not run. Neither full-repo tests nor host-side behaviors were run.
- Lair commit: `5f14b25b`. The pinned MAX_SENTENCE declaration is line 21 and the filter is line 186.
- RUST_SHAPE_RESET §8: RB voicepick shares typed voice records, borrowed scans and owned split outputs; the Pruv side uses the ABI index type, explicit UTF-8 boundary checks for slicing, and numeric scalar ranges.

## Linux smoke cells

- `split_long` L: 1 MiB mixed ASCII/Hangul, long runs without punctuation, max 200.
- `pick_voice` M: prebuilt 300-voice list with Hangul, English and digits cycling.
- `keep_piece` tiny: short mixed text; track entry call costs under LMAPJE-P1 / LMAPJP-P1.
- The Rust allocation meter may omit some rs/llvm allocations (LMAPJD-M1). The runner also reports Linux max RSS.
