# LMAP-AZ: diagnostics redaction (Lair @ 5a1b2e62)

`redact(text, home)` masks secret shapes, emails and user folder paths in diagnostic text and counts each kind
(`src/backend/diagnostics.ts`). Hand Rust first (`hand/diagredact.rs`), Pruv in the same structure (`root.pruv`),
contracts pin the boundaries. Node runs the Lair lines as the judge.

## Pieces (Lair commit 5a1b2e62)

| Lair source | lines | Port (hand and root.pruv, same order) |
|---|---|---|
| `src/backend/diagnostics.ts` `REDACTED` / `EMAIL` / `HOME` | 11-14 | three const fns `redacted`, `email`, `home_mark` (LMAPAL-G2) |
| same file, `Redactions` | 47 | `struct Redactions { secrets, emails, paths: i64 }` |
| `redact` (doc comment, signature, 8 secret regexes, Bearer/Basic, query, name=value, email, homes, user folders) | 249-280 | class helpers (`is_alpha` .. `same_at`), one `match_*` per regex, `match_at`, `replace_all`, `units_over_one`, `slash_home`, `redact` + entries `redact_text` / `redact_counts` |

The judge runs 37 lines in 3 pieces, each asserted once against the file at 5a1b2e62, plus one appended line
exporting the three marks. `homedir()` is never evaluated (every case passes `home`), so `node:os` is not loaded.

`home` is a plain `str` entry param: the `homedir()` default is filled on the host side, and at the boundary `home`
is always a string, never `undefined`. So there is no `Option<String>` param and LMAPAS-G1 does not apply.
The result `{ text, redactions }` is two entries: `redact_text -> String` and `redact_counts -> Redactions`. The i64
record entry result was accepted on both backends, so the LMAPAH-G1 fallback (three i64 entries) was not needed.
No `Vec<String>` (LMAPAU-P1), `take [u8]` (LMAPAL-G3) or `Result<String, E>` is used, so the e46 `wait` rows do not
touch this port.

## How the regexes are ported

Each global `replace` is `replace_all(t, kind, home, inout c)`: try `match_at(kind)` at every byte from left to right,
on a match push the text before it and the replacement and go on from the match end (JS `lastIndex`), count the
matches of that pass, add them to the kind's counter. The passes run in the TS order: 8 secrets, Bearer/Basic,
query, name=value (all `secrets`), email (`emails`), the homes then the user folders (`paths`).

- `\b` and `/i` without the `u` flag are ASCII: a non-ASCII byte is never a word char and never folds to ASCII.
  So `Baſic` (U+017F) and `?toKen=` (U+212A Kelvin) do not match, as in Node (pinned cases).
- `\s` is the exact JS set (`space_len`): U+0009-000D, U+0020, U+00A0, U+1680, U+2000-200A, U+2028, U+2029,
  U+202F, U+205F, U+3000, U+FEFF. Near misses U+0085, U+180E, U+200B, U+2060 are pinned as not white space.
  Negated classes (`[^&\s"'<>#]` etc.) take every non-ASCII char that is not JS white space.
- Backtracking, rule by rule (written next to each `match_*`): the optional `ant-|proj-|...` prefix is made of class
  chars, so `sk-` + one class run of 16 or more is the same language; hex `{32,}\b` matches only whole runs; the
  name rule's `$1` is always the whole `[A-Za-z0-9_.-]` run from the start (keyword chars are run chars and `$2` can
  only start after the run); email backtracks the domain run to its last `.` followed by two or more letters.
- Replacements: `$1 <redacted>` (Bearer), `$1<redacted>` (query, `$1` includes the `=`), `$1$2<redacted>` (name),
  `<email>`, `~` (home), `<home>` (user folders).
- Homes: `new Set([home, home.replace(/\\/g, '/')])`, `.length > 1` in UTF-16 units (`units_over_one`, a 4-byte char
  is two), sorted by length. The two have the same length, so the stable sort keeps `home` first and the slash form
  next when it differs. The escaped literal is followed by the lookahead `(?![A-Za-z0-9._-])`.

## Run

```
python3 bench/l3/diagredact/run.py --only cases             # judge (Node 26) vs hand and Pruv, rs/rust and rs/llvm
python3 bench/l3/diagredact/run.py --only mutants           # root.pruv mutants on rs/rust
python3 bench/l3/diagredact/run.py --only perf --rounds 9   # M (64 KB log) and L (4 MB log) vs hand
```

`cases` needs Node 26 and the Lair checkout (`git show 5a1b2e62:...`), or `--lair-copy DIR` holding
`src/backend/diagnostics.ts` at that commit. `--hand-both` puts the hand in the Pruv column (judge check of the hand
alone). Outputs go to `work/` (ignored). Every run also checks the structure (fn names of root.pruv and hand in file
order). The `C` case compares the three marks with the TS literals.

