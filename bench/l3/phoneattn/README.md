# Phone attention shape (phoneattn)

Pinned Lair commit `dc75b4738`, files `src/remote/phone-shapes.ts` and `src/shared/i18n/wire.ts` (the judge checks both sha256 sums and asserts every cut line).

| Port | TypeScript lines |
| --- | --- |
| `attention_of(item, structured, browser)` | phone-shapes.ts 1508–1531 (`attentionOf`) |
| `attention_differs(items)` | phone-shapes.ts 1500–1502 (`attentionDiffers`) |
| private `push_kind_label`, `push_kind`, `AKind` | phone-shapes.ts 167–171 (`ATTENTION_KIND`) and the summary label table inside `attentionOf` |
| private `cut`, `first_line`, `push_first`, `put`, `put_i18n`, `push_arg`, `is_wire_text`, `scrub` and its byte scan | phone-shapes.ts 37, 39–42, 44–52, 1185–1213; wire.ts 39–46; copied read-only from `bench/l3/delegview` |

`attention_of` returns the `JSON.stringify` text of the object the phone gets for one thing to check, keys in Lair's insertion order, in one pass into one reserved `String`. Approval kinds `mcp-tool` (always) and `app-action` (when the connection is not `structured`) are written as `command`. A browser-handoff approval, or a `browser-wait` item, has its `detail` scrubbed; a handoff on a phone that does not announce browser approvals gets the fixed handoff sentence built from `reason ?? detail`.

The host keeps the record field types of `src/shared/attention.ts`: text fields arrive as UTF-8, counts as integers, enum fields as their names, and each `*I18n` value after the `typeof` reads of `isWireText`.

| Shape | Reason |
| --- | --- |
| `Item.count: Option<usize>`, `checks: Option<Checks>`, `approval: Option<Ap>` | Records of scalars and `String`s only; no `Vec` under an `Option` (GAPFIX11-D1). |
| `WireText { has_args, args }` | `Option<Vec<_>>` in an entry record is refused (GAPFIX11-D1). Same in hand. |
| `attention_differs` reads the approval through `app_action_item(vec_get::<Item>(items, i))` | Same as hand (`app_action_item(&items[i])`): a read parameter is a borrow, so nothing is copied (rs/rust emits `&items[i]`, rs/llvm passes the element pointer). Since GAPFIX-20 the inline `match vec_get::<Item>(items, i).approval` also compiles and measures the same; the cost in LMAPWN-P3 is at the entry boundary, not here. |
| Writes stop at 2^39 bytes (`lit`, `text_val`, …) | These guards prove the push bounds without per-element requires. The judged range never reaches them. Same in hand. |

## Known differences

| Row | What differs | Judge handling |
| --- | --- | --- |
| KD-TN1 | `cut` slices at UTF-16 units. Inside a surrogate pair Lair keeps a lone surrogate; Pruv texts are UTF-8 and write U+FFFD there. | The judge runs a spec lane (`toWellFormed`) next to the raw Lair lane; rows where they differ carry the tag `KD-TN1` and the port is compared with the spec lane. Every other row must agree with Lair. |

The contract gives `attention_of` a result at least `len(key) + 8` bytes long; the requires bound each top-level text to 1e6 for the capacity reserve.

```sh
cd bench/l3/phoneattn
python3 run.py --lair-copy /path/to/pinned/lair --rounds 5
```

Use `--only structure`, `--only cases`, `--only mutants`, or `--only perf`. Use `PRUVC_RS` or `CLANG` to select an installed compiler. Omitting `--lair-copy` reads the pinned files with `git show` in the local Lair checkout. Generated files go in `work/`. Smoke perf cells: `attention_of_S` (1e6 calls), `_M` (4 KiB handoff reason with paths, 1e4), `_L` (64 KiB multi-line detail, 100), `attention_differs_M` (1000 items, 1e4).
