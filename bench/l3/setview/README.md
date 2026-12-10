# LMAP-IM · Settings view tables and search

The hand Rust port is in `hand/setview.rs`. `root.pruv` uses the same table walks, byte loops, borrowed inputs, and output vector construction. The reference is Lair commit `dc75b4738` (`dc75b47387aa08588e86098859d61bbf3e1d59a4`).

| Lair source and lines | Port |
| --- | --- |
| `settings-view.ts` 93, 95, 100–105, 788–793 | Host target table, page aliases, TOC gate, normalization and TOC membership |
| `settings-view.ts` 125–129, 131–151, 153–166 | Recovery, model and Git row keys and title/words selection |
| `settings-view.ts` 378, 379, 382, 997–1013 | Dictation and participant tables and one-pass `search_filter` |
| `settings-view.ts` 1035–1044, 1052 | Account result order and all-words match |
| `settings-catalog.ts` 17–55, 82–87, 91–92, 94–134 | `SETTING_IDS` order (34 ids), value lists, the `def` metadata table and ID membership |

## Host inputs and results

The host supplies the flattened TOC page list, the INDEX items, row visibility, per-window flags and localization text. DOM, `buildToc`, `tocFor` and translation lookups remain in the host. The host constructs the search haystack by joining title and words with a space. JavaScript `toLowerCase()`, query trim, `/\s+/` splitting, and empty-token removal run in the host for the relevant inputs. The port receives the completed haystack and the preprocessed word vectors.

- `normalize_page(page, toc_pages) -> Option<Alias>`: `None` means the input page stands; `Alias` is `General`, `McpSkills`, `DataAbout` or `Remote`. `page_target` returns true for host and false for device. TOC membership first resolves the requested alias, then scans the host's TOC.
- A missing row, detail or search key is the empty string (`Option<str>` parameters are refused, LMAPUZ-G1). `has_title` models the truthiness of a literal title. Model and Git translations are assumed nonempty.
- `title_key -> TitleKey` and `words_key -> WordsKey` name the translation the host must look up. `Git`, `Model` and `Recovery` carry which row. The host selects the part-specific translation, including the six concatenated strings for `ConversationColor` words. `WordsKey::WebNotify(after_words)` appends the web notification label to the normal words (true) or to the empty string (false), including the separator in both cases.
- `search_filter(items: Vec<Item>, flags: Flags) -> Vec<usize>`: `Item { page, row, mode: Mode, hidden }`; `Flags` holds the window flags, resolved feature flags and whether migrate is in the TOC. It returns kept positions in input order.
- `account_first(found: Vec<Found>, words, known) -> Vec<usize>`: `Found { row, detail }` in result order, up to 1,048,575 entries to keep even the duplicate-parent output bound within the Pruv vector size limit. It preserves Lair's behavior for repeated parents and for details without a matching parent. Comparing a row against the `row-` prefix and detail bytes avoids constructing temporary row strings in either port.
- `setting_index(s) -> Option<usize>` is the position in `SETTING_IDS`. The getters require `index < 34` (the host passes table positions) and return `Scope`, `Apply`, `Kind`, `SettingPage`, the row id as `String` (empty when the setting has none; a `'static str` result from a literal table is refused, LMAPPLAN136-G2), `Option<Values>` (which value list) and `Option<Dynamic>`.

## Run

Use Node with `node:module.stripTypeScriptTypes`, Rust, Clang and the Pruv compiler dependencies. The runner reads the pinned Lair files via `git show` from `LAIR_REPO` (default `~/Projects/lair`). For a machine without Lair, put the two full pinned files at their relative paths `src/renderer/settings-view.ts` and `src/shared/settings-catalog.ts` under a directory and pass `--lair-copy DIR`. The judge asserts the sha256 prefix of every judged line range and evaluates those slices with host stubs. The repository holds no Lair text. It does not load either module's imports.

```sh
python3 bench/l3/setview/run.py --lair-copy /path/to/pinned-files
python3 bench/l3/setview/run.py --lair-copy /path/to/pinned-files --bench 3
python3 bench/l3/setview/run.py --only structure
```

