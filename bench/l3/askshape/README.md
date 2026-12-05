# bench/l3/askshape (LMAP-EA): Lair approval question and elicitation shapes

Lair source: /Users/spica4345/Projects/lair at commit **38275d93**, file `src/backend/approval-shapes.ts` (the decision
half), plus `ELICITATION_TEXT` (line 9) and `plain` (line 53) of `src/logic/elicitation.ts` for the judge. The Lair repo
is read only; `run.py` reads both files with `git show`.

## Pieces
| Lair (src/backend/approval-shapes.ts) | Port (hand/askshape.rs = root.pruv, answers/root.pruv) |
|---|---|
| `validQuestions` (line 7) | `valid_questions(questions, headers, multi, option_starts, labels, descriptions)` per-field params; `HashSet<String>` of seen questions |
| `validAnswers` (25) | `valid_answers(questions, answers: HashMap<String,String>)` (answers/, rs/rust only) |
| `sameAnswers` (35) | `same_answers(a, b, a_keys)` map equality (answers/, rs/rust only; `a_keys` because a String-valued map cannot be walked, NOTES gap) |
| `ELICITATION_FIELDS` / `_OPTIONS` (41-42), `ELICITATION_TEXT` | `elicitation_fields()` 50, `elicitation_options()` 100, `elicitation_text()` 4000 (copied from bench/l3/elicitform). fns, since a `pub const` is not exported |
| `ELICITATION_NAME` + `RESERVED_NAMES` (43-46) | `field_name_ok(name)`: one byte loop refusing bytes 0..31 and 127, 1..200 UTF-16 units (`units`); `reserved(i)` fn table |
| `onlyKeys` / `shortText` / `count` (48-60) | `only_keys(keys, allowed)` over host key bit masks, `short_text(kind, text, max)`, `count_ok(kind, v)` |
| `parseElicitationSchema` (62) | refusal codes in TS order: `schema_head_code` 1-6, `required_code` 7-8, `field_code` 10-14, `boolean_code` 20-21, `number_code` 22-24, `array_form` / `array_code` 30-32, `options_code` 40-42, `items_count_code` 43, `multi_default_code` 44-45, `string_form` / `string_keys_code` 50, `enum_names_code` 51, `select_default_code` 52, `text_field_code` 53-55 (`format_ok`: email, date, date-time) |
| `validElicitation` (152) | `elicitation_code(..)` 60-66; the form re-parse is composed by the host from `fieldSchema` codes |
| `fieldSchema` (164) | `field_schema_type(ty)` + `field_schema_keys(ty, has)`: the type text code and the key bit mask of the record it builds |

- Not ported: the JSON walk (the host reads the value and passes kind codes, key bit masks and texts) and the f64
  checks (`Number.isFinite` / `isInteger` / `isSafeInteger`: the host passes them as kind codes 2 safe int, 3 int not
  safe, 4 finite fraction, 5 non-finite). Kind codes: 0 absent, 1 string, 6 boolean, 7 array, 8 plain object, 9 other.
- UTF-16 lengths are counted from UTF-8 bytes once (`units`, bench/l3/chunks "Unit choice"); no UTF-16 buffers.
- Key bits are in `run.py` (`RAW_BITS`, `TOP_BITS`, `ITEM_BITS`, `OPT_BITS`, one extra "other" bit each); allowed field
  masks are `allowed(i)`: boolean 15, number 63, array 463, string oneOf 527, string enum 3087, text 28687.

## Intent / bug / accident (known differences, spec judge `judge.mjs --spec`)
- **KD-1 (accident):** `trim()` empties Unicode white space (U+00A0, U+3000, U+FEFF, U+2028 ...); the port's blank test is
  ASCII white space (9..13, 32). Spec: ASCII trim.
- **KD-2 (bug):** `sameAnswers` sorts keys with `localeCompare`, which ties NFC / NFD forms (`é` / `é`), so equal maps
  in another key order can compare unequal. Spec: map equality.
- **KD-3 (bug):** `validAnswers` reads only the answers of the questions; with duplicated questions an extra key with a
  non-string answer passes. The host refuses a non-string answer before the call. Spec: refuse it.
- Accidents not generated (noted, not ported): `validElicitation` throws on a null field entry or a non-array `options`;
  stored field names are always strings.
- Intent kept as TS: `format: 'uri'` is refused (TS comment at line 135); no min <= max ordering check.

## How to run
```
python3 bench/l3/askshape/run.py --only cases     # Node judge vs hand and Pruv on rs/rust and rs/llvm
python3 bench/l3/askshape/run.py --only mutants   # 38 string mutants of root.pruv / answers/root.pruv (--mutant NAME for one)
python3 bench/l3/askshape/run.py --only perf      # smoke: valid_questions M 1e3 / L 1e5, field_name_ok L 1e5, same_answers L 1e4
```
- `--lair-copy DIR` is for lanes without the Lair repo. DIR must hold both files at 38275d93 under `src/`.
- `--seed` defaults to 1, `--random` to 1500 random cases per piece on top of the boundary grid, `--rounds` to 7.
- Output goes to `work/`, which is ignored.
- `judge.mjs` runs the exact lines cut from the copies (LMAP-O form): 15 pieces, 159 lines; `run.py` checks each cut is a
  run of lines of a copy. Types are stripped with `stripTypeScriptTypes`. One glue line is not Lair code: it exports
  `ELICITATION_NAME` and `RESERVED_NAMES`.
- rs/llvm builds `root.pruv` only (`--cfg noans`): the answers pieces take String-valued maps (LG16-L1 / -53cc refusal).

## Perf (PC Linux, REMEAS-3, K=5) — superseded by REMEAS-4 below

Measured 2026-12-05 on tree b8655471, `run.py --only perf` with 15 rounds per run; WSL 1-min load 7.1-13.1 at run start (loaded: 4 of 5 runs started above 8). Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These counted numbers replace the earlier Mac and smoke numbers above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | valid_questions_M | 1.010 (0.950-1.110) | noise band (over median) |
| rs/rust | valid_questions_L | 0.990 (0.980-1.050) | noise band (under median) |
| rs/rust | field_name_ok_L | 0.960 (0.950-1.010) | noise band (under median) |
| rs/rust | same_answers_L | 1.070 (1.060-1.170) | over hand in every run |
| rs/llvm | valid_questions_M | 0.850 (0.830-0.880) | at or under hand |
| rs/llvm | valid_questions_L | 0.860 (0.820-0.860) | at or under hand |
| rs/llvm | field_name_ok_L | 1.020 (1.000-1.110) | noise band (over median) |

## Perf (PC Linux, REMEAS-4, K=5)

Measured 2026-12-05, tree 24f89df0, `run.py --only perf --rounds 15`; WSL 1-min load 1.0-1.9 at run start. Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These numbers replace the earlier ones above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | valid_questions_M | 1.010 (0.990-1.050) | noise band (over median) |
| rs/rust | valid_questions_L | 0.990 (0.990-1.010) | noise band (under median) |
| rs/rust | field_name_ok_L | 0.950 (0.930-1.070) | noise band (under median) |
| rs/rust | same_answers_L | 1.050 (1.040-1.090) | over hand in every run |
| rs/llvm | valid_questions_M | 0.860 (0.850-0.910) | at or under hand |
| rs/llvm | valid_questions_L | 0.880 (0.860-0.880) | at or under hand |
| rs/llvm | field_name_ok_L | 0.920 (0.900-0.930) | at or under hand |
