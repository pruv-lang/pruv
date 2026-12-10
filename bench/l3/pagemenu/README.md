# bench/l3/pagemenu (LMAP-DS, re-pinned and re-shaped by LMAP-ZB)

The Electron-free half of Lair `src/desktop/browser/page-menu.ts` at Lair commit **dc75b4738**, ported as hand Rust
(`hand/pagemenu.rs`) and as Pruv (`root.pruv`). The two have the same types and the same fns in the same order
(structure diff 0; `run.py` checks the fn names and order). LMAP-ZB moved the pin from 74dc1179: page-menu.ts is
byte-identical, the judged preview-tab.ts line only moved (l232 to l255), so the output is the same.

## Pieces

| Lair (dc75b4738) | entry | notes |
|---|---|---|
| `MENU_TEXT_LIMIT` l12, `HUMAN_BASIS_MS` l14, `LINK_LIMIT` l16 | `menu_text_limit() -> usize`, `human_basis_ms() -> i64`, `link_limit() -> usize` | constants given as fns |
| `humanBasisValid` l24-25 | `human_basis_valid(basis: Option<Basis>, doc, human_gen, now: i64) -> bool` | `basis !== null` is `Some`; `kind` is not read |
| `sameMenuLayout` l30-31 | `same_layout(a: ref MenuLayout, b: ref MenuLayout) -> bool` | `f64_abs(a - b) <= 0.001`, NaN is false as in JS |
| `webUrl` l49 | `web_url(str) -> bool` | `/^https?:\/\//i` as an ASCII case-insensitive byte prefix |
| `pageMenuFacts` l56-64 (link) | `link_kept(str) -> bool` | `linkURL && linkURL.length <= LINK_LIMIT` in UTF-16 units |
| `pageMenuFacts` l56-64 (selection) | `selection_range(str) -> Option<Span>` | `trim()` then `slice(0, MENU_TEXT_LIMIT)` as a byte range, `None` for an empty trim |
| `pageMenuFacts` l56-64 (whole) | `page_menu_facts(link_url, src_url, media_type, selection_text: str) -> Facts` | `Facts { link, link_web, image, has_image: bool, selection: Option<Span> }`; the host slices the selection once |
| `PREVIEW_PAGE_MENU_ITEMS` (src/shared/preview-tab.ts l255) | `enum MenuItem` (11 variants, same order), `menu_rank(MenuItem) -> usize` | |
| `pageMenuItems` l67-80 | `page_menu_items(facts: ref Facts, state: NavState) -> Vec<MenuItem>` | |

Not ported: `popupEditMenu` (Electron `Menu`), `layoutKey`, `MENU_SCROLL_EXPRESSION`, the `PageMenuRecord` assembly
and i18n. Lone surrogates stay host-side (a `str` is UTF-8).

## Units and text

- Texts are UTF-8 bytes. UTF-16 units come from lead bytes (`width`: a continuation byte 0, a 4-byte lead 2, else 1).
- `trim()` is the exact JS WhiteSpace + LineTerminator set as a byte table. `space_at` is copied unchanged from
  bench/l3/tailtext. `space_before` is the same table read from the end. So trim needs no KD row: U+0085 and U+180E
  are kept, U+FEFF is trimmed.
- `link_kept`: at most 4,096 bytes is always kept. Past that, the units are counted, stopping early once past the
  limit.

## Contracts (root.pruv)

- **Constants:** exact.
- **`human_basis_valid`:** exact (`None` gives false). `basis.at` and `now` are JS safe integers (requires).
- **`same_layout`:** unequal int fields give false; equal ints and equal finite factors give true.
- **`web_url`:** an exact byte formula.
- **`link_kept`:** empty gives false; 1..=4096 bytes gives true; exact for all-ASCII text.
- **`selection_range`:** a span is ordered and inside the text; empty gives `None`; printable ASCII gives the exact span.
- **`page_menu_facts`:** empty link gives no link; a 1..=4096-byte link is kept; `link_web` implies `link`; `image`
  implies `has_image`; empty selection text gives no selection. The `mediaType` test is not in a contract
  (`string_eq` is refused there: LMAPBZ-C1); the cases check it.
- **`menu_rank`:** at most 10, exact for the first two and last three items.
- **`page_menu_items`:** at least three items; the last three are `Reload`, `Find`, `Inspect`; with a link, the first
  item is `LinkNewTab` when it is a web link, else `LinkCopy`. The exact length and the ascending order that the i64-code
  version stated are no longer contracts; the cases compare whole lists.

## TS behaviour classified

