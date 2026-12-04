# bench/l3/textguards (LMAP-AN): Lair text guards

Lair source: /Users/spica4345/Projects/lair at commit **657ef63e**. The Lair repo is read only; `run.py` reads the seven files with `git show`.

## Pieces
| Lair | Port (hand/textguards.rs = root.pruv) |
|---|---|
| `src/backend/evidence.ts` `sentenceBefore` | `sentence_before(&[u16], start)` over UTF-16 units, with `digit_end`, `skip_space`, `pair_end`, `group_end` (the citation regex as a loop), `stop`, `push_units`, `sentence_in` |
| `src/backend/skills-off.ts` `tomlString` | `toml_string`, `hex_digit` |
| `src/logic/lair-link.ts` `UNSAFE_TEXT`, `stripUnsafeText` | `unsafe_at`, `strip_unsafe_text` |
| `src/logic/lair-link.ts` `decodeConfigText`, `encodeConfigText` (private) | `sextet`, `text_of`, `decode_config_text`; `encode_config_text` |
| `src/web/util.ts` `base64urlEncode` | `b64_char`, `base64url_encode` |
| `src/backend/inputs/sessions.ts` `SESSION_TITLE_MAX`, `sessionTitleProblem` (+ `CONTROL_CHARS` from `inputs/common.ts`) | `SESSION_TITLE_MAX = 80`, `has_control`, `session_title_problem` |
| `src/desktop/browser/net-redact.ts` `PASSWORD_QUERY`, `redactPasswordQuery` | `lower`, `ci_at`, `has_word`, `run_end`, `redact_password_query` |
| shared: JS `\s` and `trim()` | `js_space` (one UTF-16 unit), `space_at` / `space_before` (UTF-8) |

- `sentenceBefore` works on UTF-16 units because `start`, `start - 600` and `slice(-300)` are unit offsets in TS. The other guards take a `&str` and walk UTF-8 bytes. Every character they test is ASCII or a fixed multi-byte sequence, so byte matching is exact. Kept runs are copied with `push_str`.
- Inputs to the `&str` guards are valid UTF-8, so a JS string with a lone surrogate is out of scope for them. `sentenceBefore` cases include lone surrogates.

## How to run
```
python3 bench/l3/textguards/run.py --only cases     # Node judge vs hand and Pruv on rs/rust and rs/llvm
python3 bench/l3/textguards/run.py --only mutants   # 21 string mutants of root.pruv
python3 bench/l3/textguards/run.py --only perf      # M = 1e4, L = 1e6 bytes vs hand
```
- `--lair-copy DIR` is for lanes without the Lair repo. DIR holds the seven files at 657ef63e.
- `--seed` defaults to 1. `--random` defaults to 2000 random cases per guard on top of the boundary grid. `--rounds` defaults to 9. `--sizes` defaults to `10000,1000000`.
- Output goes to `work/`, which is ignored.
- `judge.mjs` runs the exact lines cut out of the copy (LMAP-O form; `run.py` checks every cut line against the copy). The types are stripped with `stripTypeScriptTypes`. One glue line exports the two private lair-link.ts functions; it is not Lair code.

## Intent / bug / accident
There is no KD row: every behaviour below is kept as TS does it, and the judge expects the TS answer.
- **Intent:**
  - sentenceBefore: up to 600 units before `start`; citation groups `[S1-2, S3-4]` (1-6 digits) become a space; trailing white space and `.!?。` are stripped; the cut is the last `.!?。` or line feed; the result is trimmed and keeps the last 300 units.
  - tomlString: `\\`, `\"`, `\n`, `\r`, `\t`; other C0 and DEL as lower-case `\u00xx`. That is the TOML basic string rule (C1 is allowed raw).
  - stripUnsafeText: removes C0 except tab, line feed and carriage return; DEL and C1; U+061C, U+200E-200F, U+202A-202E, U+2066-2069.
  - base64urlEncode / encodeConfigText: base64 of the UTF-8 bytes, `+/` to `-_`, no padding.
  - decodeConfigText: accepts base64 and base64url, a space read as `+` (form decoding), trailing `=` dropped; length mod 4 = 1 or a bad character gives null; invalid UTF-8 gives null.
  - sessionTitleProblem: true on U+0000-001F, U+007F-009F, U+2028, U+2029 anywhere; else the JS-trimmed length must be 1..80.
  - redactPasswordQuery: a `?`/`&` key holding password, passwd, passcode or pwd (ASCII case folding only: `/i` without `u`), or the key `pass` exactly, gets its value replaced by `***`.
