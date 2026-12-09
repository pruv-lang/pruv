# Phone queue / compaction / relocation shapes (phonequeue)

Pinned Lair commit `9a9c5b848`, files `src/remote/phone-shapes.ts` and `src/shared/i18n/wire.ts` (the judge checks both sha256 sums).

| Port | TypeScript lines |
| --- | --- |
| `attachment_of`, `Attachment`, `Scene` | phone-shapes.ts 244–250 (`attachmentOf`) |
| `queue_of`, `Queued`, `WaitingFor`, `QState` | phone-shapes.ts 253 (`TASK_WAIT_WORD`), 256–263 (`waitKindOf`), 265–287 (`queueOf`) |
| `compaction_of`, `Compaction`, `RunStatus`, `Restart`, `Doc` | phone-shapes.ts 160–162 (`RUN_STATUS`), 289–303 (`compactionOf`) |
| `relocation_of`, `Relocation` | phone-shapes.ts 305–310 (`relocationOf`) |
| private `put*`, `put_i18n`, `is_wire_text`, `WireText`, `ArgVal` | phone-shapes.ts 44–46 (`put`), 49–52 (`putI18n`); wire.ts 39–46 (`isWireText`) |
| `first_line`, `wait_kind`, private `cut` and text helpers | copied read-only from `bench/l3/phonetext` (phone-shapes.ts 37, 39–42) |
| private `hex_digit`, `push_escaped` | copied read-only from `bench/l3/jsonkeep` (the `JSON.stringify` string body) |

Each shaper returns the `JSON.stringify` text of the Lair object, keys in Lair's insertion order, in one pass into one reserved `String`.

The host keeps the record field types: text fields arrive as UTF-8, numbers as integers, enum fields as their names. For each `*I18n` value the host does the `typeof` reads of `isWireText` (not an object, an array, a non-string key, or `args` that is not a plain object gives `None`). The port decides the rest of `isWireText`: an empty key, a key over 200 UTF-16 units, and argument values that are not strings or finite numbers.

| Shape | Reason |
| --- | --- |
| `WireText { has_args, args }`, `Queued { has_delivery, delivery }` | An `Option<Vec<_>>` field in an entry record is refused (GAPFIX11-D1). Hand Rust uses the same shape. |
| `ArgVal::Num(text)` carries the host's `String(n)` | There is no f64 enum payload (GAPFIX-16). `finite` reads the text. |
| `push_scene`, `push_wait`, `push_wait_text`, `push_restart`, `push_what`, `push_wait_line` take the option as a parameter | A borrowed record's `Option<record>` field, or an option field of such a payload view, cannot be matched in place (LMAPVZ-G1). Hand Rust uses the same helpers. |
| `push_*` name writers instead of `-> &'static str` name functions | A `-> ref str` result without a `from` list is refused. Hand Rust uses the same writers. |
| Writes stop at 2^39 bytes (`lit`, `text_val`, `int_val`); the summary stops at 1e6 bytes (`spush`, `push_first`) | These guards prove the push bounds and the `cut` / `first_line` domain without per-element requires. The judged range never reaches them. Hand Rust has the same guards. |

Known difference KD-TN1: `cut` slices UTF-16 units, so a cut inside a surrogate pair leaves a lone surrogate. Lair's `JSON.stringify` writes it as `\udXXX`; the port writes U+FFFD. The spec lane is the Lair object with every string made well formed. Rows where it differs from the Lair lane carry the `KD-TN1` tag. Every other row must agree.

The contracts give each entry a result of at least `len(id) + 8` bytes. The requires bound each top-level text to 1e6 bytes for the capacity reserve.

With Node type stripping, Rust, Clang, and an existing `pruvc-rs` binary:

```sh
cd bench/l3/phonequeue
python3 run.py --lair-copy /path/to/pinned/lair --rounds 5
```

Use `--only structure`, `--only cases`, `--only mutants`, or `--only perf` to select a check. Use `PRUVC_RS` or `CLANG` to select an installed compiler. Omitting `--lair-copy` reads the pinned files with `git show` in the local Lair checkout. Generated files go in `work/`.
