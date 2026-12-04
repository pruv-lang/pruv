# bench/l3/langhint (LMAP-S: browser languages and hints)

Lair source: /Users/spica4345/Projects/lair at commit 657ef63e1320da98ee1498670afb17dae220bfff (read only).

| Piece | Lair file:line | Here |
|---|---|---|
| `chromeAcceptLanguages(preferred)` | src/desktop/browser/accept-language.ts:5 | `pub fn chrome_accept_languages(preferred: Vec<String>) -> String` (real entry, R-6f-9) |
| `hostWithin(host, sites)` | src/shared/web-sources.ts:47 | `pub fn host_within(host: str, sites: Vec<String>) -> bool` (real entry, R-6f-9) |
| `parseAcceptCh(value)` + `HIGH_ENTROPY_HINT_NAMES` | src/desktop/browser/client-hints.ts:86, :10 | internal `fn parse_accept_ch(value: str) -> Vec<String>` + `pub fn parse_accept_ch_test` driver (LG-27) |

Files: `hand/langhint.rs` (hand Rust, written first), `root.pruv` (the port), `harness.rs`, `judge.mjs`, `run.py`.

## How to run

    python3 bench/l3/langhint/run.py                    # table check, cases, mutants, perf
    python3 bench/l3/langhint/run.py --only cases       # or mutants / perf
    # a lane without the Lair repo: a folder holding the three files under src/ at 657ef63e
    python3 bench/l3/langhint/run.py --lair-copy <dir>

`run.py` copies the judged Lair lines (asserted exactly, line by line, from `git show 657ef63e:<file>` or `--lair-copy`)
into `work/lair/{lang,hints,web}.ts` plus `spec_*.ts` (the KD-1 ASCII forms), so the Electron imports of those files are
not loaded. `judge.mjs` prints `<ts>\t<spec>` per case; the harness prints `<hand>\t<pruv>`; both must equal spec, and a
case where ts != spec is a KD-1 cell.

## Shape

Same structure in hand and Pruv: byte loops for the regexes, the `add` closure, `.includes` and `.some`; the same
helpers (`eq_lower`, `site_hit`, `push_lower`, `upper_subtag`, `lang_tag` returning `Tag { text, lang, parts }`, `add`,
`base_of`, `same_base`, `is_en`, `push_text`), the same allocation spots (`with_capacity` for the tag text, one `String`
per kept tag, `std::mem::replace` / `replace(inout ...)` to move `tag.text` out). File order differs only because
`root.pruv` puts the two `Vec<String>` entries after the `VEC ENTRIES` line (rs/llvm cut). Structure diff 0 (by hand,
function by function).

Shape notes:
- `lower_is(a, b)` is a bool fn so `eq_lower` / `site_hit` can state their result in a contract (an i64 fn with an `if`
  cannot be called in a contract); hand has the same fn.
- 2^40 guards on the join loops (GAPS "LMAPC note": element lengths of a `Vec<String>` are not summable in a contract,
  LG-14) and a 2^39 bound per language entry (`lang_tag` / `push_lower`); hand has the same lines. Unreachable in practice.
- `base_of(t: str, n)`: `subview` does not take a String field, so the field is passed to a `str` param.
- `parseAcceptCh`'s name set is a local `[str; 7]` table in TS order (LG-5 / LG-6: no module const table, no `str` `==`
  outside `string_eq`); `run.py` checks both tables against the TS `HIGH_ENTROPY_HINT_NAMES` (count and names, in order).

## Contracts

Exact: the byte classes, `lower` / `upper` / `lower_is`, `eq_lower`, `site_hit` (equal length and all bytes match after
ASCII lowering, or a `.` before a matching suffix), `upper_subtag`, `same_base`, `is_en`, `base_of`, `push_lower`
(length and prefix), `push_text`. `lang_tag`: parts / lang / text facts (0 parts -> empty text, 1 part -> lang is the
whole text, 2+ parts -> `-` at `lang`; empty raw -> 0 parts; one letter -> one part of length 1; one separator or space ->
0 parts). `add`: length +0 or +1, empty -> 1. None of these hold for an always-empty result.

