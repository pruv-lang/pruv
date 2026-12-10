# changesinput: input-shape verdicts of Lair's changes view

Pinned to Lair `dc75b4738`. The port decides which field shapes each reader in `src/backend/inputs/changes.ts` accepts
(with the helpers it uses from `src/backend/inputs/common.ts` and `src/backend/requests/common.ts`). The request
dispatcher (`changesAction`) and error construction are out of scope.

`run.py` cuts the judged lines out of the pinned sources (16 ranges, 106 lines, each asserted by number and sha256; no
Lair text is committed). `judge.mjs` strips the type annotations in Node, runs those lines with real Valibot 1.5.0 and
compares every verdict with the hand Rust and the Pruv programs.

## Scope

| Lair function / schema | Hand Rust and Pruv |
|---|---|
| `noNulTextSchema`, `plainTextSchema` and their aliases | `text_ok(s, max, allow_empty, ban_newline)` |
| `writeSchema.text` | `text_units(s) -> usize` |
| `versionOrEmptySchema`, `oidSchema`, `writeSchema.version` | `version_or_empty_ok`, `oid_ok`, `version_hex_ok` |
| `countSchema`, `idSchema` | `count_ok(Option<i64>)`, `id_ok` |
| `pushUrlsSchema`, the paths array of stage-files | `list_ok(items, ListKind, min, max)` |
| the `Object.entries` check of stage-all / stage-files | `entries_ok(Vec<VersionEntry>, max)` |
| `folderOnly`, `folderAndPath` | `folder_only`, `folder_and_path` -> `bool` |
| `readGeneratedCommon` | `generated(GeneratedKind, ..) -> Option<GeneratedKind>` |
| `readIssueNumber`, `readWrite` | `issue_number`, `write` -> `bool` |
| `readFileVersion` | `file_version(.., base: TextField) -> Option<FileVersionRead>` |
| `readPush` | `push(folder, Option<PushTarget>, urls: Option<Vec<String>>) -> Option<PushRead>` |
| `readStageAll`, `readStageFiles` | `stage_all`, `stage_files(.., Versions) -> Option<StageRead>` |

`id_ok` reuses the UUID byte walk of `bench/l3/browargs/`.

## Host mapping

The host does one type test per field and hands over typed values.

| JavaScript input | Port input |
|---|---|
| a text field that is not a string (including absent) | `None` |
| `number` that is not a safe integer | `None` |
| `base`: `undefined` / not a string / string | `TextField::Absent` / `Wrong` / `Text` |
| `target`: `undefined` | `None` |
| `target`: any other value that is not an object | `Some(PushTarget)` with all three fields `None` (rejected the same way) |
| `urls`, `paths`: not an array, or an element that is not a string | `None` (one host test: `Array.isArray` + all strings) |
| `versions`: `undefined` / not a plain object (null, array, scalar) / object | `Versions::Absent` / `NotObject` / `Entries` |
| an entry value that is not a string | `VersionEntry.version = None` |

`urls` is its own parameter because an `Option<Vec<String>>` record field is refused (GAPS LMAPQY-G3 family).

## Intent and known differences

| Kind | Behaviour |
|---|---|
| Intent | Lengths are UTF-16 code units. Paths and plain text reject NUL; plain text also rejects CR and LF. The write body is checked for length only, so NUL is allowed there. |
| Intent | Versions and object ids are lowercase hex. UUIDs may be uppercase. Issue numbers are 1 to 2,147,483,647. |
| Source behaviour | Valibot's `v.object` accepts an array that carries the required properties, so such a `target` is read like an object. |
| Known difference | JavaScript `every` skips the holes of a sparse array. The host passes dense lists, and an array with holes is `None`. |
| Known difference | A lone UTF-16 surrogate cannot be passed as a UTF-8 string; that case is judged in Node only. |

## Contracts and shape

Every verdict has one exact postcondition per result variant: the result is that variant if and only if every field
check holds. `list_ok` and `entries_ok` fix the length bounds and the shape of every element in both directions.

Hand Rust and Pruv have the same types and functions in the same order (`run.py --only structure`: 0 differences over
9 types and 24 functions; it compares types, signatures, control flow and calls).

| Language-forced spelling | GAPS row |
|---|---|
| Helpers take an enum by value (a `ref` enum parameter is refused); hand Rust does the same | LMAPPLAN176-G1 |
| A `str` predicate cannot take a `String` value (`some_val(o)`, a record field, a variant field), so those postconditions are written out instead of calling `path_shape` and friends | LMAPAAZ-L1 |

## Running

```sh
python3 bench/l3/changesinput/run.py                    # structure, cases on hand / rs/rust / rs/llvm, mutants
python3 bench/l3/changesinput/run.py --only perf        # smoke: time, allocations, peak heap, max RSS
```

The Lair sources and Valibot come from the checkout named by `LAIR_REPO` (default `~/Projects/lair`). On a machine
without a usable Lair repository pass `--lair-copy DIR`, where `DIR` holds the three source files at `dc75b4738` and
`valibot/index.mjs` (`work/gapfix14c7/prep_lair_copy.py bench/l3/changesinput` extracts the sources). Do not commit
that copy.

## Results (2026-12-10, compiler of main a1c5587f)

| Check | Result |
|---|---|
| Structure | 0 differences (9 types, 24 functions) |
| Cases (Mac) | hand, rs/rust, rs/llvm: 2,040 each (296 fixed, 1,744 generated, seed 1), 0 unexplained differences; known: 2 sparse arrays, 1 lone surrogate |
| Mutants (Mac) | 9/9 rejected by the verifier (6 `ensures`, 3 `verify_unknown`) |

### Perf smoke

PC Linux (WSL), one run of 9 alternating rounds per cell, `--release` compiler; smoke only. Time is Pruv / hand.

| cell | rs/rust | rs/llvm | allocations per call, peak heap (hand / Pruv) |
|---|---|---|---|
| text_ok L | 1.023x | 0.987x | 0 / 0 on both |
| stage_all, 256 entries | 0.935x | 0.956x | rs/llvm 0 / 1 allocation, 0 / 14,336 B |
| stage_all, 5,000 entries | 0.932x | 0.985x | rs/llvm 0 / 1 allocation, 0 / 280,000 B |
| push, tiny | 0.959x | 2.017x | rs/llvm 0 / 1 allocation, 0 / 24 B |

Max RSS is equal on every cell (about 10.4 MB; rs/rust text_ok L 10,412 vs 10,408 KB). On rs/llvm the typed entry
builds a new view Vec for a `Vec` of records and for an `Option<Vec<String>>` on every call; for the tiny push that
allocation is the whole difference (GAPS LMAPAAZ-P2 to P4). rs/rust text_ok L is LMAPAAZ-P1.