| row | TS behaviour | class | port |
|---|---|---|---|
| KD-1 | `slice(0, 10000)` cutting inside a surrogate pair keeps a lone high surrogate (U+FFFD once encoded) | accident | spec drops it: the cut stops before the astral char. Judged by the spec column of `judge.mjs`. Reachable only with > 9,999 units before an astral char (64 of 14,424 cases) |
| — | `trim()` set incl. U+FEFF, without U+0085 / U+180E | intent (language) | exact table, no KD |
| — | `/i` without `u` folds no non-ASCII char onto ASCII (U+017F `ſ`, U+212A `K` are not `s` / `k`) | intent | ASCII-only `lower` |
| — | NaN factor ⇒ layouts differ | intent | same f64 compare |

## same_layout on rs/llvm

`same_layout` takes two records with an f64 field. It compiles and verifies on rs/llvm and matches the judge in every
case. Its rs/llvm cell stays off the gate (LMAPBT-G1 / LG-26).

## Results (LMAP-ZB, at the commit of this folder)

- **Judge:** 14,424 cases (13,421 generated: boundaries + 6,000 random, seed 1; 1,003 fixed: control characters,
  quote / backslash / separator chars, empty texts, media-type near misses, limit-length links, special factors, null
  basis) give **0 unexplained differences** on hand, rs/rust and rs/llvm. The spec column differs from the TS in 64
  cases (KD-1).
- **Mutants:** all 35 killed (23 rejected by the verifier, 12 detected by the cases).
- **Perf, smoke:** Linux PC lane, 11 alternating rounds, tree 41833bcc + LMAP-ZB. Ratio = Pruv / hand time:

  | cell | rs/rust | rs/llvm |
  |---|---|---|
  | selection_range M 1,000 B ×10,000 | 0.81 | 0.79 |
  | selection_range L 100,000 B ×1,000 | 0.80 | 0.80 |
  | link_kept M 1,000 B | 1.11 | 1.14 |
  | link_kept L 100,000 B | 1.00 | 1.01 |
  | web_url M | 1.01 | 1.01 |
  | web_url L | 1.01 | 1.01 |
  | page_menu_facts M | 0.80 | 0.84 |

  Allocations and peak heap are 0 in every lane; max RSS is not over hand. Cells over 1.0x have GAPS rows
  LMAPZB-P1..P8. This is a smoke only, not a measurement.

## How to run

```
PRUVC_RS=/path/to/pruvc python3 bench/l3/pagemenu/run.py            # structure, cases, mutants, perf
python3 bench/l3/pagemenu/run.py --only cases|mutants|perf [--seed N] [--random N] [--rounds N] [--cells M,L]
python3 bench/l3/pagemenu/run.py --lair-copy DIR   # DIR holds src/shared/preview-tab.ts and
                                                   # src/desktop/browser/page-menu.ts at dc75b4738 (no Lair repo)
```

Needs Node (≥ 22.6 type stripping) for `judge.mjs`. The Lair checkout is `LAIR_REPO` (default `~/Projects/lair`). The
run asserts each judged Lair line range at dc75b4738 by line number and sha256. Build output goes to `work/` (ignored).

## Perf (PC Linux, REMEAS-5, K=5; history, measured on the 74dc1179 i64-code shapes)

Measured 2026-12-05/06, tree a7aae6ab, `bench/l3` perf mode of run.py, 15 rounds where the harness takes a round count; WSL 1-min load 1.1-1.2 at run start. Ratio = Pruv / hand,
median (min-max) of the per-run ratios. 

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | link cell=L | 0.998 (0.995-1.006) | noise band (under median) |
| rs/rust | sel cell=L | 0.808 (0.798-0.810) | at or under hand |
| rs/rust | web cell=L | 0.920 (0.900-0.920) | at or under hand |
| rs/rust | link cell=M | 1.112 (1.110-1.136) | over hand in every run |
| rs/rust | sel cell=M | 0.815 (0.805-0.816) | at or under hand |
| rs/rust | web cell=M | 0.906 (0.895-0.907) | at or under hand |
| rs/llvm | link cell=L | 1.003 (1.000-1.006) | noise band (over median) |
| rs/llvm | sel cell=L | 0.803 (0.797-0.813) | at or under hand |
| rs/llvm | web cell=L | 0.910 (0.899-0.921) | at or under hand |
| rs/llvm | link cell=M | 1.113 (1.113-1.114) | over hand in every run |
| rs/llvm | sel cell=M | 0.819 (0.807-0.836) | at or under hand |
| rs/llvm | web cell=M | 0.907 (0.896-0.919) | at or under hand |
