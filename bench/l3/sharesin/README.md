# sharesin

This bench ports the input checks in Lair `dc75b4738` `src/backend/inputs/{shares,pane-sets,transfer}.ts` (13 request readers with a decision, `pane-sets-read` which has none, and the pane copy check) to hand Rust and Pruv. The UUID and UTF-16 limit checks come from [viewinput](../viewinput/). Transfer IDs follow a separate rule: 1–200 ASCII letters, digits, hyphens or underscores.

The transfer manifest schema (`src/backend/transfer/schema.ts` beyond the three judged lines) is not judged here: Lair added theme limits, a kind pick list and a `themes` field to it, and no request reader judged here reads them.

## Shape

Every reader returns `Result<(), XFail>`; the failure enum's variants are in the order the checks run. Inputs are typed facts: `TextField` (absent / text / other), `ListShape` (absent / not an array / array), `TrueField`, `BoolField`, `RevisionField`, `FieldType`, `CopyField`, `DaysField`, and records `ShareFile`, `PaneRecord`, `Choice` in a `Vec`. Kind texts become `Selection`, `Side`, `Pick` and `ExpiryDays` through `selection_of`, `side_of`, `pick_of` and `days_of`. Numeric wire codes exist only in `harness.rs`.

For share arrays the host passes the elements actually visited and the original length separately; a plain Valibot array reads empty slots as `undefined`. A non-string element of a string list arrives as the empty string, which every list rule rejects. `pane-sets-read` takes no field, so it lives in the harness. The host assembles the returned object and copies fields. `audit_id_ok` decides whether `byDevice` is kept for an accepted share create or revoke request.

## Limit sources

| Value | Lair source |
| --- | --- |
| Share expiry days 1/7/30, turns 100, files 20, share ID 22 | `src/shared/share-format.ts:6–21,41` |
| Draft ID 8–64, audit ID 1–120, share file path 4096 | `src/backend/inputs/shares.ts:10`, `src/backend/input-limits.ts:6`, `src/backend/inputs/common.ts:42,117` |
| Pane ID 1–200, request list 64, transfer pane selection 9 | `src/backend/inputs/pane-sets.ts:11–12`, `src/shared/pane-sets-policy.ts:6,8` |
| Path 8192, transfer ID 1–200, selection records 500,000 | `src/shared/input-limits.ts:3`, `src/backend/transfer/schema.ts:13–14,84` |
| notes/boards/folder/sessions lists 10,000, include string 1024, skills 64, MCP 32, choice key 500 | `src/backend/inputs/transfer.ts:8–33` |

String length limits count UTF-16 units. The number type check matches Valibot's `number()` (NaN is excluded), and revision also requires finiteness. Expiry days pass only as the integers 1, 7 and 30, with no type conversion.

## Failures

Where a list distinguishes an item error from a limit error, the order follows Valibot's array → length. Share arrays follow the source's length → item order.

| Reader | Failure enum (check order) |
| --- | --- |
| share_preview | `PreviewFail`: Object, SessionId, Turns, TurnId, Files, FileObject, FileTurnId, FilePath, FileNow |
| share_create | `ShareCreateFail`: Object, DraftId, Days, Mask, Confirm |
| share_list / share_revoke | `ShareListFail`: Object, SessionId / `ShareRevokeFail`: Object, Id |
| pane_copy | `CopyFail`: Object, Base, Depth |
| pane_sets_import / pane_sets_save | `PaneFail`: Object, Records, Item, Id, Name, Layout, Auto, CopyObject, CopyBase, CopyDepth, Length, Removed, RemovedItem, RemovedLength, Order, OrderItem, OrderLength, Revision |
| transfer_export | `ExportFail`: Object, Selection, NoteIds, BoardId, CardIds, FolderPath, Include, Git, ExportId, SessionIds, WithChildren, SkillFolders, McpIds, PaneSetIds |
| transfer_inspect / transfer_discard | `InspectFail`: Object, PackageId, Target / `DiscardFail`: Object, PackageId, Side |
| transfer_export_cancel / transfer_undo | `IdFail`: Object, Id |
| transfer_skill_candidates | `QueryFail`: Object, Query |
| transfer_apply | `ApplyFail`: Object, PackageId, Choices, ChoiceObject, Key, Value, Length, Confirmed, BoardTarget, ProjectTarget, Target |

## Run

Node 22.13 or newer, Python 3, rustc, the Pruv rs compiler and the LLVM link tools are required. Run from the repository root.

```sh
python3 bench/l3/sharesin/run.py
python3 bench/l3/sharesin/run.py --only structure
python3 bench/l3/sharesin/run.py --prepare-lair-copy bench/l3/sharesin/.lair-copy
python3 bench/l3/sharesin/run.py --lair-copy bench/l3/sharesin/.lair-copy
```

Without a prepared copy the pinned commit is read with `git show` from `LAIR_REPO` (default `~/Projects/lair`). `work/gapfix14c7/prep_lair_copy.py bench/l3/sharesin` makes the copy for a machine without those objects. `run.py` cuts the judged ranges by line number and checks each sha256; the Node judge strips the type annotations and runs them with a minimal Valibot stand-in. It judges acceptance, the exact code for some compound rejections, and `byDevice` retention. Hand and Pruv are compared with each other on every case. `--only cases|mutants|perf|structure` selects what runs.

## Results

2026-12-11, re-pin to `dc75b4738` (no output change).

- Structure: hand and Pruv differ in 0 of 30 types and 51 functions.
- Cases: 2241 (1311 fixed), hand, rs/rust and rs/llvm 0 differences.
- Mutants: 11/11 killed (7 by the verifier, 4 by cases).
- Smoke (PC Linux, 9 alternating rounds, median Pruv / hand; each cell over 1.0x has a GAPS row LMAPABI-P1..P10):

| Cell | rs/rust | rs/llvm |
| --- | --- | --- |
| choices-M (1024) | 1.424x | 1.682x |
| choices-L (500000) | 1.483x | 0.989x |
| share-key | 0.944x | 1.038x |
| share-turns-M | 1.011x | 1.126x |
| panes-M (64) | 1.185x | 1.399x |
| tiny share_list | 1.084x | 5.013x |

Memory: 0 allocations and 0 bytes of peak heap on both sides in every cell, except one 3-byte allocation per process in rs/llvm share-turns-M (the binding's String layout probe). Max RSS 60480–60640 kB for both sides.
