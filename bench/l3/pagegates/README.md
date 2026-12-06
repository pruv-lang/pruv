# Page gates

Pure preview-browser key, find-owner, menu, UUID and image gates for Lair **5f14b25b**.

| Pinned source | Port |
| --- | --- |
| `src/desktop/browser/page-basics.ts:24,33–56,95–96,301–311,330,488` | UTF-16 clip boundary, owner namespace, menu filter, desktop key match and recency-ordered pushed-owner tracking |
| `src/shared/preview-tab.ts:189–200,232` | 19 ordered key rows and the menu item names used by the judge |
| `src/renderer/browser-shortcuts.ts:6,58–65` | Related renderer consumer of the shared table, outside this desktop port |
| `src/desktop/file-input.ts:14–18,43–74,137,164` | UUID shape, large-file threshold, dimensions and PNG size decisions before and after decoding |

The host supplies the Electron event fields, a nonnegative UTF-16 length, and exact interned owner IDs. Give the owner update at most 32 distinct entries in oldest-to-newest order, with JavaScript-exact integer counts from 1 through 2^53. The host calls it when a different owner displaces an active find. It applies the returned clip boundary to the original JS string. The reserved host owner is `local`. Remote owners are prefixed with `remote:`.

The host passes dimensions as exact integer values in the JS safe range, with a false flag and safe placeholders for non-integer or out-of-range numbers. Give the PNG probe the Blob length and its first up to 33 bytes. Width and height are read from the first 24 bytes, and Lair requires the 33-byte prefix before reading dimensions. Pass decoded dimensions, readability and encoded length to the post-decode gate in Lair's decision order. The Electron clipboard, native image decoding, IPC and localized errors stay in the host.

Hand Rust walks bytes as `u8` with `usize` positions. PNG words accumulate as `u32`; dimension arithmetic converts complete words to `i64`. Wire tokens are confined to the judge and harness.

From the repository root, with Node 22.13+, Python 3, Rust, clang and a built Pruv compiler:

```sh
python3 bench/l3/pagegates/run.py --only cases --lair-copy work/lmapqpqqqr/lair
python3 bench/l3/pagegates/run.py --only mutants --lair-copy work/lmapqpqqqr/lair
python3 bench/l3/pagegates/run.py --only perf --rounds 3
```

`--lair-copy` defaults to the bundled pin. Set `PRUVC_RS` for a compiler outside `pruvc-rs/target/release/pruvc`. Case and mutation runs accept `--seed` and `--random`. Smoke reports median timed-loop milliseconds and maximum per-process RSS in KiB. Both lanes are sampled from the same runner in separate processes.
