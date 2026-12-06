# msgtagsin

This bench ports the input checks in Lair `b7af0679` `src/backend/inputs/{multi-send,conversation-tags,reply-summary,browser-origins}.ts` to hand Rust and Pruv. The UUID and UTF-16 length checks use the same algorithm as [viewinput](../viewinput). Rust byte values and indexes use `u8` and `usize`.

- Batch limits are 16 attachments and 16 targets. `src/shared/session-run.ts:7,11`
- A path is at most 4096 UTF-16 units. `src/backend/inputs/common.ts:42`
- A tag name is 1–24 UTF-16 units after cleaning. A control character in the original is rejected. `src/shared/conversation-color.ts:25`, `src/backend/inputs/common.ts:26`
- An origin is at most 300 UTF-16 units. The three `allow-blocked` IDs are strings of 1–200 UTF-16 units. The other ID fields take the common UUID. `src/backend/inputs/browser-origins.ts:10,22–23`, `src/backend/requests/common.ts:71`
- A model is 1–128 ASCII bytes. The budget and risk tables follow `src/shared/schedule-lists.ts:28,35`; the engine and mode tables follow `src/shared/contracts.ts:472` and `src/shared/browser-origins.ts:20,26`.

## Host boundary

The host reads the original fields and types and assembles the object. A string slot holds the real string, or an empty string for a non-string. The attached fact code is missing or undefined (0), string (1), null (2), true (3), false (4), color normalization succeeded (5), absolute path string (6), safe integer (7) or other (8). The safe-integer value of a budget goes in a separate array and the core checks the numeric choices. A list carries each item's fact and value in the original order. On success `tag_name_clean` returns the UTF-8 byte range `[start, end)`.

The string slots and type array of `verdict` follow the order below, and unused slots are filled with empty strings and fact 0. `detail` is the result of the matching list check. Even if a list check is computed first, `verdict` gives priority to the result of an earlier condition in the outer schema.

| Kind code | Request or browser action | Slot order |
|---|---|---|
| 1–4 | multi-stage-add, multi-stage-remove, multi-stage-clear, multi-send | stageId / stageId, attachmentId / stageId / stageId, text |
| 5–8 | create-tag, update-tag, delete-tag, set-session-tag | name, color, sessionId / tagId, name, color / tagId / sessionId, tagId |
| 9–12 | reply-summary-list, get, run, delete | sessionId / sessionId, turnId / sessionId, turnId, scope, text, refresh / sessionId, turnId, id |
| 13–14 | reply-summary-settings, settings-set | none |
| 15 | allow-blocked | folder, origin, scope, sessionId, turnId, attemptId |
| 16–21 | risk-modes, set-risk-mode, list, remove, remove-grant, set-all | folder / folder, risk, mode / folder / folder, origin / folder, origin, risk / folder, on |

## Verdict codes

When several conditions of one request fail, the order of the first checks in the TypeScript applies. Inside an array the original order applies, and duplicates are checked after every target's fields.

| Code | Result |
|---|---|
| 0 | accepted |
| 1–4 | request object, stageId, attachmentId, send text rejected |
| 5–7 | path array type, path count, path item rejected |
| 8–9 | target array type, target count rejected |
| 10–14 | target object, target sessionId, target requestId, budgetSize, terminal rejected |
| 15–16 | duplicate target sessionId, duplicate target requestId |
| 17–19 | tag name type, color, sessionId rejected |
| 20–22 | WireError for tag name content, tagId rejected, WireError for no field to change |
| 23–26 | summary turnId, scope, text type, refresh rejected |
| 27–29 | selection text missing, text given with reply, summary delete id rejected |
| 30–32 | models plain-object type, engine, model rejected |
| 33–35 | folder, origin, allow-blocked scope rejected |
| 36–38 | allow-blocked sessionId, turnId, attemptId rejected |
| 39–42 | risk, mode, fixed always-ask risk, on rejected. The always-ask set is empty at the pinned commit. |
| 43–44 | host array alignment/length or detail value mismatch, unsupported kind or action |

## Run

```sh
python3 bench/l3/msgtagsin/run.py --only cases
python3 bench/l3/msgtagsin/run.py --only mutants
python3 bench/l3/msgtagsin/run.py --only perf
```

Node 22.13 or newer, Rust, the existing `pruvc-rs` compiler and the LLVM build tools are required. The default run executes every lane. `--prepare-lair-copy bench/l3/msgtagsin/.lair-copy` makes a source tree copy that can be passed with `--lair-copy` on a machine without a Lair checkout. Node asserts each line of the TypeScript source ranges, strips the types and runs the pinned readers with a Valibot stand-in. Designated cases for order checks compare down to the detailed numbers, and general rejection cases distinguish the original reader's rejection from its dedicated error. Cleaned tag names are compared too.
