# bench/l3/elicitform (LMAP-AQ): Lair elicitation form checks

Lair source: /Users/spica4345/Projects/lair at commit **6b68cbdf**, file `src/logic/elicitation.ts`. The Lair repo is read only. `run.py` reads the file with `git show`.

## Pieces
| Lair (src/logic/elicitation.ts) | Port (hand/elicitform.rs = root.pruv) |
|---|---|
| `ELICITATION_TEXT` (line 9, 4000) | `elicitation_text()`. It is a fn because a `pub const` is not exported (LMAPAL-G2). |
| `points` (12, private) | `points(&str)`: counts the bytes that do not continue a UTF-8 sequence |
| `calendarDate` (18, private) | `calendar_date(year, month, day)` with a `[i64; 12]` month table |
| `validDate` (23, private) | `valid_date`, `date_at`, `two` |
| `validDateTime` (28, private) | `valid_date_time`, `two_digits` |
| `validEmail` (37, private) | `valid_email`, `dot_atom`, `label`, `is_atext` |
| `validUri` (46, private) | `valid_uri`, `is_scheme`, `is_uri`, `is_hex` |
| `checkElicitationContent`, text branch (lines 103-110) | `text_problem(value, min, max, format) -> i64` reason code |
| shared ASCII classes | `is_digit`, `is_alpha`, `is_alnum` (pub, so contracts can use them) |

- `text_problem` codes: 0 ok, 1 tooLong (ELICITATION_TEXT), 2 minLength, 3 tooLong (maxLength), 4 email, 5 uri, 6 date, 7 dateTime. For `min` / `max`, -1 means undefined. For `format`, 0 means undefined, then 1 email, 2 uri, 3 date, 4 date-time. Each `if` maps one-to-one to lines 103-110. Line 102 (`typeof value !== 'string'`) cannot fail for a `&str`.
- **Not ported**, per LG-16: the rest of `checkElicitationContent` (the number, boolean, enum and array fields and the required check), plus `checkElicitationResponse`, `sameElicitationContent`, `elicitationOpenUrl` and `plain`. They take JSON schema objects and dynamic values. `plain` and `checkElicitationContent` are still cut into the judge so it can run the text branch.
- Every regex in the file is ASCII. (`\d` without the `u` flag is [0-9].) So each regex becomes a byte loop, and the result is exact: a non-ASCII character is never in a class, and no byte of a multi-byte character is ASCII.
- **validEmail, ASCII argument.**
  - `indexOf('@')` and `lastIndexOf('@')` are UTF-16 offsets. The code only compares them with 1 and with each other, so byte offsets give the same answers.
  - `local.length` counts UTF-16 units. The port checks the dot-atom regex first, and that regex admits ASCII only. After it passes, the byte length equals the unit length. TS checks `length > 64` first, but both checks only return false, so the order does not change the answer.
  - Non-ASCII local parts and domains are in the judged cases.

## How to run
```
python3 bench/l3/elicitform/run.py --only cases     # Node judge vs hand and Pruv on rs/rust and rs/llvm
python3 bench/l3/elicitform/run.py --only mutants   # 23 string mutants of root.pruv
python3 bench/l3/elicitform/run.py --only perf      # M = 1e4 mixed values, L = 1e6 bytes vs hand
```
- `--lair-copy DIR` is for lanes without the Lair repo. DIR must hold `src/logic/elicitation.ts` at 6b68cbdf.
- `--seed` defaults to 1. `--random` defaults to 2000 random cases per check on top of the boundary grid. `--rounds` defaults to 9. `--sizes` defaults to `10000,1000000`.
- Output goes to `work/`, which is ignored.
- `judge.mjs` runs the exact lines cut from the copy (LMAP-O form). It cuts 9 pieces, 83 lines in all, and `run.py` checks that each cut is a run of lines in the copy. Types are stripped with `stripTypeScriptTypes`. One glue line is not Lair code: it stands in for the i18n `wire(key, params)` and exports the private checks.

## Intent / bug / accident
- **Intent:**
  - `points` gives the schema length in code points.
  - Each field is limited to 4000 points.
  - `minLength` / `maxLength` count points.
  - date is `YYYY-MM-DD` and must be a real calendar date. The leap rule is /4, not /100, unless /400.
  - date-time is RFC 3339:
    - `T`/`t`;
    - hour <= 23, minute and second <= 59 (no leap second 60);
    - optional `.digits` (at least one digit);
    - `Z`/`z` or `±hh:mm` with zone hour <= 23 and zone minute <= 59.
  - email is a strict subset:
    - exactly one `@`;
    - a dot-atom local part of up to 64 units;
    - at least two LDH labels of 1-63 characters that start and end with a letter or digit.
  - URI:
    - a scheme and `:`;
    - only RFC 3986 characters;
    - every `%` followed by two hex digits;
    - at most one `#`;
    - an even total of `[` and `]`.
