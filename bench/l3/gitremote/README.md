# LMAP-ACV: git remote names (LMAP-AC re-ported in Rust shape)

Lair source, read only, at commit `dc75b4738`. `run.py` reads the four files with `git show` (or `--lair-copy DIR`), cuts
the judged ranges by line number and checks each range's sha256.

| Lair piece | Lines | Pruv / hand entry |
|---|---|---|
| `src/backend/github.ts` `reasonText` | 30 | `reason_text(str) -> String` |
| `src/backend/github.ts` `GhKind`, `classify` | 138, 143-155 | `classify(str) -> GhClass { kind: GhKind, reason: String }` |
| `src/backend/github.ts` `parseRemoteUrl` | 269-281 | `parse_remote_url(str) -> Option<Remote { host, owner, repo }>` |
| `src/backend/github-events.ts` `NAME_PART`, `repoParts` | 28, 75-79 | `repo_parts(str) -> Option<RepoParts { host, owner, name }>` |
| `src/backend/git-changes.ts` `stripUserInfo` | 238-240 | `strip_user_info(str) -> String` |
| `src/backend/worktrees.ts` `QUOTE_HEAD`, `branchSlug` | 215-226 | `branch_slug(str) -> String` |

Files: `root.pruv` (port), `hand/gitremote.rs` (hand Rust, written first), `judge.mjs` (Node on the TS ranges and a spec
copy), `harness.rs`, `run.py`.

## Shape

Bytes are `u8`, positions and counts are `usize`, "no match" is `Option`. Internal positions travel in named records
(`UrlSpan`, `RemoteSpan`, `PathParts`, `Span`, `QuoteHead { body, number: Option<Span> }`). There are no i64 codes, no
`-1` sentinels and no field-selector drivers. Packets (kind codes, hex text) exist only in `harness.rs`.

## Gaps

- **LMAPK-N1 and LMAPK-N2 are gone.** The record results and the `GhKind` field cross the entry on both back ends, so the
  per-field entries and the probe were removed.
- **LG-19, no NFKD.** `branchSlug` runs `normalize('NFKD')`. Pruv has no Unicode tables. The port is ASCII-only and the
  difference is KD-4, judged by spec.

## Not ported

| Row | Why |
|---|---|
| `classify` `reasonI18n` / `wire(...)` | UI translation keys, not behaviour. The judge stubs `wire`. |
| `branchSlug` `.replace(/^> ?/gm, '')` after the quote head | It only removes `>` and a space at line starts. Both are non-word bytes that `[a-z0-9]+` never keeps, and a line start always follows whitespace, so the slug cannot change. The skip is commented in `root.pruv`. |

## Intent / bug / accident

| Row | TS behaviour | Kind | Port / judge |
|---|---|---|---|
| intent | 3 non-blank lines, joined by space, cut at 300; kinds by keyword order; rate-limit stamp; remote forms https/http/ssh/scp, `.git` and trailing `/` dropped, 2 parts; NAME_PART 1-100, host 1-253; userinfo dropped after `scheme://`; quote-head issue number first, 5 words, 30 chars, hex/number words dropped, `task` fallback | intent | ported exactly, judged against the TS lines |
| KD-1 | `trim()`, `\s` and `toLowerCase()` are Unicode (NBSP, U+2028, U+3000, BOM; `İ`, `K` sign) | accident | ASCII only; the spec copy uses `[\t\n\v\f\r ]` and `[A-Z]` lower-casing |
| KD-2 | `/i` keyword tests and `/^https?:/i` | accident | without the `u` flag JS `/i` folds no non-ASCII letter to ASCII (`ſ`, `K` sign stay), so ASCII folding is the same; 0 cells, no spec edit |
| KD-3 | `.slice(0, 300)` counts UTF-16 units and can leave a lone high surrogate (an emoji at unit 299) | bug | the port cuts at 300 units but never splits a character; the spec copy drops a trailing lone high surrogate |
| KD-4 / LG-19 | `normalize('NFKD')` makes `ﬁ`, `Ａ`, `é` and `①` into ASCII words | accident (gap) | no NFKD; the spec copy removes the call |

The spec column differs from the TS column on 573 of 3258 cases (R 56, C 42, P 45, S 65, B 365). Both lanes match the spec
column on every case.

## Contracts

The pieces have byte-level contracts: classes, trim bounds, `cut_at` stays within 300 units on a character boundary,
`classify` never returns `Missing`, gives `Old` for a text starting "unknown flag" and `Other` for an empty one,
`parse_remote_url` returns three non-empty fields and `None` for a text without `/`, `repo_parts` pins the 253 / 100
bounds and one positive form, `dropped` pins the 6 hex / 4 digit rule, and `branch_slug` gives 1..30 bytes and `task`
(4 bytes) when there is no ASCII letter or digit. Positive per-form results of `parse_remote_url` and `strip_user_info`
are held by the judge, not by `ensures`.

## Structure

`run.py --only structure`: `root.pruv` and `hand/gitremote.rs` have the same 49 functions and 9 types in the same order,
and per function the same count of loops, `if`s, `match`es, string reservations, pushes and truncations. 0 differences.

## Results (2026-12-11, this shape)

- Cases (Mac): seed 1, 3258 cases (3232 generated as before plus 26 fixed). rs/rust and rs/llvm each show **0 unexplained
  differences**.
- Mutants (Mac, rs/rust): 15 of 15 killed. Rejected by the verifier (9): `cut_299`, `three_lines`, `stamp_t`, `host_253`,
  `name_100`, `drop_4`, `slug_30`, `kind_default`, `slug_trail`. Caught by the judge (6): `noaccess_404` (17 cases),
  `scp_len` (5), `dot_git` (51), `user_first_at` (114), `quote_nl` (15), `host_case` (31).
- Perf smoke (PC Linux, 20 cores, 1-minute load about 11 at the start, so not a quiet machine; median of 9 rounds, hand
  and Pruv alternating). Ratio is Pruv / hand. Allocations and peak heap are equal in every cell and max RSS is within
  1.0x. Smoke only, not a counted result.

| cell | rs/rust M (10k) | rs/rust L (200k) | rs/llvm M | rs/llvm L |
|---|---|---|---|---|
| classify | 0.694 | 0.685 | 0.723 | 0.754 |
| remote (parse + strip) | 0.906 | 0.898 | 0.861 | 0.851 |
| slug | 0.853 | 0.849 | 0.887 | 0.885 |

Run: `python3 bench/l3/gitremote/run.py [--only cases|mutants|structure|perf] [--lair-copy DIR]`.