- **Accident, kept:**
  - sessionTitleProblem counts UTF-16 units, so an astral character counts 2 toward the 80.
  - sentenceBefore: `start - 600` and `slice(-300)` can cut a surrogate pair. The lone half becomes U+FFFD in the port, and the UTF-8 encoding of the JS string gives the same bytes.
  - decodeConfigText: `atob` ignores the unused low bits of the last character, so non-canonical inputs decode; `TextDecoder` (fatal) drops one leading BOM.
- **Bug:** none found.

## Structure (hand vs Pruv)
The generated Rust (`pruvc --emit rs`) has the same functions, loops, branches and allocation spots as the hand port. The differences are spelling only:
- Pruv entries add the representation check and `requires len(x) <= 2^34`.
- Hand writes `usize` and slices; Pruv writes `i64` and `subview`.
- Pruv pushes a char as i64 through `string_push_char`, which keeps its scalar-value check. Hand pushes `char`.
- `text_of` (UTF-8 check plus copy) is a helper in both, because `subview` may only be passed straight to a user function.

## Results (PC Linux lane, pruvc-rs built from this tree)
- **Cases:** 14809 cases (S 2425, T 2057, U 2054, E 1016, B 1016, D 2081, Q 2118, R 2042), seed 1. rs/rust and rs/llvm both have **0 unexplained differences** and no KD.
- **Mutants: 21/21 killed**, all by the judge; none were rejected by verify.

  | Mutant | Cases | Mutant | Cases |
  |---|---|---|---|
  | space_no_feff | 115 | b64_no_tail2 | 698 |
  | space_bytes_no_nbsp | 18 | decode_allow_mod1 | 75 |
  | group_digits_7 | 6 | decode_no_space | 68 |
  | sentence_no_newline_cut | 149 | decode_keep_bom | 7 |
  | sentence_keep_301 | 9 | title_max_81 | 4 |
  | sentence_window_599 | 29 | title_astral_one | 3 |
  | toml_keep_del | 506 | title_no_2028 | 16 |
  | toml_hex_upper | 1369 | redact_no_pass_alone | 173 |
  | strip_keep_tab_only | 542 | redact_case | 168 |
  | strip_isolates_to_6a | 547 | redact_value_stops_eq | 250 |
  | strip_no_alm | 532 | | |

- **Perf** (median of 9 rounds, ratio = Pruv / hand). The text is mixed prose with Korean, emoji, controls, bidi marks, quotes, citation groups and queries. The title lane reads the base64 text because a control character ends that guard at once.

  | Guard | rs/rust M | rs/rust L | rs/llvm M | rs/llvm L |
  |---|---|---|---|---|
  | sentence | 0.77 | 0.91 | 1.14 | 1.15 |
  | toml | 1.11 | 1.12 | 1.16 | 2.52 |
  | strip | 1.01 | 1.03 | 1.26 | 1.40 |
  | encode | 0.99 | 1.01 | 1.20 | 1.05 |
  | decode | 0.93 | 0.96 | 0.97 | 0.97 |
  | title | 1.00 | 1.02 | 1.38 | 1.40 |
  | redact | 0.77 | 0.80 | 1.31 | 1.81 |

  - Allocations are equal on rs/rust. On rs/llvm each String result has one more allocation: the harness converts `PruvOwned<u8>` to `String`. The sentence lane has 1.5x because it makes one result per 600-unit step.
  - rs/rust toml 1.11x: `string_push_char` keeps its scalar and 2^40 checks on each `\u00xx` digit, which is the LMAPAH-G2 debt. rs/llvm strip, title, redact and toml (2.5x at L) belong to the LGLLVM3-C per-push guard debt. Both are listed in work/lmapan/NOTES.md as LMAPAN-P1/P2. The port does not work around them.
