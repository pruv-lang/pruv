# Work card, app action line, file versions (cardver)

Pinned Lair commit `dc75b4738`, files `src/remote/phone-shapes.ts` and `src/shared/i18n/wire.ts` (the judge checks both sha256 sums and asserts every cut line).

| Port | TypeScript lines |
| --- | --- |
| `work_card_of(card, halted, auto)` | phone-shapes.ts 423–434 (`workCardOf`) |
| `app_action_line_of(r)` | phone-shapes.ts 437–445 (`appActionLineOf`) |
| `file_version_list_of(list)` | phone-shapes.ts 979–1001 (`fileVersionListOf`) |
| `file_version_view_of(v)` | phone-shapes.ts 1004–1012 (`fileVersionViewOf`) |
| private `pick_set`, `push_strings` | phone-shapes.ts 313–317 (`pickSet`) |
| private `cut`-free text helpers `lit`, `text_val`, `uint_val`, `put`, `put_uint`, `put_i18n`, `push_arg`, `is_wire_text` | phone-shapes.ts 44–52, 1185–1213 (the `scrubArgs` step is dropped: these four functions never scrub); wire.ts 39–46; copied from `bench/l3/phoneattn` / `delegview` |

Each entry returns the `JSON.stringify` text of the object the phone gets, keys in Lair's insertion order, in one pass into one reserved `String`. Enum fields arrive as names and are written through nine small name writers.

| Shape | Reason |
| --- | --- |
| `Card.verify`, `Card.conflicts`, `List.sources`: flag + `Vec` in Pruv, `Option<Vec>` in hand | `Option<Vec>` in an entry record is refused (GAPFIX11-D1); the harness converts at the boundary. GAPS row LMAPWO-D1. |
| `Card.targets`, `Card.state`, `Rec.display` as `Option<record>` / `Option<enum>` | Records of scalars and `String`s only. |
| Counts are `usize` | A `u32` count is not available (LMAPWB-G1). Judged inputs stay within 2^53-1, the JS number range. |
| Writes stop at 2^39 bytes | These guards prove the push bounds without per-element requires; the judged range never reaches them. Same in hand. |

`file_version_list_of` carries the loop invariant `len(o) >= len(list.name) + 8` so the ensures survives the loop.

## Known differences

| Row | What differs | Judge handling |
| --- | --- | --- |
| KD-TN1 | `cut` slices at UTF-16 units; inside a surrogate pair Lair keeps a lone surrogate, Pruv texts are UTF-8 and write U+FFFD. | A spec lane (`toWellFormed`) next to the raw Lair lane; rows where they differ carry `KD-TN1` and are compared with the spec lane. |

```sh
cd bench/l3/cardver
python3 run.py --lair-copy /path/to/pinned/lair --rounds 5
```

Use `--only structure`, `--only cases`, `--only mutants`, or `--only perf`. Use `PRUVC_RS` or `CLANG` to select an installed compiler. Generated files go in `work/`. Smoke perf cells: `work_card_of_S` (1e6), `_M` (50 done, 200 verify, 50 conflicts, 1e4), `app_action_line_of_S` (1e6), `file_version_list_of_M` (100 versions x 20 sources, 1e4), `_L` (5000 versions, 100), `file_version_view_of_M` (two 64 KiB texts, 1e4).
