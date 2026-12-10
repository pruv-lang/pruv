# LMAP-AZ / LMAP-AAB: diagnostics redaction (Lair @ dc75b4738)

`redact(text, home)` masks cookie headers, secret shapes, emails and user folder paths in diagnostic text and counts
each kind (`src/backend/diagnostics.ts`). Hand Rust first (`hand/diagredact.rs`), Pruv in the same structure
(`root.pruv`), contracts pin the boundaries. Node runs the Lair lines as the judge.

## Pieces (Lair commit dc75b4738)

| Lair source | lines | Port (hand and root.pruv, same order) |
|---|---|---|
| `src/backend/diagnostics.ts` `REDACTED` / `EMAIL` / `HOME` | 11-14 | three const fns `redacted`, `email`, `home_mark` (LMAPAL-G2) |
| same file, `Redactions` | 47 | `struct Redactions { secrets, emails, paths: i64 }` (LMAPAAB-G1) |
| `redact` (doc comment, signature, cookie pass, 8 secret regexes, Bearer/Basic, query, name=value, email, homes, user folders) | 249-280 | `enum Rule` / `Class` / `Rest`, `struct Hit`, class helpers, one `match_*` per regex (`-> Option<_>`), `match_at`, `replace_all`, `units_over_one`, `slash_home`, entry `redact -> Redacted` |

The judge runs 37 lines in 3 ranges, each asserted by line number and sha256 against the file at dc75b4738, plus one
appended line exporting the three marks. `homedir()` is never evaluated (every case passes `home`), so `node:os` is
not loaded.

`home` is a plain `str` entry param: the `homedir()` default is filled on the host side. The result is one record,
`Redacted { text: String, redactions: Redactions }`, as in TS. The counters are i64, not usize, because rs/llvm refuses
a record result with small-int fields next to a `String` (LMAPUS-L1; LMAPAAB-G1).

bench/l3/logline and bench/l3/sharecopy hold copies of this port's LMAP-AZ form (Lair 5a1b2e62, Pruv 396c5c76); they
did not move with LMAP-AAB.

## How the regexes are ported

Each global `replace` is `replace_all(t, rule, home, inout c)`: try `match_at(rule)` at every byte from left to right,
on a match push the text before it and the replacement and go on from the match end (JS `lastIndex`), count the
matches of that pass, add them to the rule's counter. The passes run in the TS order: the cookie header, 8 secrets,
Bearer/Basic, query, name=value (all `secrets`), email (`emails`), the homes then the user folders (`paths`).

- `\b` and `/i` without the `u` flag are ASCII: a non-ASCII byte is never a word char and never folds to ASCII.
  So `Baſic` (U+017F) and `?toKen=` (U+212A Kelvin) do not match, as in Node (pinned cases).
- `\s` is the exact JS set (`space_len`): U+0009-000D, U+0020, U+00A0, U+1680, U+2000-200A, U+2028, U+2029,
  U+202F, U+205F, U+3000, U+FEFF. Near misses U+0085, U+180E, U+200B, U+2060 are pinned as not white space.
  Negated classes (`[^&\s"'<>#]` etc.) take every non-ASCII char that is not JS white space.
- Backtracking, rule by rule (written next to each `match_*`): the optional `ant-|proj-|...` prefix is made of class
  chars, so `sk-` + one class run of 16 or more is the same language; hex `{32,}\b` matches only whole runs; the
  name rule's `$1` is always the whole `[A-Za-z0-9_.-]` run from the start (keyword chars are run chars and `$2` can
  only start after the run); email backtracks the domain run to its last `.` followed by two or more letters.
- Cookie header (`Rule::Cookie`, first pass): optional `set-` and `cookie:` folded in ASCII, not right after a name
  char (`[A-Za-z0-9_.-]`); spaces and tabs only after the colon are kept; the value runs to CR or LF (so U+2028 and
  other controls are part of it, as in `[^\r\n]`).
- Replacements: `$1<redacted>` (cookie), `$1 <redacted>` (Bearer), `$1<redacted>` (query, `$1` includes the `=`), `$1$2<redacted>` (name),
  `<email>`, `~` (home), `<home>` (user folders).
- Homes: `new Set([home, home.replace(/\\/g, '/')])`, `.length > 1` in UTF-16 units (`units_over_one`, a 4-byte char
  is two), sorted by length. The two have the same length, so the stable sort keeps `home` first and the slash form
  next when it differs. The escaped literal is followed by the lookahead `(?![A-Za-z0-9._-])`.

## Run

```
python3 bench/l3/diagredact/run.py --only cases             # judge (Node 26) vs hand and Pruv, rs/rust and rs/llvm
python3 bench/l3/diagredact/run.py --only mutants           # 34 root.pruv mutants on rs/rust
python3 bench/l3/diagredact/run.py --only structure         # fns, types, per-fn loops and string allocations
python3 bench/l3/diagredact/run.py --only perf --rounds 9   # M (64 KB log) and L (4 MB log) vs hand
```

