# Delegation write shapes (delegwrite)

Pinned Lair commit `3a86c2288`, files `src/remote/phone-shapes.ts` and `src/shared/i18n/wire.ts` (the judge checks both sha256 sums).

| Port | TypeScript lines |
| --- | --- |
| `write_file_of`, `WriteFile`, `FileKind` | phone-shapes.ts 323–328 (`writeFileOf`), 313–317 (`pickSet`), 331–334 (`putScrubbed`) |
| `write_op_of`, `Op`, `OpFile`, `OpKind`, `Stage`, `By`, `FileAction`, `FileResult` | phone-shapes.ts 337–342 (`writeOpOf`) |
| `delegation_preview_of`, `Preview`, `PItem`, `PState` | phone-shapes.ts 345–353 (`delegationPreviewOf`) |
| `delegation_change_of`, `Change`, `Outcome` | phone-shapes.ts 356–362 (`delegationChangeOf`) |
| `write_of`, `Write`, `Attempt`, `AStatus`, `WOutcome` | phone-shapes.ts 365–384 (`writeOf`) |
| private `put*`, `put_i18n` (with `scrub_args`), `push_arg`, `is_wire_text`, `WireText`, `ArgVal` | phone-shapes.ts 44–46 (`put`), 49–52 (`putI18n`), 1187–1189 (`scrubWireArgs`); wire.ts 39–46 (`isWireText`) |
| private `scrub` and its byte scan (`find_start`, `close_end`, `head_end`, …), `space_at`, `units` | copied read-only from `bench/l3/phonetext` (phone-shapes.ts 1185 `PATH_START`, 1191–1213 `scrub`) |
| private `hex_digit`, `push_escaped` | copied read-only from `bench/l3/jsonkeep` (the `JSON.stringify` string body) |
| private `lit`, `text_val`, `put`, `put_bool`, `finite` | copied from `bench/l3/phonequeue` (LMAP-VZ) |

Each shaper returns the `JSON.stringify` text of the Lair object, keys in Lair's insertion order, in one pass into one reserved `String`.

The host keeps the record field types of `src/shared/delegation-types.ts`: text fields arrive as UTF-8, counts as integers, enum fields as their names, `merged?: true` and `resultUnknown?: true` as `bool` (false is absent), `Boolean(attempt.place)` as `has_place`. For each `*I18n` value the host does the `typeof` reads of `isWireText` (not an object, an array, a non-string key, or `args` that is not a plain object gives `None`). The port decides the rest of `isWireText`: an empty key, a key over 200 UTF-16 units, and argument values that are not strings or finite numbers. The port runs `scrub` where Lair does: `putScrubbed` texts, `delegationChangeOf`'s `message`, and the string args of `putI18n(…, true)` (`scrubWireArgs`).

| Shape | Reason |
| --- | --- |
| `WireText { has_args, args }`, `Attempt { has_ignored_new, ignored_new }`, `Attempt { has_files, files }`, `Write { has_ops, ops }` | An `Option<Vec<_>>` field in an entry record is refused (GAPFIX11-D1, 4 spots here). Hand Rust uses the same shape. |
| `ArgVal::Num(text)` carries the host's `String(n)` | There is no f64 enum payload (GAPFIX16-S4). `finite` reads the text. |
| `WOutcome::Applied(at, attempt_id, op_id)` with `Write.outcome_by: Option<By>` beside it | An enum payload field of an enum type (`by: Option<By>` or `by: By`) is refused at the entry (LMAPWD-G1). Hand Rust uses the same shape. |
| `push_change_op` takes `Option<Op>` as a parameter | A borrowed record's `Option<record>` field cannot be matched in place (LMAPVZ-G1). Hand Rust uses the same helper. |
| `push_*` name writers instead of `-> &'static str` name functions | A `-> ref str` result without a `from` list is refused (as phonequeue). Hand Rust uses the same writers. |
| `uint_val` writes nothing for a count past `i64::MAX` | `string_push_int` takes `i64` only; there is no `usize` decimal push (LMAPWD-G2). The judged range never reaches it. Hand Rust has the same guard. |
| Writes stop at 2^39 bytes (`lit`, `text_val`, `uint_val`); `scrub` runs on texts up to 1e6 bytes (`scrubbed_val` writes `""` past it) | These guards prove the push bounds and the `scrub` domain without per-element requires. The judged range never reaches them. Hand Rust has the same guards. |

There is no string map or set, so no capacity-reserve gap (LMAPVA-P1 / P2): each entry reserves one `String` from field lengths. Off-gate cells: none, every case and cell runs on hand, rs/rust and rs/llvm.

No shaper here cuts text, so there is no known difference: every judged row must agree with Lair.

The contracts give each entry a result longer than an empty object (`write_file_of` at least `len(path) + 10` bytes, `write_op_of` at least `len(id) + 8`, `delegation_preview_of` at least `len(version) + 13`, `delegation_change_of` at least 12, `write_of` at least 13). The requires bound each top-level text and list to 1e6 for the capacity reserve.

With Node type stripping, Rust, Clang, and an existing `pruvc-rs` binary:

```sh
cd bench/l3/delegwrite
python3 run.py --lair-copy /path/to/pinned/lair --rounds 5
```

Use `--only structure`, `--only cases`, `--only mutants`, or `--only perf` to select a check. Use `PRUVC_RS` or `CLANG` to select an installed compiler. Omitting `--lair-copy` reads the pinned files with `git show` in the local Lair checkout. Generated files go in `work/`.