## TS behaviour rows

| row | kind | what | judged by |
|---|---|---|---|
| A-1 | accident (kept) | The query pass leaves `?token=<redacted>`; the name pass then matches `token=<redacted>` again (`<redacted>` is in `[^\s,;&"']+`) and replaces it with the same text, so one query secret counts **2** in `secrets` (`?token=abc` -> `secrets: 2`). The port runs the same passes in the same order, so it counts 2 too. | lair.ts itself |
| A-2 | accident (kept) | Masks feed later passes: `key=sk-...` is masked by the `sk` pass, then the name pass masks `key=<redacted>` once more (2 secrets). `/Users/a@b.cc/x` loses the email first, so the path pass sees `/Users/<email>/x`. Same order, same result. | lair.ts itself |
| I-1 | intent | Homes are replaced only where no name char follows (`/Users/ann` vs `/Users/anna`), as the comment says; `/Users/anna` then falls to the user-folder rule (`<home>`). | lair.ts itself |
| B-1 | none | Lone surrogates cannot occur: a Rust / Pruv `str` is valid UTF-8, so the cases never hold them. Out of scope, not a difference. | - |

No KD rows: every rule is ported with the JS meaning (`\s` set, ASCII `\b` and `/i`), so there is no spec.ts and no
spec judge. No bug rows found.

## Results (2026-12-04)

- Source: 37 lines in 3 pieces match 5a1b2e62 once each.
- Cases (Mac): 6749 (C 1, R 6748: pins with prefixes/suffixes, every `\s` char and near miss in each Bearer/query/
  name pin, each path pin against 16 homes, + 4000 random, seed 1). rs/rust: **0 unexplained differences**;
  rs/llvm: **0 unexplained differences**. Also seed 7 with 30000 random (32749 cases): 0 / 0. Before the Pruv port the
  hand alone was judged (`--hand-both`) on seeds 1-4 (up to 22749 cases each): 0.
- Mutants (rs/rust): 25 of 25 killed, none survived, all detected by cases (12 to 1717 cases each): class edges, the
  `\s` set (NBSP, BOM, U+200A, U+200B added), `/i` folding, a query name, the quote-newline rule, `[_-]?key`, the email
  last dot and TLD length, the home lookahead, UTF-16 length of an astral home, the slash home, counters, the Bearer
  mark, a dropped pass.
- Structure: 37 fns in root.pruv, 37 in hand, same names in the same order. Diff 0.

### Perf (PC Linux lane, 9 rounds, median; ratio = Pruv / hand; allocs per round equal)

| lane | rs/rust M | rs/rust L | rs/llvm M | rs/llvm L |
|---|---|---|---|---|
| text (`redact_text`) | 0.875 | 0.872 | 0.992 | 1.000 |
| counts (`redact_counts`) | 0.867 | 0.878 | 0.999 | 0.997 |

M is 64 KB of a 12-line runtime log (keys, Bearer, query token, JSON apiKey, email, home and other user folders,
hex id, Korean text, Windows path) run 64 times per round; L is 4 MB once. Every cell is at or under 1.0. On rs/rust
the generated code reads bytes with no bounds checks (the contracts prove the ranges) where the hand indexes and
slices with checks; that difference was not isolated further.

## Contracts

- `redacted` / `email` / `home_mark`: result length 10 / 7 / 6 (the bytes are judged by the `C` case).
- `space_len`: 0..3, a 1 is ASCII, 2-3 start at a lead byte, and the end is a char boundary. `skip_space`,
  `rest_end`: the end is a char boundary. `run_end`: a non-empty run ends after an ASCII byte.
- Each `match_*`: no match, or a match starting at an ASCII byte (`match_home`: a char boundary) whose end and kept
  end are char boundaries, with a minimum length per rule. So every `subview` in `replace_all` is proved, with no
  run-time boundary test. `match_home` names `h` and `b` in an `assert` so the prover takes their UTF-8 validity
  (R-6b-5a); the assert emits no code.
- `replace_all`: the output is at most 4x the input (rules 8-10), 2x (email), 1x (the others); each counter grows by
  at most the input length. `redact` takes texts up to 2^30 bytes (TEXT_LIMIT), so every pass stays under 2^37 and
  every counter under 2^42: no overflow.

## Gaps

None hit. LMAPAS-G1 does not apply (`home` is a plain `str`); LMAPAH-G1 was not needed (the i64 record entry result
is accepted on rs/rust and rs/llvm).
