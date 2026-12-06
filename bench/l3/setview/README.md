# LMAP-IM · Settings view tables and search

The hand Rust port is in `hand/setview.rs`. `root.pruv` uses the same table walks, byte loops, borrowed inputs, and output vector construction. The reference is Lair commit `8bd72631`.

| Lair source and lines | Port |
| --- | --- |
| `settings-view.ts` 93–105, 790–795 | Host target table, page aliases, TOC gate, normalization and TOC membership |
| `settings-view.ts` 125–166 | Recovery, model and Git row keys and title/words selection |
| `settings-view.ts` 381, 384, 999–1015 | Dictation and participant tables and one-pass `search_filter` |
| `settings-view.ts` 1037–1046, 1054 | Account result order and all-words match |
| `settings-catalog.ts` 17–57, 93–138 | `SETTING_IDS` order, the `def` metadata table and ID membership |

## Host inputs and result codes

The host supplies the flattened TOC page list, INDEX columns, row visibility, per-window flags and localization text. DOM, `buildToc`, `tocFor` and translation lookups remain in the host. The host constructs the search haystack by joining title and words with a space. JavaScript `toLowerCase()`, query trim, `/\s+/` splitting, and empty-token removal run in the host for the relevant inputs. The port receives the completed haystack and the preprocessed word vectors.

- `normalize_page` returns 0 for the original input, or 1–4 for `general`, `mcp-skills`, `data-about`, `remote`. `page_target` returns true for host and false for device. TOC membership first resolves the requested alias, then scans the host's TOC.
- Empty row, detail or search key means missing. `has_title` models the truthiness of a literal title. Model and Git translations are assumed nonempty.
- Title and words codes share 0 (empty), 1 (quick setup), 2 (keyboard), 10–14 (Git communication, credentials, author, services, AI), 16 (conversation color), 17–18 (new chat and delegation models), 19 (role policy), 20 (app actions) and 26 (the search key supplied by the host). The host selects the part-specific translation, including the six concatenated strings for conversation-color words. Title codes 15 and 21–25 mean web notification label, recovery labels in resume/limit/overload/order order, and literal title. Words codes 27 and 28 append the web notification label to normal words or to the empty string, respectively, including the separator in both cases.
- Filter columns have equal lengths. Mode codes are 0 for any window, 1 for local and 2 for remote. The host supplies resolved feature flags for dictation, output folder and save locations, and supplies whether migrate is in the TOC. The filter returns zero-based kept indexes in input order.
- `account_first` receives the found rows and details in result order as equal-length columns, with up to 1,048,575 entries to keep even the duplicate-parent output bound within the Pruv vector size limit. It preserves Lair's behavior for repeated parents and for details without a matching parent. Comparing a row against the `row-` prefix and detail bytes avoids constructing temporary row strings in either port.
- `setting_index` returns the zero-based position in `SETTING_IDS`, or −1 for a miss. Field getters return −1 for an invalid index. `codebooks.json` maps codes to names, with zero for an absent field. The values field identifies the source values list, with `[` identifying the inline tool-ask enum. Dynamic and fixed values occupy separate fields.

## Run

Use Node with `node:module.stripTypeScriptTypes`, Rust, Clang and the Pruv compiler dependencies. The runner reads the pinned Lair files via `git show` from `LAIR_REPO` (default `~/Projects/lair`). For a machine without Lair, put the two full pinned files, named `settings-view.ts` and `settings-catalog.ts`, together in a directory and pass `--lair-copy DIR`. The judge asserts every pinned line at its original line number and evaluates those slices with host stubs. It does not load either module's imports.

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

## Perf (PC Linux, REMEAS-7, K=5)

Measured 2026-12-06 on main 24a2956d, perf mode of run.py with 15 rounds; WSL 1-min load 2.0-2.1 at run start. Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These numbers replace the earlier smoke figures above.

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
