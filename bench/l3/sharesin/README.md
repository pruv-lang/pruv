# sharesin

This bench ports the input checks in Lair `b7af0679` `src/backend/inputs/{shares,pane-sets,transfer}.ts` (14 request kinds plus the pane copy check) to hand Rust and Pruv. The UUID and UTF-16 limit checks come from [viewinput](../viewinput/). The hand UUID and UTF-16 code reads bytes as `u8`. Transfer IDs follow a separate rule: 1–200 ASCII letters, digits, hyphens or underscores.

The host picks the request kind and reads object, array, string and number types and optional-value codes from the raw value. An array length of `-1` means omitted and `-2` means a non-array value. String lists and type-fact columns are borrowed input. For share arrays the host passes the elements actually visited and the original length separately; a plain Valibot array reads empty slots as `undefined`. The host assembles the returned object and copies fields. `audit_id_ok` decides whether `byDevice` is kept for an accepted share create or revoke request.

## Limit sources

| Value | Lair source |
| --- | --- |
| Share expiry days 1/7/30, turns 100, files 20, share ID 22 | `src/shared/share-format.ts:7,11–12,41` |
| Draft ID 8–64, audit ID 1–120, share file path 4096 | `src/backend/inputs/shares.ts:10`, `src/backend/input-limits.ts:6`, `src/backend/inputs/common.ts:42,117` |
| Pane ID 1–200, request list 64, transfer pane selection 9 | `src/backend/inputs/pane-sets.ts:11–12`, `src/shared/pane-sets-policy.ts:5,7` |
| Path 8192, transfer ID 1–200, selection records 500,000 | `src/backend/input-limits.ts:4` → `src/shared/input-limits.ts:3`, `src/backend/transfer/schema.ts:12,83` |
| notes/boards/folder/sessions lists 10,000, include string 1024, skills 64, MCP 32, choice key 500 | `src/backend/inputs/transfer.ts:10–19` |

String length limits count UTF-16 units. The number type check matches Valibot's `number()` (NaN is excluded), and revision also requires finiteness. Expiry days pass only as the integers 1, 7 and 30, with no type conversion.

## Verdict codes

0 accepts. A type, pattern or range violation is reported with the code of the field or list check. Where a list distinguishes an item error from a limit error, the order follows Valibot's array → length. Share arrays follow the source's length → item order.

| Request | Reject codes |
| --- | --- |
| share-preview | 1 request object, 2 sessionId, 3 turnIds array/length, 4 turn ID, 5 files array/length, 6 file object, 7 file turnId, 8 file path, 9 file now |
| share-create | 1 request object, 2 draftId, 3 expiryDays, 4 mask, 5 confirmRaw |
| share-list | 1 request object, 2 sessionId |
| share-revoke | 1 request object, 2 id |
| pane-copy | 1 copy object, 2 base, 3 depth |
| pane-sets-read | always 0 |
| pane-sets-save / import | 1 request object, 2 upsert/sets array, 3 item object, 4 id, 5 name, 6 layout, 7 auto, 8 copy object, 9 copy.base, 10 copy.depth, 11 record array length |
| pane-sets-save extra | 12 removed array, 13 removed element, 14 removed length, 15 order array, 16 order element, 17 order length, 18 revision |
| transfer-export | 1 request object, 2 selection variant, 3 notes.ids, 4 boardId, 5 cardIds, 6 folder.path, 7 folder.include, 8 folder.git, 9 folder.exportId, 10 sessions.ids, 11 withChildren, 12 skills.folders, 13 mcp.ids, 14 pane-sets.ids |
| transfer-inspect | 1 request object, 2 packageId, 3 target |
| transfer-discard | 1 request object, 2 packageId, 3 side |
| transfer-export-cancel / undo | 1 request object, 2 exportId/undoId |
| transfer-skill-candidates | 1 request object, 2 query |
| transfer-apply | 1 request object, 2 packageId, 3 choices array, 4 choice object, 5 key, 6 choice value, 7 choices length, 8 confirmed, 9 boardTarget, 10 projectTarget, 11 target |

Selection codes 1–7 follow the order notes/boards/folder/sessions/skills/mcp/pane-sets. Side codes 1–2 are in/out. Choice codes 1–5 are create/copy/skip/overwrite/append. Unknown values are 0. copy.base is 1 for a number, 2 for a string and 0 otherwise. The optional query type is 0 omitted, 1 string, 2 other. A wire whose parallel column lengths disagree is rejected with the code of the matching item object.

## Run

Node 22.13 or newer, Python 3, rustc, the Pruv rs compiler and the LLVM link tools are required. Run from the repository root.

```sh
python3 bench/l3/sharesin/run.py
python3 bench/l3/sharesin/run.py --prepare-lair-copy bench/l3/sharesin/.lair-copy
python3 bench/l3/sharesin/run.py --lair-copy bench/l3/sharesin/.lair-copy
```

Without a prepared Lair tree the pinned commit is read with `git show`. The Node judge asserts the pinned TypeScript lines directly, strips the type annotations and runs them with a minimal Valibot stand-in. It judges acceptance, the exact code for some compound rejections, and `byDevice` retention. Hand and Pruv are compared with each other on the code and flags of every case. `--only cases|mutants|perf` selects what runs.