- **Accident, kept:**
  - The `[`/`]` rule counts them, not whether they pair, so `]x[` passes.
  - The `#` counted on the whole string includes the scheme part, which cannot hold one anyway.
  - A date-time zone `-00:00` passes.
  - A minLength / maxLength of 0 is taken as is (`maxLength: 0` accepts only '').
- **Bug:** none found.
- **KD-1, lone surrogate (spec judge).** A JS string can hold a lone surrogate, and `points` counts it as one point. A Rust `&str` cannot hold one. The KD-1 lane (40 cases) sends the TS string with each lone surrogate, and the port gets its UTF-8 encoding, where the surrogate becomes U+FFFD. That is also one point, and it is not ASCII, so every check gives the TS answer. These cases are judged in the totals with no exceptions.
- **Domain:** `text_problem` has `requires -1 <= min && -1 <= max`, where -1 stands for undefined. A schema with a negative minLength / maxLength is outside the port (in TS, a negative maxLength rejects every value).
- **Domain:** `calendar_date` has `requires 0 <= year`, because Pruv `%` needs a dividend >= 0. Its only caller passes a 4-digit year (0..9999). The judge grid covers years 0..10000 and 2^40.

## Contracts
- Each contract pins a boundary that an always-false (or always-0) body breaks:
  - `valid_date`, `valid_date_time`, `valid_uri` and `date_at`: the result implies the shape, and a positive value with the minimum shape gives true (`YYYY-01-01`, `YYYY-01-01T00:00:00Z`, `a:`).
  - `points`: an ASCII value gives `len`.
  - `calendar_date`: exact (iff).
  - `text_problem`: ASCII values pin code 1 iff len > 4000 and code 2 when len < min.
- **Contract limit:** `valid_email` only has `result ==> len >= 3 && value[0] != '@' && value[0] != '.'`. A positive email contract would need the verifier to carry the label loop facts, and it does not. The positive side is pinned by the judge and by 6 email mutants instead.
- Functions with `str` params cannot appear in contracts (`call_in_contract`). So `valid_date`'s contract spells out the byte conditions instead of calling `date_at`.

## Structure (hand vs Pruv)
- The generated Rust (`pruvc --emit rs`) has the same functions as the hand port, with the same `while` loops, `if` branches and `break`, and no allocation. The per-function counts match for all 20 functions.
- The differences are spelling only:
  - Pruv entries add the length representation check.
  - Pruv uses i64 indices; the hand port uses `usize`.
  - The hand port writes `b'x'`; Pruv writes the byte value.

## Results (PC Linux lane slot 2, pruvc-rs built from this tree)
- **Cases:** 20497 cases (K 1, P 2028, C 4040, D 2365, T 2326, E 2092, U 2293, X 5352), seed 1. rs/rust and rs/llvm both have **0 unexplained differences**. The KD-1 lane's 40 cases are inside these totals.
- **Mutants: 23/23 killed.** 12 were caught by the judge and 11 were rejected by verify.

  | Mutant | Killed by | Mutant | Killed by |
  |---|---|---|---|
  | points_count_cont | judge, 2435 | dot_atom_double | verify (invariant) |
  | leap_no_400 | verify (ensures) | atext_no_tick | judge, 2 |
  | month_13 | verify (index_oob) | label_64 | verify (ensures) |
  | april_31 | verify (ensures) | label_end_dash | verify (ensures) |
  | date_len_11 | verify (ensures) | uri_scheme_digit | verify (ensures) |
  | time_no_lower_t | judge, 176 | uri_percent_one | judge, 33 |
  | time_hour_24 | judge, 21 | uri_two_hashes | judge, 3 |
  | time_frac_empty | judge, 133 | uri_no_pipe_check | judge, 2 |
  | zone_hour_24 | judge, 12 | text_limit_4001 | verify (ensures) |
  | email_local_65 | judge, 1 | text_min_le | verify (ensures) |
  | email_two_ats | verify (invariant) | text_uri_as_email | judge, 136 |
  | email_one_label | judge, 98 | | |

- **Perf** (median of 9 rounds, ratio = Pruv / hand). Both lanes make 0 allocations per round.
  - M = 10,000 mixed values, each through every check and `text_problem`.
  - L = about 1 MB in each of three lanes:
    - uri: one URI;
    - email: one long dot-atom local part, which the regex reads fully before the 64 limit;
    - text: one long text through `text_problem` tooLong and `points`.

  | Lane | rs/rust | rs/llvm |
  |---|---|---|
  | mixed (M) | 0.95 | 0.96 |
  | uri (L) | 1.00 | 1.00 |
  | email (L) | 0.93 | 1.01 |
  | text (L) | 0.96 | 1.01 |
