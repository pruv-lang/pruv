# Page gates

Pure preview-browser key, find-owner, menu, UUID and image gates for Lair **dc75b4738**.

| Pinned source | Port |
| --- | --- |
| `src/desktop/browser/page-basics.ts:25,34-59,98-99,312-322,341,499` | UTF-16 clip boundary, owner namespace, menu filter, desktop key match and recency-ordered pushed-owner tracking |
| `src/shared/preview-tab.ts:196,197-220,255` | 37 ordered key rows and the 11 menu item names |
| `src/renderer/browser-shortcuts.ts:6,73-80` | Related renderer consumer of the shared table, outside this desktop port (context only, not judged) |
| `src/desktop/file-input.ts:15-19,44-75,138,165` | UUID shape, large-file threshold, dimensions and PNG size decisions before and after decoding |

The judge reads the judged ranges by line number and asserts the sha256 of each one before using it.

The host supplies the Electron event fields, the UTF-16 length of the find text, one of the 11 menu items (any other string is rejected before the port), and exact interned owner IDs. Give the owner update at most 32 distinct entries in oldest-to-newest order, with JavaScript-exact integer counts from 1 through 2^53. The host calls it when a different owner displaces an active find. It applies the returned clip boundary to the original JS string. The reserved host owner is `local`. Remote owners are prefixed with `remote:`.

The host passes dimensions as exact integer values in the JS safe range, with a false flag and safe placeholders for non-integer or out-of-range numbers. Give the PNG probe the Blob length and its first up to 33 bytes. Width and height are read from the first 24 bytes, and Lair requires the 33-byte prefix before reading dimensions. Pass decoded dimensions, readability and encoded length to the post-decode gate in Lair's decision order. The Electron clipboard, native image decoding, IPC and localized errors stay in the host.

Hand Rust walks bytes as `u8` with `usize` positions. PNG words accumulate as `u32`; dimension arithmetic converts complete words to `i64`. Wire tokens are confined to the judge and harness.

From the repository root, with Node 22.13+, Python 3, Rust, clang and a built Pruv compiler:

```sh
python3 bench/l3/pagegates/run.py --only cases
python3 bench/l3/pagegates/run.py --only mutants
python3 bench/l3/pagegates/run.py --only perf --rounds 3
```

The runner reads the pinned sources with `git -C $LAIR_REPO show dc75b4738:<path>` (`LAIR_REPO` defaults to `~/Projects/lair`). This replaced the old default of a bundled copy. `--lair-copy DIR` reads `DIR/src/...` instead. Set `PRUVC_RS` for a compiler outside `pruvc-rs/target/release/pruvc`. Case and mutation runs accept `--seed` and `--random`. Smoke reports median timed-loop milliseconds, maximum per-process RSS in KiB, and the allocation count and peak heap bytes of the timed loop. Both lanes are sampled from the same runner in separate processes.

## Structure vs hand Rust

| Part | Hand Rust | Pruv |
| --- | --- | --- |
| Key table | `Tab`, `Action::SelectTab(Tab)`, `Platform`, `Modifier`, `KeyText`, `KeyRow`, `const fn key_row(usize)` | same |
| Key match | `fold_eq`, `row_matches`, `digit_key`, `table_action -> Option<Action>` walking 37 rows | same |
| Menu, clip, owner name | `menu_hidden(MenuItem)`, `find_clip(usize)`, `remote_owner(&str) -> String` | same |
| Pushed owners | `push_owner(&[PushedOwner], usize) -> Vec<PushedOwner>` | same, but takes `Vec<PushedOwner>` (record slices are unavailable at entries, LMAPKW-G1 / LMAPKO-G1) |
| Files | `uuid_ok`, `large_file(u64)`, `image_dims_ok`, `header_word`, `png_dims -> Result<Dimensions, PngError>`, `png_output -> OutputVerdict` | same |

0 structural differences beyond the recorded entry-type gap.
