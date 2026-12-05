# bench/l3/pagemenu (LMAP-DS)

The Electron-free half of Lair `src/desktop/browser/page-menu.ts` at Lair commit **74dc1179**, ported as hand Rust
(`hand/pagemenu.rs`) and as Pruv (`root.pruv`). The two have the same fns in the same order (structure diff 0, checked
by `run.py`).

## Pieces

| Lair (74dc1179) | entry | notes |
|---|---|---|
| `MENU_TEXT_LIMIT` l12, `HUMAN_BASIS_MS` l14, `LINK_LIMIT` l16 | `menu_text_limit()`, `human_basis_ms()`, `link_limit()` | constants given as fns |
| `humanBasisValid` l24-25 | `human_basis_valid(present, basis_doc, basis_gen, basis_at, doc, human_gen, now: i64) -> i64` | `basis !== null` is `present`; `kind` is not read |
| `sameMenuLayout` l30-31 | `same_layout(ax, ay, aw, ah, bx, by, bw, bh: i64, factor_a: f64, factor_b: f64) -> i64` | `f64_abs(a - b) <= 0.001`, NaN is false as in JS |
| `webUrl` l49 | `web_url(str) -> i64` | `/^https?:\/\//i` as an ASCII case-insensitive byte prefix |
| `pageMenuFacts` l56-64 (link) | `link_kept(str) -> i64` | `linkURL && linkURL.length <= LINK_LIMIT` in UTF-16 units |
| `pageMenuFacts` l56-64 (selection) | `selection_range(str) -> i64` | `trim()` then `slice(0, MENU_TEXT_LIMIT)` as a byte range `start * 2^32 + end`, -1 for none |
| `pageMenuItems` l67-80 | `page_menu_items(has_link, link_web, has_image_url, has_image, has_selection, can_back, can_forward, human_download: i64) -> Vec<i64>` | codes in `PREVIEW_PAGE_MENU_ITEMS` order (src/shared/preview-tab.ts l232): link-new-tab 0 … inspect 10 |

The host (here `harness.rs`) composes the facts: `has_image` = mediaType `image`, `has_image_url` = has_image &&
`web_url(src)`, `link_web` = `web_url(link)` when kept, `has_selection` = `selection_range >= 0`. It also slices the
selection once.

Not ported: `popupEditMenu` (Electron `Menu`), `layoutKey`, `MENU_SCROLL_EXPRESSION`, the `PageMenuRecord` assembly
and i18n.

## Units and text

- Texts are UTF-8 bytes. UTF-16 units come from lead bytes (`width`: a continuation byte 0, a 4-byte lead 2, else 1).
- `trim()` is the exact JS WhiteSpace + LineTerminator set as a byte table. `space_at` is copied unchanged from
  bench/l3/tailtext. `space_before` is the same table read from the end. So trim needs no KD row: U+0085 and U+180E
  are kept, U+FEFF is trimmed.
- `link_kept`: at most 4,096 bytes is always kept. Past that, the units are counted, stopping early once past the
  limit.

## Contracts (root.pruv)

- **Constants and `human_basis_valid`:** exact.
- **`same_layout`:**
  - the result is 0/1;
  - unequal int fields ⇒ 0;
  - equal finite factors ⇒ 1.
- **`web_url`:** an exact byte formula.
- **`link_kept`:**
  - the result is 0/1;
  - empty ⇒ 0;
  - 1..=4096 bytes ⇒ 1;
  - exact for all-ASCII text.
- **`selection_range`:**
  - the result is ≥ -1;
  - empty ⇒ -1;
  - printable ASCII ⇒ the exact range.
- **`page_menu_items`:**
  - the exact length;
  - codes are in 0..=10, strictly ascending;
  - the last three are 8, 9, 10;
  - `has_link == 1 ⇒ result[0] == 1 - link_web`.

## TS behaviour classified

| row | TS behaviour | class | port |
|---|---|---|---|
| KD-1 | `slice(0, 10000)` cutting inside a surrogate pair keeps a lone high surrogate (U+FFFD once encoded) | accident | spec drops it: the cut stops before the astral char. Judged by the spec column of `judge.mjs`. Reachable only with > 9,999 units before an astral char (63 of 13,421 generated cases) |
| — | `trim()` set incl. U+FEFF, without U+0085 / U+180E | intent (language) | exact table, no KD |
| — | `/i` without `u` folds no non-ASCII char onto ASCII (U+017F `ſ`, U+212A `K` are not `s` / `k`) | intent | ASCII-only `lower` |
| — | NaN factor ⇒ layouts differ | intent | same f64 compare |

## same_layout on rs/llvm

`same_layout` takes two f64 params. It compiled and verified on rs/llvm, and it matches the judge in every case.
Its rs/llvm cell still stays off the gate (LMAPBT-G1 / LG-26). No entry puts an f64 param next to `[i64]`.

## Results (at the commit of this folder)

- **Judge:** 13,421 generated cases (boundaries + 6,000 random, seed 1) give **0 unexplained differences** on rs/rust
  and rs/llvm. The spec column differs from the TS in 63 cases (KD-1).
- **Mutants:** all 30 killed.
  - 22 are rejected by the verifier (ensures).
  - 8 are detected by the cases.
  - 0 survive.
- **Perf, smoke, loaded:** Linux PC lane, 11 rounds, load ~60% cap. Ratio = Pruv / hand. The cells:

  | cell | rs/rust | rs/llvm |
  |---|---|---|
  | selection_range M 1,000 B ×10,000 | 0.82 | 0.80 |
  | selection_range L 100,000 B ×1,000 | 0.82 | 0.78 |
  | link_kept M 1,000 B | 1.13 | 1.11 |
  | link_kept L 100,000 B | 1.00 | 1.02 |
  | web_url M | 0.91 | 0.93 |
  | web_url L | 0.92 | 0.93 |

  No cell reaches 1.5x hand. Allocations are 0 per round in every lane. This is a smoke only, not a measurement.

## How to run

```
PRUVC_RS=/path/to/pruvc python3 bench/l3/pagemenu/run.py            # structure, cases, mutants, perf
python3 bench/l3/pagemenu/run.py --only cases|mutants|perf [--seed N] [--random N] [--rounds N] [--cells M,L]
python3 bench/l3/pagemenu/run.py --lair-copy DIR   # DIR holds src/shared/preview-tab.ts and
                                                   # src/desktop/browser/page-menu.ts at 74dc1179 (no Lair repo)
```

Needs Node (≥ 22.6 type stripping) for `judge.mjs`. The run asserts each judged Lair line range against 74dc1179 by
line number, first line and hash. Build output goes to `work/` (ignored).

## Perf (PC Linux, REMEAS-5, K=5)

Measured 2026-12-05/06, tree a7aae6ab, `bench/l3` perf mode of run.py, 15 rounds where the harness takes a round count; WSL 1-min load 1.1-1.2 at run start. Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These numbers replace the earlier ones above.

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
