# LMAP-AC: git remote names

Lair source, read only, at commit `657ef63e1320da98ee1498670afb17dae220bfff` (`657ef63e`). `run.py` reads the blocks with
`git show 657ef63e:src/backend/<file>` (or `--lair-copy DIR`) and asserts each one occurs exactly once.

| Lair piece | Lines | Pruv / hand entry |
|---|---|---|
| github.ts `reasonText` | 27 | `reason_text(str) -> String` |
| github.ts `GhKind`, `classify` | 135, 140-152 | `classify_kind(str) -> i64` (missing 0, old 1, no-access 2, logged-out 3, rate-limit 4, other 5), `classify_reason(str) -> String` |
| github.ts `parseRemoteUrl` | 266-278 | `parse_remote_url_{host,owner,repo}(str) -> Option<String>` |
| github-events.ts `NAME_PART`, `repoParts` | 28, 75-79 | `repo_parts_{host,owner,name}(str) -> Option<String>` |
| git-changes.ts `stripUserInfo` | 238-240 | `strip_user_info(str) -> String` |
| worktrees.ts `QUOTE_HEAD`, `branchSlug` | 213-224 | `branch_slug(str) -> String` |

Files: `root.pruv` (port), `hand/gitremote.rs` (hand Rust, written first), `judge.mjs` (Node on the exact TS lines and a
spec copy), `harness.rs`, `run.py`.

## Gaps and the shape used

- **LMAPK-N1, record option result.** A `pub fn pr(raw: str) -> Option<Remote> ! alloc` entry is refused on rs/rust and
  rs/llvm at the type stage: `{"stage":"type","code":"entry_signature","message":"host entry crate::pr cannot have the type
  Option<crate::Remote> in the result"}`. `run.py` checks that exact error on both back ends every run. Moving a field out
  of a matched `Option<struct>` inside Pruv also fails (`foreign_move`, "move of a non-collection value"). So the port
  takes R-6f-8: one `Option<String>` entry per field over an internal field selector (`parse_remote(raw, field)`,
  `repo_part(repo, field)`); the host comes back lower-cased.
- **LMAPK-N2, GhKind.** `pub enum GhKind` exists in Pruv, but the entry returns its i64 code plus the reason text as a
  second entry, so a host can rebuild `{ kind, reason }`.
- **LG-19, no NFKD.** `branchSlug` runs `normalize('NFKD')`. Pruv has no Unicode tables. The port is ASCII-only and the
  difference is KD-4, judged by spec.
- **LG-27.** Does not apply: there is no `Vec<String>` result, so no LLVM half cells print `wait`. On rs/llvm, String
  results are `pruv_owned::PruvOwned<u8>` and Option<String> results are std. The whole module runs on both back ends.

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

The spec column differs from the TS column on 573 of 3232 cases (R 56, C 42, P 45, S 65, B 365). Both lanes match the spec
column on every case.

## Contracts

The pieces have byte-level contracts: classes, trim bounds, `cut_at` stays within 300 units on a character boundary,
`classify` returns kinds 1-5 and reason bounds, `host_part`/`name_part` pin 253/100, `dropped` pins the 6 hex / 4 digit
rule, and `branch_slug` gives 1..30 bytes and `task` (4 bytes) when there is no ASCII letter or digit. None of these hold
for an always-empty or always-error result. `parse_remote` and `strip_user_info` have positive per-form results pinned at
the helper level. At the entry level, the positive pins for these two are held by the judge, not by `ensures`.

## Structure

`root.pruv` and `hand/gitremote.rs` have the same functions in the same order. There are two expected differences. The hand
code has `at`/`sub` for i64 indexing in Rust. Pruv has `lower_is`/`hex_any`, which are used only in contracts. Diff 0
otherwise (`grep '^(pub )?fn'` on both).

## Results (2026-12-04)

- Cases on the Mac (PC lane busy, exit 91): seed 1, 3232 cases (boundaries plus 3000 random). rs/rust and rs/llvm each
  show **0 unexplained differences**, and the LMAPK-N1 probe was refused with the exact error on both.
- Mutants on the Mac, rs/rust: 12 of 12 killed. The verifier rejected 7 (`cut_299`, `three_lines`, `stamp_t`, `host_253`,
  `name_100`, `drop_4`, `slug_30`; contract or invariant failures). The judge caught `noaccess_404` (17
  cases), `scp_len` (5), `dot_git` (45), `user_first_at` (114) and `quote_nl` (15).
- Perf on a PC Linux lane (it passed the linuxrun cpu < 80% gate and was not otherwise checked as quiet). Median of 9
  rounds; ratio is Pruv / hand.

| cell | rs/rust M (10k) | rs/rust L (200k) | rs/llvm M | rs/llvm L |
|---|---|---|---|---|
| classify | 0.713 | 0.702 | 0.869 | 0.848 |
| remote (parse repo + strip) | 0.932 | 0.935 | 1.254 | 1.268 |
| slug | 0.839 | 0.855 | 1.190 | 1.157 |

Allocations are equal on rs/rust. rs/llvm adds about one allocation per String result. That comes from the harness copying
`PruvOwned<u8>` into a `String` at the boundary (`into_string`), not from the Pruv code.

Run: `python3 bench/l3/gitremote/run.py [--only cases|mutants|perf] [--lair-copy DIR]`.