Not pinned (gaps, rows below): the two entries' results (LG-14: no per-element facts of a `Vec<String>`; `host_within`
only has `!result || len(sites) > 0`) and `parse_accept_ch` (bounded `len(result) <= 7 * len(value) + 7`; the names are
not readable in a contract, LG-2 / LG-14), held by the judge and the table check.

## TS behaviour

- Intent: `_` -> `-`, empty parts dropped, base lower-cased, 2-letter / 3-digit subtags upper-cased, the pending base
  added when the next language differs and at the end, no duplicates, `en-US,en` appended when no `en` / `en-*` tag, `,`
  join, no q weights. `hostWithin`: exact or `.site` suffix after lowering the host. `parseAcceptCh`: known names only,
  lowered, first appearance order, no duplicates.
- Accidents kept (same in port, not KD): sites are compared as given (an upper-case site never matches); an empty site
  matches the empty host and any host ending in `.`; `parseAcceptCh` trims before it strips one `"` from each end, so
  `" sec-ch-ua-arch"` is not a name; a lone `"` becomes empty.
- KD-1 (accident, spec judge): JS `trim()` and `toLowerCase()` are Unicode (NBSP / U+3000 / U+FEFF trimmed, Kelvin sign
  U+212A lowered to `k`, `É` -> `é`, `İ` -> two units); the port uses ASCII. `spec_*.ts` replaces `raw.trim()`,
  `parts[0].toLowerCase()`, `part.trim()...toLowerCase()` and `host.toLowerCase()` by ASCII forms. `toUpperCase` is only
  reached after `/^([a-z]{2}|\d{3})$/i` matched, so it already sees ASCII.
- KD-2 (shape bound, untested): a language entry over 2^39 bytes is skipped and the joined text stops before 2^40 bytes.
- Bugs: none found.

## Gaps (GAPS.md ids)

- LG-27 (was the "LG-11 scope note"): `parseAcceptCh` returns a bare `Vec<String>`; not an entry result, so internal fn
  + `parse_accept_ch_test` driver (names joined, each followed by `;`).
- LG-14: no per-element contracts on `Vec<String>` (entry results unpinned, see Contracts).
- LG-2 / LG-5 / LG-6: name table as a local `[str; 7]`, compared with `eq_lower` loops (shape only, hand also loops).
- L-LG13: rs/llvm refuses `Vec<String>` params; `run.py` asserts the exact error (stage `codegen`, code
  `unsupported_type`, "host entry crate::host_within has owned collections in its signature, which have no C ABI"),
  builds the part above the `VEC ENTRIES` line and prints `wait` for the two entry cells.
- LMAPC note: the 2^40 guards above.

## Results (2026-12-04, Mac; the PC lanes answered busy, exit 91, three times)

- Table check: root.pruv 7 names == TS, hand 7 names == TS.
- Cases (seed 1, 3000 random per piece + boundaries): 9263 cases, 0 unexplained differences on rs/rust and rs/llvm;
  KD-1 1744 cells (A 1390, H 35, C 319) judged by spec; rs/llvm 6233 `Vec<String>` entry cells wait (L-LG13).
- Mutants: 13/13 killed (3 rejected by ensures: sep_underscore, site_dot, site_exact; 10 detected by cases).
- Perf (median of 9, Mac under load 17-34, so noisy; ratio Pruv / hand):

  | back end | cell | n=10000 | n=200000 | allocs Pruv/hand |
  |---|---|---|---|---|
  | rs/rust | parseAcceptCh driver | 1.001 | 0.912 | equal |
  | rs/rust | hostWithin | 1.073 | 1.227 | 0/0 |
  | rs/rust | chromeAcceptLanguages | 1.168 | 1.134 | equal |
  | rs/llvm | parseAcceptCh driver | 1.945 | 1.423 | +1 per non-empty result (harness copy) |

  An earlier run 1 minute before (load 33) gave rs/rust 0.93 / 1.24 / 0.93 (M) and 0.96 / 1.13 / 1.01 (L), rs/llvm
  1.21 / 1.14. rs/llvm's extra alloc and part of its time is the harness turning the owned byte buffer into a `String`
  (`into_string`, one copy per call). A quiet-lane perf rerun is carried.