The default checks both `rs/rust` and `rs/llvm` against the Node oracle and runs mutants. Set `PRUVC_RS` to an existing compiler or let the runner build it offline in a temporary directory. Use `--backend`, `--hand-only`, `--seed`, `--random`, or `--only cases|mutants|perf|structure` to narrow a run. The structure check compares function order, while/if counts, vector construction and push sites. Each case also checks exact hand/Pruv agreement, including known differences.

## Known differences

| Input | Expected behavior |
| --- | --- |
| Inherited keys such as `constructor` in `PAGE_ALIAS`, `GIT_ROWS` or `RECOVERY_TITLES` | JavaScript can retrieve an inherited object property. The ports use fixed own-key membership. The judge records the raw JS result and independently checks the own-key rule on these rows. `SETTINGS` already uses an own-property check in Lair. |
| Lone UTF-16 surrogate needles | JS may match a surrogate half within a supplementary character. The UTF-8 host boundary replaces isolated surrogates with U+FFFD. Well-formed Unicode, including non-ASCII words, is compared exactly without normalization. |

## Gaps hit

| Gap | Shape |
| --- | --- |
| LMAPHS-G1, no substring builtin | `includes` and `matches_at` scan bytes in both ports, with `u8` elements and `usize` Rust offsets. |
| Contract calls cannot expand loop bodies | Use direct boundary predicates and loop invariants in contracts instead of invoking whole table or substring walks from specifications. |

## Perf cells

The optional smoke reports median ns/call and the median paired Pruv/hand ratio per backend. Timings do not gate correctness.

| Cell | Input |
| --- | --- |
| `search_filter-M` | 1,024 mixed-page items |
| `match_all-M` | 1 KiB prefix and two suffix matches |
| `match_all-L` | 128 KiB prefix and two suffix matches |
| `account_first-M` | 256 results with alternating account details |
| `setting_index-M` | Full table walk to its final ID |

Each cell also reports the allocation count and peak heap of one call through the Rust allocator (allocations made by the C runtime on `rs/llvm` are not counted there) and the process max RSS.

## Perf smoke (PC Linux, 2026-12-10, main 62493837 + this port)

Nine alternating process pairs, median ratio Pruv / hand; two runs. Smoke only, not counted perf.

| cell | rs/rust time | rs/llvm time | memory |
|---|---|---|---|
| search_filter-M | 1.29 / 1.28 | 1.34 / 1.33 | rs/llvm peak heap 71,680 vs 6,144 B, 9 vs 8 allocations (per-call view of the item Vec); rs/rust equal |
| match_all-M | 0.83 / 0.81 | 0.73 / 0.77 | equal |
| match_all-L | 0.84 / 0.83 | 0.77 / 0.76 | equal |
| account_first-M | 0.99 / 0.99 | 1.14 / 1.12 | equal |
| setting_index-M | 0.82 / 0.82 | 0.82 / 0.81 | equal |

## Perf history (PC Linux, REMEAS-7, K=5, Lair 8bd72631, integer-coded shape)

Measured 2026-12-06 on main 24a2956d, perf mode of run.py with 15 rounds; WSL 1-min load 2.0-2.1 at run start. Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These numbers describe the earlier integer-coded port, not the current one.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | search_filter-M | 1.047 (0.990-1.068) | noise band (over median) |
| rs/rust | match_all-M | 0.819 (0.811-0.826) | at or under hand |
| rs/rust | match_all-L | 0.803 (0.799-0.812) | at or under hand |
| rs/rust | account_first-M | 1.075 (1.069-1.077) | over hand in every run |
| rs/rust | setting_index-M | 1.172 (1.162-1.186) | over hand in every run |
| rs/llvm | search_filter-M | 1.023 (0.991-1.059) | noise band (over median) |
| rs/llvm | match_all-M | 0.975 (0.952-0.977) | at or under hand |
| rs/llvm | match_all-L | 0.964 (0.952-0.971) | at or under hand |
| rs/llvm | account_first-M | 1.099 (1.087-1.116) | over hand in every run |
| rs/llvm | setting_index-M | 0.831 (0.829-0.835) | at or under hand |
