# Project default folder name and default-folder pick

This LMAP-NR piece ports the pure parts of Lair `src/backend/project-default-folder.ts` at commit `ec8f9b03` (read only,
via `git show`; the file is unchanged at Lair HEAD). Pinned lines: `LINE_SEPARATORS` 17, `defaultFolderName` 20-24,
`sameReal` 27-31, `defaultFolderFor` 38-74 (selection 43-70, `earlier` 50). The Node judge asserts each copied line
against the Lair copy and then runs the real TypeScript (types stripped) with fake `samePath` / `canonicalPath` /
`randomUUID` and compares every entry.

Host (not ported): NFC normalisation, `samePath` / `canonicalPath` and the real-path file access (the host passes the
`exact` / `real_match` flags), the `defaultFolderId` Map / list lookup (`default_index`), `randomUUID`, building the new
`SessionFolder` and the linked `Project`, the `ownerReal` lazy memo. `samePath` / `canonicalPath` are not ported on main
yet, so they are flags, not copied callees.

## Encoding

| Entry | Inputs and results |
| --- | --- |
| `default_name(name) -> String` | `name` is the NFC form (host). Controls U+0000..U+001F, U+007F..U+009F and U+2028 / U+2029 become one space; the text is trimmed (JS white space set as a byte walk), cut before the code point that passes 60 UTF-16 units, trimmed again; an empty result is the Korean word for "project". One scan finds the trim and cap bounds, one copies. |
| `pick_folder(default_index, has_path, taken, exact, real_match, created_joined, created_ends, ids_joined, id_ends) -> i64` | Flags are `[i64]` per folder (host computed: path set, taken by another project, `samePath` with the owner path, real path equal; real flags are only used when there is no exact candidate). `created` and `id` are joined text plus cumulative byte ends (no `Vec<String>` entry, LMAPIZ-P1). Result `-1` create; else `index * 4 + kind`: kind 0 reuse the folder `default_index` names (no link), 1 the earliest exact match (link), 2 the earliest real match (link). One left-to-right scan keeping the best under `earlier` (createdAt, then id, byte order) equals the two TS keep-earliest loops. |

Hand Rust walks bytes as `u8` / `usize` and never widens to `i64` (LMAPHE-S1). Run-time guards (valid `ends`, char
boundaries) replace per-element `forall` requires; entry requires are lengths only.

## Known differences (KD)

- KD-1: NFC is the host's (LG-19); the judge passes `name.normalize('NFC')` and compares with Lair on the raw name.
- KD-2: UTF-16 units are counted once from the UTF-8 bytes. When `slice(0, 60)` would cut a pair, Lair keeps a lone high surrogate (LMAPKJ-C1); the port keeps whole code points and trims again. The judge derives that expectation from Lair's own result (43 such names) and states it.
- KD-3: texts are well formed (`isWellFormed()` asserted).
- KD-4: `created` / `id` order is byte order; the judge asserts ASCII (UTF-16 order differs for non-ASCII ids).
- KD-5: the white space set is spelled out (LMAPCF-G1: no Unicode category test); judged against Lair on every member and on look-alikes (U+180E, U+200B, U+2060 ...).

## Gaps cited

LMAPCF-G1 (Unicode white space), LG-19 (NFC, host), LMAPKJ-C1 (cut pair), LMAPKF-C1 (`pick_folder` ensures: kind 1 / 2 pin the flag, path, not-taken; kind 0 pins `default_index`; result mod 4 is never 3; "earliest" is judged by Node, LMAPJR-V1), LMAPKG-G1 (no `sort_by`: single scan), LMAPJE-P1 / LMAPKR-P1 (tiny cell smoke only), LMAPKL-P1 (`str_cmp` on rs/llvm: pick L / M 1.7x, the flag-only L cell is 0.69x).