`cases` needs Node 26 and the Lair repo (`$LAIR_REPO`, default `~/Projects/lair`), or `--lair-copy DIR` holding
`src/backend/diagnostics.ts` at dc75b4738. `--hand-both` puts the hand in the Pruv column (judge check of the hand
alone). Outputs go to `work/` (ignored). Every run also runs the structure check. The `C` case compares the three
marks with the TS literals.

## TS behaviour rows

| row | kind | what | judged by |
|---|---|---|---|
| A-1 | accident (kept) | The query pass leaves `?token=<redacted>`; the name pass then matches `token=<redacted>` again (`<redacted>` is in `[^\s,;&"']+`) and replaces it with the same text, so one query secret counts **2** in `secrets` (`?token=abc` -> `secrets: 2`). The port runs the same passes in the same order, so it counts 2 too. | lair.ts itself |
| A-2 | accident (kept) | Masks feed later passes: `key=sk-...` is masked by the `sk` pass, then the name pass masks `key=<redacted>` once more (2 secrets). `/Users/a@b.cc/x` loses the email first, so the path pass sees `/Users/<email>/x`. Same order, same result. | lair.ts itself |
| I-1 | intent | Homes are replaced only where no name char follows (`/Users/ann` vs `/Users/anna`), as the comment says; `/Users/anna` then falls to the user-folder rule (`<home>`). | lair.ts itself |
| B-1 | none | Lone surrogates cannot occur: a Rust / Pruv `str` is valid UTF-8, so the cases never hold them. Out of scope, not a difference. | - |

No KD rows: every rule is ported with the JS meaning (`\s` set, ASCII `\b` and `/i`), so there is no spec.ts and no
spec judge. No bug rows found.

## Results (2026-12-10)

- Source: 37 lines in 3 ranges match dc75b4738.
- Cases (PC Linux): 7059 = 6749 generated (seed 1) + 310 fixed (every U+0000-U+001F in text and home, empty and
  one-char homes, cookie prefixes, line ends, gaps, values, double headers, near misses). rs/rust: **0 unexplained
  differences**; rs/llvm: **0 unexplained differences**.
- Mutants (rs/rust): 34 of 34 detected by cases (25 carried over + 9 for the cookie pass).
- Structure: 37 fns and 6 types, same names and members in the same order, same loops and string allocations. Diff 0.

### Perf (smoke, PC Linux, 20 cpus, load under 1, 9 alternating rounds, median; ratio = Pruv / hand)

| lane | rs/rust M | rs/rust L | rs/llvm M | rs/llvm L |
|---|---|---|---|---|
| time, `redact` | 0.894 | 0.869 | 1.100 | 1.075 |
| allocs per round (Pruv = hand) | 1024 | 16 | 1024 | 16 |
| peak heap bytes (Pruv = hand) | 129918 | 8304722 | 129918 | 8304722 |

M is 64 KB of a runtime log (cookie header, keys, Bearer, query token, JSON apiKey, email, home and other user
folders, hex id, Korean text, Windows path) run 64 times per round; L is 4 MB once. The two rs/llvm time cells are
over 1.0x and open (LMAPAAB-P1, P2). The cause was not isolated.

## Contracts

- `redacted` / `email` / `home_mark`: result length 10 / 7 / 6 (the bytes are judged by the `C` case).
- `space_len`: 0..3, a 1 is ASCII, 2-3 start at a lead byte, and the end is a char boundary. `skip_space`,
  `rest_end`: the end is a char boundary. `run_end`: a non-empty run ends after an ASCII byte.
- Each `match_*`: no match, or a match starting at an ASCII byte (`match_home`: a char boundary) whose end and kept
  end are char boundaries, with a minimum length per rule. So every `subview` in `replace_all` is proved, with no
  run-time boundary test. `match_home` names `h` and `b` in an `assert` so the prover takes their UTF-8 validity
  (R-6b-5a); the assert emits no code.
- `match_cookie`: the kept end is at least 7 bytes past the start.
- `replace_all`: a pass takes at most 2^39 bytes (PASS_LIMIT), and the rules that can grow the text (cookie, Bearer,
  query, name, email) at most 2^38 (GROW_LIMIT). The output is at most 4x the input (cookie, Bearer, query, name),
  2x (email), 1x (the others); each counter grows by at most the input length.
- `redact` takes texts up to 2^30 bytes (TEXT_LIMIT), and every counter ends in `0..=2^44` (COUNT_LIMIT).

## Gaps

- LMAPAAB-G1: `Redactions` fields are i64 where the hand would use usize (LMAPUS-L1: rs/llvm refuses a record result
  with small-int fields next to a `String`).
- Perf cells over 1.0x have their own GAPS rows (work/lgapplan/GAPS.md).
