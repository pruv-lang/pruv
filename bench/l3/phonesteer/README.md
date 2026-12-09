# Phone steer and activity shapes (phonesteer)

Pinned Lair commit `3a86c2288`, files `src/remote/phone-shapes.ts` and `src/shared/i18n/wire.ts` (the judge checks both sha256 sums).

| Port | TypeScript lines |
| --- | --- |
| `steer_of`, `Steer`, `SStatus` | phone-shapes.ts 619–624 (`steerOf`), 626–637 (`steerBaseOf`), 616–617 (`STEER_DELIVERY_STATE`) |
| `activity_of`, `Activity`, `AKind`, `ActStatus`, `Action`, `DiffStat`, `DetailItem` | phone-shapes.ts 655–665 (`activityOf`), 640–653 (`putDetailItems`), 163–166 (`ACTIVITY_KIND`) |
| `restore_mark_of`, `RestoreMark`, `RKind`, `RStage`, `Resolved` | phone-shapes.ts 588–594 (`restoreMarkOf`) |
| `folder_status_of`, `FolderStatus` | phone-shapes.ts 600–608 (`folderStatusOf`) |
| private `push_attachment`, `push_scene`, `Attachment`, `Scene` | phone-shapes.ts 244–250 (`attachmentOf`), copied from `bench/l3/phonequeue` |
| private `first_line`, `push_first`, `spush` and the trim / markdown scan | phone-shapes.ts 37 (`cut`), 39–42 (`firstLine`), copied read-only from `bench/l3/phonequeue` (from `bench/l3/phonetext`) |
| private `put*`, `put_i18n` (with `scrub_args`), `push_arg`, `is_wire_text`, `WireText`, `ArgVal` | phone-shapes.ts 44–46 (`put`), 49–52 (`putI18n`), 1187–1189 (`scrubWireArgs`); wire.ts 39–46 (`isWireText`), copied from `bench/l3/delegwrite` |
| private `scrub` and its byte scan, `push_escaped` | phone-shapes.ts 1185 (`PATH_START`), 1191–1213 (`scrub`), copied read-only from `bench/l3/delegwrite` (from `phonetext` and `jsonkeep`) |

Each shaper returns the `JSON.stringify` text of the Lair object, keys in Lair's insertion order, in one pass into one reserved `String`. `folder_status_of` returns `None` for Lair's `undefined`.

The host keeps the record field types of `src/shared/session-run.ts`, `restore-types.ts` and `project-folders.ts`: text fields arrive as UTF-8, numbers as integers, enum fields as their names, `cancelled?: true`, `missing?: true` and `worktree?: true` as `bool` (false is absent). `asyncReplyDisplay(item.text)` is the host's; its answer is the `display` parameter of `steer_of`. For each `*I18n` value the host does the `typeof` reads of `isWireText`; the port decides the empty key, the 200-unit key limit and non-finite argument values. For `detailItemsI18n` the host passes the entries with a string `raw` and a `label` only when it is a string; the port runs `scrub` on `raw` and `scrubWireArgs` on the item args (`put_i18n(…, true)`), and copies the title / detail args as they are (`put_i18n(…, false)`).

| Shape | Reason |
| --- | --- |
| `Steer.delivery`, `Steer.attachments`, `Activity.items` are plain `Vec` (no `has_*` flag) | Lair treats an absent list and an empty one alike (`?.length`, `Array.isArray` + `out.length`), so GAPFIX11-D1 is not hit. |
| The outer `cut(…, 200)` of the summaries is not ported | It is the identity here: the steer summary is at most 17 + 150 units, the activity summary 9 + 180, the delegation text 41. The inner `firstLine` cut is ported. |
| `push_kind_label` has no `?? item.kind` arm | `AKind` is a closed enum; the fallback is unreachable for a typed kind. |
| `put_action`, `push_diff_stat`, `put_resolved`, `push_scene` take the option as a parameter | A borrowed record's `Option` field of a record or enum cannot be matched in place (LMAPVZ-G1). Hand Rust uses the same helpers. |
| `ArgVal::Num(text)` carries the host's `String(n)` | There is no f64 enum payload (GAPFIX16-S4). `finite` reads the text. |
| `uint_val` writes nothing for a count past `i64::MAX` | No `usize` decimal push (LMAPWD-G2). The judged range never reaches it. Hand Rust has the same guard. |
| Writes stop at 2^39 bytes; `scrub` and `first_line` run on texts up to 1e6 bytes | These guards prove the push bounds without per-element requires. The judged range never reaches them. Hand Rust has the same guards. |

Known difference KD-TN1 (as `bench/l3/phonetext` and `phonequeue`): `firstLine` cuts UTF-16 units, so a cut inside a surrogate pair leaves a lone surrogate that `JSON.stringify` writes as `\udXXX`; the port writes U+FFFD. The judge's spec lane is the well-formed text and tags those rows; every other row must agree with Lair.

The contracts give `steer_of` and `activity_of` a result of at least `len(id) + 8` bytes and `restore_mark_of` at least `len(id) + 10`; `folder_status_of` returns `Some` exactly when the status is `Some`. The requires bound each top-level text to 1e6 for the capacity reserve.

With Node type stripping, Rust, Clang, and an existing `pruvc-rs` binary:

```sh
cd bench/l3/phonesteer
python3 run.py --lair-copy /path/to/pinned/lair --rounds 5
```

Use `--only structure`, `--only cases`, `--only mutants`, or `--only perf` to select a check. Use `PRUVC_RS` or `CLANG` to select an installed compiler. Omitting `--lair-copy` reads the pinned files with `git show` in the local Lair checkout. Generated files go in `work/`.
