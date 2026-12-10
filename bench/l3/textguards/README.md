# bench/l3/textguards (LMAP-AN, re-pinned and re-shaped by LMAP-XT): Lair text guards

Lair source: /Users/spica4345/Projects/lair at commit **dc75b4738**. The Lair repo is read only; `run.py` reads the seven files with `git show`. Nothing of the seven old guards changed between 657ef63e and this pin; `redactUrlQuery` is new.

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
| `src/desktop/browser/net-redact.ts` `SECRET_QUERY`, `QUERY_PAIR`, `redactUrlQuery` | `byte_pos`, `name_byte`, `ci_word`, `secret_word`, `secret_compound`, `secret_query_name`, `hex_value`, `decode_name`, `masked_name`, `has_space`, `pair_mask`, `redact_query_into`, `redact_url_query` (uses `lower`, `ci_at`, `text_of`, `space_at`) |
| shared: JS `\s` and `trim()` | `js_space` (one UTF-16 unit), `space_at` / `space_before` (UTF-8) |

- `sentenceBefore` works on UTF-16 units because `start`, `start - 600` and `slice(-300)` are unit offsets in TS. The other guards take a `&str` and walk UTF-8 bytes. Every character they test is ASCII or a fixed multi-byte sequence, so byte matching is exact. Kept runs are copied with `push_str`.
- Inputs to the `&str` guards are valid UTF-8, so a JS string with a lone surrogate is out of scope for them. `sentenceBefore` cases include lone surrogates.

## How to run
```
python3 bench/l3/textguards/run.py --only cases     # Node judge vs hand and Pruv on rs/rust and rs/llvm
python3 bench/l3/textguards/run.py --only mutants   # 28 string mutants of root.pruv
python3 bench/l3/textguards/run.py --only perf      # M = 1e4, L = 1e6 bytes vs hand
```
- `--lair-copy DIR` is for lanes without the Lair repo. DIR holds the seven files at dc75b4738.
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
  - redactUrlQuery: only the part between the first `?` and the first `#` after it is changed (a `#` before the `?` means no change); in each `&` segment `name=value`, a name with no white space that is a secret name after percent-decoding gets `=***`. A secret name is one of 7 compounds (`accesstoken`, `clientsecret`, ...) or ends in one of 20 words (`token`, `key`, `pass`, ...) that is the whole name or follows `_` / `-` after ASCII `[A-Za-z0-9_-]`. The output keeps the raw name.
- **Accident, kept:**
  - redactUrlQuery: a name that `decodeURIComponent` rejects is tested raw, and a raw name holding `%` never matches, so one bad escape leaves the value visible.
  - sessionTitleProblem counts UTF-16 units, so an astral character counts 2 toward the 80.
  - sentenceBefore: `start - 600` and `slice(-300)` can cut a surrogate pair. The lone half becomes U+FFFD in the port, and the UTF-8 encoding of the JS string gives the same bytes.
  - decodeConfigText: `atob` ignores the unused low bits of the last character, so non-canonical inputs decode; `TextDecoder` (fatal) drops one leading BOM.
- **Bug:** none found.

## Structure (hand vs Pruv)
Same functions, loops, branches, types and allocation spots (`usize` positions, `u8` bytes, `u16` units, `char`, `Option<usize>`). **0 structure differences.** Spelling differences only:

| Hand | Pruv | Why |
|---|---|---|
| shifts and masks on `usize` / `u8` | the packed base64 word is `i64`; `hex_digit(u8(i64(c) >> 4))` | `>>` / `<<` / `&` take only i64 (`type/small_int_op`) |
| `&mut String` writer | `inout out: String` private writer, owning entry | a `pub fn` cannot take `inout String` |
| `vec![0u8; n]`, `&text[a..b]` | `alloc(i64(n), 0)`, `subview(text, i64(a), i64(b))` | builtin signatures take i64 |
| `let k;` set by a `match` | `let mut k: usize = 0;` | Pruv has no deferred initialisation |
| `byte_pos` (a plain loop) | same | `find_byte` is a builtin name (i64, memchr) |

Binding spot: every `String` result is `PruvText` on rs/llvm (K14G2-S1); the harness reads it through the `Out` trait.

## Results (LMAP-XT, 2026-12-10, base main 582c3516)
- **Cases** (Mac): 19207 (S 2590, T 2218, U 2215, E 1177, B 1177, D 2242, Q 2279, R 2363, Y 2946), seed 1 = 14809 for the seven old guards + 2545 for redactUrlQuery (Y) + 1853 fixed cases (control characters U+0000-U+001F, U+007F, U+2028 / U+2029, U+FEFF, U+00A0, U+3000, `"`, `\` alone / leading / trailing / inside for every guard; empty text; lone surrogates for sentenceBefore). rs/rust and rs/llvm both have **0 unexplained differences** and no KD.
- **Mutants: 28/28 killed** (Mac): 27 by the judge, `url_no_fragment_first` rejected by verify (`invariant_entry`).
- **Perf smoke** (PC Linux, median of 9 rounds, ratio = Pruv / hand). `redact-url` is one URL of M / L bytes with kept, masked and percent-encoded query names.

  | Guard | rs/rust M | rs/rust L | rs/llvm M | rs/llvm L |
  |---|---|---|---|---|
  | sentence | 0.87 | 0.90 | 0.87 | 0.94 |
  | toml | 0.91 | 1.00 | 0.95 | 0.94 |
  | strip | 0.98 | 1.00 | 1.11 | 1.09 |
  | encode | 0.98 | 0.95 | 1.20 | 0.99 |
  | decode | 0.72 | 0.97 | 1.80 | 1.37 |
  | title | 1.00 | 0.98 | 1.38 | 1.36 |
  | redact | 0.83 | 0.86 | 0.88 | 0.91 |
  | redact-url | 0.70 | 0.74 | 0.86 | 0.85 |

  - Peak heap and allocation counts equal hand in every cell, except redact-url on rs/llvm, where Pruv allocates half as often.
  - Cells over 1.0x are GAPS rows LMAPXT-P1..P8. decode on rs/llvm (P2 / P3): the `match` on the `Option<usize>` from `sextet` stays branchy on that back end.
