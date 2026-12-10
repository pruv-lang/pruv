# bench/l3/langhint (LMAP-S / LMAP-ADC: browser languages and hints)

Lair source: /Users/spica4345/Projects/lair at commit dc75b4738 (read only).

| Piece | Lair file:line | Here |
|---|---|---|
| `chromeAcceptLanguages` | src/desktop/browser/accept-language.ts:5-32 | `pub fn chrome_accept_languages(preferred: Vec<String>) -> String` |
| `hostWithin` | src/shared/web-sources.ts:47-50 | `pub fn host_within(host: str, sites: Vec<String>) -> bool` |
| `parseAcceptCh` + `HIGH_ENTROPY_HINT_NAMES` | src/desktop/browser/client-hints.ts:86-93, :10-18 | `pub fn parse_accept_ch(value: str) -> Vec<String>` |

Files: `hand/langhint.rs` (hand Rust, written first), `root.pruv` (the port), `harness.rs`, `judge.mjs`, `run.py`.

## How to run

    python3 bench/l3/langhint/run.py                    # structure, table check, cases, mutants, perf
    python3 bench/l3/langhint/run.py --only cases       # or mutants / perf / structure
    # a lane without the Lair repo: a folder holding the three files under src/ at dc75b4738
    python3 bench/l3/langhint/run.py --lair-copy <dir>

`run.py` cuts the judged ranges from `git show dc75b4738:<file>` (or `--lair-copy`), asserts each by line numbers and
sha256, and writes them to `work/lair/{lang,hints,web}.ts` plus `spec_*.ts` (the KD-1 ASCII forms, made by regex edits
with asserted hit counts). No Lair line is committed here. `judge.mjs` prints `<ts>\t<spec>` per case; the harness
prints `<hand>\t<pruv>`; both must equal spec, and a case where ts != spec is a KD-1 cell. One `harness.rs` serves
rs/rust and rs/llvm.

## Shape

Hand and Pruv have the same 21 fns and the same type in the same file order: u8 bytes, usize positions and counts,
`lang_tag -> Option<Tag { text, lang, parts }>` (None for no part), `parse_accept_ch -> Vec<String>`. `run.py` checks
fns, types and per-fn loops / reservations / pushes / appends (structure diff 0).

Language-forced spellings (same structure):
- `Some(some) => { let mut tag: Tag = move some; .. }`: no `mut` in a pattern; the hand writes the same two lines.
- `i64(..)` on usize arguments of `subview` / `string_with_capacity` / `eq_range` (LMAPAAG-G1) and on the
  `string_push_char` code point (hand: `as char`).
- `same_base` calls `eq_range` (hand: slice `==`).
- `lower_is(a, b)` is a bool fn so `eq_lower` / `site_hit` can state their result in a contract; hand has the same fn.
- `base_of(t: str, n)`: `subview` does not take a String field, so the field is passed to a `str` param.
- `parseAcceptCh`'s name set is a local `[str; 7]` table in TS order (LG-5 / LG-6: no module const table, no `str` `==`
  outside `string_eq`), walked with `while i < 7`; `run.py` checks both tables against the TS names, in order.
- 2^40 guards on the join loop (GAPS "LMAPC note": element lengths of a `Vec<String>` are not summable in a contract,
  LG-14) and a 2^39 bound per language entry (`lang_tag` / `push_lower`); hand has the same lines.

## Contracts

Exact: the byte classes, `lower` / `upper` / `lower_is`, `eq_lower`, `site_hit` (equal length and all bytes match after
ASCII lowering, or a `.` before a matching suffix), `upper_subtag`, `same_base`, `is_en`, `base_of`, `push_lower`
(length and prefix), `push_text`. `lang_tag`: a result has at least one part and a text no longer than `raw`; 1 part ->
`lang` is the whole text; 2+ parts -> `-` at `lang`; empty raw -> None; one letter -> one part of length 1; one
separator or space -> None. `add`: length +0 or +1, empty -> 1. None of these hold for an always-empty result.

Not pinned (gaps, rows below): the two `Vec<String>`-param entries' results (LG-14; `host_within` only has
`!result || len(sites) > 0`) and `parse_accept_ch` (bounded `len(result) <= 7 * len(value) + 7`; the names are not
readable in a contract, LG-2 / LG-14), held by the judge and the table check.

## TS behaviour

- Intent: `_` -> `-`, empty parts dropped, base lower-cased, 2-letter / 3-digit subtags upper-cased, the pending base
  added when the next language differs and at the end, no duplicates, `en-US,en` appended when no `en` / `en-*` tag, `,`
  join, no q weights. `hostWithin`: exact or `.site` suffix after lowering the host. `parseAcceptCh`: known names only,
  lowered, first appearance order, no duplicates.
- Accidents kept (same in port, not KD): sites are compared as given (an upper-case site never matches); an empty site
  matches the empty host and any host ending in `.`; `parseAcceptCh` trims before it strips one `"` from each end, so
  `" sec-ch-ua-arch"` is not a name; a lone `"` becomes empty.
- KD-1 (accident, spec judge): JS `trim()` and `toLowerCase()` are Unicode (NBSP / U+3000 / U+FEFF trimmed, Kelvin sign
  U+212A lowered to `k`, `É` -> `é`, `İ` -> two units); the port uses ASCII. `spec_*.ts` replaces every `.trim()`
  (2 hits) and `.toLowerCase()` (3 hits) by ASCII forms. `toUpperCase` is only reached after the ASCII subtag test.
- KD-2 (shape bound, untested): a language entry over 2^39 bytes is skipped and the joined text stops before 2^40 bytes.
- Bugs: none found.

## Gaps (GAPS.md ids)

- LG-27: lifted (PLAN-204 r1): `parse_accept_ch -> Vec<String>` is the entry; the joined-text driver is gone.
- L-LG13: lifted (PLAN-203 r1, PLAN-204 r1): `Vec<String>` params build on rs/llvm; all three entries run on both.
- LG-14: no per-element contracts on `Vec<String>` (entry results unpinned, see Contracts).
- LG-2 / LG-5 / LG-6: name table as a local `[str; 7]`, compared with `eq_lower` loops (shape only, hand also loops).
- LMAPC note: the 2^40 / 2^39 guards above.

## Results (2026-12-11)

- Source: 49 lines of 3 files match dc75b4738 (number, sha256). Table check: root.pruv and hand 7 names == TS.
  Structure diff vs hand: 0 (21 fns, 1 type).
- Cases (seed 1, 3000 random per piece + boundaries + 17 fixed): 9280 cases (A 3056, H 3189, C 3035), 0 unexplained
  differences on rs/rust and rs/llvm; KD-1 1744 cells (A 1390, H 35, C 319) judged by spec. No cell waits.
- Mutants: 15/15 killed (6 rejected by ensures: sep_underscore, site_dot, site_exact, skip_empty, tag_none_one,
  subtag_two_digits; 9 detected by cases).
- Perf smoke (PC Linux, K=3 alternating processes x 9 rounds; time ratio Pruv / hand; M n=10000, L n=200000):

  | back end | cell | time M | time L | allocs, peak heap |
  |---|---|---|---|---|
  | rs/rust | parse_accept_ch | 0.982 | 1.014 | equal |
  | rs/rust | host_within | 0.984 | 0.994 | equal |
  | rs/rust | chrome_accept_languages | 0.941 | 0.945 | equal |
  | rs/llvm | parse_accept_ch | 0.935 | 0.961 | equal |
  | rs/llvm | host_within | 1.065 | 1.091 | equal |
  | rs/llvm | chrome_accept_languages | 0.810 | 0.811 | equal |

  Max RSS 1.000x - 1.002x. Cells over 1.0x: GAPS LMAPADC-P1..P5.
